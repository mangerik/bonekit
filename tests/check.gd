extends SceneTree
## How characters behave. Run tests/check.sh, which builds them and hands over the files.
##   ... -s tests/check.gd -- <file.bonekit> ...
## Drives each character only through its script interface on a flat floor: states, interruptions, signals, hit area, feet.
## Last, it lets an empty project import them all and drives them there.

const SOUNDS := ["attack_started", "hit_started", "hit_ended", "attack_finished", "hurt_finished", "defeat_finished", "revived", "landed", "blocked", "stun_finished"]
const SLIDE := 1.0         ## px per tick a foot on the ground may move, for a character of size 1
const PATIENCE := 20.0     ## seconds after which a character that is still not done counts as stuck

var fails := 0
var who: VectorCharacter
var said: Array[String] = []
var seen := {}
var worst := 0.0
var worst_at := ""
var contacts := 0
var area_wrong := 0
var _feet := {}
var _open := false
var _turned := true


func _initialize() -> void:
	ProjectSettings.set_setting("bonekit/runtime", OS.get_environment("BONEKIT_RUNTIME") if OS.has_environment("BONEKIT_RUNTIME") else "gdscript")
	_run()


func _run() -> void:
	_wipe(_own_folder())     # left over from a run that was stopped
	var files := OS.get_cmdline_user_args()
	_expect(not files.is_empty(), "there are character files to check", "run tests/check.sh")
	for path in files:
		var label := path.get_file().get_basename()
		var read: VectorCharacter = load("res://addons/bonekit/character_file.gd").new().read(path)
		var mascot := read.mascot
		read.free()
		if mascot:
			await _mascot(path, label)
			continue
		await _character(path, label)
		await _calm(path, label)
		await _targets(path, label)
	if files.size() > 1:
		await _preview(files[0], files[1])
	_fresh_project(files)
	_finish()


## Files of this run. They lie in this copy of the repository, so that a run in another copy cannot wipe them meanwhile.
func _own_folder() -> String:
	return ProjectSettings.globalize_path("res://").path_join("../target/check/godot").simplify_path()


func _finish() -> void:
	_wipe(_own_folder())
	print("ALL OK" if fails == 0 else "%d CHECK(S) FAILED" % fails)
	quit(mini(fails, 1))


# --- one character -----------------------------------------------------------

