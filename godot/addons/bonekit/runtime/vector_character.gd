class_name VectorCharacter
extends CharacterBody2D
## Runs every character made by the builder.
## A game drives it with move(), jump(), attack(), hurt(), defeat(), revive(), play(), react(), set_state(), set_value() and look_to(), and listens to the signals.
## The AnimationTree plays the locomotion clips; this script adds the steps of the feet, lays one-shot clips on top,
## and solves springs, foot locking, leg IK and the face.
## Where the Rust core is there, that does all of it in a fraction of the time, and this script only
## stands in front of it. Both do what docs/runtime-spec.md says. A game does not notice which one runs.

## Every started attack sends attack_started and attack_finished once, also when it is cut short. So does each strike of a chain.
## hit_started and hit_ended frame the active part; they are skipped only if the attack is cut before it.
signal attack_started
signal hit_started
signal hit(target: Node2D)            ## once per target per attack
signal hit_ended
signal attack_finished
signal hurt_finished
signal blocked                        ## a hit met the block instead of hurting
signal stun_finished                  ## once per stun, also when defeat ends it
signal defeat_finished                ## lies still now
signal revived                        ## back on its feet and controllable
signal clip_mark(mark: StringName, clip: StringName)     ## passed a mark that the file has in this clip, for a sound for example
signal clip_completed(clip: StringName)                  ## a clip of its own played to its end
signal clip_cut(clip: StringName)                        ## something cut it short
signal clip_finished(clip: StringName)                   ## one or the other, right after it
signal landed
signal footstep(leg: StringName)

## Calms every character of the game, for players who are sensitive to motion and for weak devices. May change while playing.
static var reduced_motion_everywhere := false

@export var player_input := true     ## reads arrows, ui_accept, Shift and X itself; the first call to move() turns it off
@export var size := 1.0:             ## size of the drawing in the world; speeds follow it. May change while playing
	set(value):
		size = value
		if hit_area:
			_fit()
@export var walk_speed := 260.0      ## px/s at the built size; the steps always match the real speed
@export var run_speed := 600.0
@export var jump_speed := 1000.0
@export var gravity := 1.0           ## 2 falls twice as hard; with it, jump_speed sets how quick a jump is
## Keeps only the motion that shows what the character does: hanging parts and the standing body hold still, nothing
## squashes or bounces, no dust. Speeds, attacks and signals keep their timing. May change while playing.
@export var reduced_motion := false
## Physics layers the attack can hit.
@export_flags_2d_physics var hit_mask := 1:
	set(value):
		hit_mask = value
		if hit_area:
			hit_area.collision_mask = value

## Read by the AnimationTree.
var moving := false
var jumping := false          ## crouched, about to leave the ground
var grounded := true
var landed_for := 1.0         ## seconds since touching down
var settled := true           ## the landing is over, sooner when running on
var airborne_for := 0.0       ## seconds off the ground, so walking off a ledge also falls

var direction := 0.0          ## -1 left to 1 right; parts of 1 walk or run slower
var running := false
var down := false             ## defeated: ignores everything until revive()

const BLOCKED_PUSH := 0.3     ## part of the push that still moves a character who blocks

## Written by the animation clips.
@export_group("Face")
@export var look := Vector2.ZERO     ## -1..1, turns the face and the eyes
@export var lid := 0.12              ## 0 open, 1 closed
@export var lid_bend := 0.0          ## closed-eye arc: 0 sleepy, 1 happy
@export var brow := 0.0              ## -1 frown, 1 raised
@export var mouth := 0.0             ## 0 closed, 1 wide open
@export var pupil := 1.0

## Filled in by the builder.
@export_group("Rig data")
@export var mascot := false          ## stands where it is put and plays clips: the orders of a game do nothing
@export var built_size := 1.0
@export var crouch_time := 0.2
@export var gaits: Dictionary        ## walk and run: stride, duty, cycle, loops
@export var actions: Dictionary      ## one-shot clip -> settings
@export var states: Array[Dictionary]     ## lasting states, the later ones over the earlier: name, fade, anim, tracks
@export var reactions: Dictionary    ## click, double_click, hold and seen -> the clips that answer it, in turn
@export var seen_again := false      ## answers `seen` each time and not once
@export var values: Array[Dictionary]     ## numbers that pick the moment in a clip, the later ones over the earlier: name, clip, anim, ease, and still or -1
@export var gaze: Dictionary         ## what goes after a point: from, reach and moves, or nothing without eyes and [follow]
@export var lower: Array             ## channels the steps keep while a one-shot plays on the move
@export var channels: Dictionary     ## channel -> [node, property]
@export var shows: Dictionary        ## part -> {nodes, rest}
@export var effects: Array[Dictionary]
@export var fades: Array[Dictionary]      ## what can be seen in part, the outermost first: number, layers, shadow, twin
@export var places: Dictionary       ## where a node usually lies -> where it lies because it fades
@export var legs: Array[Dictionary]
@export var springs: Array[Dictionary]
@export var face: Dictionary
@export var motion: PackedByteArray  ## what the Rust core needs of the character file
@export var motion_id := ""          ## the same for all copies of one character
@export var sides: Dictionary        ## what changes roles when it faces left: bones [[node, node]], parts {part: the one in its place}

var _wants_jump := false
var _crouch := 0.0
var _facing := 1.0
var _turn := 1.0
var _last_pos: Vector2
var _foot := {}
var _particles := {}
var _floor_y := 0.0
var _phase := 0.0             ## steps taken, in cycles
var _steps := 0.0             ## how much the feet follow the steps: 0 standing, 1 walking or running
var _run := 0.0               ## 0 walk, 1 run
var _brake := 0.0
var _ground := 1.0            ## 1 on the ground, 0 in the air, eased
var _layers: Array[Dictionary] = []     ## one-shots, the newest last; older ones are fading out
var _lasting := {}            ## lasting state -> {on, time, weight}, for the ones that were ever switched
var _numbers := {}            ## value -> the number that it was given last, for the ones that were ever given one
var _needles: Array[Dictionary] = []     ## of each of values where it is and how fast it goes, and whether its number keeps coming
var _answered := {}           ## event -> how often it was answered
var _to := Vector2.INF        ## the point of the world that it looks at
var _gaze: Array[Dictionary] = []     ## of each of gaze.moves where it is and how fast it goes: to the side, down, and how much it follows at all
var _begun := false           ## a tick has passed, so that a lasting state has something to fade from
var _hit_phase := 0           ## of the running attack: 0 before, 1 during, 2 after the active part
var _hit_targets := []
var _next := &""              ## strike of the chain that was asked for and waits for its moment
var _guard := false           ## block() is held
var _stun := 0.0              ## seconds of stun left
var _freeze := 0.0
var _off := {}                ## part -> hidden by a clip or [rest]
var _seen := []               ## how much is seen of each of fades, as it was shown last
var _veils := {}              ## number of an eye -> its shapes while it fades with something: [node, usual material, the other one]
var _burst := {}              ## effect shown where an attack connects
var _events: Array[Callable] = []
var _held := false
var _calm := false            ## plays the calm clips now
var _lively: AnimationLibrary ## the clips as they were built
var _core: RefCounted         ## the Rust core, or null: then this script does everything itself

