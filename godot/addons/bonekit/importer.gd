@tool
extends EditorImportPlugin
## Makes every .bonekit file in the project usable as a scene.

const CharacterFile := preload("character_file.gd")


func _get_importer_name() -> String:
	return "bonekit.character"


func _get_visible_name() -> String:
	return "Bonekit character"


func _get_recognized_extensions() -> PackedStringArray:
	return ["bonekit"]


func _get_save_extension() -> String:
	return "scn"


func _get_resource_type() -> String:
	return "PackedScene"


## One more whenever a character is put together in another way. Godot 4.7.2 does not import a file again for that alone,
## only once the file or its cache has changed, so the runtime has to go on with scenes from an older import.
func _get_format_version() -> int:
	return 4


func _get_priority() -> float:
	return 1.0


func _get_import_order() -> int:
	return IMPORT_ORDER_SCENE


func _get_preset_count() -> int:
	return 0


func _get_import_options(_path: String, _preset: int) -> Array[Dictionary]:
	return []


func _can_import_threaded() -> bool:
	return false


func _import(source: String, save_path: String, _options: Dictionary, _variants: Array[String], _files: Array[String]) -> Error:
	var file := CharacterFile.new()
	var character: Node = file.read(source)
	if character == null:
		push_error("%s: %s" % [source, file.error])
		return ERR_FILE_CORRUPT
	var scene := PackedScene.new()
	var result := scene.pack(character)
	character.free()
	if result != OK:
		return result
	return ResourceSaver.save(scene, "%s.%s" % [save_path, _get_save_extension()], ResourceSaver.FLAG_COMPRESS)