func _character(path: String, label: String) -> void:
	var stage := Node2D.new()
	root.add_child(stage)
	var floor_body := StaticBody2D.new()
	var flat := CollisionShape2D.new()
	flat.shape = WorldBoundaryShape2D.new()
	floor_body.add_child(flat)
	floor_body.collision_layer = 2
	stage.add_child(floor_body)
	who = load("res://addons/bonekit/character_file.gd").new().read(path)
	who.collision_mask = 2
	stage.add_child(who)
	said.clear()
	seen.clear()
	_feet.clear()
	worst = 0.0
	contacts = 0
	area_wrong = 0
	_open = false
	for s in SOUNDS:
		who.connect(s, func(): said.append(s))
	who.hit.connect(func(t): said.append("hit " + t.name))
	who.clip_finished.connect(func(c): said.append("clip_finished " + c))
	var steps: Array[StringName] = []
	who.footstep.connect(func(l): steps.append(l))
	who.move(0.0)
	await _wait(0.6)

	# Every speed from a slow walk to a full run, held; then stops and turns at speed.
	var walk := who.walk_speed
	var run := who.run_speed
	_expect(run > walk, "%s: run %d px/s is faster than walk %d px/s" % [label, run, walk], "")
	for speed: float in [0.4 * walk, walk, lerpf(walk, run, 0.2), lerpf(walk, run, 0.4), lerpf(walk, run, 0.6), lerpf(walk, run, 0.8), run]:
		who.move(speed / run, true)
		await _wait(1.1)
		if absf(who.velocity.x - speed) > 2.0:
			_expect(false, "%s holds %d px/s" % [label, speed], str(who.velocity.x))
	steps.clear()
	var airborne := 0
	var ticks := roundi(who.gaits.run.cycle * 120.0)     # two cycles
	for i in ticks:
		await _tick()
		if not _any_foot_down():
			airborne += 1
	var flight := _flight()
	if flight > 0.1 and who.legs:
		_expect(airborne > 0.5 * flight * ticks, "%s: the run has a flight phase (%d of %d ticks with no foot down)" % [label, airborne, ticks], "")
	var counts := {}
	for s in steps:
		counts[s] = counts.get(s, 0) + 1
	_expect(counts.size() == who.legs.size() and counts.values().all(func(n): return n >= 1 and n <= 3), "%s: footstep fires once per step and leg %s" % [label, counts], "")
	# Stops at ten different moments of the step.
	var stopped := 0
	for i in 10:
		who.move(1.0, true)
		await _wait(0.7 + 0.05 * i)
		who.move(0.0)
		await _wait(0.9)
		if who.state() == &"idle" and who.velocity.x == 0.0:
			stopped += 1
	_expect(stopped == 10, "%s: run to stop ends idle" % label, who.state())
	who.move(1.0, true)
	await _wait(0.8)
	who.move(-1.0, true)
	await _wait(0.9)
	_expect(who.facing() == -1.0 and who.velocity.x < -0.95 * run, "%s: turns round while running" % label, "")
	who.move(-1.0)
	await _wait(0.5)
	who.move(0.0)
	await _settled()
	_expect(worst < SLIDE * maxf(1.0, who.size), "%s: feet on the ground move at most %.2f px per tick over %d samples, walk to run, stop and turn" % [label, worst, contacts], worst_at)

	# Attack standing, walking, running and in the air: same signals, once, in order.
	var one := ["attack_started", "hit_started", "hit_ended", "attack_finished"]
	for how in ["standing", "walking", "running"]:
		who.move({standing = 0.0, walking = 1.0, running = 1.0}[how], how == "running")
		await _wait(0.8)
		said.clear()
		var started := who.attack()
		var again := who.attack()
		await _tick()
		var during := who.state()
		await _until(func(): return who.state() != &"attack")
		await _wait(0.1)
		_expect(started and not again and during == &"attack" and said == one, "%s: attack %s sends its signals once and in order" % [label, how], str(said))
	who.move(0.0)
	await _settled()
	said.clear()
	await _jump_to_top()
	who.attack()
	await _settled()
	_expect(said.count("landed") == 1 and said.filter(func(s): return s != "landed") == one, "%s: attack in the air, then lands" % label, str(said))
	_expect(who.state() == &"idle", "%s: idle again after the air attack" % label, who.state())

	# Hits what stands in front, once, and nothing behind. Both ways round.
	for side: float in [1.0, -1.0]:
		who.move(side * 0.3)
		await _wait(0.4)
		who.move(0.0)
		await _settled()
		# One in the middle of the hit box, one just as far behind as the box reaches forward.
		var box: Rect2 = who.actions.attack.hit
		var front := _dummy(stage, "front", who.position + box.get_center() * Vector2(side, 1.0) * who.size)
		var back := _dummy(stage, "back", who.position + Vector2(-side * maxf(box.end.x, 60.0 - box.position.x), box.get_center().y) * who.size)
		await _wait(0.1)
		said.clear()
		who.attack()
		await _settled()
		_expect(said.count("hit front") == 1 and said.count("hit back") == 0, "%s: facing %s hits only what is in front, once" % [label, "right" if side > 0 else "left"], str(said))
		front.free()
		back.free()

	# Cut an attack short at every moment. It must always close its signals and end controllable.
	var bad := ""
	var attack_ticks := _length("attack") * 60.0
	for with in ["hurt", "jump", "defeat", "run"]:
		for moment in 12:
			var wait := roundi(attack_ticks * moment / 12.0)
			said.clear()
			who.attack()
			for i in wait:
				await _tick()
			match with:
				"hurt": who.hurt()
				"jump": who.jump()
				"defeat": who.defeat()
				"run": who.move(1.0, true)
			if with == "run":
				await _wait(0.5)
				who.move(0.0)
			if with == "defeat":
				await _until(func(): return "defeat_finished" in said)
				if not who.down or who.state() != &"defeated":
					bad += " %s@%d not down" % [with, wait]
				who.revive()
			await _settled()
			var heard := said.filter(func(s): return s in one)
			if heard != one and heard != ["attack_started", "attack_finished"]:
				bad += " %s@%d %s" % [with, wait, heard]
			var wanted: Dictionary = {hurt = {"hurt_finished": 1}, jump = {"landed": 1}, defeat = {"defeat_finished": 1, "revived": 1}, run = {}}[with]
			for s in wanted:
				if said.count(s) != wanted[s]:
					bad += " %s@%d %s x%d" % [with, wait, s, said.count(s)]
			if who.state() != &"idle" or not who.can_act():
				bad += " %s@%d stuck in %s" % [with, wait, who.state()]
	_expect(bad == "", "%s: an attack cut short by hurt, jump, defeat or running never sticks (48 moments)" % label, bad)

	# Hurt and defeat by themselves, also in the air, and hurt again while hurt.
	said.clear()
	who.hurt(Vector2(-200, 0))
	var refused := not who.attack()
	await _tick()
	var hurt_state := who.state()
	who.hurt()
	await _settled()
	_expect(refused and hurt_state == &"hurt" and said == ["hurt_finished", "hurt_finished"] and who.state() == &"idle", "%s: hurt blocks acting, ends once per hit, returns to idle" % label, str(said))
	said.clear()
	await _jump_to_top()
	who.defeat()
	await _until(func(): return "defeat_finished" in said)
	who.move(1.0)
	who.attack()
	who.hurt()
	await _wait(0.5)
	_expect(who.state() == &"defeated" and who.down and said.count("defeat_finished") == 1 and said.count("hurt_finished") == 0 and not "attack_started" in said, "%s: defeated in the air falls, lies still and ignores orders" % label, str(said))
	who.move(0.0)
	who.revive()
	await _tick()
	var rising := who.state()
	await _settled()
	_expect(rising == &"get_up" and said.count("revived") == 1 and who.state() == &"idle" and who.can_act(), "%s: revive gets up and gives control back" % label, str(said))

	await _fighting(label, one)
	await _changes(label)
	await _switched(label)
	await _meddling(label)
	if who.sides:
		await _sides(label)

	for clip: StringName in who.own_clips():
		said.clear()
		who.play(clip)
		await _tick()
		var playing := who.state()
		await _settled()
		who.play(clip)
		await _wait(_length(clip) / 3.0)
		who.attack()
		await _settled()
		var done := "clip_finished " + clip
		_expect(playing == clip and (said == [done, done] + one or said == [done, "attack_started", done] + one.slice(1)), "%s: own clip %s plays to its end, and gives way to an attack" % [label, clip], str(said))

	# Fifteen seconds of random orders.
	seed(7)
	said.clear()
	for i in 120:
		match randi() % 12:
			9: who.block(randf() < 0.5)
			10: who.stun(randf_range(0.05, 0.6))
			11: who.attack(randf() < 0.3)
			0: who.jump()
			1, 2: who.attack()
			3: who.hurt(Vector2(randf_range(-300, 300), -100))
			4: who.defeat() if randf() < 0.25 else who.move(0.0)
			5, 6: who.revive()
			_: who.move([-1.0, -0.5, 0.5, 1.0].pick_random(), randf() < 0.6)
		await _wait(randf_range(0.02, 0.22))
	who.move(0.0)
	who.block(false)
	await _until(func(): return who.grounded)
	who.revive()
	await _settled()
	_expect(who.state() == &"idle" and who.can_act() and said.count("attack_started") == said.count("attack_finished") and said.count("hit_started") == said.count("hit_ended"),
		"%s: idle again after 120 random orders, %d attacks all closed" % [label, said.count("attack_started")], "%s %s" % [who.state(), said])
	_expect(area_wrong == 0, "%s: the hit area is on only between hit_started and hit_ended" % label, str(area_wrong))
	var wanted: Array = [&"idle", &"walk", &"run", &"crouch", &"air", &"land", &"attack", &"block", &"stun", &"hurt", &"defeated", &"get_up"]
	_expect(wanted.all(func(s): return seen.has(s)), "%s: reaches every state" % label, str(seen.keys()))
	stage.free()
	await physics_frame


