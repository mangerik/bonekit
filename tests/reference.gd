extends SceneTree
## Writes down, as text, what the builder makes of one character folder: rig, settings, meshes and poses.
## Run tests/reference.sh, which runs this file inside a copy of the tagged prototype. The format is described in tests/README.md.
##   godot --headless --path <copy> -s tests/reference.gd -- write <folder>            writes <folder>/<character>/*.txt
##   godot --path <copy> -s tests/reference.gd -- pictures <folder>                    writes <folder>/<character>/pictures.webp
##   godot --headless --path <copy> -s tests/reference.gd -- compare <folder> <folder> compares, exits 1 when they differ

const CAST := ["_template", "kirana", "oren", "gupala", "raka"]
const STEP := 0.05             ## seconds between two samples of a clip
const FILES := ["rig.txt", "mesh.txt", "colors.txt", "pose.txt"]
## Numbers may differ by this much, or by this part of their value if that is more. See tests/README.md.
const SLACK := 0.002
const SLACK_PART := 0.00001
const SHOWN := 12              ## differences printed per file

var code := -1


## Gives up in the end, because a script error would otherwise leave Godot running forever.
func _process(_dt: float) -> bool:
	if code < 0 and Engine.get_process_frames() < 5000:
		return false
	quit(absi(code))
	return true


## Which runtime plays does not depend on what lies in addons/bonekit/core/: the one in GDScript, unless a script asks for
## the other one.
func _init() -> void:
	ProjectSettings.set_setting("bonekit/runtime", OS.get_environment("BONEKIT_RUNTIME") if OS.has_environment("BONEKIT_RUNTIME") else "gdscript")


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	await process_frame     # only now do nodes become ready when they are added
	match args[0] if args else "":
		"write":
			for id: String in CAST:
				_write(id, args[1])
			code = 0 if CAST.all(func(id): return FILES.all(func(f): return FileAccess.file_exists("%s/%s/%s" % [args[1], id, f]))) else 1
		"pictures":
			await _pictures(args[1])
			code = 0
		"compare":
			code = 0 if _same(args[1], args[2]) else 1
		_:
			code = 2


# --- writing -----------------------------------------------------------------

func _write(id: String, to: String) -> void:
	DirAccess.make_dir_recursive_absolute(to + "/" + id)
	var whole := _builder(id, false)
	var apart := _builder(id, true)
	_store("%s/%s/rig.txt" % [to, id], _rig_text(whole))
	_store("%s/%s/mesh.txt" % [to, id], _mesh_text(whole, apart))
	_store("%s/%s/colors.txt" % [to, id], _color_text(apart))
	_store("%s/%s/pose.txt" % [to, id], _pose_text(whole.cast))
	for b in [whole, apart]:
		b.cast.free()
		b.free()


func _store(path: String, lines: PackedStringArray) -> void:
	FileAccess.open(path, FileAccess.WRITE).store_string("\n".join(lines) + "\n")


## The builder itself, run up to the finished scene but without saving it.
func _builder(id: String, parts_apart: bool) -> Object:
	var b: Object = load("res://tests/reference_build.gd").new()
	b.parts_apart = parts_apart
	b._read("res://sumber/" + id)
	b._check()
	b._assemble(id)
	if b.errors or b.svg.errors:
		push_error("%s does not build: %s %s" % [id, b.errors, b.svg.errors])
	root.add_child(b.cast)
	b.cast.process_mode = Node.PROCESS_MODE_DISABLED
	return b


# Bones and every setting the builder hands to the character script, one value per line.
func _rig_text(b: Object) -> PackedStringArray:
	var out: PackedStringArray = ["# tulang: nama induk x y"]
	for id: String in b.bones:
		var bone: Bone2D = b.bones[id]
		out.append("tulang %s %s %s" % [id, b.data.bones[id][0] if b.data.bones[id][0] else "-", _v(bone.rest.origin)])
	out.append("# setelan: alamat nilai")
	for name in ["built_size", "walk_speed", "run_speed", "jump_speed", "gravity", "crouch_time", "gaits", "actions", "lower", "channels",
			"shows", "effects", "legs", "springs", "face"]:
		_flat(out, name, b.cast.get(name))
	out.append("# klip: nama panjang berulang saluran")
	var player: AnimationPlayer = b.cast.get_node("AnimationPlayer")
	for clip in _sorted(player.get_animation_list()):
		var a := player.get_animation(clip)
		out.append("klip %s %s %s %d" % [clip, _n(a.length), "ya" if a.loop_mode else "tidak", a.get_track_count()])
	return out