@onready var rig: Node2D = $Rig
@onready var tree: AnimationTree = $AnimationTree
@onready var hit_area: Area2D = get_node_or_null("HitArea")     ## a mascot has none


func _ready() -> void:
	_last_pos = global_position
	_floor_y = global_position.y
	for leg in legs:
		_foot[leg.target] = {offset = 0.0, lock = NAN, step = -1.0, from = 0.0, x = 0.0}
	if size != built_size and not mascot:
		_fit()
	if hit_area:
		hit_area.collision_mask = hit_mask
		# Scenes from an older import have this off, and then no attack finds a StaticBody2D. See _build_hit_area().
		hit_area.set_deferred("monitorable", true)
		hit_area.body_entered.connect(_touched)
		hit_area.area_entered.connect(_touched)
	if _wants_core():
		_core = ClassDB.class_call_static(&"BonekitCore", &"make", self, motion_id, motion)
	if _core:
		tree.active = false
		for event: StringName in _answered:     # asked for before it entered the game
			for i in _answered[event]:
				_core.react(event)
		if not _layers.is_empty() and _playing() in own_clips() and _core.state() != _playing():
			_core.play(_playing())
			_layers.clear()
		for state: String in _lasting:
			_core.set_state(state, _lasting[state].on)
		for value: String in _numbers:
			_core.set_value(value, _numbers[value])
		if _to.is_finite():
			_core.look_to(_to)
	else:
		tree.mixer_applied.connect(_after_animation)


## The project setting bonekit/runtime says which runtime plays: "auto" takes the Rust core where its library is there,
## "gdscript" never does, and "rust" complains when it is missing. It counts for characters that enter the game from then on.
func _wants_core() -> bool:
	var which: String = ProjectSettings.get_setting_with_override(&"bonekit/runtime") if ProjectSettings.has_setting("bonekit/runtime") else "auto"
	if which == "gdscript":
		return false
	if ClassDB.class_exists(&"BonekitCore") and motion:
		return true
	if which == "rust":
		push_error("%s: the Rust core is not there, so the runtime in GDScript plays. tools/build-core.sh of Bonekit builds it." % name)
	return false


## Which runtime plays this character: "rust" or "gdscript".
func runtime() -> StringName:
	return &"rust" if _core else &"gdscript"


## Collision box and dust follow `size`.
func _fit() -> void:
	var k := size / built_size
	if not has_meta("box"):
		set_meta("box", $Shape.shape.size)
		$Shape.shape = $Shape.shape.duplicate()
	$Shape.shape.size = get_meta("box") * k
	$Shape.position = Vector2(0, -$Shape.shape.size.y / 2.0)
	$Dust.scale = Vector2.ONE * k
	$Trail.scale = Vector2.ONE * k


# --- for games ---------------------------------------------------------------

## Keeps moving this way until the next call. direction -1..1, 0 stops.
func move(to: float, run := false) -> void:
	if mascot:
		return
	player_input = false
	direction = clampf(to, -1.0, 1.0)
	running = run


func jump() -> void:
	if _core:
		_core.jump()
		return
	_wants_jump = true


## Strikes with what fits the moment: standing, on the run or in the air. False if it cannot right now.
## Called again during a strike it goes on with the next one of the chain, if the character has one and the moment is right.
## `again` cuts a running attack short and starts anew, for games that fire faster than the clip. The old one sends
## attack_finished before the new one sends attack_started.
func attack(again := false) -> bool:
	if mascot:
		return false
	if _core:
		var answer: bool = _core.attack(again)
		_tell()
		return answer
	if not can_act():
		return false
	if not again and _attacking():
		return _ask_next()
	var clip := &"attack"
	if not grounded:
		clip = &"attack_air"
	elif _run > 0.5 and actions.has("attack_run"):
		clip = &"attack_run"
	return _strike(clip)


## Which strike of the chain is running: 1 for the first, 0 when it does not attack.
func strike() -> int:
	if _core:
		return _core.strike()
	return maxi(1, String(_playing()).trim_prefix("attack").to_int()) if _attacking() else 0


## Holds its guard up until block(false). Whatever is stronger, such as an attack, goes first, and the guard comes back after it.
func block(on := true) -> void:
	if mascot:
		return
	_guard = on and _knows(&"block")
	if _core:
		_core.block(_guard)


## Reels for this long and cannot act. A second stun never shortens the first. Nothing happens to a defeated character.
func stun(seconds := 1.0) -> void:
	if mascot or down or not _knows(&"stun"):
		return
	if _core:
		_core.stun(seconds)
		return
	jumping = false
	_stun = maxf(_stun, seconds)
	_hold_states()


## Recoils. `push` is an optional knockback in px/s, for example Vector2(-300, -200).
## False if it does not hurt: defeated, or blocked. A block stops what comes from the front, and what has no direction.
func hurt(push := Vector2.ZERO) -> bool:
	if mascot:
		return false
	if _core:
		var answer: bool = _core.hurt(push)
		_tell()
		return answer
	if down:
		return false
	if _blocking() and push.x * _facing <= 0.0:
		velocity += push * BLOCKED_PUSH
		_start(&"block", false, true)     # the guard jerks and comes up again
		blocked.emit()
		return false
	jumping = false
	_start(&"hurt")
	velocity += push
	return true


## Falls down and stays there. In the air it first drops to the ground.
func defeat() -> void:
	if mascot:
		return
	if _core:
		_core.defeat()
		return
	if down:
		return
	down = true
	jumping = false
	if _stun > 0.0:
		_stun = 0.0
		_events.append(stun_finished.emit)
	if grounded:
		_start(&"defeated")
	else:
		_start(&"hurt", true)


func revive() -> void:
	if _core:
		_core.revive()
		return
	if down and _playing() != &"get_up":
		_start(&"get_up")


## Plays a clip of the character's own, such as a wave. Everything else cuts it short, and while one of those runs it is refused.
func play(clip: StringName) -> bool:
	if _core:
		return _core.play(clip)
	if not actions.has(clip) or not can_act() or _attacking() or _blocking():
		return false
	_start(clip)
	return true


## Plays what the file answers to click, double_click, hold or seen, the next clip each time. The game says when it happens.
## False if the file has no answer, or if it cannot play now.
func react(event: StringName) -> bool:
	if _core:
		return _core.react(event)
	var clips: Array = reactions.get(event, [])
	var times: int = _answered.get(event, 0)
	if clips.is_empty() or event == &"seen" and times and not seen_again or not play(clips[times % clips.size()]):
		return false
	_answered[event] = times + 1
	return true


## Switches a lasting state of the file on or off, such as hover, on or listening. It holds until it is switched again, also
## under the clips that play meanwhile, and several can be on at once. False if the file has none of this name.
func set_state(state: StringName, on := true) -> bool:
	if _core:
		return _core.set_state(state, on)
	if not _has_state(state):
		return false
	_lasting.get_or_add(state, {on = false, time = 0.0, weight = 0.0}).on = on
	return true