## Which parts can be seen, of those that a clip or a state shows and hides.
func _shown() -> Array:
	return who.shows.keys().filter(func(part): return who.get_node(who.shows[part].nodes[0]).visible)


## A mascot stands where it is put, plays its clips and goes back to its idle, and takes no order of a game.
func _mascot(path: String, label: String) -> void:
	var stage := Node2D.new()
	root.add_child(stage)
	who = load("res://addons/bonekit/character_file.gd").new().read(path)
	said.clear()
	seen.clear()
	for s in SOUNDS:
		who.connect(s, func(): said.append(s))
	who.clip_finished.connect(func(c): said.append("clip_finished " + c))
	var home := Vector2(40, -300)     # in the air, and there is no floor
	who.position = home
	var states := who.states.map(func(s): return s.name)
	if "on" in states:     # before it enters the game, and by the word that a page uses
		who.set("on", true)
	var first := who.react(&"click")
	stage.add_child(who)
	await _tick()
	_expect(not first or who.state() == who.reactions.click[0], "%s: what was answered before it entered the game plays in it" % label, str(who.state()))
	await _wait(2.5)
	if first:
		said.clear()
	if "on" in states:
		var on := _shown()
		who.set("on", false)
		await _wait(1.0)
		var off := _shown()
		_expect(on != off and who.set_state(&"on", true) and not who.set_state(&"nothing", true), "%s: a state holds from before it entered the game until it is switched off" % label, "%s %s" % [on, off])
		who.set_state(&"on", false)
		await _wait(1.0)
		_expect(_shown() == off, "%s: a state that ends leaves nothing behind" % label, str(_shown()))
	_expect(who.state() == &"idle" and who.position == home and who.can_act() and said.is_empty(), "%s: stands idle where it was put, without a floor" % label, "%s %s %s" % [who.state(), who.position, said])
	_expect(["Dust", "Trail", "HitArea"].all(func(n): return not who.has_node(n)) and who.get_node("Shape").disabled, "%s: has nothing that only a game needs" % label, str(who.get_children()))
	var clips := who.own_clips()
	var wrong := []
	for clip: StringName in clips:
		said.clear()
		var plays := who.play(clip)
		await _tick()
		var playing := who.state()
		await _wait(_length(clip) + 0.5)
		if not plays or playing != clip or said != ["clip_finished " + clip] or who.state() != &"idle":
			wrong.append("%s %s %s" % [clip, playing, said])
	_expect(clips.size() > 0 and wrong.is_empty(), "%s: plays %s by name and is idle again" % [label, ", ".join(clips)], str(wrong))
	said.clear()
	# What its file answers, in turn. The first turn was taken before it entered the game.
	var turns: Array = who.reactions.get("click", [])
	var answered := who.react(&"click")
	await _tick()
	_expect(answered != turns.is_empty() and who.state() == (&"idle" if turns.is_empty() else turns[1]) and not who.react(&"nothing"), "%s: answers a click if its file says how, and nothing else" % label, "%s %s %s" % [turns, answered, who.state()])
	if answered:
		await _wait(_length(turns[1]) + 0.5)
	said.clear()
	who.play(clips[0])
	await _wait(0.1)
	var next: StringName = clips[-1]
	who.play(next)
	await _tick()
	_expect(who.state() == next and said == ["clip_finished " + clips[0]], "%s: a clip takes the place of the one before" % label, "%s %s" % [who.state(), said])
	await _wait(_length(next) + 0.5)
	said.clear()
	who.move(1.0, true)
	who.jump()
	who.block()
	who.stun(1.0)
	var no := [who.attack(), who.hurt(Vector2(300, -300)), who.play(&"dance")]
	who.defeat()
	who.revive()
	await _wait(1.0)
	_expect(no == [false, false, false] and said.is_empty() and who.state() == &"idle" and who.position == home and who.can_act() and not who.down, "%s: the orders of a game do nothing" % label, "%s %s %s %s" % [no, said, who.state(), who.position])
	# Goes along with its node, turns, grows, and calms down.
	who.position += Vector2(25, 0)
	who.face_towards(-1.0)
	who.size *= 2.0
	await _wait(0.5)
	_expect(who.facing() == -1.0 and who.rig.scale.is_equal_approx(Vector2(-who.size, who.size)) and who.position == home + Vector2(25, 0), "%s: can be moved, turned and resized" % label, "%s %s" % [who.rig.scale, who.position])
	who.reduced_motion = true
	await _wait(0.5)
	var bones := who.get_node("Rig/Skel").find_children("*", "Bone2D", true, false)
	var before := bones.map(func(b): return b.transform)
	var lids := {}
	for i in 240:
		await _tick()
		lids[who.lid] = true
	var held := range(bones.size()).all(func(i): return bones[i].transform.is_equal_approx(before[i]))
	var idle := (who.get_node("AnimationPlayer") as AnimationPlayer).get_animation(&"idle")
	var blinks := range(idle.get_track_count()).any(func(i):
		var values := range(idle.track_get_key_count(i)).map(func(k): return idle.track_get_key_value(i, k))
		return str(idle.track_get_path(i)).ends_with(":lid") and values.any(func(v): return v != values[0]))
	_expect(held and (lids.size() > 1) == blinks and who.play(clips[0]), "%s: with reduced motion it holds still, only blinks, and still plays" % label, "%s %d" % [held, lids.size()])
	stage.free()
	await physics_frame


