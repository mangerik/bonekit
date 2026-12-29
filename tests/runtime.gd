extends "reference.gd"
## Writes down what the characters do in a game, tick by tick, for every other runtime to be held against. The layout of
## the files is described in docs/runtime-spec.md. Run tests/runtime.sh, which runs this.
##   godot --headless --path godot --fixed-fps 60 -s ../tests/runtime.gd -- write <folder> <character.bonekit> ...
##   godot --headless --path godot -s ../tests/runtime.gd -- compare <folder> <folder>
## With "fault" in place of "write" one number of the runtime is wrong by 2 percent, which comparing has to notice.

const CharacterFile := preload("res://addons/bonekit/character_file.gd")
const TICK := 1.0 / 60.0
const EVERY := 31              ## ticks between two looks, and one more right after each change of state
const NEAR := 0.001            ## px within which the world did what the rule of the specification says
const SETTLED := 8             ## ticks without such a bone before a look, see _steady()
const LADDER := ["kirana", "naga"]
const SIGNALS := ["attack_started", "hit_started", "hit_ended", "attack_finished", "hurt_finished", "blocked", "stun_finished",
	"defeat_finished", "revived", "landed"]

var who: VectorCharacter
var stage: Node2D
var out: PackedStringArray
var tick := 0
var early: PackedStringArray   ## what came before the tick: orders, and the signals they sent at once
var late: PackedStringArray    ## what the tick itself sent
var inside := false
var answers := {}              ## signal -> the order a game gives while it is told of it, once
var before: Array              ## place, speed and floor after the last tick, as a reader of the file has them
var known := ""
var blocked := false           ## something stands in the way: what was asked for and what came of it then differ in secret
var wrong := false
var changed := -1              ## the tick of a look right after a change of state
var due := false               ## a look is due, and waits for a steady moment
var steady := 0                ## ticks without a bone that _steady() warns of


func _process(_dt: float) -> bool:
	if code < 0 and Engine.get_process_frames() < 200000:
		return false
	quit(absi(code))
	return true


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	await process_frame
	if args[0] == "compare":
		code = 0 if _alike(args[1], args[2]) else 1
		return
	wrong = args[0] == "fault"
	DirAccess.make_dir_recursive_absolute(args[1])
	for path in args.slice(2):
		var id := path.get_file().get_basename()
		out = ["# Written by tests/runtime.sh from %s, see docs/runtime-spec.md" % path.get_file()]
		var made: CharacterBody2D = CharacterFile.new().read(path)
		var scene := PackedScene.new()
		scene.pack(made)
		for s: Dictionary in _scenes(made, id):
			await _play(scene, s)
		made.free()
		_store("%s/%s.txt" % [args[1], id], out)
	code = 0


# --- the scenes --------------------------------------------------------------

