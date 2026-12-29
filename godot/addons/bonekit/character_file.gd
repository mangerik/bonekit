@tool
extends RefCounted
## Reads a character file (docs/format.md) and builds the nodes that runtime/vector_character.gd drives.

const RUNTIME := "res://addons/bonekit/runtime/"
const MAGIC := "BONEKIT"
## A mascot is written as 2, because it has no numbers for a game, as 3 if it has lasting states, as 4 if it has reactions or marks, as 5 if it follows a point, and as 6 if it has values. Whoever has parts that fade is written as 7.
const VERSIONS := [1, 2, 3, 4, 5, 6, 7]

var error := ""            ## why read() gave null
var head := {}             ## the description at the start of the file
var cast: CharacterBody2D
var bones := {}            ## name -> Bone2D
var skins := {}            ## node name -> Polygon2D, in drawing order
var pieces := []           ## [name, Polygon2D] of everything the face and the effects are made of
var _version: int
var _block: PackedByteArray
var _rig: Node2D
var _skeleton: Skeleton2D
var _joints := {}          ## bone -> place in the drawing, from the point under the character
var _edge: ShaderMaterial
var _atlas: ImageTexture
var _pictures := {}        ## name -> its mesh in the file
var _faded: Array[Dictionary] = []     ## what cast.fades gets
var _places := {}          ## where a node usually lies -> where it lies because it fades
var _open := {}            ## node that holds others -> the nodes inside it that fade the next one, from the outermost


## The character as a node that belongs to nobody yet, or null.
func read(path: String) -> CharacterBody2D:
	var bytes := FileAccess.get_file_as_bytes(path)
	if bytes.is_empty():
		error = "cannot be read"
		return null
	if bytes.size() < 16 or bytes.slice(0, 7).get_string_from_ascii() != MAGIC:
		error = "is not a Bonekit character file"
		return null
	if not int(bytes.decode_u32(8)) in VERSIONS:
		error = "has format version %d, this importer reads versions 1 to 7" % bytes.decode_u32(8)
		return null
	_version = bytes.decode_u32(8)
	var start := 16 + bytes.decode_u32(12)
	var parsed: Variant = JSON.parse_string(bytes.slice(16, start).get_string_from_utf8())
	if not parsed is Dictionary:
		error = "is damaged"
		return null
	head = parsed
	_block = bytes.slice(start)
	_assemble()
	return cast


func _assemble() -> void:
	cast = CharacterBody2D.new()
	cast.name = String(head.name).to_pascal_case()
	cast.set_script(load(RUNTIME + "vector_character.gd"))
	cast.size = head.size
	cast.built_size = head.size
	cast.mascot = _is_mascot()
	if not cast.mascot:
		cast.jump_speed = head.jump_speed
		cast.gravity = head.gravity
		cast.walk_speed = head.walk_speed
		cast.run_speed = head.run_speed
		cast.gaits = head.gaits
		cast.lower = head.lower
	cast.motion = _motion()
	cast.motion_id = _id(cast.motion)
	_edge = ShaderMaterial.new()
	_edge.shader = load(RUNTIME + "vector.gdshader")
	var pixels := Image.create_from_data(int(head.atlas.width), int(head.atlas.height), false, Image.FORMAT_RGBA8, _bytes(head.atlas.pixels))
	_atlas = ImageTexture.create_from_image(pixels)
	_add(cast, _polygon(head.shadow.mesh), "Shadow")
	var box := _vector(head.collision)
	var shape := CollisionShape2D.new()
	shape.shape = RectangleShape2D.new()
	shape.shape.size = box
	shape.position = Vector2(0, -box.y / 2.0)
	shape.disabled = cast.mascot     # nothing runs into it, and it only says how large the mascot is
	_add(cast, shape, "Shape")
	_rig = _add(cast, Node2D.new(), "Rig")
	_rig.scale = Vector2.ONE * cast.size
	_rig.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	_rig.texture_repeat = CanvasItem.TEXTURE_REPEAT_DISABLED
	_skeleton = _add(_rig, Skeleton2D.new(), "Skel")
	_build_bones()
	_build_fades()
	_build_skins(_add(_rig, Node2D.new(), "Skin"))
	for picture: Dictionary in head.pictures:
		_pictures[picture.name] = picture
	if head.has("face"):
		_build_face()
	_build_effects(_add(_rig, Node2D.new(), "Effects"))
	_build_legs(_add(_rig, Node2D.new(), "Feet"))
	if not cast.mascot:
		_add(cast, _dust(), "Dust")
		_add(cast, _trail(cast.get_node("Dust")), "Trail")
		_build_hit_area()
	_build_springs()
	_build_animation()