## Facing left, each pair of [facing_left] has changed roles: in every clip the other bone moves and the other part shows.
func _sides(label: String) -> void:
	var wrong := []
	var poses := {}
	for way: float in [1.0, -1.0]:
		for clip: StringName in [&""] + who.actions.keys():
			who.face_towards(way)
			await _wait(0.3)
			if clip:
				await _bring(clip, way)
			await _wait(0.1)
			for pair in who.sides.bones:
				for n in 2:
					var key := "%s %s" % [clip, pair[n]]
					var bone: Node2D = who.get_node(pair[n])
					if way > 0.0:
						poses[key] = bone.rotation
					elif clip and who.actions[clip].tracks.has(String(bone.name)):
						var other: Node2D = who.get_node(pair[1 - n])
						if absf(angle_difference(poses[key], other.rotation)) > 0.02:
							wrong.append("%s: %s does not do what %s did" % [clip, other.name, bone.name])
			for part: String in who.sides.parts:
				var twin: String = who.sides.parts[part]
				var seen_part: bool = who.get_node(who.shows[part].nodes[0]).visible
				var seen_twin: bool = twin != "" and who.get_node(who.shows[twin].nodes[0]).visible
				var key := "%s %s" % [clip, part]
				if way > 0.0:
					poses[key] = seen_part
					if seen_twin:
						wrong.append("%s: %s shows while it faces right" % [clip, twin])
				elif seen_part or seen_twin != (poses[key] and twin != ""):
					wrong.append("%s: %s instead of %s" % [clip, part, twin])
			await _let_go()
	_expect(wrong.is_empty(), "%s: facing left, %d pairs of bones and %d parts change roles in every clip" % [label, who.sides.bones.size(), who.sides.parts.size()], str(wrong.slice(0, 5)))


## Starts a one-shot with the orders of a game, and returns in the tick in which it runs.
func _bring(clip: StringName, way: float) -> void:
	match clip:
		&"attack_air":
			await _jump_to_top()
			who.attack()
		&"attack_run":
			who.move(way, true)
			await _wait(0.8)
			who.attack()
			who.move(0.0)
		&"hurt": who.hurt()
		&"defeated": who.defeat()
		&"get_up":
			who.defeat()
			await _wait(_length(&"defeated"))
			who.revive()
		&"block": who.block()
		&"stun": who.stun(_length(clip))
		_ when String(clip).begins_with("attack"):
			await _until(func() -> bool:
				who.attack()
				return who.strike() == maxi(1, String(clip).trim_prefix("attack").to_int()))
		_: who.play(clip)


func _let_go() -> void:
	who.block(false)
	who.revive()
	await _settled()


## No part comes into view or goes out of it twice in one tick: Godot then draws its polygons anew for nothing.
func _switched(label: String) -> void:
	var now := {}
	var twice := {}
	var all := [0]
	var nodes := []
	for part: String in who.shows:
		nodes.append_array(who.shows[part].nodes.map(who.get_node))
	for node: CanvasItem in nodes:
		node.visibility_changed.connect(func():
			all[0] += 1
			now[node] = now.get(node, 0) + 1
			if now[node] > 1:
				twice[node.name] = now[node])
	var fresh := func() -> void: now.clear()
	physics_frame.connect(fresh)
	for way: float in [1.0, -1.0]:
		who.face_towards(way)
		await _wait(0.3)
		for clip: StringName in who.actions:
			await _bring(clip, way)
			await _wait(_length(clip))
			await _let_go()
	_expect(twice.is_empty(), "%s: no part is switched twice in a tick, %d times in all" % [label, all[0]], str(twice))
	physics_frame.disconnect(fresh)
	for node: CanvasItem in nodes:
		for heard in node.visibility_changed.get_connections():
			node.visibility_changed.disconnect(heard.callable)


## What a game does to the nodes by itself, and orders that it gives in the moment in which a node changes.
func _meddling(label: String) -> void:
	var shadow: Node2D = who.get_node("Shadow")
	var bone: Node2D = who.get_node("Rig/Skel").get_child(0).get_child(0)     # a clip moves this one
	shadow.modulate = Color(1, 0, 0, shadow.modulate.a)
	var angle := bone.rotation
	var off := 0.0
	for i in 20:
		bone.rotation += 0.5
		await _tick()
		off = maxf(off, absf(angle_difference(angle, bone.rotation)))
	_expect(off < 0.3 and shadow.modulate.r8 == 255 and shadow.modulate.g8 == 0, "%s: puts a bone back that a game has turned, and leaves the colour of the shadow to the game" % label, "%f %s" % [off, shadow.modulate])
	shadow.modulate = Color(1, 1, 1, shadow.modulate.a)
	var switches := {}     # part -> a clip that shows or hides it
	for clip: StringName in who.own_clips() + [&"hurt"]:
		for track: String in who.actions[clip].tracks:
			if track.ends_with(".show"):
				switches[track.trim_suffix(".show")] = clip
	for part: String in switches:
		var node: CanvasItem = who.get_node(who.shows[part].nodes[0])
		said.clear()
		var order := func() -> void: who.defeat()
		node.visibility_changed.connect(order, CONNECT_ONE_SHOT)
		await _bring(switches[part], 1.0)
		var left := _length(switches[part])
		while not who.down and left > 0.0:
			await _tick()
			left -= 1.0 / 60.0
		if who.down:
			await _until(func() -> bool: return "defeat_finished" in said)
			_expect(who.state() == &"defeated", "%s: takes an order in the moment in which %s changes" % [label, part], who.state())
			who.revive()
			await _settled()
			break
		node.visibility_changed.disconnect(order)
		await _settled()