## Every scene starts with a new character at 0 0. `orders` are [tick, order, arguments ...]: what a game calls before that tick.
func _scenes(c: VectorCharacter, id: String) -> Array:
	var long := func(clip: String) -> int: return ceili((c.get_node("AnimationPlayer") as AnimationPlayer).get_animation(clip).length * 60.0)
	var own := c.own_clips()
	if c.fades:
		return _fade_scenes(c, own, long)
	if c.mascot:
		return _mascot_scenes(c, own, long)
	var run := func(part: float) -> float: return part * c.walk_speed / c.run_speed     # this part of the walk, asked for as a run
	var hit: Array = c.actions.attack.active
	var during := floori(hit[0] * 60.0) + 12     # inside the active part of an attack asked for at tick 10
	var reach: float = c.actions.attack.hit.end.x * c.size
	var list := [
		{name = "stand", ticks = 320, orders = []},
		{name = "pace", ticks = 820, orders = [[5, "move", 0.5], [80, "move", 1.0], [160, "move", run.call(1.6), "run"], [230, "move", 1.0, "run"],
			[330, "move", 0.0], [420, "move", 1.0, "run"], [500, "move", -1.0, "run"], [600, "move", -1.0], [690, "move", 1.0], [760, "move", 0.0]]},
		{name = "jump standing", ticks = 260, orders = [[10, "jump"], [40, "jump"], [60, "move", 1.0], [70, "move", 0.0]]},
		{name = "jump moving", ticks = 420, orders = [[5, "move", 1.0], [60, "jump"], [150, "move", 1.0, "run"], [230, "jump"], [250, "move", -1.0, "run"]]},
		{name = "jump again", ticks = 260, orders = [[5, "move", 0.5], [40, "jump"]], again = "jump"},
		{name = "edge", ticks = 260, ground = "edge", orders = [[5, "move", 1.0]]},
		{name = "edge standing", ticks = 120, ground = "edge", orders = [[30, "place", 420.0, 0.0]]},
		{name = "wall", ticks = 200, ground = "wall", orders = [[5, "move", 1.0, "run"], [120, "move", -1.0]]},
		{name = "attack", ticks = 420, orders = [[10, "attack"], [13, "attack"], [100, "move", 1.0], [130, "attack"], [220, "move", 1.0, "run"],
			[280, "attack"], [290, "attack", "again"], [360, "move", 0.0]]},
		{name = "attack in the air", ticks = 200, orders = [[10, "jump"], [35, "attack"], [40, "attack"], [80, "attack", "again"]]},
		{name = "chain", ticks = 260, orders = range(10, 150, 5).map(func(t): return [t, "attack"])},
		{name = "chain broken", ticks = 220, orders = [[10, "attack"], [during, "attack"], [during + 3, "hurt", 0.0, 0.0], [110, "attack"], [110 + during, "attack"], [112 + during, "jump"]]},
		{name = "hit", ticks = 160, orders = [[10, "attack"], [12, "touch", "early", reach], [during, "touch", "a", reach], [during + 1, "touch", "a", reach],
			[during + 2, "touch", "b", 0.3 * reach]], answers = {"hit" = ["hit_stop", 0.07]}},
		{name = "answer", ticks = 160, orders = [[10, "attack"], [during, "attack"]], answers = {"attack_finished" = ["hurt", 0.0, 0.0], "hurt_finished" = ["attack"]}},
		{name = "block", ticks = 460, orders = [[5, "block"], [40, "hurt", -300.0, -100.0], [70, "hurt", 0.0, 0.0], [100, "move", 1.0, "run"], [160, "attack"],
			[240, "play", own[0] if own else "wave"], [260, "move", 0.5], [290, "jump"], [340, "move", 0.0], [390, "hurt", 300.0, 0.0], [450, "block", "off"]]},
		{name = "stun", ticks = 420, orders = [[10, "attack"], [14, "stun", 0.8], [24, "stun", 0.1], [30, "attack"], [120, "move", 1.0], [160, "block"], [170, "stun", 1.2],
			[190, "hurt", -150.0, 0.0], [300, "block", "off"], [320, "jump"], [340, "stun", 0.4]]},
		{name = "hurt", ticks = 260, orders = [[10, "hurt", -300.0, -200.0], [25, "hurt", 0.0, 0.0], [100, "move", 1.0, "run"], [160, "hurt", 400.0, 0.0], [215, "jump"], [235, "hurt", 0.0, -300.0]]},
		{name = "defeat", ticks = 520, orders = [[5, "move", 1.0], [60, "defeat"], [70, "hurt", 100.0, 0.0], [71, "attack"], [72, "stun", 1.0], [73, "jump"], [200, "revive"],
			[210, "revive"], [215, "attack"], [330, "move", 0.0], [340, "jump"], [355, "defeat"], [480, "revive"]]},
		{name = "left", ticks = 520, orders = [[5, "face", -1.0], [30, "attack"], [100, "move", -1.0], [160, "attack"], [220, "move", 0.0], [250, "block"], [280, "hurt", 300.0, 0.0],
			[300, "hurt", -300.0, 0.0], [350, "block", "off"], [360, "move", 1.0], [420, "move", -1.0, "run"], [470, "jump"]]},
		{name = "jump called off", ticks = 260, orders = [[10, "jump"], [14, "hurt", 0.0, 0.0], [70, "move", 1.0], [130, "jump"], [133, "stun", 0.3], [200, "jump"], [202, "defeat"]]},
		{name = "reduced motion", ticks = 620, orders = [[1, "calm", 1], [60, "move", 1.0], [120, "move", 1.0, "run"], [180, "jump"], [260, "move", 0.0], [300, "attack"], [350, "stun", 0.5],
			[400, "jump"], [470, "defeat"], [570, "revive"]]},
		{name = "reduced motion switched", ticks = 260, orders = [[5, "move", 1.0], [60, "attack"], [65, "calm", 1], [130, "calm", 0], [180, "move", 0.0]]},
		{name = "size", ticks = 300, orders = [[5, "move", 1.0, "run"], [60, "size", c.size * 1.5], [120, "jump"], [200, "place", -400.0, 0.0], [230, "size", c.size * 0.6], [240, "attack"]]},
		{name = "look at a point", ticks = 420, orders = [[5, "look", 900.0, -900.0], [60, "move", 1.0], [120, "look", -900.0, 0.0], [150, "attack"], [200, "move", 0.0], [240, "look", 600.0, -100.0],
			[270, "defeat"], [360, "revive"], [400, "look", "off"]]},
		{name = "random", ticks = 900, every = 61, orders = _random(own)},
	]
	for clip: String in own:
		list.append({name = "own " + clip, ticks = 2 * long.call(clip) + 60, orders = [[5, "play", clip], [10, "play", clip], [long.call(clip) + 20, "play", clip], [long.call(clip) + 35, "attack"], [long.call(clip) + 38, "play", clip]]})
	if id in LADDER:
		var first := {idle = [], own = [["play", own[0]]], block = [["block"]], attack = [["attack"]], stun = [["stun", 3.0]], hurt = [["hurt", 0.0, 0.0]], defeated = [["defeat"]],
			get_up = [["defeat"], ["revive"]], air = [["jump"]]}
		var then := [["play", own[0]], ["block"], ["attack"], ["stun", 0.3], ["hurt", 0.0, 0.0], ["defeat"], ["revive"], ["jump"], ["move", 1.0]]
		for a: String in first:
			for b: Array in then:
				var orders := []
				for i in first[a].size():
					orders.append([3 + i] + first[a][i])
				list.append({name = "from %s to %s" % [a, b[0]], ticks = 70, see = 24, orders = orders + [[20] + b]})
	return list