func _is_mascot() -> bool:
	return head.get("kind", "") == "mascot"


func _add(parent: Node, node: Node, node_name: String) -> Node:
	node.name = node_name
	parent.add_child(node)
	node.owner = cast
	return node


# --- for the Rust core -------------------------------------------------------

## The character file without its meshes, colours and dust, which are in the nodes already. An exported game has no
## character files, so this goes with the scene.
func _motion() -> PackedByteArray:
	var lean: Dictionary = head.duplicate(true)
	lean.erase("dust")
	lean.atlas = {width = 0, height = 0, pixels = [0, 0]}
	var no_mesh := {positions = [0, 0], uvs = [0, 0], solid = [0, 0], triangles = [0, 0]}
	lean.shadow.mesh = no_mesh
	for mesh: Dictionary in lean.skins + lean.pictures:
		mesh.merge(no_mesh, true)
	for skin: Dictionary in lean.skins:
		skin.weights = []
	var block := PackedByteArray()
	if lean.has("fades"):
		block = _bytes(lean.fades)
		lean.fades = [0, block.size()]
	for clip: Dictionary in lean.clips + lean.get("states", []):
		for track: Dictionary in clip.tracks:
			for part in ["times", "values", "easing"]:
				var slice: Variant = track.get(part)
				if slice:
					track[part] = [block.size(), slice[1]]
					block.append_array(_bytes([slice[0], slice[1] * 4]))
	var json := JSON.stringify(_whole(lean), "", false, true).to_utf8_buffer()
	var out := MAGIC.to_ascii_buffer()
	out.resize(16)
	out.encode_u32(8, _version)
	out.encode_u32(12, json.size())
	return out + json + block


## JSON gives every number as a float, and other programs refuse "12.0" where a place in the file is meant.
func _whole(v: Variant) -> Variant:
	if v is float and v == floorf(v) and absf(v) < 1e15:
		return int(v)
	if v is Array:
		return v.map(_whole)
	if v is Dictionary:
		var out := {}
		for key: String in v:
			out[key] = _whole(v[key])
		return out
	return v


func _id(bytes: PackedByteArray) -> String:
	var hash := HashingContext.new()
	hash.start(HashingContext.HASH_MD5)
	hash.update(bytes)
	return hash.finish().hex_encode()


# --- numbers -----------------------------------------------------------------

func _vector(pair: Array) -> Vector2:
	return Vector2(pair[0], pair[1])


func _bytes(slice: Array) -> PackedByteArray:
	return _block.slice(int(slice[0]), int(slice[0] + slice[1]))


func _floats(slice: Array) -> PackedFloat32Array:
	return _block.slice(int(slice[0]), int(slice[0] + slice[1] * 4)).to_float32_array()


func _vectors(slice: Array) -> PackedVector2Array:
	return _block.slice(int(slice[0]), int(slice[0] + slice[1] * 4)).to_vector2_array()


# --- rig ---------------------------------------------------------------------

func _build_bones() -> void:
	var tips := {}
	for data: Dictionary in head.bones:
		var at := _vector(data.position)
		if data.parent:
			at += _joints[data.parent]
			tips[data.parent] = at
		_joints[data.name] = at
	for data: Dictionary in head.bones:
		var b := Bone2D.new()
		_add(bones[data.parent] if data.parent else _skeleton, b, data.name)
		bones[data.name] = b
		b.position = _vector(data.position)
		b.rest = b.transform
		b.set_autocalculate_length_and_angle(false)
		var to: Vector2 = tips.get(data.name, _joints[data.name] + Vector2(0, 30)) - _joints[data.name]
		b.set_length(maxf(to.length(), 10.0))
		b.set_bone_angle(to.angle())


