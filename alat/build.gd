extends SceneTree
## Builds one character folder into a Godot scene.
##   godot --headless --path . -s alat/build.gd -- oren
##   godot --headless --path . -s alat/build.gd -- /path/to/folder [/path/to/output.scn]
## Reads <folder>/drawing.svg and <folder>/character.cfg plus alat/tubuh/<body>.cfg, and writes
## karakter/<name>/<name>.scn only when everything checks out.

const SvgMesh := preload("svg_mesh.gd")
const Clips := preload("clips.gd")
const RUNTIME := "res://karakter/runtime/"
const CELL := 10.0         ## size of the squares that bend, in drawing units
const LID_CELL := 4.0

## What each section may hold. "!" marks a required entry, the value is a sample of the type.
const CHARACTER := {"body!": "", "origin!": Vector2.ZERO, "size": 1.0, "jump_speed": 1000.0, "gravity": 1.0, "contour": 0.0, "collision!": Vector2.ZERO,
	"shadow!": Vector2.ZERO, "ink": "", "dust": ""}
const LEG := {"bones!": [], "ball!": Vector2.ZERO, "bend": 1.0, "phase": 0.0, "lift": 1.0, "roll": 1.0, "toe": 1.0, "heel": 1.0,
	"run_phase": 0.0, "run_lift": 1.0, "run_roll": 1.0, "run_toe": 1.0, "run_heel": 1.0}
const CHAIN := {"bones!": [], "tip!": Vector2.ZERO, "stiffness": 1.0, "damping": 1.0, "drag": 1.0, "limit": 1.0}
const PART := {"art": "", "bone": "", "bones": [], "tip": Vector2.ZERO, "bends": [], "blend": null, "line_under": "",
	"shift": Vector2.ZERO, "tint": Color.WHITE}
const FACE := {"bone!": "", "after!": "", "eye_travel": Vector2.ZERO, "mouth_open": "", "mouth_closed": ""}
const EYE := {"eye!": "", "at!": Vector2.ZERO, "iris!": "", "iris_at!": Vector2.ZERO, "iris_pivot!": Vector2.ZERO, "pupil!": "", "glint!": "",
	"width": 1.0, "lid!": "", "lid_low!": "", "lid_at!": Vector2.ZERO, "drop": 70.0, "brow!": "", "brow_at!": Vector2.ZERO,
	"brow_depth": Vector2.ZERO, "depth": Vector2.ZERO, "turn": 0.0, "tilt": 0.0}
const FACE_PART := {"at!": Vector2.ZERO, "depth": Vector2.ZERO}
const EFFECT := {"frames!": [], "clips!": [], "at!": Vector2.ZERO, "start": 0.0, "step": 0.04, "turn": [], "grow": [], "loop": false}
const SECTIONS := ["character", "bones", "legs", "chains", "parts", "face", "eyes", "face_parts", "effects", "rest"]

var errors: PackedStringArray = []
var code := -1
var steps := 0             ## finished build steps; a script error skips the rest of a step
var data := {}             ## section -> entries of character.cfg
var body := {}
var svg: RefCounted
var joints := {}           ## bone -> position in the drawing
var origin: Vector2
var cast: CharacterBody2D
var rig: Node2D
var skel: Skeleton2D
var skin: Node2D
var bones := {}
var nodes := {}            ## drawn part -> Polygon2D
var edge: ShaderMaterial


## A script error inside the build would otherwise leave Godot running forever.
func _process(_dt: float) -> bool:
	if code < 0:
		printerr("BUILD FAILED: the builder itself stopped, see the script error above.")
	quit(absi(code))
	return true


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if args.is_empty():
		code = 2
		print("usage: godot --headless --path . -s alat/build.gd -- <character name or folder> [output.scn]")
		return
	var folder := args[0].trim_suffix("/") if "/" in args[0] else "res://sumber/" + args[0]
	var id := folder.get_file()
	var out := args[1] if args.size() > 1 else "res://karakter/%s/%s.scn" % [id, id]
	var t := Time.get_ticks_msec()
	_read(folder)
	if errors.is_empty():
		_check()
	if errors.is_empty():
		_assemble(id)
		errors.append_array(svg.errors)
	if errors.is_empty() and steps != (8 if data.face else 7):
		errors.append("the builder itself stopped early, see the script error above")
	if errors.is_empty():
		_save(out)
	if cast:
		cast.free()
	if errors:
		for e in errors:
			printerr("ERROR %s: %s" % [id, e])
		printerr("BUILD FAILED: %s, %d problem(s). Nothing was written." % [id, errors.size()])
		code = 1
		return
	print("built %s: %d bones, %d meshes, %d KB, %.1f s" % [out, bones.size(), nodes.size(),
		FileAccess.get_file_as_bytes(out).size() / 1024, (Time.get_ticks_msec() - t) / 1000.0])
	code = 0


# --- reading and checking ----------------------------------------------------