## A mascot stands in the air as well as on a floor, plays its clips, and takes none of the orders of a game.
func _mascot_scenes(c: VectorCharacter, own: Array, long: Callable) -> Array:
	var first: String = own[0]
	var last: int = long.call(first)
	var list := [
		{name = "stand", ticks = 320, orders = []},
		{name = "one after the other", ticks = 30 * own.size() + 150, orders = range(own.size()).map(func(i): return [5 + 30 * i, "play", own[i]])},
		{name = "orders of a game", ticks = 260, orders = [[5, "move", 1.0, "run"], [20, "jump"], [25, "attack"], [30, "block"], [40, "stun", 0.5], [50, "hurt", 300.0, -200.0],
			[60, "defeat"], [70, "revive"], [80, "play", "walk"], [90, "play", first], [95, "attack"], [100, "hurt", 0.0, 0.0], [105, "block", "off"]]},
		{name = "left", ticks = 200, orders = [[5, "face", -1.0], [30, "play", first], [60, "face", 1.0]]},
		{name = "placed", ticks = 260, orders = [[10, "place", 0.0, -300.0], [60, "place", 12.0, -300.0], [100, "place", 900.0, 40.0], [110, "play", first]]},
		{name = "size", ticks = 160, orders = [[5, "size", c.size * 1.5], [20, "play", first], [60, "size", c.size * 0.5]]},
		{name = "hit stop", ticks = last + 60, orders = [[5, "play", first], [20, "hit_stop", 0.3]]},
		{name = "reduced motion", ticks = 2 * last + 60, orders = [[1, "calm", 1], [20, "play", first], [last + 30, "play", first], [last + 50, "calm", 0]]},
	]
	if c.values:
		return _value_scenes(first, last)
	if c.states:
		list.append_array(_state_scenes(first, last))
	if c.reactions:
		list.append_array(_reaction_scenes(first, last))
	if c.gaze:
		list.append_array(_follow_scenes(c, first, last))
	for clip: String in own:
		list.append({name = "own " + clip, ticks = 2 * long.call(clip) + 60, orders = [[5, "play", clip], [10, "play", clip], [long.call(clip) + 20, "play", clip]], answers = {"clip_finished" = ["play", clip]}})
	return list


## The lasting states of tests/states.toml: hover holds still, on runs once and shows a part, busy goes on, press is at once.
func _state_scenes(clip: String, long: int) -> Array:
	return [
		{name = "one state", ticks = 160, orders = [[5, "set", "hover", 1], [60, "set", "hover", 1], [80, "set", "hover", 0], [120, "set", "nothing", 1]]},
		{name = "state in the first tick", ticks = 90, orders = [[1, "set", "on", 1], [1, "set", "hover", 1], [50, "set", "on", 0]]},
		{name = "state in a hit stop", ticks = 120, every = 7, orders = [[10, "hit_stop", 0.2], [14, "set", "on", 1], [40, "hit_stop", 0.2], [45, "set", "on", 0], [48, "set", "hover", 1]]},
		{name = "state in the middle of its fade", ticks = 260, every = 7, orders = [[5, "set", "on", 1], [15, "set", "on", 0], [22, "set", "on", 1], [80, "set", "on", 0], [92, "set", "on", 1],
			[150, "set", "busy", 1], [157, "set", "busy", 0], [161, "set", "busy", 1], [200, "set", "busy", 0], [215, "set", "on", 0]]},
		{name = "two states", ticks = 200, every = 11, orders = [[5, "set", "busy", 1], [40, "set", "hover", 1], [100, "set", "busy", 0], [140, "set", "hover", 0]]},
		{name = "three states", ticks = 260, every = 11, orders = [[5, "set", "press", 1], [20, "set", "hover", 1], [30, "set", "on", 1], [70, "set", "press", 0], [100, "set", "busy", 1],
			[108, "set", "press", 1], [112, "set", "press", 0], [150, "set", "hover", 0], [155, "set", "on", 0], [200, "set", "busy", 0]]},
		{name = "clip over states", ticks = long + 160, every = 11, orders = [[5, "set", "hover", 1], [20, "set", "on", 1], [30, "play", clip], [50, "set", "hover", 0], [55, "set", "busy", 1],
			[long + 60, "play", clip], [long + 70, "set", "on", 0], [long + 75, "hit_stop", 0.2], [long + 80, "set", "busy", 0]]},
		{name = "states to the left", ticks = 160, orders = [[5, "face", -1.0], [20, "set", "hover", 1], [30, "set", "on", 1], [90, "face", 1.0]]},
		{name = "states with reduced motion", ticks = 260, orders = [[1, "calm", 1], [20, "set", "busy", 1], [50, "set", "on", 1], [90, "set", "busy", 0], [120, "calm", 0], [130, "set", "busy", 1],
			[160, "set", "on", 0], [165, "calm", 1], [200, "play", clip]]},
	]


