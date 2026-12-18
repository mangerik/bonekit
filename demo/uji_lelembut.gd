extends Node2D
## Raka from the game Lelembut under that game's own conditions: 480x920 portrait view in a 408x782 window,
## stretch canvas_items with aspect keep, GL Compatibility, ground at y=537, and the game's sizes, speeds and timing.
##   godot --path . --rendering-method gl_compatibility demo/uji_lelembut.tscn
## Add `-- --duel` to let it play the game's loop by itself, `-- --ukur` to measure 30 s of that loop and quit;
## with `--tanpa` as well it measures the same without our character drawn.
## The game's own pictures are read from demo/asli_lelembut/ (not in git, see README); without them the scene
## still runs, with plain shapes for scenery and enemy and without the comparison.

const ORIGINALS := "res://demo/asli_lelembut/"
const VIEW := Vector2(480, 920)
const FIGHT_SIZE := 188.0      ## side of the original's square picture in a fight; 207 on the home screen
const HOME_SIZE := 207.0
const GROUND := 537.0
const FIELD := 648.0           ## the battlefield ends here, the bag panel begins
const CAST := 0.225            ## the thrown item lands this long after the bell starts to ring
const ENEMY_LIFE := 95.0
const CHEST := 740.0           ## from a won fight to the chest
const GOLD := Color("ffda6a")
const PAPER := Color("fff9e9")
const NIGHT := Color("171732")
const LEDGES := [[300.0, 452.0, 120.0], [455.0, 372.0, 130.0]]      ## x, y and width, in the practice field

var auto := false
var compare := false
var measuring := false
var life := 100.0
var foe: Area2D
var foe_life := ENEMY_LIFE
var foe_hurt := 9.0
var foe_age := 0.0
var foe_gone := 9.0
var foe_bites := 0.0
var shots: Array[Dictionary] = []
var numbers: Array[Dictionary] = []
var pictures := {}
var phase := "fight"           ## of the game's loop: fight, run, chest
var clock := 0.0
var won_at := 0.0
var chest_x := -9999.0
var bars: Array[float] = []
var ledges: Array[CollisionShape2D] = []
var frames: PackedFloat64Array = []
var drawing: PackedFloat64Array = []      ## ms of CPU per frame spent on drawing
var _last := 0

@onready var raka: VectorCharacter = $Raka
@onready var camera: Camera2D = $Camera
@onready var ghost: Node2D = $Original


func _ready() -> void:
	var args := OS.get_cmdline_user_args()
	if get_viewport() == get_tree().root:
		var w := get_window()
		w.content_scale_size = Vector2i(VIEW)
		w.content_scale_aspect = Window.CONTENT_SCALE_ASPECT_KEEP
		w.size = Vector2i(408, 782)
		RenderingServer.set_default_clear_color(NIGHT)
	for id in ["raka", "makhluk", "desa", "benda", "pusaka"]:
		if ResourceLoader.exists(ORIGINALS + id + ".png"):
			pictures[id] = load(ORIGINALS + id + ".png")
	ghost.setup(self, pictures.get("raka"), ORIGINALS + "runner.gd")
	for l in LEDGES:
		var body := StaticBody2D.new()
		var shape := CollisionShape2D.new()
		shape.shape = RectangleShape2D.new()
		shape.shape.size = Vector2(l[2], 12)
		shape.one_way_collision = true
		body.add_child(shape)
		body.position = Vector2(l[0], l[1] + 6)
		add_child(body)
		ledges.append(shape)
	foe = $Enemy
	# The way a game uses the character: it gives orders and listens, nothing else.
	raka.collision_layer = 2
	raka.hit_mask = 4
	raka.move(0.0)
	raka.attack_started.connect(_rang)
	raka.hit.connect(_struck)
	raka.defeat_finished.connect(func(): get_tree().create_timer(1.2).timeout.connect(raka.revive))
	raka.revived.connect(func(): life = 100.0)
	measuring = "--ukur" in args
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), measuring)
	raka.visible = not "--tanpa" in args
	_start_fight(raka.position.x)
	if measuring or "--duel" in args:
		set_auto(true)


