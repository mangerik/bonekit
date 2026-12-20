extends SceneTree
## What a tick costs with each runtime, and where it goes in the one in GDScript. A tick is measured as on the phone: from
## the signal physics_frame to the signal process_frame, with the script, the animation, the nodes and the physics, but not
## the drawing.
##   tests/core.sh build
##   godot --headless --path target/core/godot --fixed-fps 60 -s ../tests/measure-tick.gd -- [rounds] [short] [paced]
## With "short" it leaves out five of the single characters and the clocks inside a tick. With "paced", and then without
## --fixed-fps, it waits between the ticks as a game does: the processor slows down meanwhile, and a tick takes longer.
## before   the runtime in GDScript as it was until 20 December 2026
## gdscript the same as it is now
## rust     the Rust core
## box      a body that falls and slides and nothing else, as little as any character can cost

const Before := preload("measure/before.gd")
const Timed := preload("measure/timed.gd")
const FOUR := ["kirana", "oren", "gupala", "raka"]
## As tests/phone/main.gd: [second, what], every other time to the left.
const ORDERS := [[0.0, "walk"], [1.0, "run"], [1.8, "jump"], [3.2, "attack"], [4.2, "stop"], [4.8, "attack"], [5.8, "attack"], [6.9, "own"]]
const ROUND := 480            ## ticks of ORDERS
const WARM_UP := 60

var times: PackedFloat64Array = []
var counting := false
var from := 0


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	var rounds := int(args[0]) if args else 3
	var paced := "paced" in args
	var short := paced or "short" in args
	if paced:
		Engine.max_fps = 60
	physics_frame.connect(func() -> void: from = Time.get_ticks_usec())
	process_frame.connect(func() -> void:
		if counting and from:
			times.append(Time.get_ticks_usec() - from)
		from = 0)
	await process_frame
	var all := []
	for file in ResourceLoader.list_directory("res://characters"):
		all.append(file.get_basename())
	print("Godot %s, %s, %s, %d rounds%s" % [Engine.get_version_info().string, OS.get_processor_name(), RenderingServer.get_current_rendering_method(), rounds, ", paced" if paced else ""])
	_loading(all)
	var scenes := [["nobody", [], false]]
	if not short:
		for id: String in all:
			scenes.append([id, [id], false])
	else:
		scenes.append(["kirana", ["kirana"], false])
	scenes += [["four", FOUR, false], ["all six", all, false], ["four, close-up", FOUR, true], ["all six, close-up", all, true]]
	for s: Array in scenes:
		var got := {before = [], gdscript = [], rust = [], box = [], timed = []}
		for r in rounds:
			for mode: String in got:
				if mode != "gdscript" and s[1].is_empty() or mode == "timed" and short:
					continue
				Timed.spent.clear()
				await _play(mode, s[1], s[2], 2 * ROUND)
				got[mode].append(_sum())
				if mode == "timed" and r == rounds - 1:
					_parts(s[0], 2 * ROUND)
		var line := "%-20s" % s[0]
		for mode: String in got:
			if got[mode] and mode != "timed":
				line += "  %s %s" % [mode, " / ".join([0, 1, 2].map(func(i: int) -> String: return "%.3f" % _middle(got[mode].map(func(g: Array) -> float: return g[i]))))]
		print(line, "   ms per tick, mean / median / 99%")
	quit()


func _loading(all: Array) -> void:
	for id: String in all:
		var t := Time.get_ticks_usec()
		var scene: PackedScene = load("res://characters/%s.bonekit" % id)
		var line := "%-8s scene loaded in %.1f ms" % [id, (Time.get_ticks_usec() - t) / 1000.0]
		for which in ["gdscript", "rust"]:
			ProjectSettings.set_setting("bonekit/runtime", which)
			var took := []
			for i in 2:
				t = Time.get_ticks_usec()
				var who: VectorCharacter = scene.instantiate()
				root.add_child(who)
				took.append((Time.get_ticks_usec() - t) / 1000.0)
				who.free()
			line += ", in the game with %s in %.2f ms, the next copy in %.2f ms" % [which, took[0], took[1]]
		print(line)


