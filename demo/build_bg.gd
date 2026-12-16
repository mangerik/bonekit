extends SceneTree
## Turns demo/bg/*.svg into one scene of vector meshes, so the demo background also stays sharp in a close-up.
## Run: godot --headless --path . -s demo/build_bg.gd

const SvgMesh := preload("res://alat/svg_mesh.gd")
## [picture, depth order, scroll speed, position, repeats]
const LAYERS := [["sky", -100, 0.0, Vector2(-240, -1095), false], ["mountain", -90, 0.12, Vector2(0, -690), true], ["terrace", -80, 0.28, Vector2(0, -350), true],
	["village", -70, 0.5, Vector2(0, -580), true], ["ground", -10, 1.0, Vector2(0, -60), true], ["front", 60, 1.0, Vector2(0, -14), true]]


func _initialize() -> void:
	_save_target()
	var top := Node2D.new()
	top.name = "Background"
	var edge := ShaderMaterial.new()
	edge.shader = load("res://karakter/runtime/vector.gdshader")
	for l in LAYERS:
		var svg := SvgMesh.new()
		svg.read("res://demo/bg/%s.svg" % l[0])
		svg.parts[l[0]] = {name = "g", at = {}, kids = svg.root.kids, line = 1}
		var m: Dictionary = svg.mesh(svg.layers(l[0]), Color.WHITE, 0.0)
		for e in svg.errors:
			printerr(e)
		var par := Parallax2D.new()
		par.name = str(l[0]).capitalize()
		par.z_index = l[1]
		par.scroll_scale = Vector2(l[2], 1)
		if l[4]:
			par.repeat_size = Vector2(1920, 0)
			par.repeat_times = 3
		top.add_child(par)
		par.owner = top
		var poly := Polygon2D.new()
		poly.name = "Picture"
		poly.polygon = m.points
		poly.uv = m.uv
		poly.vertex_colors = m.colors
		poly.polygons = m.polygons
		poly.texture = svg.atlas()
		poly.material = edge
		poly.position = l[3]
		poly.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
		par.add_child(poly)
		poly.owner = top
	var scene := PackedScene.new()
	scene.pack(top)
	print("background: ", error_string(ResourceSaver.save(scene, "res://demo/background.scn", ResourceSaver.FLAG_COMPRESS)))
	top.free()


## The practice post the demo characters hit. Its foot is at (0, 0).
func _save_target() -> void:
	var svg := SvgMesh.new()
	svg.read("res://demo/bg/target.svg")
	var m: Dictionary = svg.mesh(svg.layers("target"), Color.WHITE, 0.0)
	for e in svg.errors:
		printerr(e)
	var poly := Polygon2D.new()
	poly.name = "Picture"
	poly.polygon = m.points
	poly.uv = m.uv
	poly.vertex_colors = m.colors
	poly.polygons = m.polygons
	poly.texture = svg.atlas()
	poly.material = ShaderMaterial.new()
	poly.material.shader = load("res://karakter/runtime/vector.gdshader")
	poly.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	var scene := PackedScene.new()
	scene.pack(poly)
	print("target: ", error_string(ResourceSaver.save(scene, "res://demo/target.scn", ResourceSaver.FLAG_COMPRESS)))
	poly.free()


func _process(_dt: float) -> bool:
	return true