func set_auto(on: bool) -> void:
	auto = on
	phase = "fight"
	chest_x = -9999.0
	raka.move(0.0)
	raka.position = Vector2(97, GROUND)
	camera.position.x = 240.0
	for l in ledges:
		l.set_deferred("disabled", on)
	_start_fight(raka.position.x)


func _start_fight(x: float) -> void:
	foe_life = ENEMY_LIFE
	foe_gone = 9.0
	foe_bites = 0.0
	foe.position = Vector2(x + (400.0 if auto else 700.0), GROUND)
	bars.clear()
	if auto:
		bars.assign([x + 80.0, x + 80.0 + CHEST])
	foe.get_node("Shape").set_deferred("disabled", false)
	foe.show()


# --- the player --------------------------------------------------------------

func _unhandled_key_input(event: InputEvent) -> void:
	if not event.is_pressed() or event.is_echo():
		return
	match (event as InputEventKey).physical_keycode:
		KEY_SPACE: raka.jump()
		KEY_X: raka.attack(true)      # the game rings again before the last ring is over
		KEY_C: bitten()
		KEY_V: raka.revive() if raka.down else raka.defeat()
		KEY_B: raka.play(&"menang")
		KEY_O: compare = not compare
		KEY_G: set_auto(not auto)
		KEY_H: raka.size = raka.built_size * (HOME_SIZE / FIGHT_SIZE if raka.size == raka.built_size else 1.0)
		KEY_2: Engine.time_scale = 3.0 - Engine.time_scale      # the game's 1x and 2x button


func bitten() -> void:
	life = maxf(0.0, life - 12.0)
	numbers.append({at = raka.position + Vector2(0, -150), text = "−12", age = 0.0, tint = Color("ff928a")})
	if life > 0.0:
		raka.hurt(Vector2(-60.0 * raka.facing(), 0.0))
	else:
		raka.defeat()


func _rang() -> void:
	if auto and phase == "fight":
		shots.append({age = 0.0, from = raka.position + Vector2(61, -78)})


func _struck(_what: Node2D) -> void:
	if not auto:
		raka.hit_stop(0.05)
		_hurt_foe(19.0)


func _hurt_foe(amount: float) -> void:
	if foe_gone < 5.0:
		return
	foe_life -= amount
	foe_hurt = 0.0
	numbers.append({at = foe.position + Vector2(0, -100), text = ("−%.1f" % amount).replace(".", ","), age = 0.0, tint = GOLD})
	if foe_life <= 0.0:
		foe_gone = 0.0
		won_at = clock
		foe.get_node("Shape").set_deferred("disabled", true)


# --- every tick --------------------------------------------------------------

func _physics_process(dt: float) -> void:
	clock += dt
	foe_hurt += dt
	foe_age += dt
	if foe_gone < 5.0:
		foe_gone += dt
	for s in shots.duplicate():
		s.age += dt
		if s.age >= CAST:
			shots.erase(s)
			_hurt_foe(13.5)
	for n in numbers.duplicate():
		n.age += dt
		if n.age > 0.7:
			numbers.erase(n)
	if auto:
		_game_loop()
	elif get_viewport() == get_tree().root:
		raka.move(Input.get_axis("ui_left", "ui_right"), Input.is_physical_key_pressed(KEY_SHIFT))
	_move_foe(dt)
	if measuring and clock > 32.0:
		_report()
	var want := raka.position.x + (143.0 if auto else 60.0 * raka.facing())
	camera.position.x = lerpf(camera.position.x, maxf(240.0, want), 1.0 - exp(-(9.0 if auto else 5.0) * dt))