## So set("listening", true) does the same here as on a page. A property of the node with the same name goes first.
func _set(property: StringName, value: Variant) -> bool:
	return _has_state(property) and not property in self and set_state(property, true if value else false)


func _has_state(state: StringName) -> bool:
	return states.any(func(s): return s.name == state)


## Gives a value of the file its number from 0 to 1, which picks the moment in a clip: how full something is, how far along. A
## number that jumps is eased, as the file says. False if the file has none of this name.
func set_value(value: StringName, number: float) -> bool:
	if not values.any(func(v): return v.name == value):
		return false
	if not is_nan(number):
		_numbers[value] = clampf(number, 0.0, 1.0)
		if _core:
			_core.set_value(value, _numbers[value])
	return true


## The number that a value of the file was given last, 0 before that.
func get_value(value: StringName) -> float:
	return _numbers.get(value, 0.0)


## Its eyes and its head, and whatever [follow] of its file names, go after a point of the world until look_ahead(). For
## something that moves call it again and again, as with get_global_mouse_position(). False if nothing of it can follow.
func look_to(point: Vector2) -> bool:
	_to = point
	if _core:
		_core.look_to(point)
	return not gaze.is_empty()


## Ends look_to(), without a jerk.
func look_ahead() -> void:
	_to = Vector2.INF
	if _core:
		_core.look_ahead()


## Freezes the pose for a moment, to give a hit its weight. 0.05 to 0.1 feels strong.
func hit_stop(seconds := 0.07) -> void:
	if _core:
		_core.hit_stop(seconds)
		return
	_freeze = maxf(_freeze, seconds)


## The names of the clips that only this character has.
func own_clips() -> Array:
	return actions.keys().filter(func(c): return not (c in ["block", "stun", "hurt", "defeated", "get_up"] or actions[c].has("active")))


func can_act() -> bool:
	if _core:
		return _core.can_act()
	return not down and _playing() != &"hurt" and _stun <= 0.0


## idle, walk, run, crouch, air, land, attack, block, stun, hurt, defeated, get_up, or the name of an own clip.
func state() -> StringName:
	if _core:
		return _core.state()
	var now := _playing()
	if now:
		return &"attack" if _attacking() else now
	var s: StringName = tree.get("parameters/playback").get_current_node()
	return &"run" if s == &"walk" and _run > 0.5 else s


## 1 right, -1 left.
func facing() -> float:
	if _core:
		return _core.facing()
	return _facing


func face_towards(x: float) -> void:
	if _core:
		_core.face_towards(x)
	elif x:
		_facing = signf(x)


# --- every tick --------------------------------------------------------------

func _physics_process(dt: float) -> void:
	if _core:
		if player_input and not _core.is_held():
			_read_keys()
		if _core.tick(dt, direction, running, size, walk_speed, run_speed, jump_speed, gravity, reduced_motion or reduced_motion_everywhere):
			_tell(true)
			_core.pose()
		return
	if _calm != (reduced_motion or reduced_motion_everywhere):
		_calm = not _calm
		_change_clips()
	if _freeze > 0.0:
		_freeze -= dt
		tree.process_mode = Node.PROCESS_MODE_DISABLED
		return
	tree.process_mode = Node.PROCESS_MODE_INHERIT
	if player_input:
		_read_keys()
	if _stun > 0.0:
		_stun -= dt
		if _stun <= 0.0:
			_events.append(stun_finished.emit)
	if mascot:
		_stand(dt)
	else:
		_move(dt)
	_advance_layers(dt)
	_hold_states()
	_advance_states(dt)
	_advance_values(dt)
	_follow_point(dt)
	_show_effects(dt)
	_send()     # last, so a game may call anything from a signal


func _read_keys() -> void:
	direction = Input.get_axis("ui_left", "ui_right")
	running = Input.is_physical_key_pressed(KEY_SHIFT)
	if Input.is_action_just_pressed("ui_accept"):
		jump()
	var strike := Input.is_physical_key_pressed(KEY_X)
	if strike and not _held:
		attack()
	_held = strike


## Sends what the Rust core has to say: with `all` at the end of a tick, otherwise only what an order has caused at once.
func _tell(all := false) -> void:
	while true:
		var heard: Array = _core.next(all)
		if heard.is_empty():
			return
		emit_signal.callv(heard)


func _send() -> void:
	var now := _events
	_events = []
	for e in now:
		e.call()


func _move(dt: float) -> void:
	var k := size / built_size
	var walk := walk_speed * k
	var run := run_speed * k
	var want := direction if can_act() else 0.0
	var was_grounded := grounded
	grounded = is_on_floor()
	if grounded and not was_grounded and airborne_for > 0.08:
		if not _calm:
			$Dust.restart()
		landed_for = 0.0
		_events.append(landed.emit)
	landed_for = landed_for + dt if grounded else 0.0
	airborne_for = 0.0 if grounded else airborne_for + dt
	settled = landed_for > lerpf(0.28, 0.1, _run)
	if grounded and down and _playing() == &"hurt":
		_start(&"defeated")
	var speed := absf(velocity.x)
	if grounded and not jumping and _wants_jump and can_act():
		jumping = true
		# A running jump pushes off in passing instead of squatting first.
		_crouch = crouch_time * lerpf(1.0, 0.4, _run)
	_wants_jump = false
	# Turns only once the old speed is gone: it brakes facing forward, then leaves the other way.
	if absf(want) > 0.1 and grounded and not jumping and velocity.x * want >= -0.2 * walk * absf(want):
		_facing = signf(want)
	var target := want * (run if running and not _blocking() else walk)
	if grounded:
		# A standing jump and a landing plant the feet, so the character stops there unless it runs.
		if (jumping or landed_for < 0.2) and _run < 0.3 and speed < walk * 1.2:
			target = 0.0
		var rate := walk * 6.5 if absf(target) <= walk and speed <= walk * 1.05 else run * (4.6 if absf(target) < speed or target * velocity.x < 0.0 else 3.4)
		if not can_act():
			rate = walk * 3.5
		velocity.x = move_toward(velocity.x, target, dt * rate)
	elif want:
		velocity.x = move_toward(velocity.x, want * maxf(speed, walk * 1.35), dt * walk * 3.0)
	if jumping:
		_crouch -= dt
		if _crouch <= 0.0:
			jumping = false
			grounded = false
			airborne_for = 0.1
			velocity = Vector2(want * maxf(speed, walk * 1.35) if want else velocity.x, -jump_speed * sqrt(k))
	velocity.y += dt * gravity * (2150.0 if velocity.y < 0.0 else 2600.0)
	move_and_slide()
	if is_on_floor():
		_floor_y = global_position.y
	_take_steps(dt, target, walk, run)
	moving = grounded and not jumping and can_act() and (absf(want) > 0.1 or absf(velocity.x) > 0.1 * walk)
	_turn_round(dt)
	if not is_on_floor():     # touching down stops the fall, and that must not look like the top of the jump
		tree.set("parameters/air/blend_position", clampf(velocity.y / 700.0, -1.0, 1.0))
	$Trail.emitting = not _calm and grounded and (_brake > 0.5 or _run > 0.4) and absf(velocity.x) > walk
	var height := clampf((_floor_y - global_position.y) / 260.0, 0.0, 1.0)
	$Shadow.position.y = _floor_y - global_position.y
	$Shadow.scale = Vector2.ONE * k * lerpf(1.0, 0.6, height)
	$Shadow.modulate.a = lerpf(1.0, 0.45, height)