func _polygon(mesh: Dictionary) -> Polygon2D:
	var poly := Polygon2D.new()
	poly.polygon = _vectors(mesh.positions)
	poly.uv = Transform2D().scaled(_atlas.get_size()) * _vectors(mesh.uvs)
	var colors := PackedColorArray()
	for solid in _bytes(mesh.solid):
		colors.append(Color(1, 1, 1, solid))
	poly.vertex_colors = colors
	var corners := _block.slice(int(mesh.triangles[0]), int(mesh.triangles[0] + mesh.triangles[1] * 4)).to_int32_array()
	var triangles := []
	for i in range(0, corners.size(), 3):
		triangles.append(corners.slice(i, i + 3))
	poly.polygons = triangles
	poly.texture = _atlas
	poly.material = _edge
	return poly


## A mesh of several parts is named after the one at the back.
func node_name(skin: Dictionary) -> String:
	var first: Dictionary = skin.parts[0]
	return first.name + {fill = "", line = "_line", contour = "_contour"}[first.role]


func _build_skins(holder: Node2D) -> void:
	var below: int = head.face.below if head.has("face") else -1
	for data: Dictionary in head.skins:
		if skins.size() == below:
			_add_face(holder)
		var poly := _polygon(data)
		var id := node_name(data)
		_add(_within(holder, _fades_of(1 + skins.size()), _is_flat(1 + skins.size())), poly, id)
		_note(poly, "Rig/Skin/" + id)
		skins[id] = poly
		poly.skeleton = poly.get_path_to(_skeleton)
		for w: Dictionary in data.weights:
			var all := PackedFloat32Array()
			all.resize(int(w.first))
			all.append_array(_floats(w.values))
			all.resize(poly.polygon.size())
			poly.add_bone(_skeleton.get_path_to(bones[w.bone]), all)
	if skins.size() == below:
		_add_face(holder)


## It fades with what all of the face does. An eye or a part of it can do so by itself as well.
func _add_face(holder: Node2D) -> void:
	var all: Array = range(_faded.size())
	var first: int = 1 + head.skins.size() + head.pictures.size()
	for i in head.face.eyes.size() + head.face.parts.size():
		var with := _fades_of(first + i)
		all = all.filter(func(f): return f in with)
	_note(_add(_within(holder, all, false), Node2D.new(), "Face"), "Rig/Skin/Face")


func _build_legs(holder: Node2D) -> void:
	var legs: Array[Dictionary] = []
	for data: Dictionary in head.legs:
		var b: Array = data.bones
		var ball := _vector(data.ball)
		var t: Marker2D = _add(holder, Marker2D.new(), data.name)
		t.position = ball
		t.set_meta("rest", ball)
		legs.append({name = StringName(data.name), walk = data.get("walk"), run = data.get("run"), target = cast.get_path_to(t),
			upper = cast.get_path_to(bones[b[0]]), lower = cast.get_path_to(bones[b[1]]), foot = cast.get_path_to(bones[b[2]]),
			upper_vec = _joints[b[1]] - _joints[b[0]], lower_vec = _joints[b[2]] - _joints[b[1]], foot_vec = ball - _joints[b[2]],
			bend = data.bend})
	cast.legs = legs


func _build_springs() -> void:
	var out: Array[Dictionary] = []
	for data: Dictionary in head.chains:
		var chain := []
		var tips := []
		for i in data.bones.size():
			var id: String = data.bones[i]
			chain.append(cast.get_path_to(bones[id]))
			tips.append((_joints[data.bones[i + 1]] if i + 1 < data.bones.size() else _vector(data.tip)) - _joints[id])
		out.append({bones = chain, tips = tips, stiffness = data.stiffness, damping = data.damping, drag = data.drag, limit = data.limit})
	cast.springs = out


