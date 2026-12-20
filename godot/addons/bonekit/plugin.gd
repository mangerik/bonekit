@tool
extends EditorPlugin

const RUNTIME := "bonekit/runtime"     ## which runtime plays the characters, see runtime/vector_character.gd

var importer := preload("importer.gd").new()
var _written := {}             ## character file -> when it was written


func _enter_tree() -> void:
	add_import_plugin(importer)
	if not ProjectSettings.has_setting(RUNTIME):
		ProjectSettings.set_setting(RUNTIME, "auto")
	ProjectSettings.set_initial_value(RUNTIME, "auto")     # so it is only written down when somebody changes it
	ProjectSettings.set_as_basic(RUNTIME, true)
	ProjectSettings.add_property_info({name = RUNTIME, type = TYPE_STRING, hint = PROPERTY_HINT_ENUM, hint_string = "auto,gdscript,rust"})
	# Godot itself looks for changed files only when its window comes to the front.
	var clock := Timer.new()
	clock.autostart = true
	clock.timeout.connect(_import_changed)
	add_child(clock)


func _exit_tree() -> void:
	remove_import_plugin(importer)


func _import_changed() -> void:
	var files := EditorInterface.get_resource_filesystem()
	if files.is_scanning():
		return
	var changed: PackedStringArray = []
	for path in _character_files(files.get_filesystem()):
		var time := FileAccess.get_modified_time(path)
		# File times count whole seconds, so it waits for the second to end and misses no later change in it.
		if Time.get_unix_time_from_system() < time + 1:
			continue
		if time != _written.get(path, time):
			changed.append(path)
		_written[path] = time
	if changed:
		files.reimport_files(changed)


func _character_files(folder: EditorFileSystemDirectory) -> PackedStringArray:
	var found: PackedStringArray = []
	for i in folder.get_file_count():
		if folder.get_file(i).get_extension() == "bonekit":
			found.append(folder.get_file_path(i))
	for i in folder.get_subdir_count():
		found.append_array(_character_files(folder.get_subdir(i)))
	return found
