extends Node2D
## Measures on a phone what the example characters cost, and prints and shows the result. tests/measure-phone.sh builds
## and starts it. Nine minutes: the empty stage, one character, all of them, and the close-up of demo/main.gd with four and
## with all characters, which is what the numbers from the browser in docs/pengukuran.md were made with. Each of these with
## every runtime in turn: as it was until 20 December 2026, as it is now, and the Rust core. Then everything again with at
## most 60 frames per second, for phones with a faster screen.

const FrameTimes := preload("res://demo/frame_times.gd")
const Before := preload("res://before.gd")
const FOUR: Array[String] = ["kirana", "oren", "gupala", "raka"]      ## the ones that were measured in the browser
const WARM_UP := 2.0          ## seconds at the start of every part that do not count
const ROUND := 8.0            ## seconds of ORDERS; every other round goes to the left
## [second, what]
const ORDERS := [[0.0, "walk"], [1.0, "run"], [1.8, "jump"], [3.2, "attack"], [4.2, "stop"], [4.8, "attack"], [5.8, "attack"], [6.9, "own"]]
## [name, who, seconds that count, close-up, most frames per second, 0 for what the screen can, runtime]
var parts := [["empty stage", [], 10.0, false, 0, "gdscript"]]

var cast: Array[VectorCharacter] = []
var part := -1
var time := 0.0               ## of this part, in ticks of the physics
var measuring := false
var lines: Array[String] = []      ## for the screen; the log has more
var gaps: PackedFloat64Array = []
var work := {tick = PackedFloat64Array(), frame = PackedFloat64Array(), draw = PackedFloat64Array(), all = PackedFloat64Array()}
var triangles: PackedInt32Array = []
var first_longest := 0.0      ## the longest frame of the warm-up, with everything that happens only once
var loading := 0.0
var _order := 0
var _last := 0
var _tick_from := 0
var _frame_from := 0
var _draw_from := 0

@onready var camera: Camera2D = $Camera
@onready var text: Label = $Screen/Text


func _ready() -> void:
	# In the order of demo/main.gd, so that the close-up goes to the same face.
	var all: Array[String] = FOUR.slice(0, 2)
	for file in ResourceLoader.list_directory("res://characters"):
		if not file.get_basename() in all:
			all.append(file.get_basename())
	var runtimes := ["before", "gdscript"]
	if ClassDB.class_exists(&"BonekitCore"):
		runtimes.append("rust")
	for most in [0, 60]:
		for scene in [["kirana", ["kirana"], 20.0, false], ["all %d" % all.size(), all, 30.0, false], ["four, close-up", FOUR, 7.0, true], ["all %d, close-up" % all.size(), all, 7.0, true]]:
			for runtime: String in runtimes:
				parts.append(["%s, %s%s" % [scene[0], runtime, ", at most 60" if most else ""]] + scene.slice(1) + [most, runtime])
	$Screen/Again.pressed.connect(_begin)
	# Three moments of every frame: the characters move in the tick, then come the other nodes, then the drawing.
	get_tree().physics_frame.connect(func(): if not _tick_from: _tick_from = Time.get_ticks_usec())
	get_tree().process_frame.connect(_frame_starts)
	RenderingServer.frame_pre_draw.connect(func(): _draw_from = Time.get_ticks_usec())
	RenderingServer.frame_post_draw.connect(_frame_ends)
	_begin()


func _begin() -> void:
	$Screen/Again.hide()
	$Background.show()
	OS.low_processor_usage_mode = false
	lines.clear()
	var size := DisplayServer.screen_get_size()
	_say("%s, Android %s, %s, %s, screen %dx%d at %.1f Hz, window %s, Godot %s %s" % [OS.get_model_name(), OS.get_version(),
		RenderingServer.get_video_adapter_name(), RenderingServer.get_current_rendering_method(), size.x, size.y,
		DisplayServer.screen_get_refresh_rate(), get_window().size, Engine.get_version_info().string, "debug" if OS.is_debug_build() else "release"])
	_say("The Rust core is %s" % ("there" if ClassDB.class_exists(&"BonekitCore") else "NOT there"))
	part = -1
	_next()


func _say(line: String, short := line) -> void:
	lines.append(short)
	print("BONEKIT ", line)


func _next() -> void:
	measuring = false
	for c in cast:
		c.free()
	cast.clear()
	part += 1
	Engine.max_fps = 0 if part == parts.size() else parts[part][4]
	if part == parts.size():
		text.text = "\n".join(lines)
		$Screen/Again.show()
		# Nothing moves any more, so the phone may rest.
		$Background.hide()
		OS.low_processor_usage_mode = true
		print("BONEKIT MEASURED")
		return
	ProjectSettings.set_setting("bonekit/runtime", "rust" if parts[part][5] == "rust" else "gdscript")
	var start := Time.get_ticks_usec()
	for id: String in parts[part][1]:
		var c: VectorCharacter = load("res://characters/%s.bonekit" % id).instantiate()
		if parts[part][5] == "before":
			_take_over(c, Before)
		c.collision_layer = 2
		add_child(c)
		cast.append(c)
		c.move(0.0)
		if not parts[part][3]:
			# Raka is built small for a portrait game.
			c.size = maxf(c.size, 0.8)
			c.position.x = 400.0 * (cast.size() - (parts[part][1].size() + 1) / 2.0)
		else:
			c.position.x = [500.0, 60.0][cast.size() - 1] if cast.size() < 3 else 500.0 + 450.0 * (cast.size() - 2)
	loading = (Time.get_ticks_usec() - start) / 1000.0
	time = 0.0
	_order = 0
	first_longest = 0.0
	gaps.clear()
	triangles.clear()
	for key: String in work:
		work[key].clear()
	text.text = "%s  (%d of %d)" % [parts[part][0], part + 1, parts.size()]
	measuring = true