## A quick squash through the turn; never thin enough to look like paper.
func _turn_round(dt: float) -> void:
	_turn = _facing if _calm else move_toward(_turn, _facing, dt * 20.0)
	var thin := lerpf(0.55, 1.0, absf(_turn))
	rig.scale = Vector2(size * thin * (signf(_turn) if _turn else _facing), size * (2.0 - thin) ** 0.15)


## All that a mascot does in the world.
func _stand(dt: float) -> void:
	_turn_round(dt)
	$Shadow.scale = Vector2.ONE * size / built_size


## Advances the step cycle by the distance really covered, so a planted foot moves back exactly as fast as the ground.
func _take_steps(dt: float, target: float, walk: float, run: float) -> void:
	var speed := absf(velocity.x)
	var stepping := grounded and can_act() and speed > 0.05 * walk
	_steps = move_toward(_steps, 1.0 if stepping else 0.0, dt * 9.0)
	_run = move_toward(_run, clampf(inverse_lerp(walk, run, speed), 0.0, 1.0), dt * 6.0)
	_ground = move_toward(_ground, 1.0 if grounded else 0.0, dt * 10.0)
	var braking := grounded and speed > 0.5 * walk and (target * velocity.x < 0.0 or absf(target) < speed - 0.5 * walk)
	_brake = move_toward(_brake, minf(speed / walk, 1.0) if braking else 0.0, dt * 9.0)
	var before := _phase
	_phase += speed * dt / (lerpf(gaits.walk.stride / gaits.walk.duty, gaits.run.stride / gaits.run.duty, _run) * size)
	if grounded and _steps > 0.5:
		for leg in legs:
			var at := _leg_phase(leg)
			if floorf(_phase - at) > floorf(before - at):
				_events.append(footstep.emit.bind(leg.name))
	for g in ["walk", "run"]:
		tree.set("parameters/walk/%s_at/seek_request" % g, fposmod(_phase, gaits[g].loops) * gaits[g].cycle)
	tree.set("parameters/walk/run_mix/blend_amount", _run)
	tree.set("parameters/walk/brake_mix/blend_amount", _brake)


func _leg_phase(leg: Dictionary) -> float:
	return lerpf(leg.walk.phase, leg.run.phase, _run)


## Where the steps put a foot, as an offset from standing, and how far it is rolled.
func _step(leg: Dictionary) -> Array:
	var g := {}
	for key in leg.walk:
		g[key] = lerpf(leg.walk[key], leg.run[key], _run)
	var duty: float = lerpf(gaits.walk.duty, gaits.run.duty, _run)
	var stride: float = lerpf(gaits.walk.stride / gaits.walk.duty, gaits.run.stride / gaits.run.duty, _run) * duty
	var p := fposmod(_phase - g.phase, 1.0)
	var q := (p - duty) / (1.0 - duty)
	var roll: float
	if p < duty:
		roll = g.roll * smoothstep(0.62, 1.0, p / duty) - g.toe * (1.0 - smoothstep(0.0, 0.14, p / duty))
	else:
		roll = lerpf(g.roll + 18.0 * sin(PI * minf(q * 2.0, 1.0)), -g.toe, smoothstep(0.15, 1.0, q))
	# While the toes are up the foot turns on its heel, so the ball rides higher.
	var heel: float = g.heel * sin(deg_to_rad(maxf(0.0, -roll)))
	if p < duty:
		return [Vector2(stride * (0.5 - p / duty), -heel), deg_to_rad(roll)]
	# The swing starts and ends at ground speed, so there is no slide and no pop at contact.
	var slope := -stride * (1.0 - duty) / duty
	var x := (2*q*q*q - 3*q*q + 1) * -stride / 2.0 + (q*q*q - 2*q*q + q) * slope + (3*q*q - 2*q*q*q) * stride / 2.0 + (q*q*q - q*q) * slope
	return [Vector2(x, -g.lift * sin(PI * pow(q, 0.85)) - heel), deg_to_rad(roll)]


# --- reduced motion ----------------------------------------------------------

func _change_clips() -> void:
	var player: AnimationPlayer = $AnimationPlayer
	if _lively == null:
		_lively = player.get_animation_library("")
	if not _lively.has_meta("calm"):     # made once for all copies of this character
		_lively.set_meta("calm", _calm_clips())
	player.remove_animation_library("")
	player.add_animation_library("", _lively.get_meta("calm") if _calm else _lively)
	_particles.clear()


## The same clips with the same lengths, in which fewer things move.
func _calm_clips() -> AnimationLibrary:
	var idle := _lively.get_animation("idle")
	var body := rig.get_node("Skel").get_child(0)     # the root bone, which squashes
	var still := {NodePath("%s:scale" % get_path_to(body)): Vector2.ONE}
	for chain in springs:
		for bone: NodePath in chain.bones:
			var path := NodePath("%s:rotation" % bone)
			still[path] = _average(idle, path)
	var squash: NodePath = still.keys()[0]
	var sinks := false
	if _lively.has_animation("defeated"):
		var falls := _lively.get_animation("defeated")
		var flat := falls.find_track(squash, Animation.TYPE_VALUE)
		sinks = flat >= 0 and falls.value_track_interpolate(flat, falls.length).y < 0.8
	var trunk := NodePath("%s:position" % get_path_to(body.get_child(0)))
	var out := AnimationLibrary.new()
	for clip in _lively.get_animation_list():
		var a: Animation = _lively.get_animation(clip).duplicate()
		for i in a.get_track_count():
			var path := a.track_get_path(i)
			if path == squash and sinks and clip in [&"defeated", &"get_up"]:
				pass     # a body of any build falls by sinking flat, which has to be seen
			elif still.has(path):
				_hold(a, i, still[path])
			elif clip == &"idle" and path != ^".:lid":     # still blinks
				_hold(a, i, a.value_track_interpolate(i, 0.0))
			elif path == trunk and clip in [&"walk", &"run"] or clip == &"stun" and path != ^".:lid" and path != ^".":
				_hold(a, i, _average(a, path))
			elif path == trunk and clip == &"land":     # dips a little and does not bounce back up
				var end: Vector2 = a.value_track_interpolate(i, a.length)
				for k in a.track_get_key_count(i):
					a.track_set_key_value(i, k, end + 0.4 * ((a.track_get_key_value(i, k) as Vector2) - end).max(Vector2(-INF, 0.0)))
		out.add_animation(clip, a)
	return out


