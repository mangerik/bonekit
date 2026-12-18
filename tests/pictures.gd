extends "reference.gd"
## Paints every clip of every character at four moments, one row each, for the comparison with the editor.
##   godot --path godot --rendering-method gl_compatibility -s ../tests/pictures.gd -- <folder> <character.bonekit> ...

const CharacterFile := preload("res://addons/bonekit/character_file.gd")
const BIG := Vector2i(540, 460)


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	await process_frame
	for path in args.slice(1):
		var file := CharacterFile.new()
		var who: VectorCharacter = file.read(path)
		var view := SubViewport.new()
		view.size = BIG
		view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
		root.add_child(view)
		var paper := ColorRect.new()
		paper.color = Color("e9eef2")
		paper.size = BIG
		view.add_child(paper)
		view.add_child(who)
		who.process_mode = Node.PROCESS_MODE_DISABLED
		var player: AnimationPlayer = who.get_node("AnimationPlayer")
		var clips := _sorted(player.get_animation_list())
		var box := Rect2()
		for poly: Polygon2D in file.skins.values():
			for p in poly.polygon:
				box = box.expand(p * who.size)
		var fit := minf(BIG.x * 0.66 / box.size.x, BIG.y * 0.66 / box.size.y)
		who.scale = Vector2.ONE * fit
		who.position = Vector2(BIG.x * 0.47 - box.get_center().x * fit, BIG.y * 0.93)
		var sheet := Image.create(BIG.x * 4, BIG.y * clips.size(), false, Image.FORMAT_RGBA8)
		for i in clips.size():
			for j in 4:
				_pose(who, clips[i], player.get_animation(clips[i]).length * j / 3.0)
				await process_frame
				await RenderingServer.frame_post_draw
				var shot := view.get_texture().get_image()
				shot.convert(Image.FORMAT_RGBA8)
				sheet.blit_rect(shot, Rect2i(Vector2i.ZERO, BIG), Vector2i(BIG.x * j, BIG.y * i))
		sheet.save_png("%s/%s-godot.png" % [args[0], path.get_file().get_basename()])
		view.free()
	code = 0