func _read(folder: String) -> void:
	for file in ["character.cfg", "drawing.svg"]:
		if not FileAccess.file_exists(folder + "/" + file):
			errors.append("%s/%s is missing" % [folder, file])
	if errors:
		return
	data = _load_cfg(folder + "/character.cfg")
	if errors:
		return
	for section in data:
		if section.begins_with("clip."):
			var own: String = section.trim_prefix("clip.")
			if not own.is_valid_ascii_identifier() or own in Clips.CLIPS + Clips.ACTIONS + ["air", "hit"]:
				errors.append("[%s]: \"%s\" cannot be the name of an own clip" % [section, own])
		elif not section in SECTIONS and not section in Clips.CLIPS and not section in Clips.ACTIONS:
			errors.append("[%s] is not a known section, own clips are written as [clip.name]" % section)
	for section in ["character", "bones", "legs", "parts"]:
		if not data.has(section):
			errors.append("section [%s] is missing" % section)
	if errors:
		return
	for section in SECTIONS:
		data.get_or_add(section, {})
	_fields("[character]", data.character, CHARACTER)
	if errors:
		return
	var body_file := "res://alat/tubuh/%s.cfg" % data.character.body
	if not FileAccess.file_exists(body_file):
		errors.append("[character] body: \"%s\" is not a body type, use four_legs or two_legs" % data.character.body)
		return
	body = _load_cfg(body_file)
	svg = SvgMesh.new()
	svg.grain = maxf(1.0, 0.6 / maxf(float(data.character.get("size", 1.0)), 0.05))
	svg.read(folder + "/drawing.svg")
	errors.append_array(svg.errors)
	svg.errors.clear()


func _load_cfg(path: String) -> Dictionary:
	var cfg := ConfigFile.new()
	var out := {}
	if cfg.load(path) != OK:
		errors.append("%s cannot be read, the line is in the Godot message above" % path)
		return out
	for section in cfg.get_sections():
		out[section] = {}
		for key in cfg.get_section_keys(section):
			out[section][key] = cfg.get_value(section, key)
	return out


func _fields(where: String, entry: Variant, schema: Dictionary) -> void:
	if not entry is Dictionary:
		errors.append("%s must be written as {name=value, ...}" % where)
		return
	for key: String in schema:
		var id := key.trim_suffix("!")
		if not entry.has(id):
			if key != id:
				errors.append("%s: \"%s\" is missing" % [where, id])
		elif schema[key] != null and not (typeof(entry[id]) == typeof(schema[key]) or (schema[key] is float and entry[id] is int)):
			errors.append("%s: \"%s\" must be a %s" % [where, id, type_string(typeof(schema[key]))])
	for id in entry:
		if not schema.has(id) and not schema.has(id + "!"):
			errors.append("%s: \"%s\" is not a known setting" % [where, id])


func _check() -> void:
	origin = data.character.origin
	for id: String in data.bones:
		var b: Variant = data.bones[id]
		if not b is Array or b.size() != 2 or not b[0] is String or not b[1] is Vector2:
			errors.append("bone \"%s\" must be [\"parent\", Vector2(x, y)]" % id)
			continue
		if b[0] != "" and not joints.has(b[0]):
			errors.append("bone \"%s\": parent \"%s\" is missing or listed after it" % [id, b[0]])
		joints[id] = b[1]
	for id in body.body.bones:
		if not joints.has(id):
			errors.append("bone \"%s\" is missing, every %s character needs it" % [id, data.character.body])
	for id in body.body.legs:
		if not data.legs.has(id):
			errors.append("[legs] \"%s\" is missing, a %s body has %s" % [id, data.character.body, ", ".join(body.body.legs.keys())])
	for id in data.legs:
		if not body.body.legs.has(id):
			errors.append("[legs] \"%s\" is not a leg of a %s body" % [id, data.character.body])
			continue
		_fields("[legs] " + id, data.legs[id], LEG)
		_bone_list("[legs] " + id, data.legs[id].get("bones", []), 3)
	for id in data.chains:
		if joints.has(id):
			errors.append("[chains] \"%s\" has the same name as a bone" % id)
		_fields("[chains] " + id, data.chains[id], CHAIN)
		_bone_list("[chains] " + id, data.chains[id].get("bones", []), 0)
	for id: String in data.parts:
		var where := "[parts] " + id
		var p: Variant = data.parts[id]
		_fields(where, p, PART)
		if not p is Dictionary:
			continue
		_art(where, p.get("art", id))
		if p.has("line_under") and not data.parts.has(p.line_under):
			errors.append("%s: line_under \"%s\" is not in [parts]" % [where, p.line_under])
		if p.has("bone") == p.has("bones"):
			errors.append("%s: give either bone=\"...\" or bones=[...]" % where)
			continue
		_bone_list(where, p.get("bones", [p.get("bone")]), 0)
		if p.has("bones"):
			var blends: Variant = p.get("blend")
			if p.has("bends") == p.has("tip"):
				errors.append("%s: a part with bones=[...] needs tip=Vector2(x, y), or bends=[y, ...] for limbs drawn upright" % where)
			elif p.has("bends") and (p.bends.size() != p.bones.size() - 1 or not blends is Array or blends.size() != p.bends.size()):
				errors.append("%s: bends and blend need %d numbers each, one per joint between its bones" % [where, p.bones.size() - 1])
			elif p.has("tip") and not (blends is float or blends is int):
				errors.append("%s: blend must be one number" % where)
	if data.face:
		_fields("[face]", data.face, FACE)
		_bone_list("[face]", [data.face.get("bone")], 1)
		if not data.parts.has(data.face.get("after")):
			errors.append("[face] after: \"%s\" is not in [parts]" % data.face.get("after"))
		for id in ["mouth_open", "mouth_closed"]:
			if data.face.has(id) and not data.face_parts.has(data.face[id]):
				errors.append("[face] %s: \"%s\" is not in [face_parts]" % [id, data.face[id]])
		for id in data.eyes:
			_fields("[eyes] " + id, data.eyes[id], EYE)
			for art in ["eye", "iris", "pupil", "glint", "lid", "lid_low", "brow"]:
				_art("[eyes] " + id, data.eyes[id].get(art, ""))
		for id in data.face_parts:
			_fields("[face_parts] " + id, data.face_parts[id], FACE_PART)
			_art("[face_parts] " + id, id)
	if data.character.has("dust"):
		_art("[character] dust", data.character.dust)
	for id in data.effects:
		var where := "[effects] %s" % id
		_fields(where, data.effects[id], EFFECT)
		if not data.effects[id] is Dictionary:
			continue
		for art in data.effects[id].get("frames", []):
			_art(where, art)
		if data.effects[id].get("frames") == []:
			errors.append("%s: frames needs at least one part of the drawing" % where)
		for clip in data.effects[id].get("clips", []):
			if clip != "hit" and not clip in Clips.ACTIONS and not data.has("clip.%s" % clip):
				errors.append("%s: \"%s\" is not a one-shot clip, nor \"hit\"" % [where, clip])
		for pair in ["turn", "grow"]:
			if data.effects[id].get(pair, [0, 0]).size() != 2:
				errors.append("%s: %s needs two numbers, from and to" % [where, pair])
	steps += 1


