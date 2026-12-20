extends VectorCharacter
## The runtime in GDScript as it was until 20 December 2026: a part that a clip shows or hides was switched twice in every
## tick, first to how it is at rest and then to what the clip wants. Only for tests/measure-tick.gd and tests/phone/.

func _switch(part: String, shown: bool) -> void:
	super(part, shown)
	for path: NodePath in shows[part].nodes:
		get_node(path).visible = shown
