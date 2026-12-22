extends Node2D
## Plays every character in characters/.
## Arrows walk, hold Shift to run, space jumps, X attacks, hold G to block, T stuns, C gets hurt, V falls down or gets up, B plays the own clip,
## Tab takes the next character, 1 to 6 pick one, hold Z for the face close-up, M switches reduced motion on and off,
## L takes the landscape away and puts it back.
##   -- --calm       starts with reduced motion
##   -- --page       hides the list of keys, for the web page, which has its own, and begins without the landscape
##   -- --demo       plays the sequence of the sample video by itself
##   -- --view=name  plays every move of one character from characters/, own clips last, then quits;
##                    prints the second each move starts, moved back where a clip needs longer than usual
##   -- --zoom       live zoom from 1x to 8x and back while every character in characters/ attacks,
##                    and prints the frame times it measured
##   -- --measure       goes on to the same measurement in lelembut.tscn, for an exported game, which cannot be
##                    started with another scene

const FrameTimes := preload("frame_times.gd")
const BASE_ZOOM := 1.06
## The plain stage and its ground, as in the editor.
const SHEET := Color("e9eef2")
const GROUND := Color("5c6f86")
## [second, who (0 Kirana, 1 Oren), what, argument, label on screen]
const CUES := [
	[0.0, 0, "stop", 0, "Idle"],
	[1.2, 0, "walk", 1, "Walk"],
	[2.6, 0, "run", 1, "Run"],
	[4.5, 0, "stop", 0, "Brake"],
	[5.4, 0, "target", 285, ""],
	[5.7, 0, "attack", 0, "Attack"],
	[6.7, 0, "run", 1, ""],
	[7.1, 0, "jump", 0, "Running jump"],
	[8.35, 0, "target", 330, ""],
	[8.6, 0, "attack", 0, "Attack on the run"],
	[9.6, 0, "jump", 0, ""],
	[9.7, 0, "target", 480, ""],
	[10.0, 0, "attack", 0, "Attack in the air"],
	[10.9, 0, "stop", 0, ""],
	[11.7, 0, "hurt", 0, "Hurt"],
	[12.7, 0, "defeat", 0, "Defeated"],
	[14.4, 0, "revive", 0, "Get up"],
	[15.6, 1, "enter", 0, ""],
	[15.6, 1, "walk", 1, "Walk"],
	[16.7, 1, "run", 1, "Run"],
	[18.2, 1, "stop", 0, "Brake"],
	[18.8, 1, "target", 400, ""],
	[19.0, 1, "attack", 0, "Attack"],
	[19.9, 1, "run", 1, ""],
	[20.25, 1, "jump", 0, "Running jump"],
	[21.4, 1, "target", 380, ""],
	[21.6, 1, "attack", 0, "Attack on the run"],
	[22.4, 1, "jump", 0, ""],
	[22.5, 1, "target", 560, ""],
	[22.75, 1, "attack", 0, "Attack in the air"],
	[23.6, 1, "stop", 0, ""],
	[24.2, 1, "hurt", 0, "Hurt"],
	[24.9, 1, "defeat", 0, "Defeated"],
	[26.2, 1, "revive", 0, "Get up"],
	[27.2, 0, "duo", 0, "Together"],
	[27.2, 0, "run", 1, ""],
	[27.25, 1, "run", 1, ""],
	[28.1, 0, "stop", 0, ""],
	[28.2, 1, "stop", 0, ""],
	[28.5, 0, "wave", 0, "Own clip: wave"],
]
const LENGTH := 30.3
const ALONE := 15.5        ## the cues before this are the first character's

var mode := ""
var time := 0.0
var focus := 0.0          ## 0 follows, 1 is the face close-up
var frames: PackedFloat64Array = []
var duo := 0.0
var cues := CUES
var length := LENGTH
var _cue := 0
var _tick := 0

