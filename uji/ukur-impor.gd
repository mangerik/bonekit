extends SceneTree
## Times how long Godot needs to import and to load characters. Prints the median of RUNS in ms.
##   godot --path . --rendering-method gl_compatibility -s uji/ukur-impor.gd -- <.bonekit or .scn in res://> ...

const RUNS := 20


func _initialize() -> void:
	await process_frame
	for path in OS.get_cmdline_user_args():
		var line := path.get_file()
		if path.ends_with(".bonekit"):
			line += "  import %.0f" % _median(_import.bind(path))
		line += "  load %.1f  instantiate %.1f" % [_median(_load.bind(path)), _median(_place.bind(load(path)))]
		print(line)
	quit()


func _median(step: Callable) -> float:
	var times := []
	for i in RUNS:
		var start := Time.get_ticks_usec()
		step.call()
		times.append((Time.get_ticks_usec() - start) / 1000.0)
	times.sort()
	return (times[RUNS / 2 - 1] + times[RUNS / 2]) / 2.0


## What addons/bonekit/importer.gd does with a file.
func _import(path: String) -> void:
	var character: Node = load("res://addons/bonekit/character_file.gd").new().read(path)
	var scene := PackedScene.new()
	scene.pack(character)
	character.free()
	ResourceSaver.save(scene, "user://ukur-impor.scn", ResourceSaver.FLAG_COMPRESS)


func _load(path: String) -> void:
	ResourceLoader.load(path, "", ResourceLoader.CACHE_MODE_IGNORE_DEEP)


func _place(scene: PackedScene) -> void:
	var character := scene.instantiate()
	root.add_child(character)
	character.free()
