extends "runtime.gd"
## Holds the Rust core inside Godot against tests/runtime/: the same scenes, orders and world, and what there is to see is
## read from Godot's nodes. It looks in the ticks in which the reference has looked. Run tests/core.sh, which runs this.
##   godot --headless --path <project> --fixed-fps 60 -s ../tests/core.gd -- <tests/runtime> <character.bonekit> ...

const ALLOWED := 0.02          ## the tolerance of docs/runtime-spec.md

var looks := {}                ## ticks of this scene in which the reference has looked
var home := {}                 ## bone -> its place in the file
var worst := {}                ## kind of line -> the largest difference, in all its scenes


func _init() -> void:
	ProjectSettings.set_setting("bonekit/runtime", "rust")


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	await process_frame
	var ok := _switch(args[1])
	for path in args.slice(1):
		var id := path.get_file().get_basename()
		var expected := _by_scene(FileAccess.get_file_as_string("%s/%s.txt" % [args[0], id]))
		var made: VectorCharacter = CharacterFile.new().read(path)
		home.clear()
		for b: Bone2D in made.get_node("Rig/Skel").find_children("*", "Bone2D", true, false):
			home[String(b.name)] = _v(b.rest.origin)
		var scene := PackedScene.new()
		scene.pack(made)
		worst.clear()
		var lines := 0
		var scenes := _scenes(made, id)
		for s: Dictionary in scenes:
			looks.clear()
			for line: String in expected.get(s.name, []):
				if line.ends_with(" see"):
					looks[line.to_int()] = true
			out.clear()
			await _play(scene, s)
			lines += out.size()
			ok = _held_against(id, s.name, expected.get(s.name, []), out.slice(1)) and ok
		made.free()
		print("%s: %d scenes, %d lines, largest difference %s" % [id, scenes.size(), lines, ", ".join(worst.keys().map(func(kind): return "%s %.3f" % [kind, worst[kind]]))])
	print("CORE OK" if ok else "CORE DIFFERS")
	code = 0 if ok else 1


## The project setting chooses the runtime, and without one it is the Rust core.
func _switch(path: String) -> bool:
	var got := []
	for which: Variant in ["gdscript", "auto", null, "rust"]:
		ProjectSettings.set_setting("bonekit/runtime", which)
		var one: VectorCharacter = CharacterFile.new().read(path)
		root.add_child(one)
		got.append(one.runtime())
		one.free()
	if got == [&"gdscript", &"rust", &"rust", &"rust"]:
		return true
	print("the setting bonekit/runtime chooses %s" % [got])
	return false


func _by_scene(text: String) -> Dictionary:
	var all := {}
	var lines := []
	for line in text.strip_edges().split("\n"):
		if line.begins_with("[scene "):
			lines = []
			all[line.trim_prefix("[scene ").trim_suffix("]")] = lines
		lines.append(line)
	for scene: String in all:
		all[scene].remove_at(0)
	return all


func _looks_now(_s: Dictionary) -> bool:
	return looks.has(tick)


## Two things that the other runtime keeps in the script.
func _look() -> void:
	if who.runtime() != &"rust":
		out.append("the runtime is %s" % who.runtime())
	var inside: Dictionary = who._core.inside()
	who._hit_phase = int(inside.hits)
	who._off.clear()
	for part: String in inside.hidden:
		who._off[part] = true
	super()


## Its numbers do not go into the nodes that hold them for the script, only into what they fade.
func _seen_of(which: int) -> float:
	return who._core.inside().seen[which]


func _held_against(id: String, scene: String, old: Array, new: PackedStringArray) -> bool:
	# The lines about the world say how the physics missed the rule of the specification, which depends on the last digit.
	var told := func(l: String) -> bool: return l.get_slice(" ", 1) != "world"
	var a := old.filter(told)
	var b := Array(new).filter(told)
	var off: PackedStringArray = []
	if a.size() != b.size() or a.is_empty():
		off.append("%d lines, the reference has %d" % [b.size(), a.size()])
	for i in mini(a.size(), b.size()):
		var x := _whole(a[i])
		var y := _whole(b[i])
		var same := x.size() == y.size()
		for n in mini(x.size(), y.size()):
			if x[n] == y[n]:
				continue
			if not (x[n].contains(".") and x[n].is_valid_float() and y[n].is_valid_float()):
				same = false
				break
			var gap := absf(x[n].to_float() - y[n].to_float())
			if x[0] == "bone" and n == 2 or x[0] == "effect" and n == 3:
				gap = absf(wrapf(gap, -180.0, 180.0))     # a whole turn more or less is the same angle
			worst[x[0]] = maxf(worst.get(x[0], 0.0), gap)
			same = same and gap <= ALLOWED
		if not same:
			off.append("%s\n      Rust core: %s" % [a[i], b[i]])
	for l in off.slice(0, 4):
		print("  %s [%s] %s" % [id, scene, l])
	return off.is_empty()


## The place and the scale of a bone are written only when they are not as in the file. Here they always count.
func _whole(line: String) -> PackedStringArray:
	var words := line.split(" ")
	if words[0] == "bone":
		if words.size() == 3:
			words.append_array(home[words[1]].split(" "))
		if words.size() == 5:
			words.append_array(["1.000", "1.000"])
	return words