@onready var cast: Array[VectorCharacter] = [$Kirana, $Oren]
@onready var lead: VectorCharacter = $Kirana
@onready var camera: Camera2D = $Camera
@onready var target: Area2D = $Target


func _ready() -> void:
	if "--measure" in OS.get_cmdline_user_args():
		get_tree().change_scene_to_file.call_deferred("res://demo/lelembut.tscn")
		return
	VectorCharacter.reduced_motion_everywhere = "--calm" in OS.get_cmdline_user_args()
	for a in OS.get_cmdline_user_args():
		if a in ["--demo", "--zoom"]:
			mode = a
		elif a.begins_with("--view="):
			mode = "--demo"
			_show_only(a.trim_prefix("--view="))
	if mode in ["", "--zoom"]:
		for file in ResourceLoader.list_directory("res://characters"):
			if not file in ["kirana.bonekit", "oren.bonekit"]:
				cast.append(load("res://characters/" + file).instantiate())
				cast[-1].collision_layer = 2
				cast[-1].position.x = 500.0 + 450.0 * (cast.size() - 2)
				add_child(cast[-1])
	if mode == "":
		lead.z_index = 1
		for c in cast:
			c.player_input = c == lead
			if c.position.x > 900.0:
				c.position.x += 350.0
				c.face_towards(-1.0)
			# Raka is built small for a portrait game.
			c.size = maxf(c.size, 0.8)
		# A window wider than 2:1 looks past the right edge of the sky, where its mirror image goes on.
		var sky: Node2D = $Background/Sky/Picture.duplicate()
		sky.scale.x = -1.0
		sky.position.x = 2.0 * 2160.0 + 240.0
		$Background/Sky.add_child(sky)
	cast[0].position.x = 500.0
	if cast[1] != cast[0]:
		cast[1].position.x = {"--demo": -3000.0, "": -60.0}.get(mode, 60.0)
	$Help/Keys.visible = mode == "" and not "--page" in OS.get_cmdline_user_args()
	$Help/Meter.visible = mode == "--zoom"
	$Help/Move.visible = false
	for c in (cast if cast[0] != cast[1] else cast.slice(0, 1)):
		c.hit_mask = 4     # the target, and not the floor
		c.hit.connect(_on_hit.bind(c))
		if mode:
			c.move(0.0)
	target.visible = mode == ""
	target.position.x = 900.0
	camera.position = _follow_point()
	_landscape(not "--page" in OS.get_cmdline_user_args())


func _landscape(on: bool) -> void:
	$Background.visible = on
	RenderingServer.set_default_clear_color(ProjectSettings.get_setting("rendering/environment/defaults/default_clear_color") if on else SHEET)
	queue_redraw()


## The ground of the plain stage: a line, with small strokes under it, or nobody would see that it moves.
func _draw() -> void:
	if $Background.visible:
		return
	var half := get_viewport_rect().size.x / camera.zoom.x
	var from := snappedf(camera.position.x - half, 48.0)
	draw_line(Vector2(from, 0.0), Vector2(from + 2.0 * half, 0.0), GROUND, 2.0)
	for x in range(0, int(2.0 * half), 48):
		draw_line(Vector2(from + x, 0.0), Vector2(from + x - 10.0, 12.0), Color(GROUND, 0.45), 2.0)