## Another script for a character that the importer made, with what the importer has set.
func _take_over(who: VectorCharacter, script: Script) -> void:
	var kept := {}
	for p in who.get_property_list():
		if p.usage & PROPERTY_USAGE_SCRIPT_VARIABLE and p.usage & PROPERTY_USAGE_STORAGE:
			kept[p.name] = who.get(p.name)
	who.set_script(script)
	for id: String in kept:
		who.set(id, kept[id])


func _play(mode: String, ids: Array, close: bool, ticks: int) -> void:
	var stage := Node2D.new()
	root.add_child(stage)
	var ground := StaticBody2D.new()
	ground.add_child(CollisionShape2D.new())
	ground.get_child(0).shape = WorldBoundaryShape2D.new()
	stage.add_child(ground)
	var cast := []
	for id: String in ids:
		var path := "res://characters/%s.bonekit" % id
		var who: CharacterBody2D
		if mode == "box":
			who = Box.new()
			who.add_child(CollisionShape2D.new())
			who.get_child(0).shape = RectangleShape2D.new()
			who.get_child(0).position.y = -10.0
		else:
			ProjectSettings.set_setting("bonekit/runtime", "rust" if mode == "rust" else "gdscript")
			who = load(path).instantiate()
			if mode in ["before", "timed"]:
				_take_over(who, Before if mode == "before" else Timed)
		who.collision_layer = 2
		who.position.x = 400.0 * cast.size()
		stage.add_child(who)
		cast.append(who)
		who.move(0.0)
	for i in WARM_UP:
		await physics_frame
	await process_frame
	times.clear()
	Timed.spent.clear()
	for i in ticks:
		for who in cast:
			if close:
				if who.state() == &"idle":
					who.attack()
				continue
			var way := 1.0 if i % (2 * ROUND) < ROUND else -1.0
			for order: Array in ORDERS:
				if i % ROUND == int(order[0] * 60.0):
					match order[1]:
						"walk": who.move(way)
						"run": who.move(way, true)
						"jump": who.jump()
						"attack": who.attack()
						"stop": who.move(0.0)
						"own":
							for clip: StringName in who.own_clips().slice(0, 1):
								who.play(clip)
		counting = true
		await process_frame
		while times.size() <= i:
			await process_frame
		counting = false
	stage.free()


class Box extends CharacterBody2D:
	var want := 0.0
	func _physics_process(dt: float) -> void:
		velocity = Vector2(want, velocity.y + dt * 2600.0)
		move_and_slide()
	func move(to: float, run := false) -> void: want = to * (600.0 if run else 260.0)
	func jump() -> void: pass
	func attack() -> void: pass
	func own_clips() -> Array: return []
	func state() -> StringName: return &"idle"


func _sum() -> Array:
	var sorted := times.duplicate()
	sorted.sort()
	var sum := 0.0
	for t in times:
		sum += t
	return [sum / times.size() / 1000.0, sorted[sorted.size() / 2] / 1000.0, sorted[int(sorted.size() * 0.99)] / 1000.0]


func _middle(list: Array) -> float:
	list.sort()
	return list[list.size() / 2]


## Microseconds per tick of each part, for all characters of the scene together.
func _parts(label: String, ticks: int) -> void:
	var s := Timed.spent
	var us := func(part: String) -> float: return float(s.get(part, 0)) / ticks
	var inside: float = us.call("script before") + us.call("AnimationTree") + us.call("script after")
	var whole: float = _sum()[0] * 1000.0
	var known := {"body and walking": us.call("moving") - us.call("steps"), "steps": us.call("steps"), "one-shots, their clock": us.call("one-shots"),
		"effects": us.call("effects"), "signals": us.call("signals"), "AnimationTree": us.call("AnimationTree"), "feet on their way": us.call("feet on their way"),
		"one-shots over the pose": us.call("one-shots over the pose"), "chains": us.call("chains"), "legs": us.call("legs"), "face": us.call("face")}
	var sum := 0.0
	for part: String in known:
		sum += known[part]
	known["rest of the script, clocks"] = inside - sum
	known["after all characters: nodes, skeletons, physics"] = whole - inside
	print("parts of %s, %.1f us: %s" % [label, whole, ", ".join(known.keys().map(func(p: String) -> String: return "%s %.1f" % [p, known[p]]))])
