extends SceneTree
## Makes docs/media/uji-lelembut.mp4 and its stills: the original beside ours, every move of ours, then the test scene.
##   godot --path godot --rendering-method gl_compatibility --always-on-top --fixed-fps 60 --disable-vsync -s demo/lelembut_film.gd
## Needs ffmpeg and the game's pictures in demo/lelembut_original/. Do not cover the window while it runs.
## The film and two of the stills show the game's own pictures, so git ignores them.

const SIZE := Vector2i(1920, 1080)
const CAPTION := Color("fff9e9")
const GOLD := Color("ffda6a")
## [second, what, label]
const CUES := [
	[0.0, "pair", "Asli dan versi vektor, berdampingan"],
	[2.2, "attack", "Dentang lonceng"],
	[2.9, "attack", ""],
	[3.9, "hurt", "Kena"],
	[4.8, "run", "Lari"],
	[6.4, "stop", ""],
	[7.1, "close", "Dilihat dari dekat"],
	[9.6, "far", "Kalah"],
	[9.8, "defeat", ""],
	[11.3, "revive", "Bangun"],
	[12.4, "alone", "Semua gerakan: diam"],
	[13.6, "walk", "Jalan"],
	[15.2, "run", "Lari"],
	[16.9, "stop", "Rem"],
	[17.8, "jump", "Lompat"],
	[19.0, "attack", "Serang: dentang lonceng"],
	[20.0, "run", ""],
	[20.6, "attack", "Serang sambil lari: keris"],
	[21.4, "jump", ""],
	[21.62, "attack", "Serang di udara: keris"],
	[22.4, "stop", ""],
	[23.2, "hurt", "Kena"],
	[24.1, "defeat", "Kalah"],
	[25.5, "revive", "Bangun"],
	[26.6, "menang", "Klip sendiri: menang"],
	[28.4, "game", "Kondisi game: potret 480×920, GL Compatibility"],
	[39.2, "free", "Main bebas: panggung dan keris"],
	[43.6, "end", ""],
]
const STILLS := {1.6: "uji-lelembut-banding", 20.8: "uji-lelembut-keris", 30.3: "uji-lelembut-game"}

## Stands in for the test scene where only the two characters are shown.
class Plain extends Node2D:
	const GROUND := 0.0
	var raka: VectorCharacter
	func _draw() -> void:
		var x := raka.position.x if raka else 0.0
		draw_rect(Rect2(x - 1500, -1500, 3000, 1500), Color("2b3f8f"))
		draw_rect(Rect2(x - 1500, -190, 3000, 190), Color("31499c"))
		draw_rect(Rect2(x - 1500, 0, 3000, 900), Color("6c63b8"))
		draw_rect(Rect2(x - 1500, 0, 3000, 3), Color("8d86d6"))
		for i in range(floori((x - 900) / 70.0), floori((x + 900) / 70.0)):
			var at := Vector2(i * 70.0 + 23.0 * sin(i * 5.3), 12 + 22.0 * absf(sin(i * 2.1)))
			draw_set_transform(at, 0, Vector2(1, 0.22))
			draw_circle(Vector2.ZERO, 11 + 6 * sin(i * 1.7), Color("554e9e"))
			draw_set_transform(Vector2.ZERO)
	func _process(_dt: float) -> void:
		queue_redraw()

var out: SubViewport
var film: SubViewport
var plain: Plain
var ghost: Node2D
var camera: Camera2D
var game: Node2D
var views: Array[SubViewport] = []
var near: Camera2D
var label: Label
var names: Array[Label] = []
var zoom := 3.6
var want := 3.6
var lift := 0.0
var pipe: Dictionary
var stills := STILLS.duplicate()
var free := 0                  ## steps of the short free play: two ledges, then down on the enemy


func _initialize() -> void:
	out = _view(root, SIZE, Vector2.ZERO)
	var back := ColorRect.new()
	back.color = Color("171732")
	back.size = SIZE
	out.add_child(back)
	film = _view(out, SIZE, Vector2.ZERO)
	var floor_body := StaticBody2D.new()
	var flat := CollisionShape2D.new()
	flat.shape = WorldBoundaryShape2D.new()
	floor_body.add_child(flat)
	film.add_child(floor_body)
	plain = Plain.new()
	film.add_child(plain)
	ghost = load("res://demo/lelembut_original.gd").new()
	film.add_child(ghost)
	plain.raka = load("res://characters/raka.bonekit").instantiate()
	film.add_child(plain.raka)
	plain.raka.move(0.0)
	plain.raka.position = Vector2.ZERO
	ghost.offset = Vector2(-215, 0)
	ghost.setup(plain, load("res://demo/lelembut_original/raka.png"), "res://demo/lelembut_original/runner.gd")
	camera = Camera2D.new()
	film.add_child(camera)
	label = _label(Vector2(0, 36), 46, GOLD)
	label.size.x = SIZE.x
	label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	for i in 2:
		var l := _label(Vector2([180, 980][i], 960), 40, CAPTION)
		l.size.x = 760
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		l.text = ["Asli (gambar game)", "Buatan tool (vektor)"][i]
		names.append(l)
	_shoot()