func _art(where: String, part: String) -> void:
	if part and not svg.parts.has(part):
		errors.append("%s: the drawing has no <g id=\"%s\">" % [where, part])


func _bone_list(where: String, list: Variant, count: int) -> void:
	if not list is Array or list.is_empty() or (count and list.size() != count):
		errors.append("%s: bones needs a list of %s bone names" % [where, count if count else "one or more"])
		return
	for id in list:
		if not joints.has(id):
			errors.append("%s: bone \"%s\" does not exist" % [where, id])


# --- scene -------------------------------------------------------------------

func _assemble(id: String) -> void:
	var c: Dictionary = data.character
	cast = CharacterBody2D.new()
	cast.name = id.to_pascal_case()
	cast.set_script(load(RUNTIME + "vector_character.gd"))
	cast.size = float(c.get("size", 1.0))
	cast.built_size = cast.size
	cast.jump_speed = float(c.get("jump_speed", 1000.0))
	cast.gravity = float(c.get("gravity", 1.0))
	edge = ShaderMaterial.new()
	edge.shader = load(RUNTIME + "vector.gdshader")
	_add(cast, _shadow(c.shadow), "Shadow")
	var shape := CollisionShape2D.new()
	shape.shape = RectangleShape2D.new()
	shape.shape.size = c.collision
	shape.position = Vector2(0, -c.collision.y / 2.0)
	_add(cast, shape, "Shape")
	rig = _add(cast, Node2D.new(), "Rig")
	rig.scale = Vector2.ONE * cast.size
	rig.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	rig.texture_repeat = CanvasItem.TEXTURE_REPEAT_DISABLED
	skel = _add(rig, Skeleton2D.new(), "Skel")
	_build_bones()
	skin = _add(rig, Node2D.new(), "Skin")
	_build_parts()
	if data.face:
		_build_face()
	_build_effects()
	var picture: ImageTexture = svg.atlas()
	for n in nodes.values():
		n.texture = picture
	_build_legs()
	_add(cast, _dust(), "Dust")
	_add(cast, _trail(cast.get_node("Dust")), "Trail")
	_add(cast, _hit_area(), "HitArea")
	_add(cast.get_node("HitArea"), CollisionShape2D.new(), "Shape")
	cast.get_node("HitArea/Shape").shape = RectangleShape2D.new()
	cast.get_node("HitArea/Shape").shape.resource_local_to_scene = true
	cast.get_node("HitArea/Shape").disabled = true
	_build_springs()
	_build_animation()


func _add(parent: Node, node: Node, node_name: String) -> Node:
	node.name = node_name
	parent.add_child(node)
	node.owner = cast
	return node


func _shadow(half: Vector2) -> Polygon2D:
	var pts := PackedVector2Array()
	for i in 64:
		pts.append(Vector2.from_angle(-TAU * i / 64.0) * half)
	var poly := _polygon(svg.mesh([{regions = [{outer = svg._wind(pts, false), holes = []}], paint = "#21203D", alpha = 0.38, shape = Rect2()}], Color.WHITE, 0.0), Vector2(-5, -2))
	nodes.Shadow = poly
	return poly


