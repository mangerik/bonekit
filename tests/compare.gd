extends "reference.gd"
## Compares characters built by the Rust compiler with the reference data in tests/reference/, within the limits of tests/README.md.
##   godot --headless --path godot -s ../tests/compare.gd -- data <folder with <character>.bonekit files> <character> ...
##   godot --path godot --rendering-method gl_compatibility -s ../tests/compare.gd -- pictures <the same folder> <character> ...

const CharacterFile := preload("res://addons/bonekit/character_file.gd")
const REFERENCE := "res://../tests/reference/"
const PLACE := 0.05            ## drawing units, for bones and feet
const ANGLE := 0.05            ## degrees
const EDGE := 0.5              ## drawing units, for the bounds of a mesh
const AREA := 0.01             ## part of the area
const MIDDLE := 1.0            ## drawing units, for the middle of a weight
const STRANGE := 48            ## of 255: colours further apart than this in red, green or blue count as different
const CELL_SHARE := 0.001      ## part of one picture that may be different
const SHEET_SHARE := 0.0001    ## part of the whole sheet that may be different
const COLOR := 1.5             ## of 255, for the mean colour of a fill and its spread
const GROWTH := 1.25           ## more points or triangles than this is pointed out, but passes

var _worst := {}               ## kind of number -> [part of what is allowed, where]
var _off: PackedStringArray = []


## Stands in for the old builder, with the fields the writers in reference.gd read.
class Built extends Object:
	var cast: CharacterBody2D
	var data := {bones = {}}
	var bones := {}
	var nodes := {}
	var skin: Node2D


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	await process_frame
	var ok := args.size() > 2 and args[0] in ["data", "pictures"]
	for id in args.slice(2):
		var file := CharacterFile.new()
		var path := "%s/%s.bonekit" % [args[1], id]
		var whole := _built(file, path, id)
		if whole == null:
			print("FAIL  %s %s" % [path, file.error])
			ok = false
		elif args[0] == "data":
			ok = _character(file, whole, id) and ok
		else:
			ok = await _picture(whole, id, args[1]) and ok
	code = 0 if ok else 1


func _built(file: CharacterFile, path: String, id: String) -> Built:
	var whole := Built.new()
	whole.cast = file.read(path)
	if whole.cast == null:
		whole.free()
		return null
	_set_newer_aside(file)
	_set_sides_aside(file, id)
	root.add_child(whole.cast)
	whole.cast.process_mode = Node.PROCESS_MODE_DISABLED
	whole.bones = file.bones
	for bone: Dictionary in file.head.bones:
		whole.data.bones[bone.name] = [bone.parent if bone.parent else ""]
	whole.skin = whole.cast.get_node("Rig/Skin")
	whole.nodes = file.skins
	return whole


## Blocks, stuns and chains of attacks are newer than the prototype. Only clips of these names are left out, with what
## nothing but them uses; all others have to be there and equal.
func _set_newer_aside(file: CharacterFile) -> void:
	var cast := file.cast
	var name := RegEx.create_from_string("^(block|stun|attack[0-9]+)$")
	var newer := func(clip): return name.search(clip) != null
	var clips: AnimationLibrary = (cast.get_node("AnimationPlayer") as AnimationPlayer).get_animation_library("")
	for clip in cast.actions.keys().filter(newer):
		cast.actions.erase(clip)
		clips.remove_animation(clip)
	var used := {}
	for settings: Dictionary in cast.actions.values():
		settings.erase("combo")
		for channel in settings.tracks:
			used[channel] = true
	for channel in cast.channels.keys():
		if not used.has(channel):
			cast.channels.erase(channel)
	var effects: Array[Dictionary] = []
	for effect in cast.effects:
		effect.clips = effect.clips.filter(func(c): return not newer.call(c))
		if effect.clips:
			effects.append(effect)
		else:
			file.pieces = file.pieces.filter(func(piece): return piece[1].get_parent() != cast.get_node(effect.node))
	cast.effects = effects