## Puts one character through the whole sequence alone, then plays its own clips.
func _show_only(id: String) -> void:
	for c in cast:
		c.free()
	var c: VectorCharacter = load("res://characters/%s.bonekit" % id).instantiate()
	c.collision_layer = 2
	add_child(c)
	cast.assign([c, c])
	lead = c
	var plan := CUES.filter(func(q): return q[0] < ALONE)
	for clip in c.own_clips():
		plan.append([ALONE + 0.2, 0, "clip", clip, clip])
	# A move never cuts the one before it: when a clip is long, everything after it starts later.
	cues = []
	var late := 0.0
	var free := 0.0
	var jumping := false
	for q: Array in plan:
		var cue := q.duplicate()
		if cue[2] in ["target", "jump", "attack", "hurt", "defeat", "revive", "clip"]:
			late = maxf(late, free - cue[0])
		cue[0] += late
		cues.append(cue)
		var clip: String = {"attack": "attack_air" if jumping else ("attack_run" if c.actions.has("attack_run") and cue[4] != "Attack" else "attack"), "defeat": "defeated", "revive": "get_up", "clip": cue[4]}.get(cue[2], cue[2])
		if c.actions.has(clip):
			# Lies still for half a second before getting up; elsewhere a little room for the freeze of a hit.
			free = cue[0] + c.get_node("AnimationPlayer").get_animation(clip).length + (0.5 if clip == "defeated" else 0.1)
			length = maxf(ALONE + late, free + 0.3)
		jumping = cue[2] == "jump" or (jumping and cue[2] == "target")
		if cue[4]:
			print("%5.1f  %s" % [cue[0], cue[4]])


## What a game does when an attack lands: a short freeze, and the target reacts.
func _on_hit(_what: Node2D, by: VectorCharacter) -> void:
	by.hit_stop(0.06)
	if VectorCharacter.reduced_motion_everywhere:
		return
	var post: Node2D = target.get_node("Post")
	post.rotation = 0.5 * by.facing()
	create_tween().tween_property(post, "rotation", 0.0, 0.9).set_trans(Tween.TRANS_ELASTIC).set_ease(Tween.EASE_OUT)


func _unhandled_key_input(event: InputEvent) -> void:
	if mode or event.is_echo():
		return
	if (event as InputEventKey).physical_keycode == KEY_G:
		lead.block(event.is_pressed())
	if not event.is_pressed():
		return
	match (event as InputEventKey).physical_keycode:
		KEY_TAB: _take(cast[(cast.find(lead) + 1) % cast.size()])
		KEY_1, KEY_2, KEY_3, KEY_4, KEY_5, KEY_6: _take(cast[mini(event.physical_keycode - KEY_1, cast.size() - 1)])
		KEY_M: VectorCharacter.reduced_motion_everywhere = not VectorCharacter.reduced_motion_everywhere
		KEY_L: _landscape(not $Background.visible)
		KEY_T: lead.stun()
		KEY_C: lead.hurt(Vector2(-260.0 * lead.facing(), 0.0))
		KEY_V: lead.revive() if lead.down else lead.defeat()
		KEY_B:
			for clip: StringName in lead.own_clips():
				lead.play(clip)


func _take(next: VectorCharacter) -> void:
	lead.player_input = false
	lead.block(false)
	lead.direction = 0.0
	lead.z_index = 0
	# Whoever was left far behind waits just outside the picture.
	next.position.x = clampf(next.position.x, lead.position.x - 1100.0, lead.position.x + 1100.0)
	lead = next
	lead.z_index = 1
	lead.player_input = true


func _cue_now(c: Array) -> void:
	var who := cast[c[1]]
	match c[2]:
		"stop": who.move(0.0)
		"walk": who.move(c[3])
		"run": who.move(c[3], true)
		"jump": who.jump()
		"attack": who.attack()
		"hurt": who.hurt(Vector2(-230.0 * who.facing(), 0.0))
		"defeat": who.defeat()
		"revive": who.revive()
		"wave": who.play(&"wave")
		"clip": who.play(c[3])
		"enter":
			lead = who
			who.size = who.built_size
			who.position.x = cast[0].position.x + 1500.0
			camera.position = _follow_point()
		"duo":
			cast[0].position.x = who.position.x if who == cast[1] else cast[1].position.x - 700.0
		"target":
			target.visible = true
			target.position.x = who.position.x + c[3]
	if c[4]:
		$Help/Move/Box/Text.text = c[4]
		$Help/Move/Box/Name.text = who.name if c[2] != "duo" else "Kirana + Oren"
		$Help/Move.visible = true
		$Help/Move.reset_size.call_deferred()
		# On a screen no taller than the video, the movie writer cuts both sides of a wider view.
		if OS.has_feature("movie"):
			$Help/Move.position.x = 56.0 + maxf(0.0, get_viewport().get_visible_rect().size.x - 1920.0) / 2.0
		$Help/Move.modulate.a = 0.0
		create_tween().tween_property($Help/Move, "modulate:a", 1.0, 0.12)


