extends Node2D
## The original Raka of Lelembut beside ours, for comparison: the game's picture sheet with the game's own timing,
## and the game's own runner script for running and leaping. Does nothing without the copies in demo/lelembut_original/.

const SIZE := 188.0
const CAPTION := "asli"

## What the game's runner script asks of the route it is given.
class Route:
	var TAKEOFF := 0.56
	var LAND := 1.0
	var STEP := 0.2
	var STOP := 1.0e9
	var time := 0.0
	var height := 0.0
	func ground(_t): return Vector2.ZERO
	func jump(): return height

var offset := Vector2(-150, 0)
var fixed := false             ## stays where it is put instead of keeping beside ours
var show_frame := -1           ## one picture of the sheet, for stills
var _stage: Node2D
var _sheet: Texture2D
var _runner: RefCounted
var _route := Route.new()
var _time := 0.0
var _attack := 9.0
var _hurt := 9.0


func setup(stage: Node2D, sheet: Texture2D, runner: String) -> void:
	_stage = stage
	_sheet = sheet
	texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
	if sheet and ResourceLoader.exists(runner):
		_runner = load(runner).new()
	stage.raka.attack_started.connect(func(): _attack = 0.0)


func _physics_process(dt: float) -> void:
	_time += dt
	_attack += dt
	_hurt = _hurt + dt if _stage.raka.state() == &"hurt" else -dt
	_route.time = _route.time + dt if _stage.raka.state() == &"run" and _route.time > _route.LAND else _route.LAND + 0.5
	if not fixed:
		position = Vector2(_stage.raka.position.x + offset.x * _stage.raka.facing(), _stage.GROUND)
	queue_redraw()


func _draw() -> void:
	if not _sheet:
		return
	var raka: VectorCharacter = _stage.raka
	draw_set_transform(Vector2.ZERO, 0, Vector2(1, 0.19))
	draw_circle(Vector2.ZERO, SIZE * 0.32, Color("020612ac"))
	draw_set_transform(Vector2.ZERO)
	var now := raka.state()
	if _runner and show_frame < 0 and now in [&"run", &"air", &"walk"]:
		_route.height = clampf((_stage.GROUND - raka.position.y) / 113.0, 0.0, 1.0)
		if now == &"air":
			_route.time = _route.TAKEOFF + 0.3
		_runner.paint(self, _route)
		return
	var i := 0
	var x := 0.0
	var cycle := fmod(_time, 3.6)
	i = 2 if cycle > 3.47 else (1 if cycle > 0.83 and cycle < 1.77 else (3 if cycle >= 1.77 else 0))
	if raka.down:
		i = 10
	elif now == &"hurt":
		i = [8, 9, 10, 11][mini(3, int(_hurt / 0.085))]
		x = -10.0 * sin(PI * minf(_hurt, 0.34) / 0.34)
	elif _attack < 0.325:
		i = [0, 5, 6, 6, 7][mini(4, int(_attack / 0.065))]
		x = -5.0 * sin(PI * minf(1.0, _attack / 0.072)) + 15.0 * sin(PI * clampf((_attack - 0.062) / 0.263, 0.0, 1.0))
	if show_frame >= 0:
		i = show_frame
	draw_texture_rect_region(_sheet, Rect2(x - 0.5 * SIZE, -0.93 * SIZE, SIZE, SIZE), Rect2(i % 4 * 362 + 1, i / 4 * 362 + 1, 360, 360))