## A lasting state without movement: what repeats holds its middle, and what does not its end.
func _calm_state(a: Animation) -> Animation:
	if not a.has_meta("calm"):     # made once for all copies of this character
		var still: Animation = a.duplicate()
		for i in a.get_track_count():
			_hold(still, i, _middle(a, i) if a.loop_mode else a.value_track_interpolate(i, a.length))
		a.set_meta("calm", still)
	return a.get_meta("calm")


func _hold(a: Animation, track: int, value: Variant) -> void:
	while a.track_get_key_count(track):
		a.track_remove_key(track, 0)
	a.track_insert_key(track, 0.0, value)


func _average(a: Animation, path: NodePath) -> Variant:
	return _middle(a, a.find_track(path, Animation.TYPE_VALUE))


func _middle(a: Animation, track: int) -> Variant:
	var sum: Variant = a.value_track_interpolate(track, 0.0)
	for n in range(1, 24):
		sum += a.value_track_interpolate(track, a.length * n / 24.0)
	return sum / 24.0


# --- one-shot clips ----------------------------------------------------------

func _playing() -> StringName:
	return &"" if _layers.is_empty() or _layers[-1].leaving else _layers[-1].clip


## What makes an attack is that it hits. A clip of its own may be called attack_big and is none.
func _attacking() -> bool:
	return not _playing().is_empty() and _layers[-1].set.has("active")


func _knows(clip: StringName) -> bool:
	if not actions.has(clip):
		push_warning("%s was built before [%s] existed. Build it again." % [name, clip])
	return actions.has(clip)


func _blocking() -> bool:
	return _playing() == &"block" and _layers[-1].held


## Stun and block last as long as they are asked for, and show whenever nothing stronger runs:
## defeated, hurt, stun, attack, block, own clips.
func _hold_states() -> void:
	var now := _playing()
	if not now.is_empty() and _layers[-1].held and not (_stun > 0.0 if now == &"stun" else _guard):
		_end_current()
		now = &""
	if down or now == &"hurt" or not now.is_empty() and _layers[-1].held and (now == &"stun" or _stun <= 0.0):
		return
	if _stun > 0.0:
		_start(&"stun", false, true)
	elif _guard and grounded and not jumping and not _attacking():
		_start(&"block", false, true)


func _strike(clip: StringName) -> bool:
	if not can_act():     # something in between, such as a hit answered at the end of the strike before
		return false
	if _attacking():     # cut short: its end is told before the new start
		_end_current()
		_send()
		if not can_act() or _attacking():     # a game that listens has already gone on by itself
			return _attacking()
	_start(clip)
	_hit_phase = 0
	_hit_targets.clear()
	_place_hit_area()
	attack_started.emit()
	return true


## The next strike of the chain waits until this one has done its work. `combo` in the clip says when it may be asked for.
func _ask_next() -> bool:
	var l := _layers[-1]
	var following := StringName("attack%d" % (strike() + 1))
	if l.clip == &"attack_air" or not grounded or not l.set.has("active") or not actions.has(following) or not actions[following].has("active"):
		return false
	var window: Array = l.set.get("combo", [l.set.active[0], l.anim.length])
	if l.time < window[0] or l.time > window[1]:
		return false
	_next = following
	return true


## `waiting` marks a recoil that only bridges the fall to the ground before lying down, `held` a block or a stun that lasts.
func _start(clip: StringName, waiting := false, held := false) -> void:
	_end_current()
	var a: Dictionary = actions[clip]
	var anim: Animation = $AnimationPlayer.get_animation(clip)
	_layers.append({clip = clip, anim = anim, set = a, time = 0.0, weight = 0.0, leaving = false, ended = false, waiting = waiting, held = held})


## Lets go of the running one-shot and reports it, whether it ran out or was cut short.
func _end_current() -> void:
	if _layers.is_empty() or _layers[-1].ended:
		return
	var l := _layers[-1]
	l.leaving = true
	l.ended = true
	_next = &""
	if l.held:
		return
	if l.set.has("active"):
		if _hit_phase == 1:
			_set_hitting(false)
		_hit_phase = 2
		_events.append(attack_finished.emit)
		return
	match l.clip:
		&"hurt":
			if not l.waiting:
				_events.append(hurt_finished.emit)
		&"defeated":
			pass
		&"get_up":
			down = false
			_events.append(revived.emit)
		_:
			_events.append((clip_completed if l.time >= l.anim.length else clip_cut).emit.bind(l.clip))
			_events.append(clip_finished.emit.bind(l.clip))


func _advance_layers(dt: float) -> void:
	for l in _layers:
		var before: float = l.time
		l.time += dt
		var fade: float = l.set.fade_out
		var stays: bool = l.set.hold or l.waiting or l.held
		var going: bool = l.leaving or (not stays and l.time > l.anim.length - fade)
		l.weight = move_toward(l.weight, 0.0 if going else 1.0, dt / maxf(fade if going else l.set.fade_in, 0.001))
		if l.leaving:
			continue
		for mark: Array in l.set.get("marks", []):
			if l.time >= mark[0] and (before < mark[0] or before == 0.0):
				_events.append(clip_mark.emit.bind(StringName(mark[1]), l.clip))
		if l.clip == &"defeated" and before < l.anim.length and l.time >= l.anim.length:
			_events.append(defeat_finished.emit)
		if l.set.has("active") and l == _layers[-1]:
			if _hit_phase == 0 and l.time >= l.set.active[0]:
				_hit_phase = 1
				_set_hitting(true)
			elif _hit_phase == 1 and l.time >= l.set.active[1]:
				_hit_phase = 2
				_set_hitting(false)
		if _next and _hit_phase == 2 and l == _layers[-1]:
			var following := _next
			_end_current()
			if grounded:
				_events.append(_strike.bind(following))
		elif not stays and l.time >= l.anim.length:
			_end_current()
	_layers = _layers.filter(func(l): return l.weight > 0.0 or not l.leaving)
	if _hit_phase == 1:
		_place_hit_area()


func _set_hitting(on: bool) -> void:
	hit_area.set_deferred("monitoring", on)
	hit_area.get_node("Shape").set_deferred("disabled", not on)
	_events.append(hit_started.emit if on else hit_ended.emit)


func _place_hit_area() -> void:
	var box: Rect2 = _layers[-1].set.hit
	var shape: CollisionShape2D = hit_area.get_node("Shape")
	shape.shape.size = box.size * size
	shape.position = box.get_center() * Vector2(_facing, 1.0) * size


func _touched(target: Node2D) -> void:
	if _core:
		if target != self:
			_core.touched(target)
			_tell()
		return
	if target == self or target in _hit_targets or _hit_phase != 1:
		return
	_hit_targets.append(target)
	for e in effects:
		if "hit" in e.clips:
			var box: Vector2 = hit_area.get_node("Shape").global_position
			# Between weapon and target, but never back over the attacker when the target stands close.
			var reach := maxf(0.0, (target.global_position.x - box.x) * _facing * 0.5)
			_burst = {effect = e, time = 0.0, at = box + Vector2((reach + 0.2 * hit_area.get_node("Shape").shape.size.x) * _facing, 0.0)}
	hit.emit(target)


