@tool
extends EditorPlugin

var importer := preload("importer.gd").new()


func _enter_tree() -> void:
	add_import_plugin(importer)


func _exit_tree() -> void:
	remove_import_plugin(importer)
