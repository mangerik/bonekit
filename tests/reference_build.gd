extends "res://alat/build.gd"
## The builder with one switch more, for tests/reference.gd: with parts_apart every part stays a mesh of its own.

var parts_apart := false


## Does nothing here: tests/reference.gd calls the steps itself.
func _initialize() -> void:
	pass


## The builder keeps apart what some clip or [rest] shows and hides, so for this step every part is named there.
func _build_parts() -> void:
	var rest: Dictionary = data.rest
	if parts_apart:
		data.rest = rest.duplicate()
		for id in data.parts:
			data.rest[id + ".show"] = 1.0
	super()
	data.rest = rest