## [facing_left] is newer too. Left out are the parts and bones that exist only to stand in for another one.
func _set_sides_aside(file: CharacterFile, id: String) -> void:
	if not file.head.has("facing_left"):
		return
	var cast := file.cast
	var known := Array(_reference(id, "rig.txt")).filter(func(line): return line.begins_with("tulang ")).map(func(line): return line.get_slice(" ", 1))
	var parts: Array = file.head.facing_left.parts.map(func(pair): return pair[1])
	file.head.skins = file.head.skins.filter(func(skin): return not skin.parts[0].name in parts)
	for skin: String in file.skins.keys().filter(func(s): return s.trim_suffix("_line").trim_suffix("_contour") in parts):
		file.skins[skin].free()
		file.skins.erase(skin)
	file.pieces = file.pieces.filter(func(piece): return not piece[0] in parts)
	for path: NodePath in cast.face.get("depth", {}).keys():
		if String(path).get_file() in parts:
			cast.face.depth.erase(path)
	var switched := {}
	for settings: Dictionary in cast.actions.values():
		for channel: String in settings.tracks:
			switched[channel.trim_suffix(".show")] = true
	for part: String in cast.shows.keys():
		if part in parts or (cast.shows[part].rest > 0.5 and not switched.has(part)):
			cast.shows.erase(part)
	var clips: AnimationLibrary = (cast.get_node("AnimationPlayer") as AnimationPlayer).get_animation_library("")
	for pair: Array in file.head.facing_left.bones:
		if pair[1] in known:
			continue
		var at := String(cast.get_path_to(file.bones[pair[1]]))
		for clip in clips.get_animation_list():
			var a := clips.get_animation(clip)
			for track in range(a.get_track_count() - 1, -1, -1):
				if String(a.track_get_path(track)).begins_with(at + ":"):
					a.remove_track(track)
		file.head.bones = file.head.bones.filter(func(bone): return bone.name != pair[1])
		file.bones[pair[1]].free()
		file.bones.erase(pair[1])
	cast.sides = {}


func _character(file: CharacterFile, whole: Built, id: String) -> bool:
	_worst.clear()
	_off.clear()
	var apart := Built.new()
	apart.nodes = _apart(file)
	_lines("rig.txt", _reference(id, "rig.txt"), _rig_text(whole))
	_lines("pose.txt", _reference(id, "pose.txt"), _pose_text(whole.cast))
	_meshes(_reference(id, "mesh.txt"), _mesh_text(whole, apart))
	_colors(_reference(id, "colors.txt"), _color_text(apart))
	for node: Node in apart.nodes.values():
		if not node.is_inside_tree():
			node.free()
	whole.cast.free()
	whole.free()
	apart.free()
	print("%s  %s equals the prototype" % ["FAIL" if _off else "ok  ", id])
	for kind in _worst:
		print("      %-16s at most %3.0f%% of what is allowed%s" % [kind, _worst[kind][0] * 100.0, ", " + _worst[kind][1] if _worst[kind][1] else ""])
	for line in _off.slice(0, SHOWN):
		print("      ", line)
	if _off.size() > SHOWN:
		print("      and %d more" % (_off.size() - SHOWN))
	return _off.is_empty()


func _reference(id: String, file: String) -> PackedStringArray:
	return FileAccess.get_file_as_string(REFERENCE + "%s/%s" % [id, file]).strip_edges().split("\n")


## Every part as a mesh of its own again, as the reference lists them.
func _apart(file: CharacterFile) -> Dictionary:
	var out := {Shadow = file.cast.get_node("Shadow")}
	for skin: Dictionary in file.head.skins:
		var all: Polygon2D = file.skins[file.node_name(skin)]
		for part: Dictionary in skin.parts:
			var first := int(part.points[0])
			var last := first + int(part.points[1])
			var poly := Polygon2D.new()
			poly.polygon = all.polygon.slice(first, last)
			poly.vertex_colors = all.vertex_colors.slice(first, last)
			poly.uv = all.uv.slice(first, last)
			poly.texture = all.texture
			poly.polygons = all.polygons.slice(int(part.triangles[0]), int(part.triangles[0] + part.triangles[1])).map(
				func(tri): return PackedInt32Array([tri[0] - first, tri[1] - first, tri[2] - first]))
			for i in all.get_bone_count():
				poly.add_bone(all.get_bone_path(i), all.get_bone_weights(i).slice(first, last))
			out[file.node_name({parts = [part]})] = poly
	for piece in file.pieces:
		# The mask of an eye goes by its own name, everything else is numbered.
		out[piece[0] if piece[1].clip_children else "%s %d" % [piece[0], out.size()]] = piece[1]
	return out


