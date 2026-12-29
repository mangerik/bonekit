extends "reference.gd"
## Writes down how Godot moves the characters, for crates/play, which has to move them in the same way.
## tests/play.sh runs this. One file per character:
##   [pose <clip> <second>]                       a clip by itself, at four moments
##   [run <base> <one-shot or -> <facing> <tick>] after so many ticks of running time, with everything that depends on the
##                                                moments before: chains, feet that hold their place, and fading
##   <bone> <degrees> <x> <y> [<scale x> <scale y>]     against its parent; the scale only where it is not 1
##   face <look x> <look y> <lid> <lid_bend> <brow> <mouth> <pupil>, and hidden <part> ...
##   godot --headless --path godot -s ../tests/play.gd -- <folder> <character.bonekit> ...

const CharacterFile := preload("res://addons/bonekit/character_file.gd")
const TICK := 1.0 / 60.0
const TAKES := [
	["idle", "-", 1, 120], ["walk", "-", 1, 120], ["run", "-", 1, 120], ["fall", "-", 1, 45],
	["idle", "attack", 1, 60], ["idle", "hurt", 1, 60], ["idle", "defeated", 1, 90], ["idle", "stun", 1, 90],
	["walk", "attack", 1, 60], ["walk", "block", 1, 45], ["top", "attack_air", 1, 45],
	["walk", "-", -1, 60], ["idle", "attack", -1, 45],
]


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	await process_frame
	DirAccess.make_dir_recursive_absolute(args[0])
	for path in args.slice(1):
		var file := CharacterFile.new()
		var who: VectorCharacter = file.read(path)
		root.add_child(who)
		who.process_mode = Node.PROCESS_MODE_DISABLED
		var out: PackedStringArray = ["# Written by tests/play.sh from %s" % path.get_file()]
		var player: AnimationPlayer = who.get_node("AnimationPlayer")
		for clip in _sorted(player.get_animation_list()):
			for i in 4:
				var t := player.get_animation(clip).length * i / 3.0
				_pose(who, clip, t)
				out.append("[pose %s %.6f]" % [clip, t])
				_note(out, who)
		for take: Array in TAKES:
			_run(out, who, take[0], take[1], take[2], take[3])
		_store("%s/%s.txt" % [args[0], path.get_file().get_basename()], out)
		who.free()
	code = 0


func _run(out: PackedStringArray, who: VectorCharacter, base: String, once: String, facing: int, ticks: int) -> void:
	var gait: Dictionary = who.gaits.get(base, {})
	who.position = Vector2.ZERO
	who._last_pos = Vector2.ZERO
	who._particles.clear()
	who._layers.clear()
	for foot: Dictionary in who._foot.values():
		foot.merge({offset = 0.0, lock = NAN, step = -1.0, from = 0.0, x = 0.0}, true)
	who._facing = facing
	who._turn = facing
	who.rig.scale = Vector2(who.size * facing, who.size)
	who._run = 1.0 if base == "run" else 0.0
	who._steps = 1.0 if gait else 0.0
	who.moving = not gait.is_empty()
	who.grounded = not base in ["rise", "top", "fall"]
	who._ground = 1.0 if who.grounded else 0.0
	if once != "-":
		who._start(once, false, once in ["block", "stun"])
		who._hit_phase = 0
	var clip: Animation = (who.get_node("AnimationPlayer") as AnimationPlayer).get_animation(base)
	for n in range(1, ticks + 1):
		who._advance_layers(TICK)
		if gait:
			who.position.x += gait.stride / (gait.duty * gait.cycle) * TICK * who.size * facing
			who._phase = n * TICK / gait.cycle
		for track in clip.get_track_count():
			var path := clip.track_get_path(track)
			var names := String(path.get_concatenated_names())
			who.get_node(names if names else ".").set_indexed(NodePath(path.get_concatenated_subnames()), clip.value_track_interpolate(track, fposmod(n * TICK, clip.length)))
		who._after_animation()
		if n % 15 == 0:
			out.append("[run %s %s %d %d]" % [base, once, facing, n])
			_note(out, who)
	who._facing = 1.0
	who._turn = 1.0
	who.rig.scale = Vector2.ONE * who.size


func _note(out: PackedStringArray, who: VectorCharacter) -> void:
	for b: Node2D in who.get_node("Rig/Skel").find_children("*", "Bone2D", true, false):
		var line := "%s %s %s" % [b.name, _n(rad_to_deg(b.rotation)), _v(b.position)]
		out.append(line if b.scale.is_equal_approx(Vector2.ONE) else line + " " + _v(b.scale))
	out.append("face %s %s" % [_v(who.look), " ".join([who.lid, who.lid_bend, who.brow, who.mouth, who.pupil].map(_n))])
	var hidden: Array = _sorted(who._off.keys().filter(func(part): return who._off[part]))
	if hidden:
		out.append("hidden " + " ".join(hidden))