func _flat(out: PackedStringArray, path: String, value: Variant) -> void:
	if value is Dictionary:
		for key in _sorted(value.keys()):
			_flat(out, "%s.%s" % [path, key], value[key])
		if value.is_empty():
			out.append("%s kosong" % path)
	elif value is Array:
		for i in value.size():
			_flat(out, "%s[%d]" % [path, i], value[i])
		if value.is_empty():
			out.append("%s kosong" % path)
	elif value is Vector2:
		out.append("%s %s" % [path, _v(value)])
	elif value is Rect2:
		out.append("%s %s %s" % [path, _v(value.position), _v(value.size)])
	elif value is float:
		out.append("%s %s" % [path, _n(value)])
	else:
		out.append("%s %s" % [path, value])


# Facts per part and drawing layer, then which parts ended up in one mesh.
func _mesh_text(whole: Object, apart: Object) -> PackedStringArray:
	var out: PackedStringArray = ["# bagian: nama titik segitiga kiri atas kanan bawah luas"]
	for name: String in apart.nodes:
		out.append_array(_facts("bagian", name, apart.nodes[name]))
	out.append("# gabungan: nama titik segitiga kiri atas kanan bawah luas")
	for name: String in whole.nodes:
		if whole.nodes[name].get_parent() == whole.skin:
			out.append_array(_facts("gabungan", name, whole.nodes[name]))
	return out


func _facts(kind: String, name: String, poly: Polygon2D) -> PackedStringArray:
	var pts := poly.polygon
	var box := Rect2(pts[0], Vector2.ZERO)
	for p in pts:
		box = box.expand(p)
	# Area without the soft rim, whose outer points have alpha 0: what is left is the shape itself.
	var area := 0.0
	var share := PackedFloat64Array()      # area around each point, so a weight does not depend on how finely a part is cut
	share.resize(pts.size())
	for tri: PackedInt32Array in poly.polygons:
		var a := absf((pts[tri[1]] - pts[tri[0]]).cross(pts[tri[2]] - pts[tri[0]])) / 2.0
		if [tri[0], tri[1], tri[2]].all(func(i): return poly.vertex_colors[i].a > 0.0):
			area += a
			for i in tri:
				share[i] += a / 3.0
	var out: PackedStringArray = ["%s %s %d %d %s %s %s" % [kind, name.replace(" ", "#"), pts.size(), poly.polygons.size(), _v(box.position), _v(box.end), _n(area)]]
	for i in poly.get_bone_count():
		var w := poly.get_bone_weights(i)
		var sum := 0.0
		var middle := Vector2.ZERO
		var touched := 0
		for j in w.size():
			sum += w[j] * share[j]
			middle += pts[j] * w[j] * share[j]
			touched += int(w[j] > 0.0)
		out.append("  bobot %s %d %s %s" % [String(poly.get_bone_path(i)).get_file(), touched, _n(sum), _v(middle / sum if sum else Vector2.ZERO)])
	return out


# What the atlas paints on every fill of a part, back to front, from 0 to 255: the mean colour and how far it spreads.
func _color_text(apart: Object) -> PackedStringArray:
	var out: PackedStringArray = ["# isian: bagian nomor luas merah hijau biru alpha, lalu sebaran keempatnya"]
	for name: String in apart.nodes:
		var fills := _fills(apart.nodes[name])
		for i in fills.size():
			var f: Dictionary = fills[i]
			var off: Vector4 = f.sum / f.area
			var mean: Vector4 = f.first + off
			var spread: Vector4 = f.squares / f.area - off * off
			out.append("isian %s %d %s %s" % [name.replace(" ", "#"), i, _n(f.area), " ".join(
				[mean.x, mean.y, mean.z, mean.w].map(_n) + [spread.x, spread.y, spread.z, spread.w].map(func(x): return _n(sqrt(maxf(x, 0.0)))))])
	return out