## Switched on only while an attack is in its active part. It stays monitorable: Godot treats an area that is not like
## something that never moves, and never compares it with a StaticBody2D. In no layer, it is still found by nobody.
func _build_hit_area() -> void:
	var area: Area2D = _add(cast, Area2D.new(), "HitArea")
	area.monitoring = false
	area.collision_layer = 0
	var shape: CollisionShape2D = _add(area, CollisionShape2D.new(), "Shape")
	shape.shape = RectangleShape2D.new()
	shape.shape.resource_local_to_scene = true
	shape.disabled = true


## Landing dust. The only part used as a small picture, because particles need a texture.
func _dust() -> CPUParticles2D:
	var half: float = head.shadow.half[0]
	var d := CPUParticles2D.new()
	d.emitting = false
	d.one_shot = true
	d.explosiveness = 0.95
	d.lifetime = 0.55
	d.position = Vector2(0, -4)
	d.emission_shape = CPUParticles2D.EMISSION_SHAPE_RECTANGLE
	d.emission_rect_extents = Vector2(half, 2)
	d.direction = Vector2.UP
	d.spread = 80.0
	d.scale_amount_curve = Curve.new()
	for p in [Vector2(0, 0.4), Vector2(0.25, 1), Vector2(1, 0)]:
		d.scale_amount_curve.add_point(p)
	# Speeds and puffs suit a character about 500 px tall; a much smaller one gets them in proportion.
	var small := minf(1.0, cast.size / 0.8)
	d.gravity = Vector2(0, 120) * small
	d.initial_velocity_min = 60.0 * small
	d.initial_velocity_max = 170.0 * small
	d.scale_amount_min = 0.5 / 4.0 * small
	d.scale_amount_max = 1.1 / 4.0 * small
	var img := Image.new()
	if head.has("dust") and img.load_svg_from_string(head.dust, 4.0) == OK:
		img.generate_mipmaps()
		d.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
		d.texture = ImageTexture.create_from_image(img)
		d.amount = maxi(6, roundi(half / 12.0))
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


# --- face and effects --------------------------------------------------------

## A picture that moves as one piece around `pivot`, a point of the drawing, under a node whose own pivot is `base`.
func _pinned(parent: Node, picture: String, pivot: Vector2, base: Vector2, node_name: String) -> Polygon2D:
	var poly := _polygon(_pictures[picture])
	poly.polygon = Transform2D(0.0, -pivot) * poly.polygon
	poly.position = pivot - base
	poly.set_meta("rest", poly.position)
	pieces.append([node_name, poly])
	return _add(parent, poly, node_name)