## Landing dust. The only part kept as a small picture, because particles need a texture.
func _dust() -> CPUParticles2D:
	var d := CPUParticles2D.new()
	d.emitting = false
	d.one_shot = true
	d.explosiveness = 0.95
	d.amount = maxi(6, roundi(data.character.shadow.x / 12.0))
	d.lifetime = 0.55
	d.position = Vector2(0, -4)
	d.emission_shape = CPUParticles2D.EMISSION_SHAPE_RECTANGLE
	d.emission_rect_extents = Vector2(data.character.shadow.x, 2)
	d.direction = Vector2.UP
	d.spread = 80.0
	d.gravity = Vector2(0, 120)
	d.initial_velocity_min = 60.0
	d.initial_velocity_max = 170.0
	d.scale_amount_min = 0.5 / 4.0
	d.scale_amount_max = 1.1 / 4.0
	d.scale_amount_curve = Curve.new()
	for p in [Vector2(0, 0.4), Vector2(0.25, 1), Vector2(1, 0)]:
		d.scale_amount_curve.add_point(p)
	# Speeds and puffs suit a character about 500 px tall; a much smaller one gets them in proportion.
	var small := minf(1.0, cast.size / 0.8)
	d.gravity *= small
	d.initial_velocity_min *= small
	d.initial_velocity_max *= small
	d.scale_amount_min *= small
	d.scale_amount_max *= small
	if data.character.has("dust"):
		var img := Image.new()
		var source: String = svg.picture(data.character.dust)
		if source and img.load_svg_from_string(source, 4.0) == OK:
			img.generate_mipmaps()
			d.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
			d.texture = ImageTexture.create_from_image(img)
	else:
		d.amount = 1
		d.color = Color.TRANSPARENT
	return d


## Small puffs at the feet while running and braking.
func _trail(dust: CPUParticles2D) -> CPUParticles2D:
	var d: CPUParticles2D = dust.duplicate()
	d.one_shot = false
	d.explosiveness = 0.0
	d.amount = maxi(4, dust.amount / 2)
	d.lifetime = 0.35
	d.emission_rect_extents.x *= 0.5
	d.initial_velocity_min *= 1.0 / 3.0
	d.initial_velocity_max *= 0.41
	d.scale_amount_min *= 0.7
	d.scale_amount_max *= 0.7
	return d


## Switched on only while an attack is in its active part.
func _hit_area() -> Area2D:
	var a := Area2D.new()
	a.monitoring = false
	a.monitorable = false
	a.collision_layer = 0
	return a


func _build_effects() -> void:
	var holder: Node2D = _add(rig, Node2D.new(), "Effects")
	var out: Array[Dictionary] = []
	for id in data.effects:
		var e: Dictionary = data.effects[id]
		var node: Node2D = _add(holder, Node2D.new(), id)
		node.position = e.at - origin
		for art in e.frames:
			_pinned(node, art, e.at, e.at, art).visible = false
		var turn: Array = e.get("turn", [0.0, 0.0])
		var grow: Array = e.get("grow", [1.0, 1.0])
		out.append({node = cast.get_path_to(node), clips = e.clips, start = float(e.get("start", 0.0)), step = float(e.get("step", 0.04)),
			turn = turn, grow = grow, loop = bool(e.get("loop", false))})
	cast.effects = out
	steps += 1


func _build_bones() -> void:
	var tips := {}
	for id in joints:
		if data.bones[id][0]:
			tips[data.bones[id][0]] = joints[id]
	for id: String in joints:
		var parent: String = data.bones[id][0]
		var at: Vector2 = joints[id]
		var b := Bone2D.new()
		_add(bones[parent] if parent else skel, b, id)
		bones[id] = b
		b.position = at - (joints[parent] if parent else origin)
		b.rest = b.transform
		b.set_autocalculate_length_and_angle(false)
		var to: Vector2 = tips.get(id, at + Vector2(0, 30)) - at
		b.set_length(maxf(to.length(), 10.0))
		b.set_bone_angle(to.angle())
	steps += 1


## Parts are stacked in the order of [parts], so two characters can overlap without mixing.
func _build_parts() -> void:
	var order := []        # [part, is outline]
	for id: String in data.parts:
		var p: Dictionary = data.parts[id]
		if svg.parts[p.get("art", id)].at.has("data-line"):
			var at := order.size()
			for i in order.size():
				if order[i][0] == p.get("line_under", ""):
					at = i
					break
			order.insert(at, [id, true])
		order.append([id, false])
		if id == data.face.get("after", ""):
			order.append(["Face", false])
	# The contour is one more, wider outline behind everything, so only the silhouette as a whole gets thicker.
	if data.character.get("contour", 0.0):
		order = order.filter(func(e): return e[1]).map(func(e): return [e[0], true, "_contour"]) + order
	# Neighbours in the stack share one mesh: the Compatibility renderer pays for every mesh that bends, however small.
	# Only parts that some clip or [rest] switches on and off stay by themselves.
	var switched := {}
	for section in data:
		for channel: String in data[section]:
			if channel.ends_with(".show"):
				switched[channel.trim_suffix(".show")] = true
	var group := {}
	for entry in order:
		if entry[0] == "Face":
			_flush(group)
			_add(skin, Node2D.new(), "Face")
			continue
		var p: Dictionary = data.parts[entry[0]]
		var art: String = p.get("art", entry[0])
		var chain: Array = p.get("bones", [p.get("bone")])
		var shift: Vector2 = p.get("shift", Vector2.ZERO)
		var weigh := func(_at): return [1.0]
		if p.has("bends"):
			weigh = func(at): return _upright_weights(at.y, p.bends, p.blend)
		elif p.has("tip"):
			var line := chain.map(func(b): return joints[b] - shift) + [p.tip - shift]
			weigh = func(at): return _chain_weights(at, line, p.blend)
		var ending: String = entry[2] if entry.size() > 2 else ("_line" if entry[1] else "")
		var extra := float(data.character.contour) if ending == "_contour" else 0.0
		var layers: Array = svg.outline(art, _ink(), extra) if entry[1] else svg.layers(art)
		var m: Dictionary = svg.mesh(layers, p.get("tint", Color.WHITE), CELL if chain.size() > 1 else 0.0, weigh)
		if switched.has(entry[0]):
			_flush(group)
		if group.is_empty():
			group.merge({name = entry[0] + ending, points = PackedVector2Array(), uv = PackedVector2Array(),
				colors = PackedColorArray(), polygons = [], weights = {}})
		var first: int = group.points.size()
		group.points.append_array(Transform2D(0.0, shift) * (m.points as PackedVector2Array))
		group.uv.append_array(m.uv)
		group.colors.append_array(m.colors)
		for tri: PackedInt32Array in m.polygons:
			group.polygons.append(PackedInt32Array([tri[0] + first, tri[1] + first, tri[2] + first]))
		for i in mini(chain.size(), m.weights.size()):
			var w: PackedFloat32Array = group.weights.get(chain[i], PackedFloat32Array())
			w.resize(first)      # new places are zero: the parts before this one do not follow this bone
			w.append_array(m.weights[i])
			group.weights[chain[i]] = w
		if switched.has(entry[0]):
			_flush(group)
	_flush(group)
	steps += 1