## The values of tests/values.toml: tide is eased, sun follows at once and lies over it, scroll rests with reduced motion.
func _value_scenes(clip: String, long: int) -> Array:
	var drag := func(from: int, steps: int, a: float, b: float) -> Array: return range(steps + 1).map(func(i): return [from + i, "value", "tide", snappedf(lerpf(a, b, float(i) / steps), 0.001)])
	return [
		{name = "value up and down", ticks = 260, every = 7, orders = [[5, "value", "tide", 0.3], [60, "value", "tide", 0.9], [130, "value", "tide", 0.4], [200, "value", "tide", 0.0]]},
		{name = "value jumps", ticks = 160, every = 3, orders = [[5, "value", "tide", 1.0], [60, "value", "tide", 0.0], [70, "value", "tide", 1.0]]},
		{name = "value in the first tick", ticks = 60, every = 7, orders = [[1, "value", "tide", 0.7], [1, "value", "sun", 1.0]]},
		{name = "value at its ends and past them", ticks = 260, every = 7, orders = [[5, "value", "tide", 1.0], [60, "value", "tide", 7.5], [100, "value", "tide", -3.0], [160, "value", "tide", INF], [210, "value", "tide", -INF]]},
		{name = "value that is no number", ticks = 100, every = 7, orders = [[5, "value", "tide", 0.6], [40, "value", "tide", NAN], [70, "value", "nothing", 0.5]]},
		{name = "value under a finger", ticks = 260, every = 3, orders = drag.call(5, 60, 0.0, 1.0) + drag.call(80, 12, 1.0, 0.1) + [[100, "value", "tide", 0.8], [150, "value", "tide", 0.81], [153, "value", "tide", 0.84], [157, "value", "tide", 0.9], [200, "value", "tide", 0.2]]},
		{name = "value without ease", ticks = 120, every = 3, orders = [[5, "value", "sun", 0.5], [30, "value", "sun", 1.0], [60, "value", "sun", 0.1]]},
		{name = "values one over the other", ticks = 160, every = 7, orders = [[5, "value", "tide", 0.8], [30, "value", "sun", 0.7], [60, "value", "scroll", 0.9], [110, "value", "sun", 0.0]]},
		{name = "value under states and clips", ticks = long + 200, every = 11, orders = [[5, "value", "tide", 0.7], [40, "set", "hover", 1], [70, "set", "busy", 1], [100, "play", clip], [110, "value", "tide", 0.2],
			[long + 120, "set", "hover", 0], [long + 130, "set", "busy", 0], [long + 150, "play", "swell"]]},
		{name = "value under a clip that is its own", ticks = 160, every = 7, orders = [[5, "value", "tide", 0.5], [40, "play", "swell"]]},
		{name = "value and follow", ticks = 200, every = 11, orders = [[5, "look", 900.0, -300.0], [40, "value", "scroll", 0.8], [100, "value", "tide", 1.0], [140, "look", "off"]]},
		{name = "value in a hit stop", ticks = 120, every = 5, orders = [[5, "value", "tide", 0.8], [10, "hit_stop", 0.2], [14, "value", "tide", 0.3], [60, "hit_stop", 0.2], [61, "value", "tide", 0.9]]},
		{name = "value to the left", ticks = 120, every = 11, orders = [[5, "face", -1.0], [20, "value", "tide", 0.8], [60, "face", 1.0]]},
		{name = "values with reduced motion", ticks = 260, every = 7, orders = [[1, "calm", 1], [10, "value", "tide", 0.8], [30, "value", "scroll", 0.9], [60, "calm", 0], [120, "value", "tide", 0.1], [125, "calm", 1], [160, "value", "scroll", 0.1], [200, "calm", 0]]},
		{name = "answers to marks of a value", ticks = 120, orders = [[5, "value", "tide", 1.0], [60, "value", "tide", 0.0]], answers = {"clip_mark" = ["value", "tide", 0.2]}},
	]