## Another script for a character that the importer made, with what the importer has set.
func _take_over(who: VectorCharacter, script: Script) -> void:
	var kept := {}
	for p in who.get_property_list():
		if p.usage & PROPERTY_USAGE_SCRIPT_VARIABLE and p.usage & PROPERTY_USAGE_STORAGE:
			kept[p.name] = who.get(p.name)
	who.set_script(script)
	for id: String in kept:
		who.set(id, kept[id])


func _physics_process(dt: float) -> void:
	if not measuring:
		return
	time += dt
	if parts[part][3]:
		for c in cast:
			if c.state() == &"idle":
				c.attack()
		return
	var now := fmod(time, ROUND * 2.0)
	var way := 1.0 if now < ROUND else -1.0
	if fmod(time, ROUND) < dt:
		_order = 0
	while _order < ORDERS.size() and fmod(time, ROUND) >= ORDERS[_order][0]:
		for c in cast:
			match ORDERS[_order][1]:
				"walk": c.move(way)
				"run": c.move(way, true)
				"jump": c.jump()
				"attack": c.attack()
				"stop": c.move(0.0)
				"own":
					for clip: StringName in c.own_clips().slice(0, 1):
						c.play(clip)
		_order += 1


func _process(_dt: float) -> void:
	var tall := get_viewport_rect().size.y / 1080.0
	camera.offset = Vector2.ZERO
	if cast.is_empty() or not parts[part][3]:
		var x := 0.0
		for c in cast:
			x += c.position.x / cast.size()
		camera.position = Vector2(x, -330.0)
		camera.zoom = Vector2.ONE * tall * (1.06 if cast.size() < 2 else 0.85)
		return
	# As in demo/main.gd: two seconds to load in, two to come close, two held at eight times, two back out.
	var lead := cast[0]
	var zoom := pow(8.0, smoothstep(2.0, 4.0, time) * (1.0 - smoothstep(6.0, 8.0, time)))
	camera.zoom = Vector2.ONE * zoom
	camera.position = Vector2(lead.position.x + 60.0, -410.0)
	var head: Node2D = lead.get_node(lead.face.node)
	var aim: Vector2 = head.global_transform * (lead.get_node(lead.face.eyes[0].eye).get_meta("rest") as Vector2) + Vector2(38, 18) * lead.size
	camera.offset = (aim - camera.position) * clampf((1.0 - 1.0 / zoom) / (1.0 - 1.0 / 8.0), 0.0, 1.0)


func _frame_starts() -> void:
	_frame_from = Time.get_ticks_usec()
	if measuring and _last:
		var gap := (_frame_from - _last) / 1000.0
		if time > WARM_UP:
			gaps.append(gap)
		else:
			first_longest = maxf(first_longest, gap)
	_last = _frame_from


func _frame_ends() -> void:
	var now := Time.get_ticks_usec()
	var from := _tick_from if _tick_from else _frame_from
	if measuring and time > WARM_UP:
		if _tick_from:
			work.tick.append((_frame_from - _tick_from) / 1000.0)
		work.frame.append((_draw_from - _frame_from) / 1000.0)
		work.draw.append((now - _draw_from) / 1000.0)
		work.all.append((now - from) / 1000.0)
		triangles.append(RenderingServer.viewport_get_render_info(get_viewport().get_viewport_rid(), RenderingServer.VIEWPORT_RENDER_INFO_TYPE_CANVAS, RenderingServer.VIEWPORT_RENDER_INFO_PRIMITIVES_IN_FRAME))
	_tick_from = 0
	if measuring and time > WARM_UP + parts[part][2]:
		_sum_up()
		_next.call_deferred()


func _sum_up() -> void:
	measuring = false
	var rate := DisplayServer.screen_get_refresh_rate()
	if parts[part][4]:
		rate = minf(rate, parts[part][4])
	var took := 0.0
	for g in gaps:
		took += g / 1000.0
	# Counted over the whole part and not by long gaps: on a screen of 120 Hz only every second frame has a tick, so the
	# gaps are uneven although every refresh gets its picture.
	var due := roundi(took * rate)
	var most := 0
	var sum := 0.0
	for n in triangles:
		most = maxi(most, n)
		sum += n
	var sorted := gaps.duplicate()
	sorted.sort()
	_say("%s: %s" % [parts[part][0], FrameTimes.summary(gaps)], "%s: %.0f pictures per second, 99%% of the frames under %.1f ms, the longest %.1f ms, %d triangles" % [
		parts[part][0], gaps.size() / took, sorted[int(sorted.size() * 0.99)], sorted[-1], sum / triangles.size()])
	print("BONEKIT     %.1f per second of %.0f, missed %d of %d (%.1f%%); work, median / 99%%: tick %s, nodes %s, drawing %s, together %s ms; triangles %d, at most %d; loaded in %.0f ms, longest frame before the count %.0f ms" % [
		gaps.size() / took, rate, maxi(0, due - gaps.size()), due, 100.0 * maxi(0, due - gaps.size()) / due, _two(work.tick), _two(work.frame), _two(work.draw), _two(work.all),
		sum / triangles.size(), most, loading, first_longest])


func _two(list: PackedFloat64Array) -> String:
	var sorted := list.duplicate()
	sorted.sort()
	return "%.2f / %.2f" % [sorted[sorted.size() / 2], sorted[int(sorted.size() * 0.99)]]