## Turns the parts gathered so far into one node.
func _flush(group: Dictionary) -> void:
	if group.is_empty():
		return
	var poly := _polygon(group, origin)
	_add(skin, poly, group.name)
	nodes[group.name] = poly
	poly.skeleton = poly.get_path_to(skel)
	for bone in group.weights:
		group.weights[bone].resize(group.points.size())
		poly.add_bone(skel.get_path_to(bones[bone]), group.weights[bone])
	group.clear()


func _ink() -> Color:
	return Color.html(data.character.get("ink", "#3B1426"))


func _polygon(m: Dictionary, zero: Vector2) -> Polygon2D:
	var poly := Polygon2D.new()
	poly.polygon = Transform2D(0.0, -zero) * (m.points as PackedVector2Array)
	poly.uv = m.uv
	poly.vertex_colors = m.colors
	poly.polygons = m.polygons
	poly.material = edge
	return poly


func _chain_weights(p: Vector2, line: Array, radius: float) -> Array:
	var best := INF
	var along := 0.0
	var start := 0.0
	var starts := []
	for i in line.size() - 1:
		starts.append(start)
		var q := Geometry2D.get_closest_point_to_segment(p, line[i], line[i + 1])
		if p.distance_to(q) < best:
			best = p.distance_to(q)
			along = start + q.distance_to(line[i])
		start += (line[i] as Vector2).distance_to(line[i + 1])
	# passed[i] = how far the point is past joint i; weight i is what passes i but not i + 1.
	var passed := [1.0]
	for i in range(1, starts.size()):
		passed.append(smoothstep(starts[i] - radius, starts[i] + radius, along))
	var out := []
	for i in passed.size():
		out.append(passed[i] - (passed[i + 1] if i + 1 < passed.size() else 0.0))
	return out


## Limbs drawn upright bend at fixed heights, so thigh, shin and foot each stay whole.
func _upright_weights(y: float, bends: Array, blend: Array) -> Array:
	var passed := [1.0]
	for i in bends.size():
		passed.append(minf(passed[-1], smoothstep(bends[i] - blend[i], bends[i] + blend[i], y)))
	var out := []
	for i in passed.size():
		out.append(passed[i] - (passed[i + 1] if i + 1 < passed.size() else 0.0))
	return out


# --- face --------------------------------------------------------------------

## A part that moves as one piece, pinned at `pivot` (drawing point) under `parent`, whose own pivot is `base`.
func _pinned(parent: Node, part: String, pivot: Vector2, base: Vector2, node_name: String, cell := 0.0) -> Polygon2D:
	var poly := _polygon(svg.mesh(svg.layers(part), Color.WHITE, cell), pivot)
	poly.position = pivot - base
	poly.set_meta("rest", poly.position)
	nodes["%s %s" % [node_name, nodes.size()]] = poly
	return _add(parent, poly, node_name)