## From one basic movement to the next, where the way there is easily lost.
func _changes(label: String) -> void:
	var way: Array[StringName] = []
	var follow := func(done: Callable) -> void:
		way.clear()
		await _until(func():
			if way.is_empty() or way[-1] != who.state():
				way.append(who.state())
			return done.call())
	who.move(1.0, true)
	await _wait(0.8)
	said.clear()
	who.jump()
	await follow.call(func(): return "landed" in said and not who.state() in [&"air", &"land"])
	_expect(way in [[&"run", &"crouch", &"air", &"land", &"run"], [&"run", &"crouch", &"air", &"land", &"walk"]], "%s: runs on after a landing" % label, str(way))
	who.move(0.0)
	await _settled()
	said.clear()
	who.jump()
	await _until(func(): return "landed" in said)
	who.jump()
	await follow.call(func(): return said.count("landed") == 2)
	_expect(way.slice(0, 3) == [&"land", &"crouch", &"air"] and not &"idle" in way, "%s: jumps again out of a landing" % label, str(way))
	who.move(1.0)
	await _wait(1.2)
	var ticks := [0]
	who.position.y -= 400.0     # the ground is gone
	await follow.call(func():
		ticks[0] += 1
		return who.state() == &"air")
	_expect(way == [&"walk", &"air"] and ticks[0] <= 8, "%s: falls as soon as it walks off an edge" % label, "%s in %d ticks" % [way, ticks[0]])
	var bad := ""
	for with: Array in [["hurt", 0.0], ["stun", 0.0], ["defeat", 0.0], ["hurt", 1.0], ["stun", 1.0]]:
		who.move(with[1])
		await _until(func(): return who.grounded and who.state() == (&"walk" if with[1] else &"idle"))
		await _wait(0.5)
		who.jump()
		await _tick()
		await _tick()
		match with[0]:
			"hurt": who.hurt()
			"stun": who.stun(0.3)
			"defeat": who.defeat()
		await _wait(0.1)
		who.revive()
		await _until(func(): return who.can_act())
		await _wait(0.5)
		if who.state() != (&"walk" if with[1] else &"idle"):
			bad += " %s at %s: %s" % [with[0], with[1], who.state()]
	_expect(bad == "", "%s: stands up again when a hit, a stun or a defeat calls a jump off" % label, bad)
	who.move(0.0)
	await _settled()
	said.clear()
	who.attack()
	await _wait(0.05)
	who.attack(true)
	_expect(said == ["attack_started", "attack_finished", "attack_started"], "%s: an attack that starts anew ends the one before first" % label, str(said))
	await _settled()


## The chain of attacks, the block and the stun, and what cuts what short.
func _fighting(label: String, one: Array) -> void:
	# Pressed all the time, the strikes follow each other to the end of the chain, then it starts over.
	var strikes: Array = [1]
	while who.actions.has("attack%d" % (strikes.size() + 1)):
		strikes.append(strikes.size() + 1)
	var counted := []
	var count := func(): counted.append(who.strike())
	who.attack_started.connect(count)
	said.clear()
	await _until(func():
		who.attack()
		return counted.size() > strikes.size())
	await _settled()
	var wanted := []
	for i in strikes.size() + 1:
		wanted += one
	_expect(counted == strikes + [1] and said == wanted and who.strike() == 0, "%s: held down, the attacks run as %s, each with its signals in order" % [label, counted], str(said))
	if strikes.size() > 1:
		# Too early is refused. At the right moment the press counts, but the strike that runs does its work first.
		var window: Array = who.actions.attack.get("combo", [who.actions.attack.active[0], _length("attack")])
		counted.clear()
		said.clear()
		who.attack()
		await _wait(window[0] - 0.04)
		var early := who.attack()
		await _wait(0.07)
		var right := who.attack()
		var still := who.strike()
		await _until(func(): return who.strike() != 1)
		var ended := said.count("hit_ended")
		await _settled()
		_expect(not early and right and still == 1 and ended == 1 and counted == [1, 2], "%s: the next strike is taken from %.2f s on and waits for the one before" % [label, window[0]], "%s %s %s %s" % [early, right, counted, said])
		# One press is one strike, and a chain that was cut short starts over.
		counted.clear()
		who.attack()
		await _settled()
		who.attack()
		await _wait(window[0] + 0.03)
		who.attack()
		who.hurt()
		await _settled()
		who.attack()
		await _settled()
		_expect(counted == [1, 1, 1], "%s: a pause or a hit ends the chain" % label, str(counted))
	who.attack_started.disconnect(count)

	# The guard: up as long as it is held, stops what comes from the front, and comes back after an attack.
	said.clear()
	who.block()
	await _wait(0.5)
	var up := who.state()
	var from := who.position.x
	var hurt_front := who.hurt(Vector2(-400.0 * who.facing(), 0.0))
	var hurt_anyhow := who.hurt()
	await _wait(0.3)
	var pushed := (who.position.x - from) * who.facing()
	_expect(up == &"block" and not hurt_front and not hurt_anyhow and said == ["blocked", "blocked"] and who.state() == &"block" and pushed < -1.0 and who.can_act(),
		"%s: the block holds, two hits from the front only push it back a little" % label, "%s %s %f" % [up, said, pushed])
	who.move(who.facing(), true)
	await _wait(0.8)
	_expect(who.state() == &"block" and absf(absf(who.velocity.x) - who.walk_speed) < 2.0, "%s: walks behind its guard, and does not run" % label, str(who.velocity.x))
	who.move(0.0)
	await _wait(0.4)
	said.clear()
	var struck := who.attack()
	await _tick()
	var during := who.state()
	await _until(func(): return who.state() != &"attack")
	await _wait(0.1)
	var after := who.state()
	var hurt_back := who.hurt(Vector2(200.0 * who.facing(), 0.0))
	await _tick()
	var now := who.state()
	await _until(func(): return who.state() == &"block")
	who.block(false)
	await _settled()
	_expect(struck and during == &"attack" and after == &"block" and hurt_back and now == &"hurt" and said == one + ["hurt_finished"],
		"%s: attacks out of the block, which comes back, and does not stop a hit from behind" % label, "%s %s %s %s" % [during, after, now, said])

	# A stun lasts as long as it was given, cuts an attack, and only a hit or defeat go before it.
	said.clear()
	who.attack()
	await _wait(0.05)
	who.stun(0.8)
	var ticks := 0
	while not "stun_finished" in said and ticks < 600:
		if ticks == 10:
			who.stun(0.1)     # never shortens the first
			_expect(who.state() == &"stun" and not who.can_act() and not who.attack() and said.slice(-1) == ["attack_finished"], "%s: a stun cuts the attack and refuses another" % label, str(said))
		ticks += 1
		await _tick()
	await _settled()
	_expect(absi(ticks - 48) <= 1 and said.count("stun_finished") == 1, "%s: a stun of 0.8 s takes 48 ticks" % label, str(ticks))
	said.clear()
	who.block()
	who.stun(1.2)
	await _wait(0.2)
	var hurt_stunned := who.hurt()
	await _tick()
	var hit := who.state()
	await _until(func(): return who.state() != &"hurt")
	await _tick()
	var again := who.state()
	await _until(func(): return who.state() != &"stun")
	await _tick()
	var then := who.state()
	who.block(false)
	await _settled()
	_expect(hurt_stunned and hit == &"hurt" and again == &"stun" and then == &"block" and said == ["hurt_finished", "stun_finished"],
		"%s: a hit goes before the stun, the stun before the block" % label, "%s %s %s %s" % [hit, again, then, said])
	said.clear()
	who.stun(5.0)
	await _wait(0.1)
	who.defeat()
	who.stun()
	await _until(func(): return "defeat_finished" in said)
	who.revive()
	await _settled()
	_expect(said == ["stun_finished", "defeat_finished", "revived"] and who.can_act(), "%s: defeat ends the stun" % label, str(said))