func _build_face() -> void:
	var data: Dictionary = head.face
	var f: Node2D = _node("Rig/Skin/Face")
	var thing: int = 1 + head.skins.size() + head.pictures.size()
	var head_at: Vector2 = _joints[data.bone]
	f.position = head_at
	var depth := {}
	var eyes: Array[Dictionary] = []
	for e: Dictionary in data.eyes:
		var at := _vector(e.at)
		var lid_at := _vector(e.lid_at)
		var pivot := _vector(e.iris_pivot)
		var with := _fades_of(thing).filter(func(i): return not _holds(f, i))
		thing += 1
		var inside := _within(f, with, false)
		var eye := _pinned(inside, e.mask, at, head_at, "eye_" + e.name)
		_note(eye, "Rig/Skin/Face/eye_" + e.name)
		eye.clip_children = CanvasItem.CLIP_CHILDREN_ONLY
		eye.material = ShaderMaterial.new()
		eye.material.shader = load(RUNTIME + "eye_mask.gdshader")
		_pinned(eye, e.white, at, at, "white")
		var iris := _pinned(eye, e.iris, pivot, Vector2.ZERO, "iris")
		iris.position = _vector(e.iris_at) - at
		iris.scale.x = e.width
		var pupil := _pinned(iris, e.pupil, pivot, pivot, "pupil")
		_pinned(iris, e.glint, pivot, pivot, "glint")
		var lids := []
		for id in ["lid_low", "lid"]:
			var lid := _pinned(eye, e[id], lid_at, Vector2.ZERO, id)
			lid.position = Vector2(0, lid_at.y - at.y)
			lid.polygon = Transform2D().scaled(Vector2(e.width, 1)) * lid.polygon
			lid.material = _edge.duplicate()
			lid.material.resource_local_to_scene = true    # each copy of the character blinks on its own
			lid.material.set_shader_parameter("half_width", 48.0 * e.width)
			lids.append(lid)
		var brow := _pinned(inside, e.brow, _vector(e.brow_at), head_at, "brow_" + e.name)
		_note(brow, "Rig/Skin/Face/brow_" + e.name)
		depth[cast.get_path_to(eye)] = _vector(e.depth)
		depth[cast.get_path_to(brow)] = _vector(e.brow_depth)
		eyes.append({eye = cast.get_path_to(eye), iris = cast.get_path_to(iris), iris_rest = iris.position, pupil = cast.get_path_to(pupil),
			lid = cast.get_path_to(lids[1]), lid_low = cast.get_path_to(lids[0]), lid_rest = lids[1].position, drop = e.drop,
			brow = cast.get_path_to(brow), turn = e.turn, tilt = e.tilt})
		if _fades_of(thing - 1):
			var veil := _outline(_pictures[e.mask], at)
			veil.fades = _fades_of(thing - 1)
			veil.items = [NodePath("white"), NodePath("iris"), NodePath("iris/pupil"), NodePath("iris/glint"), NodePath("lid_low"), NodePath("lid")]
			eyes[-1].veil = veil
	for p: Dictionary in data.parts:
		var with := _fades_of(thing).filter(func(i): return not _holds(f, i))
		thing += 1
		var part := _pinned(_within(f, with, _is_flat(1 + head.skins.size() + _pictures.keys().find(p.name))), p.name, _vector(p.at), head_at, p.name)
		_note(part, "Rig/Skin/Face/" + p.name)
		depth[cast.get_path_to(part)] = _vector(p.depth)
	var face := {node = cast.get_path_to(f), bone = cast.get_path_to(bones[data.bone]), depth = depth, eyes = eyes,
		eye_travel = _vector(data.eye_travel)}
	for id in ["mouth_open", "mouth_closed"]:
		if data.has(id):
			face[id] = cast.get_path_to(_node("Rig/Skin/Face/" + data[id]))
	cast.face = face


func _build_effects(holder: Node2D) -> void:
	var out: Array[Dictionary] = []
	for e: Dictionary in head.effects:
		var at := _vector(e.at)
		var node: Node2D = _add(holder, Node2D.new(), e.name)
		node.position = at
		for frame: String in e.frames:
			_pinned(node, frame, at, at, frame).visible = false
		out.append({node = cast.get_path_to(node), clips = e.clips, start = e.start, step = e.step, turn = e.turn, grow = e.grow, loop = e.loop})
	cast.effects = out


# --- fading ------------------------------------------------------------------

## One entry for each thing that fades, the outermost first. Its number is the alpha of a node of its own, for the clips.
func _build_fades() -> void:
	var all: Array = head.channels.filter(func(c): return c.kind == "fade")
	if all.is_empty():
		return
	var holder := _add(_rig, Node2D.new(), "Fades")
	for c: Dictionary in all:
		var number: Node2D = _add(holder, Node2D.new(), c.target)
		number.modulate.a = c.rest
		_faded.append({number = cast.get_path_to(number), rest = c.rest, layers = [], shadow = false, twin = -1})
	for i in _fades_of(0):
		_faded[i].shadow = true
	var face: int = head.face.eyes.size() + head.face.parts.size() if head.has("face") else 0
	for i in all.size():
		for other in _fades_of(1 + head.skins.size() + head.pictures.size() + face + i):
			_faded[i].twin = other


## The row of a thing in the table of the file: by the number of what it fades with, from the outermost.
func _fades_of(thing: int) -> Array:
	if _faded.is_empty():
		return []
	var row := _fade_row(thing)
	return range(_faded.size()).filter(func(i): return row[i])


## A single shape, which shows nothing of itself through itself.
func _is_flat(thing: int) -> bool:
	return not _faded.is_empty() and _fade_row(thing)[-1] > 0


func _fade_row(thing: int) -> PackedByteArray:
	var wide := _faded.size() + 1
	return _bytes([head.fades[0] + thing * wide, wide])


