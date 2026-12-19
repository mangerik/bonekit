extends SceneTree
## Makes the pictures of the demo page that show more than one playing session: the poster with the whole cast on the plain
## stage, and the films of Jalak and Naga. Run by tools/page-media.sh. Opens a window, which may be covered.
##   godot --path godot --fixed-fps 60 -s ../tools/page_media.gd -- poster <file.webp>
##   godot --path godot --fixed-fps 60 -s ../tools/page_media.gd -- --view=<name> <film.webp> <folder for frames, 30 a second>

const FILMS := {
	"--view=jalak": [[0.0, "walk", 1.0], [1.2, "run", 1.0], [2.3, "jump", 0], [3.4, "target", 540], [3.8, "stop", 0],
		[4.5, "attack", 0], [5.6, "clip", "sing"], [7.4, "end", 0]],
	"--view=naga": [[0.0, "walk", 1.0], [1.5, "run", 1.0], [2.7, "jump", 0], [3.6, "target", 640], [3.9, "stop", 0],
		[4.5, "attack", 0], [5.6, "clip", "hiss"], [7.2, "end", 0]],
}
## [name, x, the way it faces, what lies above what]
const CAST := [["Naga", 690, 1, 0], ["Oren", 1250, 1, 1], ["Kirana", 1800, 1, 2], ["Jalak", 2235, -1, 1], ["Raka", 2620, -1, 2], ["Gupala", 3120, -1, 0]]

var view := SubViewport.new()
var demo: Node2D


func _initialize() -> void:
	var words := OS.get_cmdline_user_args()
	view.size = Vector2i(1920, 738) if words[0] == "poster" else Vector2i(2160, 1215)
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	root.add_child(view)
	demo = load("res://demo/main.tscn").instantiate()
	view.add_child(demo)
	await process_frame
	demo.get_node("Help").visible = false
	# Left of the sky its mirror image goes on, as it does on the right.
	var sky: Node2D = demo.get_node("Background/Sky/Picture").duplicate()
	sky.scale.x = -1.0
	sky.position.x = -240.0
	demo.get_node("Background/Sky").add_child(sky)
	if words[0] == "poster":
		await _poster(words[1])
	else:
		await _film(FILMS[words[0]], words[1], words[2])
	quit()


func _poster(file: String) -> void:
	for place: Array in CAST:
		var who: VectorCharacter = demo.get_node(place[0])
		who.position.x = place[1]
		who.player_input = false
		who.face_towards(place[2])
		who.z_index = place[3]
	demo.target.visible = false
	for i in 90:     # between two blinks
		await physics_frame
	demo.set_process(false)
	demo.set_physics_process(false)
	demo.camera.offset = Vector2.ZERO
	demo.camera.zoom = Vector2.ONE * 0.64
	demo.camera.position = Vector2(1910, -450)
	demo._landscape(false)
	await process_frame
	await process_frame
	(await _picture()).save_webp(file, true, 0.88)


func _film(cues: Array, cover: String, folder: String) -> void:
	# The demo plays them: [second, who, what, argument, label].
	demo.cues = cues.map(func(c): return [c[0], 0, c[1], c[2], ""])
	demo.length = INF
	demo.time = 0.0
	demo._cue = 0
	var frame := 0
	while demo.time < cues[-1][0]:
		# Closer than the demo: these two are small.
		var picture := (await _picture()).get_region(Rect2i(240, 190, 1728, 972))
		picture.resize(864, 486, Image.INTERPOLATE_LANCZOS)
		picture.save_png("%s/%04d.png" % [folder, frame])
		if frame == 75:
			picture.save_webp(cover, true, 0.85)
		frame += 1
		await process_frame
		await process_frame


func _picture() -> Image:
	await RenderingServer.frame_post_draw
	return view.get_texture().get_image()
