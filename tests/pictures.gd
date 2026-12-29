extends "runtime.gd"
## Paints every clip of every character at four moments, one row each, for the comparison with the editor and with the
## player for web pages: <character>-godot.png. For the player also the moments of tests/moments.json, which show what
## only a game has, and last the dust, <character>-game.png.
## With "compare <folder> <folder>" it compares the moments of a game from two runs, see tests/core.sh.
##   godot --path godot --rendering-method gl_compatibility --fixed-fps 60 -s ../tests/pictures.gd -- <folder> <character.bonekit> ...

## The moments of a game as both runtimes paint them: how far a colour may be off, and in how many of a million pixels.
const OFF := 24
const MANY := 20.0
const BIG := Vector2i(540, 460)
## Where the dust is painted: x and y in px from the character, and the scale of its picture. As in tests/player/check.js.
const PUFFS := [[-120.0, -60.0, 0.3], [-40.0, -90.0, 0.7], [60.0, -60.0, 1.1]]


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	await process_frame
	if args[0] == "compare":
		code = 0 if _same_pictures(args[1], args[2]) else 1
		return
	for path in args.slice(1):
		var file := CharacterFile.new()
		who = file.read(path)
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
				if OS.get_environment("BONEKIT_RUNTIME") == "rust":
					continue     # this reaches into the runtime in GDScript; the moments of a game are for both
				_pose(who, clips[i], player.get_animation(clips[i]).length * j / 3.0)
				await process_frame
				await RenderingServer.frame_post_draw
				var shot := view.get_texture().get_image()
				shot.convert(Image.FORMAT_RGBA8)
				sheet.blit_rect(shot, Rect2i(Vector2i.ZERO, BIG), Vector2i(BIG.x * j, BIG.y * i))
		sheet.save_png("%s/%s-godot.png" % [args[0], path.get_file().get_basename()])
		who.free()
		if path.get_file() != "_fades.bonekit":     # a mascot, which has no game
			await _game(view, path, fit, box, args[0])
		view.free()
	code = 0


## Plays the moments on a floor. The view goes along with the character, whose size and place in it are those of the sheet.
func _game(view: SubViewport, path: String, fit: float, box: Rect2, folder: String) -> void:
	var moments: Array = JSON.parse_string(FileAccess.get_file_as_string("res://../tests/moments.json"))
	var shots: Array[Image] = []
	var shoot := func() -> void:
		var middle := Vector2(BIG.x * 0.47 - box.get_center().x * fit, BIG.y * 0.93)
		# The paper stands in the world, so it is put under the view again.
		view.canvas_transform = Transform2D(0.0, Vector2(fit, fit), 0.0, middle - who.position * fit)
		(view.get_child(0) as Control).position = -view.canvas_transform.origin / fit - Vector2(BIG)
		(view.get_child(0) as Control).size = Vector2(BIG) * (1.0 / fit + 2.0)
		stage.process_mode = Node.PROCESS_MODE_DISABLED
		await process_frame
		await RenderingServer.frame_post_draw
		var shot := view.get_texture().get_image()
		shot.convert(Image.FORMAT_RGBA8)
		shots.append(shot)
		# Goes on at the beginning of a tick, as it stopped.
		await physics_frame
		stage.process_mode = Node.PROCESS_MODE_INHERIT
	for m: Dictionary in moments:
		await physics_frame
		stage = Node2D.new()
		view.add_child(stage)
		_ground("flat")
		who = CharacterFile.new().read(path)
		who.collision_mask = 2
		who.safe_margin = 0.001
		who.player_input = false
		who.disable_mode = CollisionObject2D.DISABLE_MODE_KEEP_ACTIVE
		# Its puffs fly by chance. They are compared by themselves.
		for id in ["Dust", "Trail"]:
			(who.get_node(id) as Node2D).visible = false
		stage.add_child(who)
		for t in range(1, int(m.ticks) + 1):
			for order: Array in m.orders:
				if int(order[0]) == t:
					_order("do", order.slice(1))
			if m.has("touch") and t >= m.touch[0] and t <= m.touch[1]:
				_order("do", ["touch", "post", float(m.touch[2])])
			await physics_frame
			if t in Array(m.looks).map(func(n): return int(n)):
				await shoot.call()
		if m == moments[-1]:
			var dust: CPUParticles2D = who.get_node("Dust")
			who.get_node("Rig").visible = false
			who.get_node("Shadow").visible = false
			for puff: Array in PUFFS:
				var one := Sprite2D.new()
				one.texture = dust.texture
				one.texture_filter = dust.texture_filter
				one.position = who.position + Vector2(puff[0], puff[1])
				one.scale = Vector2.ONE * puff[2] / 4.0
				stage.add_child(one)
			# Light puffs show on dark paper only.
			(view.get_child(0) as ColorRect).color = Color("4a2c42")
			await shoot.call()
		stage.free()
	var rows := ceili(shots.size() / 4.0)
	var sheet := Image.create(BIG.x * 4, BIG.y * rows, false, Image.FORMAT_RGBA8)
	for i in shots.size():
		sheet.blit_rect(shots[i], Rect2i(Vector2i.ZERO, BIG), Vector2i(BIG.x * (i % 4), BIG.y * (i / 4)))
	sheet.save_png("%s/%s-game.png" % [folder, path.get_file().get_basename()])


func _same_pictures(old: String, new: String) -> bool:
	var ok := true
	for file in DirAccess.get_files_at(old):
		if not file.ends_with("-game.png"):
			continue
		var a := Image.load_from_file(old + "/" + file)
		var b := Image.load_from_file(new + "/" + file)
		if b == null or a.get_size() != b.get_size():
			print("FAIL  %s has another size" % file)
			ok = false
			continue
		var x := a.get_data()
		var y := b.get_data()
		var most := 0
		var off := 0
		for i in range(0, x.size(), 4):
			var gap := maxi(absi(x[i] - y[i]), maxi(absi(x[i + 1] - y[i + 1]), absi(x[i + 2] - y[i + 2])))
			most = maxi(most, gap)
			off += int(gap > OFF)
		var part := off * 4e6 / x.size()
		var fine := part <= MANY
		print("%s  %s: %.1f of a million pixels are off by more than %d of 255, the most by %d" % ["ok  " if fine else "FAIL", file, part, OFF, most])
		ok = ok and fine
	return ok
