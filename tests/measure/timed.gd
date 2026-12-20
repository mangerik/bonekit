extends VectorCharacter
## The runtime of the addon with a clock around each of its parts. The clocks themselves cost a little, so the parts are
## for comparing with each other, and the whole is measured without them.

static var spent := {}

var _left := 0         ## when _physics_process was done; what comes until _after_animation is the AnimationTree


static func add(part: String, from: int) -> void:
	spent[part] = spent.get(part, 0) + Time.get_ticks_usec() - from


func _physics_process(dt: float) -> void:
	var t := Time.get_ticks_usec()
	super(dt)
	add("script before", t)
	_left = Time.get_ticks_usec()


func _move(dt: float) -> void:
	var t := Time.get_ticks_usec()
	super(dt)
	add("moving", t)


func _take_steps(dt: float, target: float, walk: float, run: float) -> void:
	var t := Time.get_ticks_usec()
	super(dt, target, walk, run)
	add("steps", t)


func _advance_layers(dt: float) -> void:
	var t := Time.get_ticks_usec()
	super(dt)
	add("one-shots", t)


func _hold_states() -> void:
	var t := Time.get_ticks_usec()
	super()
	add("one-shots", t)


func _show_effects(dt: float) -> void:
	var t := Time.get_ticks_usec()
	super(dt)
	add("effects", t)


func _send() -> void:
	var t := Time.get_ticks_usec()
	super()
	add("signals", t)


func _after_animation() -> void:
	var t := Time.get_ticks_usec()
	if _left:
		add("AnimationTree", _left)
		_left = 0
	super()
	add("script after", t)


func _step(leg: Dictionary) -> Array:
	var t := Time.get_ticks_usec()
	var out := super(leg)
	add("feet on their way", t)
	return out


func _apply_layers() -> void:
	var t := Time.get_ticks_usec()
	super()
	add("one-shots over the pose", t)


func _spring_chain(chain: Dictionary, moved: Vector2, dt: float) -> void:
	var t := Time.get_ticks_usec()
	super(chain, moved, dt)
	add("chains", t)


func _plant(path: NodePath, moved: float, dt: float) -> Transform2D:
	var t := Time.get_ticks_usec()
	var out := super(path, moved, dt)
	add("legs", t)
	return out


func _solve_leg(leg: Dictionary, foot: Transform2D) -> void:
	var t := Time.get_ticks_usec()
	super(leg, foot)
	add("legs", t)


func _pose_face() -> void:
	var t := Time.get_ticks_usec()
	super()
	add("face", t)