## Where a node that fades with these goes: into the nodes that hold what comes right before it as far as that fades with
## the same, and into new ones from there on.
func _within(holder: Node2D, with: Array, flat: bool) -> Node2D:
	var open: Array = _open.get(holder, [])
	var same := 0
	while same < mini(open.size(), with.size()) and open[same][0] == with[same]:
		same += 1
	open = open.slice(0, same)
	for entry: Array in open:
		entry[2].flat = false     # there are several now
	for i: int in with.slice(same):
		var layer: Node2D = _add(open[-1][1] if open else holder, Node2D.new(), "Fade")
		layer.name = "Fade%d_%d" % [i, _faded[i].layers.size()]
		layer.visible = _faded[i].rest > 0.0
		layer.modulate.a = _faded[i].rest
		var about := {node = cast.get_path_to(layer), flat = flat}
		_faded[i].layers.append(about)
		open.append([i, layer, about])
	_open[holder] = open
	return open[-1][1] if open else holder


## Whether a node lies inside one that fades the thing with this number.
func _holds(node: Node, fade: int) -> bool:
	var path := String(cast.get_path_to(node))
	return _faded[fade].layers.any(func(l): return path.begins_with(String(l.node) + "/"))


## Whoever looks for a node where it lies in a character without fades finds it by this.
func _note(node: Node, usual: String) -> void:
	var path := cast.get_path_to(node)
	if String(path) != usual:
		_places[usual] = path


func _node(usual: String) -> Node:
	return cast.get_node_or_null(_places.get(usual, NodePath(usual)))


## How far each place lies outside a shape, below 0 inside of it, as a small texture around it. `pivot` is its 0 0.
func _outline(mesh: Dictionary, pivot: Vector2) -> Dictionary:
	var points := Transform2D(0.0, -pivot) * _vectors(mesh.positions)
	var solid := _bytes(mesh.solid)
	var corners := _block.slice(int(mesh.triangles[0]), int(mesh.triangles[0] + mesh.triangles[1] * 4)).to_int32_array()
	var sides := {}     # of the triangles without the soft rim, by their places. Those of the outline come once
	var box := Rect2()
	for i in range(0, corners.size(), 3):
		var t := [corners[i], corners[i + 1], corners[i + 2]]
		if t.any(func(p): return solid[p] == 0):
			continue
		for k in 3:
			var a := points[t[k]]
			var b := points[t[(k + 1) % 3]]
			box = box.expand(a) if box.size else Rect2(a, Vector2.ZERO).expand(b)
			if sides.has([b, a]):
				sides.erase([b, a])
			elif sides.has([a, b]):
				sides.erase([a, b])
			else:
				sides[[a, b]] = true
	box = box.grow(0.05 * maxf(box.size.x, box.size.y))
	const WIDE := 64
	var image := Image.create_empty(WIDE, WIDE, false, Image.FORMAT_RH)
	for y in WIDE:
		for x in WIDE:
			var p := box.position + box.size * Vector2(x + 0.5, y + 0.5) / WIDE
			var near := INF
			var inside := false
			for side: Array in sides:
				var a: Vector2 = side[0]
				var b: Vector2 = side[1]
				near = minf(near, p.distance_squared_to(Geometry2D.get_closest_point_to_segment(p, a, b)))
				if (a.y > p.y) != (b.y > p.y) and p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y):
					inside = not inside
			image.set_pixel(x, y, Color(-sqrt(near) if inside else sqrt(near), 0.0, 0.0))
	return {outline = ImageTexture.create_from_image(image), box = Vector4(box.position.x, box.position.y, box.size.x, box.size.y)}


# --- animation ---------------------------------------------------------------

