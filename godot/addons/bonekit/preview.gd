extends Node2D
## Plays with a character and reads its file again whenever that changes, so `bonekit watch` shows at once.
##   godot --path <project> res://addons/bonekit/preview.tscn                        every character file of the project
##   godot --path <project> res://addons/bonekit/preview.tscn -- <file.bonekit>      one file, inside the project or not

const CharacterFile := preload("character_file.gd")
const KEYS := "arrows walk   Shift run   space jump   X attack   C hurt   V fall, get up   B own moves   Tab next"

var files: PackedStringArray = []
var shown := 0
var who: VectorCharacter
var _read_at := 0              ## when the file on screen was written
var _own := 0                  ## which of its own clips B plays next

@onready var camera := Camera2D.new()
@onready var text := Label.new()


func _ready() -> void:
	files = OS.get_cmdline_user_args()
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
	text.text = "%s\n%s" % [files[shown].get_file(), KEYS]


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
	if who == null or not event.is_pressed() or event.is_echo():
		return
	match (event as InputEventKey).physical_keycode:
		KEY_TAB:
			shown = (shown + 1) % files.size()
			_read_at = 0
		KEY_C: who.hurt(Vector2(-260.0 * who.facing(), 0.0))
		KEY_V: who.revive() if who.down else who.defeat()
		KEY_B:
			var own := who.actions.keys().filter(func(c): return not c in [&"attack", &"attack_run", &"attack_air", &"hurt", &"defeated", &"get_up"])
			if own:
				who.play(own[_own % own.size()])
				_own += 1