## What fades in tests/fades.toml, with states and a value, and in tests/fades-game.toml, where the arms and the staff change
## places when it faces left.
func _fade_scenes(c: VectorCharacter, own: Array, long: Callable) -> Array:
	var list := [
		{name = "stand", ticks = 200, orders = []},
	]
	if c.mascot:
		list.append_array([
			{name = "size and place", ticks = 160, orders = [[5, "play", own[0]], [30, "size", c.size * 1.5], [50, "place", 300.0, -40.0]]},
			{name = "fades away", ticks = 200, every = 7, orders = [[5, "set", "gone", 1], [100, "set", "gone", 0]]},
			{name = "turns round halfway", ticks = 160, every = 3, orders = [[5, "set", "gone", 1], [20, "set", "gone", 0], [30, "set", "gone", 1], [90, "set", "gone", 0], [100, "play", "haze"]]},
			{name = "two that fade", ticks = 260, every = 7, orders = [[5, "set", "pale", 1], [40, "set", "gone", 1], [90, "set", "pale", 0], [120, "set", "gone", 0], [140, "set", "hover", 1], [170, "set", "pale", 1]]},
			{name = "a clip under a state", ticks = 260, every = 7, orders = [[5, "play", "vanish"], [20, "set", "pale", 1], [90, "play", "haze"], [100, "set", "gone", 1], [130, "set", "gone", 0], [190, "play", "fog"]]},
			{name = "along a value", ticks = 220, every = 7, orders = [[5, "value", "mist", 0.6], [50, "value", "mist", 1.0], [90, "play", "haze"], [120, "value", "mist", 0.0], [160, "set", "pale", 1]]},
			{name = "in a hit stop", ticks = 90, every = 3, orders = [[5, "set", "gone", 1], [15, "hit_stop", 0.3]]},
			{name = "to the left", ticks = 200, every = 7, orders = [[5, "face", -1.0], [10, "play", "haze"], [60, "face", 1.0], [80, "value", "mist", 0.5]]},
			{name = "with reduced motion", ticks = 300, every = 7, orders = [[1, "calm", 1], [10, "set", "pale", 1], [40, "set", "gone", 1], [70, "set", "gone", 0], [90, "value", "mist", 0.7], [120, "play", "haze"], [220, "calm", 0], [240, "set", "pale", 0]]},
		])
	else:
		list.append_array([
			{name = "to the left", ticks = 300, every = 7, orders = [[5, "face", -1.0], [10, "play", "empty_hand"], [50, "face", 1.0], [70, "face", -1.0], [110, "play", "ghost"], [150, "face", 1.0]]},
			{name = "in a game", ticks = 400, every = 11, orders = [[5, "play", "ghost"], [30, "attack"], [90, "play", "empty_hand"], [110, "hurt", -200.0, 0.0], [160, "play", "faint"], [180, "jump"], [240, "play", "ghost"], [260, "move", -1.0], [330, "defeat"]]},
			{name = "with reduced motion", ticks = 200, every = 7, orders = [[1, "calm", 1], [5, "play", "ghost"], [120, "play", "empty_hand"]]},
		])
	for clip: String in own.filter(func(id): return id in ["vanish", "haze", "fog", "ghost", "empty_hand", "faint"]):
		list.append({name = "own " + clip, ticks = 2 * long.call(clip) + 60, every = 7, orders = [[5, "play", clip], [long.call(clip) + 20, "play", clip]]})
	return list


## The reactions and marks of tests/states.toml: click takes turns between three clips, double_click and hold have one, seen
## has one that is played once.
func _reaction_scenes(clip: String, long: int) -> Array:
	return [
		{name = "reactions in turn", ticks = 420, orders = range(6).map(func(i): return [5 + 60 * i, "react", "click"]) + [[30, "react", "double_click"], [31, "react", "click"]]},
		{name = "a double click", ticks = 160, every = 7, orders = [[5, "react", "click"], [17, "react", "click"], [17, "react", "double_click"], [90, "react", "hold"]]},
		{name = "seen once", ticks = 200, orders = [[1, "react", "seen"], [40, "react", "seen"], [90, "react", "seen"], [120, "react", "nothing"]]},
		{name = "reactions over states", ticks = 260, every = 11, orders = [[5, "set", "hover", 1], [20, "set", "on", 1], [40, "react", "click"], [60, "set", "hover", 0], [70, "react", "hold"],
			[80, "set", "busy", 1], [170, "set", "on", 0]]},
		{name = "marks", ticks = 200, orders = [[5, "play", "tap"], [40, "play", "tap"], [55, "play", "tap"], [57, "play", clip], [90, "play", "tap"], [100, "hit_stop", 0.2]]},
		{name = "answers to marks", ticks = 160, orders = [[5, "play", "tap"], [80, "play", "tap"]], answers = {"clip_mark" = ["react", "click"], "clip_cut" = ["react", "hold"], "clip_completed" = ["hit_stop", 0.1]}},
		{name = "reactions with reduced motion", ticks = 200, orders = [[1, "calm", 1], [5, "react", "click"], [60, "react", "click"], [70, "calm", 0], [75, "react", "hold"], [78, "calm", 1]]},
	]


