extends Node2D
## Plays with a character and reads its file again whenever that changes, so `bonekit watch` shows at once.
##   godot --path <project> res://addons/bonekit/preview.tscn                        every character file of the project
##   godot --path <project> res://addons/bonekit/preview.tscn -- <file.bonekit>      one file, inside the project or not
## With --show after the --, the character plays all its moves by itself and the preview closes, for a recording:
##   godot --path <project> --write-movie moves.avi --fixed-fps 60 res://addons/bonekit/preview.tscn -- --show

const CharacterFile := preload("character_file.gd")
const KEYS := "arrows walk   Shift run   space jump   X attack   G block   T stun   C hurt   V fall, get up   B own moves   M reduced motion   Tab next"
const MASCOT_KEYS := "B its clips, one after the other   M reduced motion   Tab next"

var files: PackedStringArray = []
var shown := 0
var who: VectorCharacter
var _read_at := 0              ## when the file on screen was written
var _own := 0                  ## which of its own clips B plays next

@onready var camera := Camera2D.new()
@onready var text := Label.new()


func _ready() -> void:
	files = OS.get_cmdline_user_args()
	var show_moves := files.has("--show")
	files = PackedStringArray(Array(files).filter(func(a): return a != "--show"))
	if files.is_empty():
		files = _all_in("res://")
	var ground := StaticBody2D.new()
	ground.add_child(CollisionShape2D.new())
	ground.get_child(0).shape = WorldBoundaryShape2D.new()
	add_child(ground)
	add_child(camera)
	var layer := CanvasLayer.new()
	layer.add_child(text)
	add_child(layer)
	text.position = Vector2(16, 12)
	text.text = "There is no .bonekit file in this project. Build one into it with: bonekit build <folder> -o <project folder>"
	if show_moves:
		_show_moves()


func _all_in(folder: String) -> PackedStringArray:
	var found: PackedStringArray = []
	for file in DirAccess.get_files_at(folder):
		if file.get_extension() == "bonekit":
			found.append(folder.path_join(file))
	for sub in DirAccess.get_directories_at(folder):
		found.append_array(_all_in(folder.path_join(sub)))
	return found


func _process(_dt: float) -> void:
	if files.is_empty():
		return
	var written := FileAccess.get_modified_time(files[shown])
	# File times count whole seconds, so it waits for the second to end and misses no later change in it.
	if written != _read_at and Time.get_unix_time_from_system() >= written + 1:
		_read_at = written
		_show()
	if who:
		camera.position = Vector2(who.position.x, -0.5 * _height())
		camera.zoom = Vector2.ONE * 0.5 * get_viewport_rect().size.y / _height()
		queue_redraw()


func _show() -> void:
	var file := CharacterFile.new()
	var fresh: VectorCharacter = file.read(files[shown])
	if fresh == null:
		text.text = "%s %s" % [files[shown], file.error]
		return
	if who:
		fresh.position = who.position
		who.free()
	who = fresh
	add_child(who)
	text.text = "%s\n%s" % [files[shown].get_file(), MASCOT_KEYS if who.mascot else KEYS]


## Every move once, one after the other.
func _show_moves() -> void:
	while who == null:
		if files.is_empty() or text.text.begins_with(files[shown]):
			printerr("ERROR: ", text.text)
			get_tree().quit(1)
			return
		await get_tree().process_frame
	await _move("idle", who.move.bind(0.0), 1.5)
	if not who.mascot:
		await _show_game()
	for clip: StringName in who.own_clips():
		await _move(clip, who.play.bind(clip), 0.3)
	get_tree().quit()


## What only a character for a game has.
func _show_game() -> void:
	await _move("walk", who.move.bind(1.0), 2.0)
	await _move("run", who.move.bind(1.0, true), 2.0)
	await _move("brake", who.move.bind(0.0), 1.0)
	await _move("jump", who.jump, 1.0)
	await _move("attack", who.attack, 0.5)
	if who.actions.has("attack2"):
		await _chain()
	await _move("block", who.block, 1.0)
	await _move("a hit on the block", who.hurt, 0.5, [&"block"])
	who.block(false)
	await _move("stun", who.stun.bind(1.5), 1.6)
	await _move("hurt", who.hurt, 0.5)
	await _move("fall", who.defeat, 1.5)
	await _move("get up", who.revive, 0.5)


## The whole chain, as a player gets it who keeps pressing.
func _chain() -> void:
	var press := func(): who.attack()
	get_tree().physics_frame.connect(press)
	who.attack_started.connect(func():
		if not who.actions.has("attack%d" % (who.strike() + 1)):
			get_tree().physics_frame.disconnect(press))
	await _move("chain of attacks", who.attack, 0.5)


## Lasts at least `seconds`, and until the character is done or in one of the states of `rest`.
func _move(label: String, start: Callable, seconds: float, rest := [&"idle", &"walk", &"run", &"defeated", &"block"]) -> void:
	print("%5.1f  %s" % [Engine.get_physics_frames() / float(Engine.physics_ticks_per_second), label])
	text.text = label
	start.call()
	await get_tree().create_timer(seconds).timeout
	while not who.state() in rest:
		await get_tree().process_frame


func _height() -> float:
	return who.get_node("Shape").shape.size.y


func _draw() -> void:
	if who:
		var half := get_viewport_rect().size / camera.zoom
		draw_rect(Rect2(who.position.x - half.x, 0, 2.0 * half.x, half.y), Color(0.3, 0.34, 0.4))
		# Marks on the ground show how fast it moves.
		var step := 0.5 * _height()
		for i in range(floori((who.position.x - half.x) / step), ceili((who.position.x + half.x) / step)):
			draw_rect(Rect2(i * step, 0.0, 0.04 * step, 0.1 * step), Color(0.5, 0.55, 0.62))


func _unhandled_key_input(event: InputEvent) -> void:
	if who == null or event.is_echo():
		return
	if (event as InputEventKey).physical_keycode == KEY_G:
		who.block(event.is_pressed())
	if not event.is_pressed():
		return
	match (event as InputEventKey).physical_keycode:
		KEY_TAB:
			shown = (shown + 1) % files.size()
			_read_at = 0
		KEY_M: VectorCharacter.reduced_motion_everywhere = not VectorCharacter.reduced_motion_everywhere
		KEY_C: who.hurt(Vector2(-260.0 * who.facing(), 0.0))
		KEY_T: who.stun()
		KEY_V: who.revive() if who.down else who.defeat()
		KEY_B:
			var own := who.own_clips()
			if own:
				who.play(own[_own % own.size()])
				_own += 1
