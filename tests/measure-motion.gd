extends SceneTree
## Times what a character costs the processor per tick, with and without reduced motion. Nothing is drawn.
##   godot --headless --path godot --fixed-fps 60 -s ../tests/measure-motion.gd
## Ten copies of each character stand, walk, attack and run. Both ways take turns, and the median of the rounds counts.

const COPIES := 10
const ROUNDS := 5


func _initialize() -> void:
	for file in ResourceLoader.list_directory("res://characters"):
		var scene: PackedScene = load("res://characters/" + file)
		VectorCharacter.reduced_motion_everywhere = false
		var first: VectorCharacter = scene.instantiate()
		root.add_child(first)
		await physics_frame
		first.reduced_motion = true
		var start := Time.get_ticks_usec()
		first._physics_process(1.0 / 60.0)
		var making := (Time.get_ticks_usec() - start) / 1000.0
		first.free()
		var times := {false: [], true: []}
		for i in ROUNDS:
			for calm: bool in times:
				times[calm].append(await _round(scene, calm))
		for calm: bool in times:
			times[calm].sort()
		var full: float = times[false][ROUNDS / 2]
		var less: float = times[true][ROUNDS / 2]
		print("%-18s %.3f ms per tick, with reduced motion %.3f ms (%+.0f%%). First switch %.1f ms" % [file, full, less, 100.0 * (less / full - 1.0), making])
	quit()


## Milliseconds per character and tick.
func _round(scene: PackedScene, calm: bool) -> float:
	VectorCharacter.reduced_motion_everywhere = calm
	var stage := Node2D.new()
	root.add_child(stage)
	var ground := StaticBody2D.new()
	ground.add_child(CollisionShape2D.new())
	ground.get_child(0).shape = WorldBoundaryShape2D.new()
	stage.add_child(ground)
	var cast: Array[VectorCharacter] = []
	for i in COPIES:
		cast.append(scene.instantiate())
		cast[i].collision_layer = 0
		stage.add_child(cast[i])
		cast[i].move(0.0)
	for i in 60:
		await physics_frame
	var start := Time.get_ticks_usec()
	for i in 600:
		for c in cast:
			match i:
				150: c.move(1.0)
				300, 450: c.attack()
				400: c.move(1.0, true)
		await physics_frame
	var took := (Time.get_ticks_usec() - start) / 1000.0 / 600.0 / COPIES
	stage.free()
	return took