## A point far away and near, straight above, on the very place it looks from, on the other side of the page, and the way back.
func _follow_scenes(c: VectorCharacter, clip: String, long: int) -> Array:
	var eye: Vector2 = c.gaze.from * c.size
	var on_eye := ["look", eye.x, eye.y]
	var list := [
		{name = "follow far and back", ticks = 260, every = 7, orders = [[5, "look", 3000.0, 500.0], [120, "look", "off"]]},
		{name = "follow near", ticks = 200, every = 7, orders = [[5, "look", eye.x + 40.0, eye.y + 25.0], [80, "look", eye.x - 90.0, eye.y - 60.0], [150, "look", "off"]]},
		{name = "follow straight above", ticks = 120, every = 7, orders = [[5, "look", eye.x, eye.y - 900.0]]},
		{name = "follow the very place", ticks = 200, every = 7, orders = [[5, "look", 900.0, 0.0], [70] + on_eye, [130, "look", eye.x + 0.5, eye.y], [136] + on_eye, [142, "look", eye.x - 0.5, eye.y - 0.5]]},
		{name = "follow a jump", ticks = 200, every = 5, orders = [[5, "look", -2500.0, -300.0], [60, "look", 2500.0, 200.0], [68, "look", -2500.0, 200.0], [120, "look", 2500.0, -900.0]]},
		{name = "follow what moves", ticks = 200, every = 11, orders = range(5, 150, 2).map(func(t): return [t, "look", -900.0 + 14.0 * t, eye.y + 200.0 * sin(t * 0.1)]) + [[160, "look", "off"]]},
		{name = "follow to the left", ticks = 200, every = 11, orders = [[5, "face", -1.0], [20, "look", 2000.0, -900.0], [90, "face", 1.0], [130, "place", 900.0, 0.0], [160, "size", c.size * 0.5]]},
		{name = "follow under a clip", ticks = long + 160, every = 11, orders = [[5, "look", -900.0, -300.0], [60, "play", clip], [long + 80, "hit_stop", 0.2], [long + 90, "look", "off"], [long + 100, "play", clip]]},
		{name = "follow with reduced motion", ticks = 200, orders = [[1, "calm", 1], [10, "look", 900.0, 0.0], [60, "calm", 0], [120, "calm", 1]]},
	]
	if c.states:
		list.append({name = "follow over states", ticks = 260, every = 11, orders = [[5, "look", 900.0, -300.0], [40, "set", "hover", 1], [80, "set", "busy", 1], [140, "look", "off"], [150, "set", "busy", 0], [180, "look", -900.0, 0.0]]})
	return list


## The same every time; what came out is written into the file, so no other runtime needs this generator.
func _random(own: Array) -> Array:
	seed(7)
	var all := []
	var t := 5
	while t < 840:
		var order: Array
		match randi() % 14:
			0: order = ["jump"]
			1, 2: order = ["attack"]
			3: order = ["hurt", snappedf(randf_range(-300, 300), 1.0), -100.0]
			4: order = ["defeat"] if randf() < 0.3 else ["move", 0.0]
			5, 6: order = ["revive"]
			7: order = ["block"] if randf() < 0.6 else ["block", "off"]
			8: order = ["stun", snappedf(randf_range(0.05, 0.6), 0.01)]
			9: order = ["attack", "again"]
			10: order = ["play", own.pick_random() if own else "wave"]
			11: order = ["hit_stop", 0.05]
			_: order = ["move", [-1.0, -0.5, 0.5, 1.0].pick_random()] + (["run"] if randf() < 0.6 else [])
		all.append([t] + order)
		t += randi_range(1, 16)
	return all + [[850, "block", "off"], [850, "move", 0.0], [850, "revive"]]


# --- playing one -------------------------------------------------------------