## Every fill is a run of triangles followed by its soft rim. Runs that follow each other with one paint are one fill,
## however many pieces it was cut into: a plain colour sits on one point of the atlas, a straight gradient on one row.
func _fills(poly: Polygon2D) -> Array:
	var atlas := poly.texture.get_image()
	var pts := poly.polygon
	var out := []
	var in_rim := true
	for tri: PackedInt32Array in poly.polygons:
		if not (poly.vertex_colors[tri[0]].a > 0.0 and poly.vertex_colors[tri[1]].a > 0.0 and poly.vertex_colors[tri[2]].a > 0.0):
			in_rim = true
			continue
		if in_rim:
			# Colours are summed as steps from the first one, which keeps small differences exact.
			out.append({area = 0.0, first = _texel(atlas, poly.uv[tri[0]]), sum = Vector4.ZERO, squares = Vector4.ZERO, box = Rect2(poly.uv[tri[0]], Vector2.ZERO)})
			in_rim = false
		var f: Dictionary = out[-1]
		var area := absf((pts[tri[1]] - pts[tri[0]]).cross(pts[tri[2]] - pts[tri[0]])) / 2.0
		var a := poly.uv[tri[0]]
		var ab := poly.uv[tri[1]] - a
		var ac := poly.uv[tri[2]] - a
		f.box = f.box.expand(a).expand(a + ab).expand(a + ac)
		# Looks at the middle of equal smaller triangles, small enough to see every colour of a gradient.
		var n := clampi(ceili(maxf(ab.length(), ac.length()) / 4.0), 1, 32)
		for i in n:
			for j in n - i:
				for up in (2 if i + j < n - 1 else 1):
					var third := (1.0 + up) / 3.0
					var c: Vector4 = _texel(atlas, a + ab * (i + third) / n + ac * (j + third) / n) - f.first
					f.sum += c * area / (n * n)
					f.squares += c * c * area / (n * n)
		f.area += area
	var merged := []
	for f: Dictionary in out:
		if merged and _one_paint(merged[-1].box, f.box):
			var last: Dictionary = merged[-1]
			var step: Vector4 = f.first - last.first
			last.squares += f.squares + 2.0 * step * f.sum + step * step * f.area
			last.sum += f.sum + step * f.area
			last.area += f.area
			last.box = last.box.merge(f.box)
		else:
			merged.append(f)
	return merged.filter(func(f): return f.area > 0.0)


func _one_paint(a: Rect2, b: Rect2) -> bool:
	var still := [a.size.x < 0.01, b.size.x < 0.01]
	if a.size.y > 0.01 or b.size.y > 0.01:
		return a.size.y > 0.01 and b.size.y > 0.01
	return absf(a.position.y - b.position.y) < 0.01 and still[0] == still[1] and (not still[0] or absf(a.position.x - b.position.x) < 0.01)


## The atlas at a place between its pixels, as a graphics card reads it.
func _texel(atlas: Image, at: Vector2) -> Vector4:
	var p := (at - Vector2(0.5, 0.5)).clamp(Vector2.ZERO, Vector2(atlas.get_size()) - Vector2.ONE)
	var x := int(p.x)
	var y := int(p.y)
	var right := mini(x + 1, atlas.get_width() - 1)
	var below := mini(y + 1, atlas.get_height() - 1)
	var top := atlas.get_pixel(x, y).lerp(atlas.get_pixel(right, y), p.x - x)
	var c := top.lerp(atlas.get_pixel(x, below).lerp(atlas.get_pixel(right, below), p.x - x), p.y - y)
	return Vector4(c.r, c.g, c.b, c.a) * 255.0