## An attack against everything that physics can find, in the world of Godot and not by a call: each is hit once. The area
## that looks for them is itself found by nobody.
func _targets(path: String, label: String) -> void:
	var stage := Node2D.new()
	root.add_child(stage)
	var ground := StaticBody2D.new()     # in the one layer that no attack here looks at
	ground.add_child(CollisionShape2D.new())
	ground.get_child(0).shape = WorldBoundaryShape2D.new()
	ground.collision_layer = 1 << 31
	stage.add_child(ground)
	var made: Array[VectorCharacter] = []
	for i in 2:
		var one: VectorCharacter = load("res://addons/bonekit/character_file.gd").new().read(path)
		one.collision_mask = 1 << 31
		if i == 0:     # as in a scene from an import before the hit area could find a StaticBody2D
			_expect(one.get_node("HitArea").monitorable, "%s: the hit area is built to find what never moves" % label, "")
			one.get_node("HitArea").monitorable = false
		stage.add_child(one)
		one.move(0.0)
		made.append(one)
	who = made[0]
	var other := made[1]
	other.position.x = 9000.0
	var hits: Array[String] = []
	who.hit.connect(func(t): hits.append(String(t.name)))
	var box: Rect2 = who.actions.attack.hit
	var middle := box.get_center() * who.size
	for kind: String in ["StaticBody2D", "AnimatableBody2D", "CharacterBody2D", "RigidBody2D", "Area2D"]:
		var target: CollisionObject2D = ClassDB.instantiate(kind)
		target.name = kind
		if target is RigidBody2D:
			target.gravity_scale = 0.0
		for i in 2:     # two shapes are still one target
			var part := CollisionShape2D.new()
			part.shape = RectangleShape2D.new()
			part.shape.size = Vector2(40, 40)
			part.position.x = 10.0 * i
			target.add_child(part)
		target.position = middle
		stage.add_child(target)
		await _strike_once()
		var first := hits.duplicate()
		hits.clear()
		# It leaves and comes back while the same attack still hits.
		who.attack()
		await _until(func(): return not hits.is_empty() or who.state() != &"attack")
		target.position.x += 5000.0
		await _wait(0.034)
		target.position.x -= 5000.0
		await _settled()
		_expect(first == [kind] and hits == [kind], "%s: an attack hits a %s once, and the next one hits it again" % [label, kind], "%s, then %s" % [first, hits])
		hits.clear()
		target.free()

	# An attack that may hit every layer, while another character attacks in the same place and an area watches every layer.
	var watcher := _dummy(stage, "Watcher", middle)
	watcher.collision_layer = 0
	watcher.collision_mask = 0x7fffffff
	watcher.get_child(0).shape.size = Vector2(4000, 4000)
	var noticed: Array[String] = []
	watcher.area_entered.connect(func(a): noticed.append(String(a.name)))
	other.position = Vector2(2.0 * middle.x, 0)
	other.face_towards(0.0)
	other.name = "Other"
	var back: Array[String] = []
	other.hit.connect(func(t): back.append(String(t.name)))
	for one in made:
		one.hit_mask = 0x7fffffff
	who.size *= 1.5     # wide enough to reach over its own body and that of the other
	await _wait(0.3)
	other.attack()
	await _strike_once()
	_expect(not String(who.name) in hits and hits.count("Other") == 1 and not "HitArea" in hits + back + noticed and not "Other" in back,
		"%s: an attack on every layer finds neither its own character nor the area of another attack, and no area finds it" % label, "%s, %s, %s" % [hits, back, noticed])
	stage.free()


func _strike_once() -> void:
	who.attack()
	await _settled()