# --- lasting states ----------------------------------------------------------

func _advance_states(dt: float) -> void:
	var at_once := _calm or not _begun
	_begun = true
	for s in states:
		var l: Dictionary = _lasting.get(s.name, {})
		if l.is_empty():
			continue
		if l.on or l.weight > 0.0:
			l.time += dt
		var goal := 1.0 if l.on else 0.0
		l.weight = goal if at_once else move_toward(l.weight, goal, dt / maxf(s.fade, 0.001))
		if not l.on and l.weight == 0.0:
			l.time = 0.0


# --- values ------------------------------------------------------------------

func _advance_values(dt: float) -> void:
	var first := _needles.is_empty()
	for i in values.size():
		var v := values[i]
		var number: float = _numbers.get(v.name, 0.0)
		if first:
			_needles.append({at = number, speed = 0.0, last = number, quiet = 1.0, flow = 0.0})
		var n := _needles[i]
		var before: float = n.at
		if not first:
			n.quiet += dt
			if number != n.last:
				if n.quiet <= 0.06:     # it keeps coming, as under a finger, and is eased less and less
					n.flow = minf(1.0, n.flow + n.quiet / 0.06)
				n.last = number
				n.quiet = 0.0
			if n.quiet > 0.06:
				n.flow = 0.0
		if _calm and v.still >= 0.0:
			n.at = v.still
			n.speed = 0.0
			continue
		var delay: float = v.ease * (1.0 - n.flow)
		if delay >= 0.01:
			var rate := 2.0 / delay
			var left := exp(-rate * dt)
			var off: float = n.at - number
			var push: float = n.speed + rate * off
			n.at = number + (off + push * dt) * left
			n.speed = (n.speed - rate * push * dt) * left
		if _calm or delay < 0.01 or absf(n.at - number) < 0.0005 and absf(n.speed) < 0.005:
			n.at = number
			n.speed = 0.0
		if first:
			continue
		for mark: Array in actions[v.clip].get("marks", []):
			if n.at * v.anim.length >= mark[0] and before * v.anim.length < mark[0]:
				_events.append(clip_mark.emit.bind(StringName(mark[1]), v.clip))


# --- following a point -------------------------------------------------------

func _follow_point(dt: float) -> void:
	if gaze.is_empty():
		return
	if _gaze.is_empty() or _calm:
		_gaze.assign(gaze.moves.map(func(_m): return {at = Vector3.ZERO, speed = Vector3.ZERO}))
	if _calm:
		return
	var goal := Vector3.ZERO
	if _to.is_finite() and not down:
		var far: Vector2 = ((_to - global_position) / Vector2(size * _facing, size) - gaze.from) / maxf(gaze.reach, 1.0)
		far = far * (2.0 - far.length()) if far.length() < 1.0 else far.normalized()
		goal = Vector3(far.x, far.y, 1.0)
	for i in _gaze.size():
		var g := _gaze[i]
		# Starts softly, arrives softly and never goes past where it was told to go.
		var rate: float = 2.0 / maxf(gaze.moves[i].delay, 0.01)
		var left := exp(-rate * dt)
		var off: Vector3 = g.at - goal
		var push: Vector3 = g.speed + rate * off
		g.at = goal + (off + push * dt) * left
		g.speed = (g.speed - rate * push * dt) * left
		var still: Vector3 = (g.at - goal).abs().max(g.speed.abs() / 10.0)
		if maxf(still.x, maxf(still.y, still.z)) < 0.0005:
			g.at = goal
			g.speed = Vector3.ZERO


## Adds to the pose what follows. Clips, values and lasting states that move the look keep it to themselves, as far as they are seen.
func _lay_gaze() -> void:
	for i in _gaze.size():
		var move: Dictionary = gaze.moves[i]
		var at: Vector3 = _gaze[i].at
		if move.property != &"look":
			var node: Node2D = get_node(move.node)
			if move.property == &"rotation":
				node.rotation += deg_to_rad(at.x * move.most.x + at.y * move.most.y)
			else:
				node.position += Vector2(at.x, at.y) * move.most
			continue
		var free := 1.0
		for s in states:
			var l: Dictionary = _lasting.get(s.name, {})
			if l and "look" in s.tracks:
				free *= 1.0 - smoothstep(0.0, 1.0, l.weight)
		for v in values:
			if "look" in actions[v.clip].tracks:
				free = 0.0
		for l in _layers:
			if "look" in l.set.tracks:
				free *= 1.0 - smoothstep(0.0, 1.0, l.weight)
		var way := Vector2(at.x, at.y)
		if i + 1 < _gaze.size():     # the eyes go ahead, and take a little back once the next one has come after
			var after: Vector3 = _gaze[i + 1].at
			way -= 0.2 * Vector2(after.x, after.y)
		look = look * (1.0 - at.z * free) + way.limit_length() * move.most * free


# --- laying over the pose ----------------------------------------------------

## Lays the values, the lasting states and the one-shots over the pose the AnimationTree made. Each touches only the channels it has keys for.
func _apply_layers() -> void:
	for part in shows:
		if not sides or not part in sides.parts.values():
			_show(part, shows[part].rest)
	for i in _needles.size():
		var v := values[i]
		_lay(v.anim, actions[v.clip].tracks, _needles[i].at * v.anim.length, 1.0, true, 1.0)
	for s in states:
		var l: Dictionary = _lasting.get(s.name, {})
		if l and l.weight > 0.0:
			_lay(_calm_state(s.anim) if _calm else s.anim, s.tracks, l.time, l.weight, l.weight > 0.5, 1.0)
	for l in _layers:
		# The steps keep the legs while moving, and the jump keeps them in the air, unless the clip is made for the air.
		var legs_free: float = 1.0 - _ground if l.set.air else _ground * (1.0 - _steps)
		_lay(l.anim, l.set.tracks, l.time, l.weight, l.weight > 0.5 or not l.leaving, legs_free)
	# Only now do the nodes hear of it. One that is hidden and shown again in the same tick is drawn anew with all its points,
	# which costs more than the rest of the tick. The mouth is left to _pose_face().
	for part: String in _off:
		for path: NodePath in shows[part].nodes:
			if path != face.get("mouth_open") and path != face.get("mouth_closed"):
				get_node(path).visible = not _off[part]


func _lay(anim: Animation, tracks: Array, time: float, faded: float, shows_parts: bool, legs_free: float) -> void:
	for i in anim.get_track_count():
		var channel: String = tracks[i]
		var value: Variant = anim.value_track_interpolate(i, fposmod(time, anim.length) if anim.loop_mode else minf(time, anim.length))
		if channel.ends_with(".show"):
			if shows_parts:
				_show(channel.trim_suffix(".show"), value)
			continue
		var weight: float = smoothstep(0.0, 1.0, faded) * (legs_free if channel in lower else 1.0)
		var node: Node = get_node(channels[channel][0])
		var property: StringName = channels[channel][1]
		if property == &"modulate:a":
			node.modulate.a = lerpf(node.modulate.a, value, weight)
		else:
			node.set(property, lerp(node.get(property), value, weight))