func _play(scene: PackedScene, s: Dictionary) -> void:
	out.append("[scene %s]" % s.name)
	await physics_frame     # the first tick of this scene comes right after
	stage = Node2D.new()
	root.add_child(stage)
	_ground(s.get("ground", "flat"))
	blocked = s.get("ground") == "wall"
	who = scene.instantiate()
	who.collision_mask = 2
	# As close to the floor as the physics allow, so that the rule of the specification holds nearly always.
	who.safe_margin = 0.001
	who.player_input = false
	if wrong:
		who.run_speed *= 1.02
	for id: String in SIGNALS:
		who.connect(id, _heard.bind(id, ""))
	who.hit.connect(func(target: Node2D) -> void: _heard("hit", target.name))
	who.clip_mark.connect(func(mark: StringName, clip: StringName) -> void: _heard("clip_mark", "%s %s" % [mark, clip]))
	who.clip_completed.connect(func(clip: StringName) -> void: _heard("clip_completed", clip))
	who.clip_cut.connect(func(clip: StringName) -> void: _heard("clip_cut", clip))
	who.clip_finished.connect(func(clip: StringName) -> void: _heard("clip_finished", clip))
	who.footstep.connect(func(leg: StringName) -> void: _heard("footstep", leg))
	answers = s.get("answers", {}).duplicate()
	stage.add_child(who)
	early.clear()
	late.clear()
	before = [Vector2.ZERO, Vector2.ZERO, false]
	known = ""
	changed = -1
	due = false
	steady = 0
	for t in range(1, s.ticks + 1):
		tick = t
		inside = false
		for order: Array in s.orders:
			if order[0] == t:
				_order("do", order.slice(1))
		if s.has("again") and who.grounded and who.landed_for < 0.05 and t > 60:
			_order("do", [s.again])
		inside = true
		await physics_frame
		var was := known
		_write_tick()
		if known != was:
			changed = t + 2     # two ticks into every change, while it blends
		if _looks_now(s):
			out.append("%d see" % t)
			_look()
	stage.free()


## Looks every now and then, and after each change, but never at a moment that _steady() warns of.
func _looks_now(s: Dictionary) -> bool:
	var look: int = s.get("see", 0)
	due = due or ((tick == look) if look else (tick % s.get("every", EVERY) == 0 or tick == changed or tick == s.ticks))
	steady = steady + 1 if _steady() else 0
	if not due or steady <= SETTLED:
		return false
	due = false
	return true


func _ground(kind: String) -> void:
	var add := func(shape: Shape2D, at: Vector2) -> void:
		var body := StaticBody2D.new()
		var place := CollisionShape2D.new()
		place.shape = shape
		body.add_child(place)
		body.collision_layer = 2
		body.position = at
		stage.add_child(body)
	var box := func(extent: Vector2) -> RectangleShape2D:
		var shape := RectangleShape2D.new()
		shape.size = extent
		return shape
	if kind == "edge":
		add.call(box.call(Vector2(2000, 100)), Vector2(-800, 50))
		add.call(WorldBoundaryShape2D.new(), Vector2(0, 300))
		return
	add.call(WorldBoundaryShape2D.new(), Vector2.ZERO)
	if kind == "wall":
		add.call(box.call(Vector2(100, 1000)), Vector2(300, -400))


func _order(kind: String, order: Array) -> void:
	var given := " ".join(order.map(func(x): return _f(x) if x is float else str(x)))
	var line := (early if not inside else late).size()
	var result: Variant = null
	var flag: bool = order.size() > 1 and order[-1] is String
	match order[0]:
		"move": who.move(order[1], flag)
		"jump": who.jump()
		"attack": result = who.attack(flag)
		"block": who.block(not flag)
		"stun": who.stun(order[1])
		"hurt": result = who.hurt(Vector2(order[1], order[2]))
		"defeat": who.defeat()
		"revive": who.revive()
		"play": result = who.play(order[1])
		"hit_stop": who.hit_stop(order[1])
		"face": who.face_towards(order[1])
		"react": result = who.react(order[1])
		"set": result = who.set_state(order[1], order[2] == 1)
		"value": result = who.set_value(order[1], order[2])
		"look":
			if order.size() > 2:
				result = who.look_to(Vector2(order[1], order[2]))
			else:
				who.look_ahead()
		"calm": who.reduced_motion = order[1] == 1
		"size": who.size = order[1]
		"place": who.position = Vector2(order[1], order[2])
		"touch":
			var target := stage.get_node_or_null(str(order[1])) as Node2D
			if target == null:
				target = Node2D.new()
				target.name = order[1]
				stage.add_child(target)
			target.position.x = order[2]
			who._touched(target)
	if order[0] == "place":
		before[0] = who.position
	# The order stands before the signals it sent.
	(early if not inside else late).insert(line, "%d %s %s%s" % [tick, kind, given, "" if result == null else " : yes" if result else " : no"])