# Every clip, sampled at fixed times and posed by the character script itself: steps, leg IK and face, but no springs,
# because those depend on what happened before.
func _pose_text(who: VectorCharacter) -> PackedStringArray:
	var out: PackedStringArray = []
	var bones: Array[Node] = who.get_node("Rig/Skel").find_children("*", "Bone2D", true, false)
	out.append("# tulang: nama sudut x y skala_x skala_y")
	var player: AnimationPlayer = who.get_node("AnimationPlayer")
	for clip in _sorted(player.get_animation_list()):
		var length := player.get_animation(clip).length
		for i in ceili(length / STEP - 0.001) + 1:
			var t := minf(i * STEP, length)
			_pose(who, clip, t)
			out.append("[%s %s]" % [clip, _n(t)])
			for b: Node2D in bones:
				out.append("%s %s %s %s" % [b.name, _n(rad_to_deg(b.rotation)), _v(b.position), _v(b.scale)])
			for leg in who.legs:
				var foot: Node2D = who.get_node(leg.target)
				out.append("kaki.%s %s %s %s" % [leg.name, _n(rad_to_deg(foot.rotation)), _v(foot.position), _v(foot.scale)])
			out.append("wajah look %s lid %s lid_bend %s brow %s mouth %s pupil %s" % [_v(who.look), _n(who.lid), _n(who.lid_bend), _n(who.brow), _n(who.mouth), _n(who.pupil)])
			var hidden: Array = _sorted(who._off.keys().filter(func(part): return who._off[part]))
			if hidden:
				out.append("tersembunyi " + " ".join(hidden))
	return out


## Looping clips stand alone. One-shots lie at full strength over the first moment of idle, as they do in a game.
func _pose(who: VectorCharacter, clip: StringName, t: float) -> void:
	var player: AnimationPlayer = who.get_node("AnimationPlayer")
	var once := who.actions.has(clip)
	var base := player.get_animation(&"idle" if once else clip)
	for track in base.get_track_count():
		var path := base.track_get_path(track)
		var names := String(path.get_concatenated_names())
		who.get_node(names if names else ".").set_indexed(NodePath(path.get_concatenated_subnames()), base.value_track_interpolate(track, 0.0 if once else t))
	who._steps = 0.0
	who._run = 1.0 if clip == &"run" else 0.0
	who._layers.clear()
	if who.gaits.has(clip):
		who._steps = 1.0
		who._phase = t / who.gaits[clip].cycle
	if once:
		var settings: Dictionary = who.actions[clip]
		who._ground = 0.0 if settings.air else 1.0
		who._layers.append({clip = clip, anim = player.get_animation(clip), set = settings, time = t, weight = 1.0, leaving = false, ended = true, waiting = false})
	for leg in who.legs:
		var target: Node2D = who.get_node(leg.target)
		var at: Array = who._step(leg)
		target.position += at[0] * who._steps
		target.rotation += at[1] * who._steps
	who._apply_layers()
	for leg in who.legs:
		who._solve_leg(leg, who.get_node(leg.target).transform)
	who._pose_face()
	# The tagged prototype knows no fading.
	if who.has_method(&"_pose_fades"):
		who.call(&"_pose_fades")


func _sorted(list: Array) -> Array:
	var out := list.duplicate()
	out.sort_custom(func(a, b): return String(a) < String(b))
	return out


func _n(x: float) -> String:
	var s := "%.3f" % x
	return "0.000" if s == "-0.000" else s


func _v(v: Vector2) -> String:
	return "%s %s" % [_n(v.x), _n(v.y)]


# --- comparing ---------------------------------------------------------------

func _same(old: String, new: String) -> bool:
	var ok := true
	for id: String in CAST:
		for file: String in FILES:
			ok = _same_file("%s/%s/%s" % [old, id, file], "%s/%s/%s" % [new, id, file], id + "/" + file) and ok
	return ok