func _view(parent: Node, size: Vector2i, at: Vector2) -> SubViewport:
	var v := SubViewport.new()
	v.size = size
	v.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	parent.add_child(v)
	var shown := TextureRect.new()
	shown.texture = v.get_texture()
	shown.position = at
	shown.size = size
	if parent == root:
		shown.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		shown.set_anchors_preset(Control.PRESET_FULL_RECT)
	v.set_meta("shown", shown)
	parent.add_child(shown)
	return v


func _label(at: Vector2, size: int, tint: Color) -> Label:
	var l := Label.new()
	l.position = at
	l.add_theme_font_size_override("font_size", size)
	l.add_theme_color_override("font_color", tint)
	l.add_theme_color_override("font_outline_color", Color("171732"))
	l.add_theme_constant_override("outline_size", 14)
	out.add_child(l)
	return l


func _cue(what: String) -> void:
	var raka: VectorCharacter = plain.raka
	match what:
		"walk": raka.move(1.0)
		"run": raka.move(1.0, true)
		"stop": raka.move(0.0)
		"jump": raka.jump()
		"attack": raka.attack(true)
		"hurt": raka.hurt(Vector2(-60, 0))
		"defeat": raka.defeat()
		"revive": raka.revive()
		"menang": raka.play(&"menang")
		"close": want = 8.0
		"far": want = 3.6
		"alone":
			ghost.hide()
			for n in names:
				n.hide()
			want = 4.0
		"game": _open_game()
		"free":
			game.set_auto(false)
			game.foe.position.x = 880.0
			free = 1


## The test scene twice: as the phone shows it, and a closer look at the same moment.
func _open_game() -> void:
	(film.get_meta("shown") as TextureRect).hide()
	film.render_target_update_mode = SubViewport.UPDATE_DISABLED
	var phone := _view(out, Vector2i(563, 1080), Vector2(150, 0))
	phone.size_2d_override = Vector2i(480, 920)
	phone.size_2d_override_stretch = true
	game = load("res://demo/lelembut.tscn").instantiate()
	phone.add_child(game)
	game.set_auto(true)
	game.foe.position.x -= 160.0
	game.foe_life = 54.0
	var close := _view(out, Vector2i(960, 800), Vector2(820, 170))
	close.world_2d = phone.world_2d
	near = Camera2D.new()
	near.zoom = Vector2.ONE * 2.9
	close.add_child(near)
	var l := _label(Vector2(820, 980), 34, CAPTION)
	l.size.x = 960
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	l.text = "Saat yang sama, didekatkan"
	label.position.x = 340.0
	out.move_child(label, -1)


func _play_free() -> void:
	var raka: VectorCharacter = game.raka
	raka.move(1.0 if raka.position.x < 590.0 else 0.0, true)
	if free <= 3 and raka.grounded and raka.position.x > [160.0, 330.0, 492.0][free - 1]:
		raka.jump()
		free += 1
	elif free == 4 and not raka.grounded and raka.position.y > 400.0 and raka.velocity.y > 0.0:
		raka.attack()
		free += 1
	elif free == 5 and raka.state() == &"idle":
		raka.attack()


func _shoot() -> void:
	var cues := CUES.duplicate()
	var target := ProjectSettings.globalize_path("res://../docs/media/uji-lelembut.mp4")
	pipe = OS.execute_with_pipe("ffmpeg", ["-y", "-v", "error", "-f", "image2pipe", "-c:v", "mjpeg", "-r", "60", "-i", "-", "-vf", "scale=in_range=full:out_range=tv,format=yuv420p", "-color_range", "tv", "-c:v", "libx264",
		"-preset", "slow", "-b:v", "2450k", "-maxrate", "6000k", "-bufsize", "9000k", "-pix_fmt", "yuv420p", "-movflags", "+faststart", target])
	var frame := 0
	while true:
		var time := frame / 60.0
		while cues and time >= cues[0][0] - 0.001:
			var c: Array = cues.pop_front()
			if c[1] == "end":
				(pipe.stdio as FileAccess).close()
				while OS.is_process_running(pipe.pid):
					OS.delay_msec(100)
				quit()
				return
			_cue(c[1])
			if c[2]:
				label.text = c[2]
		if free:
			_play_free()
		await physics_frame
		await process_frame
		zoom = lerpf(zoom, want, 0.09)
		var raka: VectorCharacter = plain.raka
		var pair := ghost.visible
		camera.zoom = Vector2.ONE * zoom
		var apart := clampf((zoom - 3.6) / 4.4, 0.0, 1.0)      # close up the two stand nearer, so both faces fit
		ghost.offset.x = lerpf(-215.0, -122.0, apart)
		camera.position = Vector2(raka.position.x + (ghost.offset.x / 2.0 + 4.0 * apart if pair else 0.0), lerpf(-95.0, -108.0, apart) + minf(0.0, raka.position.y * 0.8))
		if near:
			near.position = game.raka.position + Vector2(62, -82) - Vector2(0, (game.raka.position.y - 537.0) * 0.15)
		await RenderingServer.frame_post_draw
		var im := out.get_texture().get_image()
		im.convert(Image.FORMAT_RGB8)
		(pipe.stdio as FileAccess).store_buffer(im.save_jpg_to_buffer(0.96))
		for at: float in stills.keys():
			if time >= at:
				im.save_png("res://../docs/media/%s.png" % stills[at])
				stills.erase(at)
		frame += 1