## With reduced motion the same orders lead to the same signals in the same ticks, while hanging parts hold still.
func _calm(path: String, label: String) -> void:
	var heard := [[], []]
	var ends := []
	var moved := {}        ## bone -> the most it turned from one tick to the next, with reduced motion
	for calm in [false, true]:
		VectorCharacter.reduced_motion_everywhere = calm
		var stage := Node2D.new()
		root.add_child(stage)
		var ground := StaticBody2D.new()
		ground.add_child(CollisionShape2D.new())
		ground.get_child(0).shape = WorldBoundaryShape2D.new()
		stage.add_child(ground)
		var c: VectorCharacter = load("res://addons/bonekit/character_file.gd").new().read(path)
		stage.add_child(c)
		c.move(0.0)
		var tick := [0]
		for s in SOUNDS:
			c.connect(s, func(): heard[int(calm)].append("%d %s" % [tick[0], s]))
		c.footstep.connect(func(leg): heard[int(calm)].append("%d step %s" % [tick[0], leg]))
		var orders := {60: c.move.bind(1.0), 150: c.attack, 240: c.move.bind(1.0, true), 320: c.attack, 400: c.jump, 520: c.move.bind(0.0), 600: c.attack,
			680: c.hurt, 760: c.jump, 900: c.defeat, 1050: c.revive}
		var hanging := {}
		for chain in c.springs:
			for bone in chain.bones:
				hanging[c.get_node(bone)] = NAN
		var body := c.get_node("Rig/Skel").find_children("*", "Bone2D", true, false)
		var before := {}
		var standing := 0.0
		var lids := {}
		for i in range(-120, 1200):     # two seconds to blink in
			tick[0] = i
			if orders.has(i):
				orders[i].call()
			await physics_frame
			if not calm:
				continue
			for bone in hanging:
				if i > -118:
					moved[bone.name] = maxf(moved.get(bone.name, 0.0), absf(bone.rotation - hanging[bone]))
				hanging[bone] = bone.rotation
			if i > -110 and i < 60:
				lids[c.lid] = true
				for bone in body:
					var now: Transform2D = bone.transform
					if before.has(bone):
						standing = maxf(standing, (now.origin - before[bone].origin).length() + (now.x - before[bone].x).length() + (now.y - before[bone].y).length())
					before[bone] = now
		ends.append(c.position.x)
		if calm:
			_expect(standing < 0.001 and lids.size() > 1, "%s: with reduced motion it stands still and only blinks" % label, "%f %d" % [standing, lids.size()])
			_expect(moved.values().all(func(m): return m < 0.0001), "%s: with reduced motion nothing swings in any move" % label, str(moved))
			# And back, in the middle of a walk.
			var compared: Array = heard[1].duplicate()
			c.move(1.0)
			for i in 30:
				await physics_frame
			VectorCharacter.reduced_motion_everywhere = false
			var swung := false
			for i in 60:
				await physics_frame
				swung = swung or hanging.keys().any(func(b): return absf(b.rotation - hanging[b]) > 0.001)
			_expect(c.state() == &"walk" and (swung or hanging.is_empty()), "%s: switched off while walking, it walks on and swings again" % label, c.state())
			heard[1] = compared
		stage.free()
		await physics_frame
	_expect(heard[0] == heard[1] and ends[0] == ends[1] and heard[0].size() > 15, "%s: reduced motion changes no speed and no signal, %d signals in the same ticks" % [label, heard[0].size()],
		"%s\n      %s\n      %s" % [ends, heard[0], heard[1]])


## The preview shows a file, and the new one once that takes its place, as bonekit watch does it. Standing where it stood.
func _preview(first: String, second: String) -> void:
	var path := _own_folder().path_join("shown.bonekit")
	DirAccess.make_dir_recursive_absolute(path.get_base_dir())
	DirAccess.copy_absolute(first, path)
	var preview: Node = load("res://addons/bonekit/preview.tscn").instantiate()
	root.add_child(preview)
	preview.files = PackedStringArray([path])
	while preview.who == null:
		await process_frame
	var before: String = preview.who.name
	preview.who.position.x = 300.0
	DirAccess.copy_absolute(second, path)
	# The preview reads the file once the second in which it was written has ended. From then on frames are counted and
	# not seconds, so that a slow machine gets as many as a fast one.
	while Time.get_unix_time_from_system() < FileAccess.get_modified_time(path) + 1:
		await process_frame
	var left := PATIENCE * 60.0
	while preview.who.name == before and left > 0.0:
		left -= 1.0
		await process_frame
	_expect(preview.who.name != before and preview.who.position.x == 300.0, "the preview shows a changed file by itself", "%s is still %s" % [before, preview.who.name])
	preview.free()


func _dummy(stage: Node, id: String, at: Vector2) -> Area2D:
	var a := Area2D.new()
	a.name = id
	var s := CollisionShape2D.new()
	s.shape = RectangleShape2D.new()
	s.shape.size = Vector2(60, 200)
	a.add_child(s)
	a.position = at
	stage.add_child(a)
	return a


func _length(clip: StringName) -> float:
	return (who.get_node("AnimationPlayer") as AnimationPlayer).get_animation(clip).length


## Part of the run cycle in which, by its own numbers, no foot is down.
func _flight() -> float:
	var free := 0
	for i in 100:
		if who.legs.all(func(l): return fposmod(i / 100.0 - l.run.phase, 1.0) >= who.gaits.run.duty):
			free += 1
	return free / 100.0


## Waits for what a clip or a jump of any length leads to, instead of for a fixed time.
func _until(done: Callable) -> void:
	var left := PATIENCE * 60.0
	while not done.call() and left > 0.0:
		await _tick()
		left -= 1.0


## Back on its feet, idle and controllable for a quarter of a second.
func _settled() -> void:
	var calm := [0]
	await _until(func():
		calm[0] = calm[0] + 1 if who.state() == &"idle" and who.can_act() and who.grounded else 0
		return calm[0] > 15)


func _jump_to_top() -> void:
	who.jump()
	await _until(func(): return not who.grounded and who.velocity.y >= 0.0)


func _wait(seconds: float) -> void:
	for i in roundi(seconds * 60.0):
		await _tick()