# --- rig.txt and pose.txt: the same lines, with numbers that may differ a little ---

func _lines(file: String, old: PackedStringArray, new: PackedStringArray) -> void:
	if old.size() != new.size():
		_off.append("%s has %d lines, the reference %d" % [file, new.size(), old.size()])
	var section := ""
	for i in mini(old.size(), new.size()):
		var a := old[i].split(" ")
		var b := new[i].split(" ")
		if a[0].begins_with("["):
			section = old[i]
		var where := "%s line %d %s %s" % [file, i + 1, section, a[0]]
		if a.size() != b.size():
			_off.append("%s: \"%s\" became \"%s\"" % [where, old[i], new[i]])
			continue
		for n in a.size():
			if not (a[n].is_valid_float() and b[n].is_valid_float()):
				if a[n] != b[n]:
					_off.append("%s: \"%s\" became \"%s\"" % [where, old[i], new[i]])
					break
			elif file == "rig.txt" and a[0] == "tulang":
				_near("bone position", where, a[n], b[n], PLACE)
			elif file == "pose.txt" and a[0] != "wajah" and not a[0].begins_with("["):
				match n:
					1: _near("bone angle", where, a[n], b[n], ANGLE)
					2, 3: _near("bone position", where, a[n], b[n], PLACE)
					_: _near("scale", where, a[n], b[n], SLACK)
			else:
				_near("setting", where, a[n], b[n], SLACK)


func _near(kind: String, where: String, old: String, new: String, allowed: float) -> void:
	# Both sides are rounded to 0.001, which alone can make two equal numbers 0.001 apart.
	var gap := (absf(old.to_float() - new.to_float()) - 0.0000001) / allowed
	if not _worst.has(kind):
		_worst[kind] = [0.0, ""]
	if gap > _worst[kind][0]:
		_worst[kind] = [gap, "%s: %s became %s" % [where, old, new]]
	if gap > 1.0:
		_off.append("%s, %s: %s became %s" % [where, kind, old, new])


# --- mesh.txt: the same parts and bones, cut into other triangles ---

func _meshes(old: PackedStringArray, new: PackedStringArray) -> void:
	var a := _parsed(old)
	var b := _parsed(new)
	for id in b:
		if not a.has(id):
			_off.append("mesh.txt: %s is not in the reference" % id)
	var counts := [0, 0, 0, 0]
	for id: String in a:
		if not b.has(id):
			_off.append("mesh.txt: %s is missing" % id)
			continue
		var x: PackedStringArray = a[id].numbers
		var y: PackedStringArray = b[id].numbers
		if id.begins_with("gabungan"):
			for n in 2:
				counts[n] += int(x[n])
				counts[n + 2] += int(y[n])
		for n in [2, 3, 4, 5]:
			_near("bounds", id, x[n], y[n], EDGE)
		_near("area", id, x[6], y[6], AREA * x[6].to_float())
		for bone in a[id].bones:
			var w: PackedStringArray = a[id].bones[bone]
			var v: PackedStringArray = b[id].bones.get(bone, PackedStringArray(["0", "0", "0", "0"]))
			if w[1].to_float() == 0.0 and v[1].to_float() == 0.0:
				continue
			_near("weight", "%s %s" % [id, bone], w[1], v[1], AREA * w[1].to_float())
			_near("weight middle", "%s %s" % [id, bone], w[2], v[2], MIDDLE)
			_near("weight middle", "%s %s" % [id, bone], w[3], v[3], MIDDLE)
		for bone in b[id].bones:
			if not a[id].bones.has(bone) and b[id].bones[bone][0] != "0":
				_off.append("mesh.txt: %s follows %s, the reference does not" % [id, bone])
	print("      %d points and %d triangles, the prototype had %d and %d%s" % [counts[2], counts[3], counts[0], counts[1],
		"  MORE THAN 25% UP" if counts[2] > counts[0] * GROWTH or counts[3] > counts[1] * GROWTH else ""])