func _heard(id: String, what: String) -> void:
	(late if inside else early).append("%d say %s" % [tick, id if what.is_empty() else id + " " + what])
	if answers.has(id):
		var order: Array = answers[id]
		answers.erase(id)
		_order("answer", order)


func _write_tick() -> void:
	out.append_array(early)
	# The rule: what stands on the floor stays at its height and loses its fall, everything else moves freely.
	var at := who.position
	var stood: bool = before[2] and who.velocity.y >= 0.0
	var free: Vector2 = before[0] + Vector2(who.velocity.x, 0.0 if stood else who.velocity.y) * TICK
	# Coming to rest may be the work of the world: Godot does not move a body by less than a hair.
	var rests: bool = who.velocity.x == 0.0 and before[1].x != 0.0
	if who._freeze > 0.0 or who.tree.process_mode == Node.PROCESS_MODE_DISABLED:
		pass     # nothing was asked of the world
	elif blocked or rests or (at - free).length() > NEAR or who.is_on_floor() != stood or stood and who.velocity.y != 0.0:
		out.append("%d world %s %s %s %s %d" % [tick, _f(at.x), _f(at.y), _f(who.velocity.x), _f(who.velocity.y), int(who.is_on_floor())])
		before = [at, who.velocity, who.is_on_floor()]
	else:
		before = [free, who.velocity, who.is_on_floor()]
	out.append_array(late)
	early.clear()
	late.clear()
	var now := "is %s %d %d %d" % [who.state(), int(who.facing()), int(who.can_act()), who.strike()]
	if now != known:
		known = now
		out.append("%d %s" % [tick, now])


## A bone whose tip is dragged right past its joint turns by degrees for a difference in the last digit. The look waits
## until that is over and has died away, so that every runtime has to see the same.
func _steady() -> bool:
	return who._particles.keys().all(func(bone: Node2D) -> bool: return who._in_rig(bone).origin.distance_to(who._particles[bone][0]) > 15.0)


## Everything there is to draw, in units of the drawing; place, speed and hit in px of the world.
func _look() -> void:
	out.append("place %s %s" % [_v(who.position), _v(who.velocity)])
	out.append("rig %s" % _v(who.rig.scale / who.size))
	var shadow: Node2D = who.get_node("Shadow")
	out.append("shadow %s %s %s" % [_n(shadow.position.y), _n(shadow.scale.x), _n(shadow.modulate.a)])
	if not who.mascot and (who.get_node("Trail") as CPUParticles2D).emitting:
		out.append("trail")
	if who._hit_phase == 1:
		var shape: CollisionShape2D = who.hit_area.get_node("Shape")
		out.append("hit %s %s" % [_v(shape.position - shape.shape.size / 2.0), _v(shape.shape.size)])
	for e in who.effects:
		var node: Node2D = who.get_node(e.node)
		for i in node.get_child_count():
			if node.get_child(i).visible:
				out.append("effect %s %d %s %s %s" % [node.name, i, _n(rad_to_deg(node.rotation)), _n(node.scale.x), _v(node.position)])
	for b: Bone2D in who.get_node("Rig/Skel").find_children("*", "Bone2D", true, false):
		var line := "bone %s %s" % [b.name, _n(rad_to_deg(b.rotation))]
		if not b.scale.is_equal_approx(Vector2.ONE):
			line += " %s %s" % [_v(b.position), _v(b.scale)]
		elif _v(b.position) != _v(b.rest.origin):
			line += " " + _v(b.position)
		out.append(line)
	out.append("face %s %s" % [_v(who.look), " ".join([who.lid, who.lid_bend, who.brow, who.mouth, who.pupil].map(_n))])
	var hidden: Array = _sorted(who._off.keys().filter(func(part): return who._off[part]))
	if hidden:
		out.append("hidden " + " ".join(hidden))
	for i in who.fades.size():
		out.append("fade %s %s" % [who.fades[i].number.get_name(who.fades[i].number.get_name_count() - 1), _n(_seen_of(i))])


## How much is seen of one of the things that fade.
func _seen_of(which: int) -> float:
	return who.get_node(who.fades[which].number).modulate.a


func _f(x: float) -> String:
	var s := "%.6f" % x     # all that 32 bits hold
	s = s.rstrip("0").rstrip(".")
	return "0" if s in ["-0", ""] else s


# --- comparing ---------------------------------------------------------------

func _alike(old: String, new: String) -> bool:
	var ok := true
	var files := _sorted(Array(DirAccess.get_files_at(old)))
	if files != _sorted(Array(DirAccess.get_files_at(new))):
		print("FAIL  other characters: %s, %s" % [files, DirAccess.get_files_at(new)])
		ok = false
	for file: String in files:
		ok = _same_file(old + "/" + file, new + "/" + file, file) and ok
	return ok