## Hops closer, leaps at him on every third hop.
func _move_foe(dt: float) -> void:
	if foe_gone < 5.0:
		if foe_gone > 0.9 and not auto:
			_start_fight(raka.position.x - 100.0)
		return
	var gap := foe.position.x - raka.position.x
	if absf(gap) < 520.0 and absf(gap) > 112.0 and fmod(foe_age, 1.0) > 0.18:
		foe.position.x -= signf(gap) * 62.0 * dt
	if fmod(foe_age, 3.0) > 2.75 and absf(gap) < 125.0 and foe_bites <= 0.0 and raka.grounded and not raka.down and phase == "fight":
		foe_bites = 2.0
		bitten()
	foe_bites -= dt


## What the game does by itself: bells and thrown nails until the enemy falls, the leap over the bar,
## ten steps to the chest, one more ring of the bell, and the next wave.
func _game_loop() -> void:
	match phase:
		"fight":
			raka.move(0.0)
			raka.face_towards(1.0)
			if foe_gone < 5.0:
				if clock - won_at > 0.76:
					phase = "run"
					chest_x = raka.position.x + CHEST
			elif clock - won_at > 0.85 and absf(foe.position.x - raka.position.x) < 330.0:
				won_at = clock
				raka.attack(true)
		"run":
			var left := chest_x - raka.position.x
			raka.move(1.0 if left > 92.0 else 0.0, true)
			if bars and bars[0] - raka.position.x < 42.0 and left > CHEST - 80.0 and raka.grounded:
				raka.jump()
			if left <= 96.0 and raka.state() == &"idle" and raka.play(&"menang"):
				phase = "chest"
		"chest":
			if raka.state() == &"idle":
				chest_x = -9999.0
				phase = "fight"
				won_at = clock
				_start_fight(raka.position.x)


# --- pictures ----------------------------------------------------------------

func _process(_dt: float) -> void:
	ghost.visible = compare
	queue_redraw()
	$Panel/Draw.queue_redraw()
	$Front.queue_redraw()
	var now := Time.get_ticks_usec()
	if measuring and _last and clock > 2.0:
		frames.append((now - _last) / 1000.0)
		var view := get_viewport().get_viewport_rid()
		drawing.append(RenderingServer.viewport_get_measured_render_time_cpu(view) + RenderingServer.get_frame_setup_time_cpu())
	_last = now


func _report() -> void:
	measuring = false
	frames.sort()
	print("%s, window %s, %d frames: median %.1f ms, 99%% under %.1f ms, longest %.1f ms, over 33 ms: %d" % [
		RenderingServer.get_current_rendering_method(), get_window().size, frames.size(), frames[frames.size() / 2],
		frames[int(frames.size() * 0.99)], frames[-1], Array(frames).filter(func(f): return f > 33.0).size()])
	drawing.sort()
	print("  drawing on the CPU: median %.2f ms, 99%% under %.2f ms" % [drawing[drawing.size() / 2], drawing[int(drawing.size() * 0.99)]])
	get_tree().quit()


func _draw() -> void:
	var left := camera.get_screen_center_position().x - 240.0
	draw_rect(Rect2(left - 10, 0, 500, 920), NIGHT)
	if pictures.has("desa"):
		# The far bank follows more slowly than the ground under his feet, as in the game.
		var w := FIELD * 1.777
		var shift := left * 0.35
		for i in range(floori((left - shift) / w) - 1, floori((left - shift) / w) + 2):
			var r := Rect2(shift + i * w - 80.0, 0, w, FIELD)
			draw_texture_rect(pictures.desa, Rect2(r.position + Vector2(w, 0), Vector2(-w, FIELD)) if i % 2 else r, false)
	else:
		draw_rect(Rect2(left - 10, 400, 500, 248), Color("4a4a9a"))
	if not auto:
		for l in LEDGES:
			var r := Rect2(l[0] - l[2] / 2.0, l[1], l[2], 14)
			draw_rect(r.grow(3), Color("1c0e20"))
			draw_rect(r, Color("b5652f"))
			draw_rect(Rect2(r.position, Vector2(r.size.x, 5)), Color("f0a04a"))
			for x in [r.position.x + 12, r.end.x - 20]:
				draw_rect(Rect2(x - 3, l[1] + 17, 14, GROUND - l[1] - 14), Color("1c0e20"))
				draw_rect(Rect2(x, l[1] + 14, 8, GROUND - l[1] - 14), Color("8c4a2a"))
	for x in bars:
		_bar(x)
	if chest_x > 0.0:
		_glow(Vector2(chest_x, GROUND - 40), 85.0, Color(GOLD, 0.35))
		if pictures.has("pusaka"):
			draw_texture_rect_region(pictures.pusaka, Rect2(chest_x - 54, GROUND - 100, 108, 108), Rect2(941, 941, 312, 312))
		else:
			_chest(Vector2(chest_x, GROUND))
	_enemy()