# --- colors.txt: the same fills in every part, in the same order and colours ---

func _colors(old: PackedStringArray, new: PackedStringArray) -> void:
	if old.size() != new.size():
		_off.append("colors.txt has %d fills, the reference %d" % [new.size() - 1, old.size() - 1])
	for i in range(1, mini(old.size(), new.size())):
		var a := old[i].split(" ")
		var b := new[i].split(" ")
		var where := "%s fill %s" % [a[1], a[2]]
		if a[1] != b[1] or a[2] != b[2]:
			_off.append("colors.txt: %s became %s fill %s" % [where, b[1], b[2]])
			return
		for n in range(4, 12):
			_near("colour", where, a[n], b[n], COLOR)


func _parsed(lines: PackedStringArray) -> Dictionary:
	var out := {}
	var last := ""
	for line in lines:
		var words := line.strip_edges().split(" ")
		if words[0] == "bobot":
			out[last].bones[words[1]] = words.slice(2)
		elif words[0] != "#":
			last = words[0] + " " + words[1]
			out[last] = {numbers = words.slice(2), bones = {}}
	return out


# --- pictures.webp: the same pictures, give or take one pixel ---

func _picture(whole: Built, id: String, folder: String) -> bool:
	# Saved and read back, because the reference went through the same lossy file format. The file also shows what is off.
	var path := "%s/%s.webp" % [folder, id]
	(await _sheet(whole)).save_webp(path, true, 0.8)
	var new := Image.load_from_file(path)
	var old := Image.load_from_file(REFERENCE + "%s/pictures.webp" % id)
	if old.get_size() != new.get_size():
		print("FAIL  %s: the sheet is %s, the reference %s" % [id, new.get_size(), old.get_size()])
		return false
	var size := old.get_size()
	old.convert(Image.FORMAT_RGB8)
	new.convert(Image.FORMAT_RGB8)
	var a := old.get_data()
	var b := new.get_data()
	var total := 0
	var cells := {}
	for y in range(1, size.y - 1):
		var i := (y * size.x + 1) * 3
		for x in range(1, size.x - 1):
			if (absi(a[i] - b[i]) > STRANGE or absi(a[i + 1] - b[i + 1]) > STRANGE or absi(a[i + 2] - b[i + 2]) > STRANGE) \
					and (_missing(a, b, i, size.x) or _missing(b, a, i, size.x)):
				total += 1
				var cell := Vector2i(x / CELL.x + 1, y / CELL.y + 1)
				cells[cell] = cells.get(cell, 0) + 1
			i += 3
	var worst := Vector2i.ONE
	for cell in cells:
		if cells[cell] > cells.get(worst, 0):
			worst = cell
	var in_cell: float = cells.get(worst, 0) / float(CELL.x * CELL.y)
	var in_sheet := total / float(size.x * size.y)
	var ok := in_cell <= CELL_SHARE and in_sheet <= SHEET_SHARE
	print("%s  %s looks like the prototype: %.4f%% of the sheet differs (%.4f%% allowed), at most %.3f%% of one picture, column %d row %d (%.3f%% allowed)" % [
		"ok  " if ok else "FAIL", id, in_sheet * 100.0, SHEET_SHARE * 100.0, in_cell * 100.0, worst.x, worst.y, CELL_SHARE * 100.0])
	return ok


## True when the colour at byte i of one picture is nowhere within one pixel of that place in the other.
## An edge that lies right between two pixels may fall to either side, and that is no difference.
func _missing(one: PackedByteArray, other: PackedByteArray, i: int, width: int) -> bool:
	for down in [-3 * width, 0, 3 * width]:
		for right in [-3, 0, 3]:
			var j: int = i + down + right
			if absi(one[i] - other[j]) <= STRANGE and absi(one[i + 1] - other[j + 1]) <= STRANGE and absi(one[i + 2] - other[j + 2]) <= STRANGE:
				return false
	return true