func _same_file(old: String, new: String, label: String) -> bool:
	var a := FileAccess.get_file_as_string(old).split("\n")
	var b := FileAccess.get_file_as_string(new).split("\n")
	var off: PackedStringArray = []
	var biggest := 0.0
	var section := ""
	if a.size() != b.size() or a.size() < 2:
		off.append("  %d lines became %d" % [a.size(), b.size()])
	for i in mini(a.size(), b.size()):
		if a[i].begins_with("["):
			section = a[i] + " "
		if a[i] == b[i]:
			continue
		var gap := _gap(a[i], b[i])
		biggest = maxf(biggest, gap)
		if gap > 1.0:
			off.append("  line %d %s\n    - %s\n    + %s" % [i + 1, section, a[i], b[i]])
	print("%s  %s%s" % ["FAIL" if off else "ok  ", label, "" if biggest == 0.0 else "  largest difference %.0f%% of what is allowed" % (biggest * 100.0)])
	for line in off.slice(0, SHOWN):
		print(line)
	if off.size() > SHOWN:
		print("  and %d more" % (off.size() - SHOWN))
	return off.is_empty()


## How far two lines are apart, as a part of what is allowed. Words and whole numbers must be the same.
func _gap(a: String, b: String) -> float:
	var x := a.split(" ")
	var y := b.split(" ")
	if x.size() != y.size():
		return INF
	var out := 0.0
	for i in x.size():
		if x[i] == y[i]:
			continue
		if not (x[i].contains(".") and x[i].is_valid_float() and y[i].is_valid_float()):
			return INF
		var allowed := maxf(SLACK, SLACK_PART * absf(x[i].to_float()))
		# Values are rounded to 0.001 in the files, which alone can make two equal numbers 0.001 apart.
		out = maxf(out, (absf(x[i].to_float() - y[i].to_float()) - 0.0000001) / allowed)
	return out


# --- pictures ----------------------------------------------------------------

const CELL := Vector2i(270, 230)

func _pictures(to: String) -> void:
	for id: String in CAST:
		var sheet := await _sheet(_builder(id, false))
		DirAccess.make_dir_recursive_absolute(to + "/" + id)
		sheet.save_webp("%s/%s/pictures.webp" % [to, id], true, 0.8)


## One sheet per character: each clip at its start, one third, two thirds and its end.
func _sheet(b: Object) -> Image:
	var who: VectorCharacter = b.cast
	root.remove_child(who)
	var player: AnimationPlayer = who.get_node("AnimationPlayer")
	var clips := _sorted(player.get_animation_list())
	var view := SubViewport.new()
	view.size = CELL
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	root.add_child(view)
	var paper := ColorRect.new()
	paper.color = Color("e9eef2")
	paper.size = CELL
	view.add_child(paper)
	view.add_child(who)
	var label := Label.new()
	label.position = Vector2(6, 2)
	label.add_theme_color_override("font_color", Color("21203d"))
	label.add_theme_font_size_override("font_size", 14)
	view.add_child(label)
	# Sized by the drawing itself, with room for poses that reach outside it.
	var box := Rect2()
	for poly: Polygon2D in b.nodes.values().filter(func(n): return n.get_parent() == b.skin):
		for p in poly.polygon:
			box = box.expand(p * who.size)
	var fit := minf(CELL.x * 0.66 / box.size.x, CELL.y * 0.66 / box.size.y)
	who.scale = Vector2.ONE * fit
	who.position = Vector2(CELL.x * 0.47 - box.get_center().x * fit, CELL.y * 0.93)
	var sheet := Image.create(CELL.x * 8, CELL.y * ceili(clips.size() / 2.0), false, Image.FORMAT_RGBA8)
	sheet.fill(Color.WHITE)
	for i in clips.size():
		for j in 4:
			var t := player.get_animation(clips[i]).length * j / 3.0
			_pose(who, clips[i], t)
			label.text = "%s  %.2f" % [clips[i], t]
			await process_frame
			await RenderingServer.frame_post_draw
			var shot := view.get_texture().get_image()
			shot.convert(Image.FORMAT_RGBA8)
			sheet.blit_rect(shot, Rect2i(Vector2i.ZERO, CELL), Vector2i(CELL.x * (j + 4 * (i % 2)), CELL.y * (i / 2)))
	view.free()
	b.free()
	return sheet