## Whole dictionaries are handed over at the end: in the editor the character script does not run, and forgets what is
## put into its own empty ones.
func _build_animation() -> void:
	var channels := {}
	var shows := {}
	for c: Dictionary in head.channels:
		if c.kind == "part":
			shows[c.target] = {nodes = _switch(c.target, c.rest > 0.5), rest = c.rest}
		var node: Node = {part = cast, bone = bones.get(c.target), leg = _rig.get_node_or_null("Feet/" + c.target), face = cast,
			fade = _rig.get_node_or_null("Fades/" + c.target)}[c.kind]
		c.node = cast.get_path_to(node)
		if c.kind == "fade":
			c.property = "modulate:a"
		if c.kind == "face":
			c.property = c.target
		c.origin = node.position if c.property == "position" else null
		channels[c.name] = c
	var lib := AnimationLibrary.new()
	var actions := {}
	var moved := {}        # channel -> [node, property], for the ones that one-shots and lasting states change
	for data: Dictionary in head.clips:
		lib.add_animation(data.name, _animation(data, channels, data.has("action")))
		if not data.has("action"):
			continue
		var a: Dictionary = data.action.duplicate()
		if a.has("hit"):
			a.hit = Rect2(a.hit[0], a.hit[1], a.hit[2], a.hit[3])
		a.tracks = data.tracks.map(func(t): return t.channel)
		if data.has("marks"):
			a.marks = data.marks
		actions[data.name] = a
		for id: String in a.tracks.filter(func(t): return channels[t].kind != "part"):
			moved[id] = [channels[id].node, StringName(channels[id].property)]
	var states: Array[Dictionary] = []
	for data: Dictionary in head.get("states", []):
		var tracks: Array = data.tracks.map(func(t): return t.channel)
		states.append({name = data.name, fade = data.fade, anim = _animation(data, channels, true), tracks = tracks})
		for id: String in tracks.filter(func(t): return channels[t].kind != "part"):
			moved[id] = [channels[id].node, StringName(channels[id].property)]
	cast.states = states
	var values: Array[Dictionary] = []
	for data: Dictionary in head.get("values", []):
		values.append({name = data.name, ease = data.ease, still = data.get("still", -1.0), clip = StringName(data.clip), anim = lib.get_animation(data.clip)})
	cast.values = values
	cast.gaze = _gaze(channels)
	var reactions := {}
	for pair: Array in head.get("on", []):
		reactions.get_or_add(pair[0], []).append(pair[1])
	cast.reactions = reactions
	cast.seen_again = head.get("seen_again", false)
	cast.shows = shows
	cast.fades = _faded
	cast.places = _places
	if head.has("facing_left"):
		var pairs := []
		for pair: Array in head.facing_left.bones:
			pairs.append(pair.map(func(id): return cast.get_path_to(bones[id])))
		var twins := {}
		for pair: Array in head.facing_left.parts:
			twins[pair[0]] = pair[1] if pair[1] else ""
		cast.sides = {bones = pairs, parts = twins}
	cast.actions = actions
	cast.channels = moved
	if not cast.mascot:
		cast.crouch_time = lib.get_animation("crouch").length
	var player := AnimationPlayer.new()
	_add(cast, player, "AnimationPlayer")
	player.add_animation_library("", lib)
	var tree := AnimationTree.new()
	_add(cast, tree, "AnimationTree")
	tree.anim_player = NodePath("../AnimationPlayer")
	tree.advance_expression_base_node = NodePath("..")
	tree.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_PHYSICS
	tree.tree_root = _states()


## What goes after a point. Without a word about it in the file it is the eyes and the head, for a game that asks for it.
func _gaze(channels: Dictionary) -> Dictionary:
	var follow: Dictionary = head.get("follow", {})
	if follow.is_empty():
		if not head.has("face") or head.face.eyes.is_empty():
			return {}
		var eyes: Array = head.face.eyes.map(func(e): return _vector(e.at))
		var from: Vector2 = eyes.reduce(func(sum, at): return sum + at, Vector2.ZERO) / eyes.size()
		# Who stands sideways nods, and who looks out of the picture tilts the head.
		var most := [6.0, 0.0] if cast.mascot else [0.0, 9.0]
		follow = {from = [from.x, from.y], reach = 2.0 * absf(from.y), moves = [
			{channel = "look", most = [1.0, 1.0], delay = 0.12}, {channel = head.face.bone, most = most, delay = 0.3}]}
	var moves := []
	for m: Dictionary in follow.moves:
		if channels.has(m.channel):
			moves.append({node = channels[m.channel].node, property = StringName(channels[m.channel].property), most = _vector(m.most), delay = m.delay})
	return {from = _vector(follow.from), reach = follow.reach, moves = moves}