## Two posts at different depths with a rope bound in red, like the marks along the game's village path.
func _bar(x: float) -> void:
	var a := Vector2(x - 17, GROUND - 89)
	var b := Vector2(x + 12, GROUND + 4)
	var from := a - Vector2(0, 38)
	var to := b - Vector2(0, 46)
	draw_line(from, to, Color("411e31"), 7.0, true)
	draw_line(from, to, Color("ffba59"), 3.0, true)
	for j in 7:
		var p := from.lerp(to, (j + 0.45) / 7.0)
		draw_line(p, p + Vector2(1, 5), Color("e44a42"), 4.0, true)
	for foot: Vector2 in [a, b]:
		var top := foot - Vector2(0, 51 if foot == a else 61)
		draw_line(foot, top, Color("21112c"), 16.0, true)
		draw_line(foot, top, Color("b46643"), 11.0, true)
		draw_line(foot - Vector2(3, 0), top - Vector2(3, 0), Color("ffb659"), 2.0, true)
		draw_circle(top, 8.0, Color("281527"))
		draw_circle(top, 5.0, Color("ffd68b"))
		for dy in [10.0, 17.0, 42.0]:
			draw_line(top + Vector2(-7, dy), top + Vector2(7, dy), Color("471c31"), 6.0, true)
			draw_line(top + Vector2(-7, dy), top + Vector2(7, dy), Color("f33d44"), 3.0, true)


func _chest(p: Vector2) -> void:
	var ink := Color("1c0e20")
	draw_rect(Rect2(p.x - 42, p.y - 62, 84, 64), ink)
	draw_rect(Rect2(p.x - 37, p.y - 32, 74, 29), Color("d63a30"))
	draw_rect(Rect2(p.x - 37, p.y - 57, 74, 21), Color("ee5540"))
	for x in [-37, 25]:
		draw_rect(Rect2(p.x + x, p.y - 57, 12, 54), GOLD)
	draw_rect(Rect2(p.x - 9, p.y - 42, 18, 18), ink)
	draw_rect(Rect2(p.x - 6, p.y - 39, 12, 12), GOLD)


func _glow(p: Vector2, r: float, c: Color) -> void:
	for i in 5:
		draw_circle(p, r * (1.0 - i * 0.18), Color(c, c.a * 0.22))


func _enemy() -> void:
	if foe_gone > 0.4 and foe_gone < 5.0:
		return
	var t := fmod(foe_age, 1.0)
	var leap := fmod(foe_age, 3.0) >= 2.5
	var u := (t - 0.5) * 2.0 if leap else clampf((t - 0.18) / 0.74, 0.0, 1.0)
	var hop := 4.0 * u * (1.0 - u) * (21.0 if leap else 8.0)
	var p := foe.position
	draw_set_transform(p, 0, Vector2(1, 0.19))
	draw_circle(Vector2.ZERO, 52, Color("020612ac"))
	draw_set_transform(Vector2.ZERO)
	if foe_hurt < 0.23:
		p.x += 7.0 * sin(PI * foe_hurt / 0.23)
	var tint := Color(1.85, 1.45, 1.25).lerp(Color.WHITE, clampf(foe_hurt / 0.135, 0.0, 1.0))
	if foe_gone < 5.0:
		tint.a = 1.0 - foe_gone / 0.4
		p += Vector2(90.0 * foe_gone, -40.0 * foe_gone)
	var box := Rect2(p - Vector2(84, 160 + hop), Vector2(168, 168))
	if pictures.has("makhluk"):
		var i := 3 if foe_hurt < 0.13 else (2 if leap else (1 if t < 0.13 else 0))
		var xs := [0, 313, 625, 925, 1254]
		draw_texture_rect_region(pictures.makhluk, box, Rect2(xs[i] + 1, 1, xs[i + 1] - xs[i] - 2, 314), tint)
	else:
		draw_rect(Rect2(p.x - 34, p.y - 130 - hop, 68, 130), Color("e6ddf5") * tint)
	if foe_gone < 5.0:
		return
	var bar := Rect2(p.x - 54, GROUND - 190, 108, 13)
	draw_rect(bar.grow(2), Color("171629"))
	draw_rect(Rect2(bar.position, Vector2(108.0 * maxf(0.0, foe_life) / ENEMY_LIFE, 13)), Color("ef343e"))