func _tick() -> void:
	await physics_frame
	await process_frame
	seen[who.state()] = true
	# A foot counts as down when its ball is within 2.5 drawing units of the ground.
	# A foot may stand still only from the tick after a turn, when it faces all the way to one side.
	var was_turned := _turned
	_turned = is_equal_approx(absf(who.rig.scale.x), who.size)
	var fresh := {}
	for leg in who.legs:
		var ball: Vector2 = who.get_node(leg.foot).global_transform * (leg.foot_vec as Vector2)
		var rest: float = who.global_position.y + who.get_node(leg.target).get_meta("rest").y * who.size
		if who.grounded and ball.y > rest - 2.5 * who.size and was_turned and _turned:
			fresh[leg.name] = ball.x
			if _feet.has(leg.name) and (who._core.inside().steps if who._core else who._steps) > 0.0:
				contacts += 1
				var moved := absf(ball.x - _feet[leg.name])
				if moved > worst:
					worst = moved
					worst_at = "%s in %s at %d px/s" % [leg.name, who.state(), who.velocity.x]
	_feet = fresh
	# The physics server applies the switch at the end of the tick, so the state may trail the signal by one.
	var on: bool = who.hit_area != null and who.hit_area.monitoring
	var open := said.count("hit_started") > said.count("hit_ended")
	if on != open and on != _open:
		area_wrong += 1
	_open = open


func _any_foot_down() -> bool:
	return not _feet.is_empty()


# --- a fresh project ----------------------------------------------------------------

func _expect(ok: bool, what: String, detail: String) -> void:
	print("%s  %s" % ["ok  " if ok else "FAIL", what])
	if not ok:
		fails += 1
		print("      ", detail)


func _godot(args: Array) -> Array:
	var out := []
	var code := OS.execute(OS.get_executable_path(), ["--headless"] + args, out, true)
	return [code, out[0]]


## Plays two small games with Kirana and Oren in that project.
func _games(folder: String) -> void:
	FileAccess.open(folder + "/guest.gd", FileAccess.WRITE).store_string(FileAccess.get_file_as_string("res://../tests/guest.txt"))
	var r := _godot(["--path", folder, "--fixed-fps", "60", "-s", "guest.gd"])
	_expect("GUEST OK" in r[1] and not "SCRIPT ERROR" in r[1], "a game script drives both characters in a fresh empty project", r[1])
	# The two example scripts, taken from the guide as they are printed there.
	for block in FileAccess.get_file_as_string("res://../docs/guide.md").split("```gdscript\n").slice(1):
		var code := block.get_slice("```", 0)
		FileAccess.open(folder + "/" + code.get_slice("\n", 0).trim_prefix("# "), FileAccess.WRITE).store_string(code)
	var printed := func(guide: String): return Array(FileAccess.get_file_as_string("res://../docs/" + guide).split("```gdscript\n").slice(1)).map(func(b): return b.get_slice("```", 0))
	_expect(printed.call("guide.md") == printed.call("id/guide.md"), "the Indonesian guide prints the same scripts", "docs/guide.md and docs/id/guide.md differ")
	FileAccess.open(folder + "/example.gd", FileAccess.WRITE).store_string(FileAccess.get_file_as_string("res://../tests/guide-example.txt"))
	r = _godot(["--path", folder, "--fixed-fps", "60", "-s", "example.gd"])
	_expect("EXAMPLE OK" in r[1] and not "SCRIPT ERROR" in r[1], "the example scripts printed in docs/guide.md work there", r[1])


## Copies the addon into an empty project, as the guide says, with the given files in their places. The
## editor imports them, and each one walks there.
func _fresh_project(paths: PackedStringArray) -> void:
	var folder := _own_folder().path_join("empty")
	_copy("res://addons/bonekit", folder + "/addons/bonekit")
	DirAccess.make_dir_recursive_absolute(folder + "/characters")
	for path in paths:
		DirAccess.copy_absolute(path, folder + "/characters/" + path.get_file())
	FileAccess.open(folder + "/project.godot", FileAccess.WRITE).store_string(
		"config_version=5\n[editor_plugins]\nenabled=PackedStringArray(\"res://addons/bonekit/plugin.cfg\")\n")
	FileAccess.open(folder + "/import.gd", FileAccess.WRITE).store_string(FileAccess.get_file_as_string("res://../tests/guest-import.txt"))
	var i := _godot(["--path", folder, "--import"])
	var shown := _godot(["--path", folder, "--fixed-fps", "60", "res://addons/bonekit/preview.tscn", "--", "--show"])
	_expect(shown[0] == 0 and ["get up", "talk", "done"].any(func(last): return last in shown[1]) and not "ERROR" in shown[1], "the preview shows every move there and closes", shown[1])
	var r := _godot(["--path", folder, "--fixed-fps", "60", "-s", "import.gd"])
	_expect(r[1].count("GUEST OK") == paths.size() and not "SCRIPT ERROR" in r[1], "a fresh empty project imports the character files, which walk and strike there, or play a clip", i[1] + r[1])
	_games(folder)
	_wipe(folder)


func _copy(from: String, to: String) -> void:
	DirAccess.make_dir_recursive_absolute(to)
	for f in DirAccess.get_files_at(from):
		DirAccess.copy_absolute(ProjectSettings.globalize_path(from + "/" + f), to + "/" + f)
	for d in DirAccess.get_directories_at(from):
		_copy(from + "/" + d, to + "/" + d)


## Also takes the hidden .godot folder of a project.
func _wipe(folder: String) -> void:
	var d := DirAccess.open(folder) if DirAccess.dir_exists_absolute(folder) else null
	if d == null:
		return
	d.include_hidden = true
	for f in d.get_files():
		d.remove(f)
	for sub in d.get_directories():
		_wipe(folder.path_join(sub))
	DirAccess.remove_absolute(folder)