## Every node that draws a part which clips show and hide.
func _switch(part: String, shown: bool) -> Array:
	var nodes := []
	for path in ["Rig/Skin/" + part, "Rig/Skin/" + part + "_line", "Rig/Skin/" + part + "_contour", "Rig/Skin/Face/" + part,
			"Rig/Skin/Face/eye_" + part, "Rig/Skin/Face/brow_" + part]:
		var node: Node2D = _node(path)
		if node:
			nodes.append(cast.get_path_to(node))
			node.visible = shown
	return nodes


## The AnimationTree clips key every channel, so blends never inherit a stale pose. One-shots and lasting
## states key only what they change.
func _animation(data: Dictionary, channels: Dictionary, own: bool) -> Animation:
	var a := Animation.new()
	a.length = data.length
	a.loop_mode = Animation.LOOP_LINEAR if data.loop else Animation.LOOP_NONE
	var tracks := {}
	for t: Dictionary in data.tracks:
		tracks[t.channel] = t
	for id: String in (tracks if own else channels):
		var c: Dictionary = channels[id]
		if c.kind == "part" and not own:
			continue
		var track := a.add_track(Animation.TYPE_VALUE)
		a.track_set_path(track, NodePath(".") if c.kind == "part" else NodePath("%s:%s" % [c.node, c.property]))
		if not tracks.has(id):
			a.track_insert_key(track, 0.0, _value(c, c.rest))
			a.track_set_interpolation_type(track, Animation.INTERPOLATION_LINEAR)
			continue
		var t: Dictionary = tracks[id]
		var smooth: bool = t.curve == "smooth"
		a.track_set_interpolation_type(track, Animation.INTERPOLATION_CUBIC if smooth else Animation.INTERPOLATION_LINEAR)
		var times := _floats(t.times)
		var values := _floats(t.values)
		var easing := PackedFloat32Array() if smooth else _floats(t.easing)
		for i in times.size():
			var v: Variant = [values[2 * i], values[2 * i + 1]] if c.rest is Array else values[i]
			a.track_insert_key(track, times[i], _value(c, v), 1.0 if smooth else easing[i])
	return a


## A value of the file as the property wants it.
func _value(channel: Dictionary, v: Variant) -> Variant:
	if v is Array:
		v = _vector(v)
	if channel.property == "rotation":
		return deg_to_rad(v)
	return v if channel.origin == null else channel.origin + v


func _states() -> AnimationNodeStateMachine:
	var sm := AnimationNodeStateMachine.new()
	sm.add_node("idle", _clip("idle"), Vector2(300, 100))
	_go(sm, "Start", "idle", "", 0.0)
	if cast.mascot:
		return sm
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
	_go(sm, "idle", "crouch", "jumping", 0.07)
	_go(sm, "walk", "crouch", "jumping", 0.07)
	_go(sm, "idle", "walk", "moving", 0.2)
	_go(sm, "walk", "idle", "not moving and not jumping and grounded", 0.25)
	for from in ["idle", "walk", "land"]:
		_go(sm, from, "air", "airborne_for > 0.08", 0.12)
	_go(sm, "crouch", "air", "not grounded", 0.07)
	# A hit, a stun or a defeat in the crouch calls the jump off.
	_go(sm, "crouch", "walk", "moving", 0.2)
	_go(sm, "crouch", "idle", "grounded and not jumping and not moving", 0.25)
	_go(sm, "air", "land", "grounded", 0.04)
	_go(sm, "land", "crouch", "jumping", 0.07)
	_go(sm, "land", "walk", "moving and settled", 0.2)
	var settle := _go(sm, "land", "idle", "", 0.3)
	settle.switch_mode = AnimationNodeStateMachineTransition.SWITCH_MODE_AT_END
	settle.priority = 2     # it always holds, and of two that hold Godot takes the later one unless its number is higher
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