func _build_face() -> void:
	var f: Node2D = skin.get_node("Face")
	var head_at: Vector2 = joints[data.face.bone]
	f.position = head_at - origin
	var depth := {}
	var eyes: Array[Dictionary] = []
	for id in data.eyes:
		var e: Dictionary = data.eyes[id]
		var width := float(e.get("width", 1.0))
		# The first shape of the eye drawing doubles as the mask for everything drawn inside the eye.
		var eye := _polygon(svg.mesh(svg.layers(e.eye).slice(0, 1), Color.WHITE, 0.0), e.at)
		eye.position = e.at - head_at
		eye.set_meta("rest", eye.position)
		eye.clip_children = CanvasItem.CLIP_CHILDREN_ONLY
		eye.material = ShaderMaterial.new()
		eye.material.shader = load(RUNTIME + "eye_mask.gdshader")
		nodes["eye_" + id] = eye
		_add(f, eye, "eye_" + id)
		_pinned(eye, e.eye, e.at, e.at, "white")
		var iris := _pinned(eye, e.iris, e.iris_pivot, Vector2.ZERO, "iris")
		iris.position = e.iris_at - e.at
		iris.scale.x = width
		var pupil := _pinned(iris, e.pupil, e.iris_pivot, e.iris_pivot, "pupil")
		_pinned(iris, e.glint, e.iris_pivot, e.iris_pivot, "glint")
		var lids := []
		for l in ["lid_low", "lid"]:
			var lid := _pinned(eye, e[l], e.lid_at, Vector2.ZERO, l, LID_CELL)
			lid.position = Vector2(0, e.lid_at.y - e.at.y)
			lid.polygon = Transform2D().scaled(Vector2(width, 1)) * lid.polygon
			lid.material = edge.duplicate()
			lid.material.resource_local_to_scene = true    # each copy of the character blinks on its own
			lid.material.set_shader_parameter("half_width", 48.0 * width)
			lids.append(lid)
		var brow := _pinned(f, e.brow, e.brow_at, head_at, "brow_" + id)
		depth[cast.get_path_to(eye)] = e.get("depth", Vector2.ZERO)
		depth[cast.get_path_to(brow)] = e.get("brow_depth", Vector2.ZERO)
		eyes.append({eye = cast.get_path_to(eye), iris = cast.get_path_to(iris), iris_rest = iris.position, pupil = cast.get_path_to(pupil),
			lid = cast.get_path_to(lids[1]), lid_low = cast.get_path_to(lids[0]), lid_rest = lids[1].position, drop = float(e.get("drop", 70.0)),
			brow = cast.get_path_to(brow), turn = float(e.get("turn", 0.0)), tilt = float(e.get("tilt", 0.0))})
	for id in data.face_parts:
		var p: Dictionary = data.face_parts[id]
		depth[cast.get_path_to(_pinned(f, id, p.at, head_at, id))] = p.get("depth", Vector2.ZERO)
	cast.face = {node = cast.get_path_to(f), bone = cast.get_path_to(bones[data.face.bone]), depth = depth, eyes = eyes,
		eye_travel = data.face.get("eye_travel", Vector2(13, 11))}
	for id in ["mouth_open", "mouth_closed"]:
		if data.face.has(id):
			cast.face[id] = cast.get_path_to(f.get_node(data.face[id]))
	steps += 1


# --- legs, springs, animation ------------------------------------------------

func _build_legs() -> void:
	var feet: Node2D = _add(rig, Node2D.new(), "Feet")
	var legs: Array[Dictionary] = []
	for id: String in data.legs:
		var leg: Dictionary = body.body.legs[id].merged(data.legs[id], true)
		var b: Array = leg.bones
		var t: Marker2D = _add(feet, Marker2D.new(), id)
		t.position = leg.ball - origin
		t.set_meta("rest", t.position)
		var gait := {walk = {}, run = {}}
		for key in ["phase", "lift", "roll", "toe", "heel"]:
			gait.walk[key] = float(leg[key])
			gait.run[key] = float(leg["run_" + key])
		for g in [["walk", "lift"], ["run", "run_lift"]]:
			if not data.legs[id].has(g[1]):
				gait[g[0]].lift *= _leg_scale()
		legs.append({name = StringName(id), walk = gait.walk, run = gait.run, target = cast.get_path_to(t),
			upper = cast.get_path_to(bones[b[0]]), lower = cast.get_path_to(bones[b[1]]), foot = cast.get_path_to(bones[b[2]]),
			upper_vec = joints[b[1]] - joints[b[0]], lower_vec = joints[b[2]] - joints[b[1]], foot_vec = leg.ball - joints[b[2]],
			bend = float(leg.bend)})
	cast.legs = legs
	steps += 1


func _build_springs() -> void:
	var out: Array[Dictionary] = []
	for id in data.chains:
		var c: Dictionary = data.chains[id]
		var chain := []
		var tips := []
		for i in c.bones.size():
			chain.append(cast.get_path_to(bones[c.bones[i]]))
			tips.append((joints[c.bones[i + 1]] if i + 1 < c.bones.size() else c.tip) - joints[c.bones[i]])
		out.append({bones = chain, tips = tips, stiffness = float(c.get("stiffness", 150.0)), damping = float(c.get("damping", 9.0)),
			drag = float(c.get("drag", 0.3)), limit = float(c.get("limit", 0.4))})
	cast.springs = out
	steps += 1


func _leg_scale() -> float:
	var length := 0.0
	for id in data.legs:
		length += (data.legs[id].ball.y - joints[data.legs[id].bones[0]].y) / data.legs.size()
	return length / body.body.leg_length


## Distances in the body file were measured on one leg length; other characters get them in proportion.
func _resized(value: Variant, k: float) -> Variant:
	if value is Vector2:
		return value * k
	if value is Array:
		return value.map(func(v): return _resized(v, k))
	if value is Dictionary:
		var out := {}
		for key in value:
			out[key] = _resized(value[key], k)
		return out
	return value