func _show(part: String, amount: float) -> void:
	var shown := amount > 0.5
	if sides and sides.parts.has(part):     # one of the two, by the way it faces
		var twin: String = sides.parts[part]
		if twin:
			_switch(twin, shown and _faces_left())
		shown = shown and not _faces_left()
	_switch(part, shown)


func _switch(part: String, shown: bool) -> void:
	_off[part] = not shown


func _faces_left() -> bool:
	return (_turn if _turn else _facing) < 0.0


## What one arm does the other one does now, so that each hand keeps what it holds.
func _change_sides() -> void:
	for pair in sides.bones:
		var a: Bone2D = get_node(pair[0])
		var b: Bone2D = get_node(pair[1])
		var moved := a.position - a.rest.origin
		a.position = a.rest.origin + b.position - b.rest.origin
		b.position = b.rest.origin + moved
		var turned := a.rotation
		a.rotation = b.rotation
		b.rotation = turned
		var grown := a.scale
		a.scale = b.scale
		b.scale = grown
	for i in fades.size():
		if fades[i].twin > i:
			var one: Node2D = get_node(fades[i].number)
			var other: Node2D = get_node(fades[fades[i].twin].number)
			var seen := one.modulate.a
			one.modulate.a = other.modulate.a
			other.modulate.a = seen


## Drawn effects such as a slash: a few pictures shown in turn while they turn and grow.
func _show_effects(dt: float) -> void:
	for e in effects:
		var t := -1.0
		if _burst and _burst.effect == e:
			_burst.time += dt
			t = _burst.time
		elif _playing() in e.clips:
			t = _layers[-1].time - e.start
		var node: Node2D = get_node(e.node)
		var count := node.get_child_count()
		var i := floori(t / e.step) if t >= 0.0 else -1
		if e.loop and i >= 0:
			i = 0 if _calm else i % count
		for n in count:
			node.get_child(n).visible = n == i
		var done := 0.5 if _calm else fposmod(t / (e.step * count), 1.0)
		node.rotation = deg_to_rad(lerpf(e.turn[0], e.turn[1], done))
		node.scale = Vector2.ONE * lerpf(e.grow[0], e.grow[1], done)
		if _burst and _burst.effect == e:
			node.global_position = _burst.at
			if i >= count:
				_burst = {}


# --- after the AnimationTree -------------------------------------------------

func _after_animation() -> void:
	var dt := get_physics_process_delta_time()
	var moved := (global_position - _last_pos) / Vector2(size * _facing, size)
	_last_pos = global_position
	if moved.length() > 150.0:     # placed somewhere else, not walked there: let feet and springs start fresh
		moved = Vector2.ZERO
		for f in _foot.values():
			f.lock = NAN
			f.offset = 0.0
			f.step = -1.0
	for leg in [] if mascot else legs:
		var target: Node2D = get_node(leg.target)
		var at := _step(leg)
		target.position += at[0] * _steps
		target.rotation += at[1] * _steps
	_apply_layers()
	_lay_gaze()
	if sides and _faces_left():
		_change_sides()
	if not _calm:
		for chain in springs:
			_spring_chain(chain, moved, dt)
	for leg in legs:
		_solve_leg(leg, _plant(leg.target, moved.x, dt))
	_pose_face()
	_pose_fades()


## Each bone's tip is dragged by a damped particle, so bones lag, overshoot and settle.
func _spring_chain(chain: Dictionary, moved: Vector2, dt: float) -> void:
	for i in chain.bones.size():
		var bone: Node2D = get_node(chain.bones[i])
		var xf := _in_rig(bone)
		var want: Vector2 = xf * (chain.tips[i] as Vector2)
		var p: Array = _particles.get_or_add(bone, [want, Vector2.ZERO])
		p[0] -= moved * chain.drag
		p[1] += (want - p[0]) * chain.stiffness * dt
		p[1] *= exp(-chain.damping * dt)
		p[0] += p[1] * dt
		var bend := (want - xf.origin).angle_to(p[0] - xf.origin)
		bone.rotation += clampf(bend, -chain.limit, chain.limit)


## Keeps a grounded foot at a fixed world spot while clips blend, then steps it back into place.
func _plant(path: NodePath, moved: float, dt: float) -> Transform2D:
	var target: Node2D = get_node(path)
	var f: Dictionary = _foot[path]
	var xf := target.transform
	var down: bool = grounded and xf.origin.y > target.get_meta("rest").y - 2.5 and absf(_turn) == 1.0
	var lift := 0.0
	if f.step >= 0.0:
		f.step += dt / 0.17
		f.offset = f.from * (1.0 - smoothstep(0.0, 1.0, f.step))
		lift = 20.0 * sin(PI * minf(f.step, 1.0))
		f.lock = NAN
		if f.step >= 1.0 or not grounded:
			f.step = -1.0
			lift = 0.0
			if grounded:     # sets down straight from where it hangs, even if its place has moved on meanwhile
				f.lock = f.x - moved
				f.offset = f.lock - xf.origin.x
	elif down:
		if is_nan(f.lock):
			f.lock = xf.origin.x + f.offset     # this tick's movement is already in the pose
		else:
			f.lock -= moved
		f.offset = f.lock - xf.origin.x
		var others := _foot.values().filter(func(o): return o.step >= 0.0).size()
		if absf(f.offset) > (40.0 if moving or jumping else 7.0) and others * 2 < legs.size():
			f.step = 0.0
			f.from = f.offset
	else:
		f.lock = NAN
		f.offset *= exp(-16.0 * dt)
	xf.origin += Vector2(f.offset, -lift)
	f.x = xf.origin.x
	return xf


## Two-bone IK up to the ankle, then the foot bone points at the ball of the foot.
## Solved in the parent bone's space so squash and stretch above it just works.
func _solve_leg(leg: Dictionary, foot: Transform2D) -> void:
	var u: Node2D = get_node(leg.upper)
	var l: Node2D = get_node(leg.lower)
	var f: Node2D = get_node(leg.foot)
	var to_parent := _in_rig(u.get_parent()).affine_inverse()
	var ball := to_parent * foot.origin
	# <leg>.scale x from 1 to -1 turns foot and knee from pointing forward to pointing back, never seen edge on.
	var aim: Node2D = get_node(leg.target)
	var yaw := Vector2((1.0 if aim.scale.x >= 0.0 else -1.0) * maxf(absf(aim.scale.x), 0.6), 1.0)
	var foot_vec: Vector2 = leg.foot_vec * yaw
	var ankle := to_parent * (foot.origin - foot_vec.rotated(aim.rotation))
	var a: Vector2 = leg.upper_vec
	var b: Vector2 = leg.lower_vec
	var reach := ankle - u.position
	var stretch := clampf(reach.length() / ((a.length() + b.length()) * 0.985), 1.0, 1.35)
	var la := a.length() * stretch
	var lb := b.length() * stretch
	var d := clampf(reach.length(), absf(la - lb) + 8.0, la + lb - 0.01)
	var knee := Vector2.from_angle(reach.angle() + leg.bend * yaw.x * acos(clampf((la * la + d * d - lb * lb) / (2.0 * la * d), -1.0, 1.0))) * la
	u.rotation = a.angle_to(knee)
	l.position = a * stretch
	l.rotation = b.angle_to(reach - knee) - u.rotation
	f.position = b.normalized() * (reach - knee).length()
	f.rotation = foot_vec.angle_to(ball - ankle) - l.rotation - u.rotation
	f.scale = yaw * (ball - ankle).length() / foot_vec.length()   # squash changes its length