## In front of the character: flying nails and damage numbers.
func _on_front_draw() -> void:
	var f: Node2D = $Front
	var font := ThemeDB.fallback_font
	for s in shots:
		var u: float = clampf((s.age / CAST - 0.2) / 0.8, 0.0, 1.0)
		if u <= 0.0:
			continue
		var to := foe.position + Vector2(0, -72)
		var pts := PackedVector2Array()
		for j in 10:
			var v := maxf(0.0, u - 0.035 * j)
			pts.append((s.from as Vector2).lerp(to, v) - Vector2(0, 76.0 * v * (1.0 - v)))
		f.draw_polyline(pts, Color(GOLD, 0.25), 13.0, true)
		f.draw_polyline(pts, Color(GOLD, 0.84), 4.0, true)
		if pictures.has("benda"):
			f.draw_set_transform(pts[0], TAU * u + 0.82)
			f.draw_texture_rect_region(pictures.benda, Rect2(-26, -26, 52, 52), Rect2(1, 1, 311, 320))
			f.draw_set_transform(Vector2.ZERO)
	for n in numbers:
		var at: Vector2 = n.at - Vector2(40, 20.0 * n.age / 0.7)
		var c := Color(n.tint, 1.0 - smoothstep(0.45, 0.7, n.age))
		f.draw_string_outline(font, at, n.text, HORIZONTAL_ALIGNMENT_CENTER, 80, 22, 6, Color(NIGHT, c.a))
		f.draw_string(font, at, n.text, HORIZONTAL_ALIGNMENT_CENTER, 80, 22, c)


func _on_panel_draw() -> void:
	var d: Control = $Panel/Draw
	var font := ThemeDB.fallback_font
	d.draw_rect(Rect2(0, FIELD, 480, 920 - FIELD), Color("21182f"))
	d.draw_line(Vector2(0, FIELD), Vector2(480, FIELD), Color("9d6577"), 2.0)
	d.draw_rect(Rect2(12, FIELD - 66, 226, 52), Color("1c1c40f5"))
	d.draw_string(font, Vector2(24, FIELD - 46), "Raka", HORIZONTAL_ALIGNMENT_LEFT, -1, 16, PAPER)
	d.draw_string(font, Vector2(128, FIELD - 46), "%d/100" % life, HORIZONTAL_ALIGNMENT_RIGHT, 100, 16, PAPER)
	d.draw_rect(Rect2(22, FIELD - 38, 206, 14), Color("18132c"))
	d.draw_rect(Rect2(22, FIELD - 38, 2.06 * life, 14), Color("67ed47"))
	var y := FIELD + 34.0
	for line in ["← →  jalan     Shift  lari     Spasi  lompat", "X  dentang lonceng / keris     C  kena     V  kalah, bangun",
			"B  menang     H  ukuran beranda     2  kecepatan 2×", "O  bandingkan dengan gambar asli", "G  putar sendiri seperti di game"]:
		d.draw_string(font, Vector2(0, y), line, HORIZONTAL_ALIGNMENT_CENTER, 480, 15, Color("cedbf9"))
		y += 30.0