func _build_animation() -> void:
	var clips := Clips.new()
	var k := _leg_scale()
	for id in data.legs:
		clips.rest[id + ".foot"] = Vector2.ZERO
		clips.rest[id + ".roll"] = 0.0
		clips.rest[id + ".scale"] = Vector2.ONE
		var target := rig.get_node("Feet/" + id)
		clips.paths[id + ".foot"] = NodePath("%s:position" % cast.get_path_to(target))
		clips.paths[id + ".roll"] = NodePath("%s:rotation" % cast.get_path_to(target))
		clips.paths[id + ".scale"] = NodePath("%s:scale" % cast.get_path_to(target))
		clips.origins[id + ".foot"] = target.position
	for id in data.chains:
		clips.chains[id] = data.chains[id].bones
	for id in bones:
		clips.rest[id] = 0.0
		clips.paths[id] = NodePath("%s:rotation" % cast.get_path_to(bones[id]))
	for v in Clips.FACE:
		clips.rest[v] = Clips.FACE[v]
		clips.paths[v] = NodePath(".:" + v)
	for part in data.parts.keys() + (data.face_parts.keys() + data.eyes.keys() if data.face else []):
		clips.rest[part + ".show"] = 1.0
		clips.paths[part + ".show"] = NodePath(".")
	for channel in data.rest:
		var list: Array = clips.chains.get(channel, [channel])
		if not clips.rest.has(list[0]):
			errors.append("[rest] %s: no such bone, chain or face value" % channel)
		elif clips.chains.has(channel) and (not data.rest[channel] is Array or data.rest[channel].size() != list.size()):
			errors.append("[rest] %s: needs %d numbers, one per bone" % [channel, list.size()])
		else:
			for i in list.size():
				var v: Variant = data.rest[channel][i] if clips.chains.has(channel) else data.rest[channel]
				clips.rest[list[i]] = float(v) if v is int else v

	var sections := {}
	var own: Array = data.keys().filter(func(s): return s.begins_with("clip."))
	for clip in Clips.CLIPS + Clips.ACTIONS + own:
		var mine: Dictionary = data.get(clip, {})
		if clip in Clips.ACTIONS and mine.is_empty() and not body.has(clip):
			continue
		var merged := {}
		for channel: String in ({} if mine.get("fresh", false) else body.get(clip, {})):
			var sized: bool = channel.ends_with(".pos") or channel.ends_with(".foot")
			merged[channel] = _resized(body[clip][channel], k) if sized else body[clip][channel]
		if clip in Clips.GAITS and merged.has("stride"):
			merged.stride *= k
		# Anything that hangs sways a little even when the character file does not say how.
		for chain in clips.chains:
			if clip == "idle":
				merged[chain] = {"sin": [[[2.0, 2.0], 2, [0.0, 0.1]]]}
			elif clip == "walk":
				merged[chain] = {"sin": [[[6.0, 4.0], 2, [0.0, 0.12]]]}
			elif clip == "run":
				merged[chain] = data.get("walk", {}).get(chain, {"sin": [[[9.0, 5.0], 2, [0.0, 0.12]]]})
		merged.merge(mine, true)
		sections[clip.trim_prefix("clip.")] = merged
		for channel: String in merged:
			var bone := channel.get_basename()
			if bones.has(bone) and channel.get_extension() in ["pos", "scale"]:
				var pos := channel.ends_with(".pos")
				clips.rest[channel] = Vector2.ZERO if pos else Vector2.ONE
				clips.origins[channel] = bones[bone].position if pos else Vector2.ZERO
				clips.paths[channel] = NodePath("%s:%s" % [cast.get_path_to(bones[bone]), "position" if pos else "scale"])
	for g in Clips.GAITS:
		clips.gaits[g] = {}
		for s in ["stride", "cycle", "duty", "loops"]:
			var v: Variant = sections[g].get(s)
			if not (v is float or v is int) or v <= 0.0:
				errors.append("[%s] %s must be a number above 0" % [g, s])
				return
			clips.gaits[g][s] = float(v)
		if clips.gaits[g].duty >= 1.0 or clips.gaits[g].loops < 1.0:
			errors.append("[%s] needs duty below 1 and loops of at least 1" % g)
			return
	for clip in sections:
		if not clip in Clips.CLIPS:
			_action(clip, sections[clip])
	var lib: AnimationLibrary = clips.build(sections)
	errors.append_array(clips.errors)
	if errors:
		return
	for clip in cast.actions:
		cast.actions[clip].tracks = clips.tracks[clip]
	cast.gaits = clips.gaits
	cast.walk_speed = clips.gaits.walk.stride / (clips.gaits.walk.duty * clips.gaits.walk.cycle) * cast.size
	cast.run_speed = clips.gaits.run.stride / (clips.gaits.run.duty * clips.gaits.run.cycle) * cast.size
	if cast.run_speed <= cast.walk_speed:
		errors.append("[run] comes out slower than [walk], raise its stride or lower its cycle or duty")
		return
	cast.crouch_time = lib.get_animation("crouch").length
	cast.lower = body.body.lower
	for channel: String in clips.rest:
		if channel.ends_with(".show"):
			var part := channel.trim_suffix(".show")
			var shown := []
			for path in ["Rig/Skin/" + part, "Rig/Skin/" + part + "_line", "Rig/Skin/" + part + "_contour", "Rig/Skin/Face/" + part,
					"Rig/Skin/Face/eye_" + part, "Rig/Skin/Face/brow_" + part]:
				if cast.has_node(path):
					shown.append(NodePath(path))
			# Only parts that some clip or [rest] really switches are handled while the game runs.
			if clips.rest[channel] < 0.5 or cast.actions.values().any(func(a): return channel in a.tracks):
				cast.shows[part] = {nodes = shown, rest = clips.rest[channel]}
				for path in shown:
					cast.get_node(path).visible = clips.rest[channel] > 0.5
		elif cast.actions.values().any(func(a): return channel in a.tracks):
			var path: NodePath = clips.paths[channel]
			cast.channels[channel] = [NodePath(str(path.get_concatenated_names()) if path.get_name_count() else "."), StringName(path.get_concatenated_subnames())]

	var player := AnimationPlayer.new()
	_add(cast, player, "AnimationPlayer")
	player.add_animation_library("", lib)
	var tree := AnimationTree.new()
	_add(cast, tree, "AnimationTree")
	tree.anim_player = NodePath("../AnimationPlayer")
	tree.advance_expression_base_node = NodePath("..")
	tree.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_PHYSICS
	tree.tree_root = _states()
	steps += 1