func _pose_face() -> void:
	if face.is_empty():
		return
	get_node(face.node).transform = _in_rig(get_node(face.bone))
	# Parts shift by depth when the head turns: fake 3D, like a Rive face rig.
	for path in face.depth:
		var node: Node2D = get_node(path)
		node.position = node.get_meta("rest") + look * (face.depth[path] as Vector2)
	for side in face.eyes:
		get_node(side.iris).position = side.iris_rest + look * (face.eye_travel as Vector2)
		get_node(side.pupil).scale = Vector2(pupil, lerpf(1.0, pupil, 0.5))
		var lid_node: Polygon2D = get_node(side.lid)
		lid_node.position = side.lid_rest + Vector2(0, lerpf(-4.0, side.drop, lid))
		var bend := lerpf(14.0, lerpf(-13.0, 18.0, lid_bend), smoothstep(0.1, 0.85, lid))
		lid_node.material.set_shader_parameter("bend", bend)
		var low: Polygon2D = get_node(side.lid_low)
		low.position = lid_node.position + Vector2(0, lerpf(110.0, 2.0, smoothstep(0.5, 0.9, lid)))
		low.material.set_shader_parameter("bend", bend)
		get_node(side.eye).scale.x = 1.0 + look.x * side.turn
		var brow_node: Node2D = get_node(side.brow)
		brow_node.position += Vector2(0, lerpf(0.0, 10.0, lid) - brow * 11.0)
		brow_node.rotation = -brow * side.tilt
	if face.has("mouth_open"):
		var open: Node2D = get_node(face.mouth_open)
		open.visible = mouth > 0.04 and not _off.get(String(open.name), false)
		open.scale = Vector2(lerpf(0.8, 1.0, mouth), mouth)
	if face.has("mouth_closed"):
		var closed: Node2D = get_node(face.mouth_closed)
		closed.visible = mouth <= 0.04 and not _off.get(String(closed.name), false)


func _pose_fades() -> void:
	if fades:
		show_fades(fades.map(func(f): return get_node(f.number).modulate.a))


## Shows each of fades as far as it is seen. The outermost one that is seen in part is painted as one picture and laid down
## as a whole, so that nothing shows through its shapes, and what fades inside that one does it shape by shape: Godot has
## one such picture at a time. The Rust core calls this too.
func show_fades(seen: Array) -> void:
	seen = seen.map(func(s): return 1.0 if s > 0.998 else 0.0 if s < 0.002 else s)
	var veiled := seen.any(func(s): return s < 1.0)
	if seen != _seen:
		var shadow := 1.0
		for i in fades.size():
			var s: float = seen[i]
			if fades[i].shadow:
				shadow *= s
			for layer: Dictionary in fades[i].layers:
				var node: Node2D = get_node(layer.node)
				var whole: bool = s < 1.0 and not layer.flat and not _in_part(node, seen)
				if node.visible != (s > 0.0):
					node.visible = s > 0.0
				if whole != node.get_meta("whole", false):
					node.set_meta("whole", whole)
					RenderingServer.canvas_item_set_canvas_group_mode(node.get_canvas_item(),
						RenderingServer.CANVAS_GROUP_MODE_TRANSPARENT if whole else RenderingServer.CANVAS_GROUP_MODE_DISABLED, 10.0, true, 10.0, false)
					if not whole:     # Godot leaves behind the box that it laid the picture down with
						RenderingServer.canvas_item_clear(node.get_canvas_item())
				node.self_modulate.a = s if whole else 1.0
				node.modulate.a = 1.0 if whole else s
		$Shadow.self_modulate.a = shadow
		_seen = seen
	for i in face.get("eyes", []).size():
		if face.eyes[i].has("veil") and (veiled or _veils.has(i)):
			_veil(i, face.eyes[i].veil.fades.any(func(f): return seen[f] < 1.0))


## Whether something that holds this node is painted as one picture already.
func _in_part(node: Node, seen: Array) -> bool:
	for i in fades.size():
		if seen[i] < 1.0 and fades[i].layers.any(func(l): return get_node(l.node).is_ancestor_of(node)):
			return true
	return false


## An eye shows what lies inside it through a picture of its own, and that cannot be inside another one. While `on` each of
## its shapes is cut off at the eye by its shader instead.
func _veil(number: int, on: bool) -> void:
	var data: Dictionary = face.eyes[number].veil
	var eye: Polygon2D = get_node(face.eyes[number].eye)
	if not _veils.has(number):
		var shapes := []
		for path: NodePath in data.items:
			var shape: Polygon2D = eye.get_node(path)
			var cut := ShaderMaterial.new()
			cut.shader = load("res://addons/bonekit/runtime/eye_inside.gdshader")
			cut.set_shader_parameter("outline", data.outline)
			cut.set_shader_parameter("box", data.box)
			var half: Variant = shape.material.get_shader_parameter("half_width")
			if half:
				cut.set_shader_parameter("half_width", half)
			shapes.append([shape, shape.material, cut])
		_veils[number] = {on = false, shapes = shapes, mask = eye.material}
	var veil: Dictionary = _veils[number]
	if veil.on != on:
		veil.on = on
		eye.clip_children = CanvasItem.CLIP_CHILDREN_DISABLED if on else CanvasItem.CLIP_CHILDREN_ONLY
		eye.material = veil.shapes[0][1] if on else veil.mask
		eye.self_modulate.a = 0.0 if on else 1.0
		for shape: Array in veil.shapes:
			shape[0].material = shape[2] if on else shape[1]
			if not _core and not on:
				_bend(shape[2], shape[1])
			elif not _core:
				_bend(shape[1], shape[2])
	if not on:
		return
	for shape: Array in veil.shapes:
		var at: Transform2D = shape[0].transform
		if shape[0].get_parent() != eye:
			at = shape[0].get_parent().transform * at
		shape[2].set_shader_parameter("place", Vector4(at.x.x, at.y.y, at.origin.x, at.origin.y))
		if _core:     # which only knows the usual material
			_bend(shape[1], shape[2])


func _bend(from: ShaderMaterial, to: ShaderMaterial) -> void:
	var bend: Variant = from.get_shader_parameter("bend")
	if bend != null:
		to.set_shader_parameter("bend", bend)


func _in_rig(node: Node2D) -> Transform2D:
	return rig.global_transform.affine_inverse() * node.global_transform