func _physics_process(dt: float) -> void:
	time += dt
	if mode == "--demo":
		while _cue < cues.size() and time >= cues[_cue][0]:
			_cue_now(cues[_cue])
			_cue += 1
		duo = smoothstep(27.2, 28.2, time) if cast[0] != cast[1] else 0.0
		if time > length:
			get_tree().quit()
	elif mode == "--zoom":
		# Everything at once: all characters attack with their effects, again and again.
		for c in cast:
			if c.state() == &"idle":
				c.attack()
	elif mode == "" and absf(target.position.x - lead.position.x) > 1600.0:
		# Out of the picture, so nobody sees it move ahead of a runner.
		target.position.x = lead.position.x + 1400.0 * lead.facing()
	var follow := _follow_point()
	camera.position.x = lerpf(camera.position.x, follow.x, 1.0 - exp(-(5.0 + absf(lead.velocity.x) / 90.0) * dt))
	camera.position.y = lerpf(camera.position.y, follow.y, 1.0 - exp(-13.0 * dt))


func _process(dt: float) -> void:
	var now := Time.get_ticks_usec()
	if mode == "":
		var near := 1.0 if Input.is_key_pressed(KEY_Z) else 0.0
		focus = near if VectorCharacter.reduced_motion_everywhere else lerpf(focus, near, 1.0 - exp(-5.0 * dt))
	# A window taller than 16:9 shows less of the sides, not smaller characters.
	var zoom := BASE_ZOOM * get_viewport_rect().size.y / 1080.0 * pow(3.4, focus)
	if mode == "--zoom":
		# Two seconds to load in, two to zoom, two held close, two back out. Full speed, no movie writer.
		zoom = pow(8.0, smoothstep(2.0, 4.0, time) * (1.0 - smoothstep(6.0, 8.0, time)))
		if _tick:
			if time > 2.0:
				frames.append((now - _tick) / 1000.0)
			$Help/Meter.text = "zoom %.1fx    frame %.1f ms    longest %.1f ms" % [zoom, (now - _tick) / 1000.0, _longest()]
		if time > 9.0:
			print("live zoom 1x-8x-1x, window %s, %s" % [get_window().size, FrameTimes.summary(frames)])
			mode = "done"
			get_tree().quit()
	_tick = now
	camera.zoom = Vector2.ONE * zoom
	if not $Background.visible:
		queue_redraw()
	if lead.face.is_empty():
		return
	# Zoom towards the face: the offset shrinks with the zoom so the move stays centred.
	var head: Node2D = lead.get_node(lead.face.node)
	var aim: Vector2 = head.global_transform * (lead.get_node(lead.face.eyes[0].eye).get_meta("rest") as Vector2) + Vector2(38, 18) * lead.size
	var most := 8.0 if mode == "--zoom" else 3.4
	var near := zoom if mode == "--zoom" else pow(3.4, focus)
	camera.offset = (aim - camera.position) * clampf((1.0 - 1.0 / near) / (1.0 - 1.0 / most), 0.0, 1.0)


func _longest() -> float:
	var out := 0.0
	for f in frames:
		out = maxf(out, f)
	return out


func _follow_point() -> Vector2:
	var x := lerpf(lead.position.x, (cast[0].position.x + cast[1].position.x) / 2.0, duo)
	return Vector2(x + 60.0 + 90.0 * lead.velocity.x / lead.run_speed, -410.0 + lead.position.y * 0.6)