## Settings of a one-shot clip for the character script.
func _action(clip: String, set_to: Dictionary) -> void:
	var a := {fade_in = float(set_to.get("fade_in", 0.06)), fade_out = float(set_to.get("fade_out", 0.15)),
		hold = clip == "defeated", air = clip == "attack_air"}
	if clip.begins_with("attack"):
		var active: Variant = set_to.get("active")
		var length := float(set_to.get("length", Clips.LENGTH[clip]))
		if not active is Array or active.size() != 2 or active[0] >= active[1] or active[1] > length:
			errors.append("[%s] active must be [start, end] in seconds, within its %.2f s" % [clip, length])
			return
		a.active = active
		var size: Vector2 = data.character.collision
		var box: Variant = set_to.get("hit", Rect2(origin + Vector2(size.x * 0.3, -size.y * 0.85), Vector2(size.x * 0.4 + size.y * 0.35, size.y * 0.75)))
		if not box is Rect2:
			errors.append("[%s] hit must be a Rect2(x, y, width, height) in the drawing" % clip)
			return
		a.hit = Rect2(box.position - origin, box.size)
	cast.actions[clip] = a


func _states() -> AnimationNodeStateMachine:
	var sm := AnimationNodeStateMachine.new()
	sm.add_node("idle", _clip("idle"), Vector2(300, 100))
	# Walk and run are placed by the steps really taken, so they stay in time with the feet and each other.
	var walk := AnimationNodeBlendTree.new()
	for g in ["walk", "run"]:
		walk.add_node(g, _clip(g))
		walk.add_node(g + "_at", AnimationNodeTimeSeek.new())
		walk.connect_node(g + "_at", 0, g)
	walk.add_node("brake", _clip("brake"))
	walk.add_node("run_mix", AnimationNodeBlend2.new())
	walk.add_node("brake_mix", AnimationNodeBlend2.new())
	walk.connect_node("run_mix", 0, "walk_at")
	walk.connect_node("run_mix", 1, "run_at")
	walk.connect_node("brake_mix", 0, "run_mix")
	walk.connect_node("brake_mix", 1, "brake")
	walk.connect_node("output", 0, "brake_mix")
	sm.add_node("walk", walk, Vector2(300, 300))
	sm.add_node("crouch", _clip("crouch"), Vector2(550, 200))
	var air := AnimationNodeBlendSpace1D.new()
	air.add_blend_point(_clip("rise"), -1.0, -1, "rise")
	air.add_blend_point(_clip("top"), 0.0, -1, "top")
	air.add_blend_point(_clip("fall"), 1.0, -1, "fall")
	sm.add_node("air", air, Vector2(800, 200))
	sm.add_node("land", _clip("land"), Vector2(550, 400))
	_go(sm, "Start", "idle", "", 0.0)
	_go(sm, "idle", "crouch", "jumping", 0.07)
	_go(sm, "walk", "crouch", "jumping", 0.07)
	_go(sm, "idle", "walk", "moving", 0.2)
	_go(sm, "walk", "idle", "not moving and not jumping", 0.25)
	for from in ["idle", "walk", "land"]:
		_go(sm, from, "air", "airborne_for > 0.08", 0.12)
	_go(sm, "crouch", "air", "not grounded", 0.07)
	_go(sm, "air", "land", "grounded", 0.04)
	_go(sm, "land", "crouch", "jumping", 0.07)
	_go(sm, "land", "walk", "moving and settled", 0.2)
	var settle := _go(sm, "land", "idle", "", 0.3)
	settle.switch_mode = AnimationNodeStateMachineTransition.SWITCH_MODE_AT_END
	return sm


func _clip(anim: String) -> AnimationNodeAnimation:
	var n := AnimationNodeAnimation.new()
	n.animation = anim
	return n


func _go(sm: AnimationNodeStateMachine, from: String, to: String, when: String, fade: float) -> AnimationNodeStateMachineTransition:
	var t := AnimationNodeStateMachineTransition.new()
	t.xfade_time = fade
	t.advance_mode = AnimationNodeStateMachineTransition.ADVANCE_MODE_AUTO
	t.advance_expression = when
	sm.add_transition(from, to, t)
	return t


## Saves beside the target and swaps it in, so a failed write never leaves half a scene.
func _save(out: String) -> void:
	DirAccess.make_dir_recursive_absolute(ProjectSettings.globalize_path(out.get_base_dir()))
	var scene := PackedScene.new()
	var draft := out.get_base_dir() + "/.draft.scn"
	var ok := scene.pack(cast) == OK and ResourceSaver.save(scene, draft, ResourceSaver.FLAG_COMPRESS) == OK
	if not ok or DirAccess.rename_absolute(ProjectSettings.globalize_path(draft), ProjectSettings.globalize_path(out)) != OK:
		errors.append("cannot write %s" % out)
		if FileAccess.file_exists(draft):
			DirAccess.remove_absolute(ProjectSettings.globalize_path(draft))
