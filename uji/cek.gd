extends SceneTree
## The one automated check. Run uji/cek.sh. It builds everything, feeds the builder broken folders, then drives each
## character only through its script interface on a flat floor: states, interruptions, signals, hit area, feet.
## Every folder in sumber/ takes part, except those whose name starts with "_".
## Last, it copies the result into an empty project and drives it there.
##   ... -s uji/cek.gd -- <file.bonekit> ...    checks characters made by the Rust compiler instead: how they behave, and
##                                              that a fresh project imports them

const VERSION_1 := ["oren", "kirana"]     ## have a version 1 folder in uji/v1
const SOUNDS := ["attack_started", "hit_started", "hit_ended", "attack_finished", "hurt_finished", "defeat_finished", "revived", "landed"]
const SLIDE := 1.0         ## px per tick a foot on the ground may move, for a character of size 1
const PATIENCE := 20.0     ## seconds after which a character that is still not done counts as stuck

var fails := 0
var who: VectorCharacter
var said: Array[String] = []
var seen := {}
var worst := 0.0
var worst_at := ""
var contacts := 0
var area_wrong := 0
var _feet := {}
var _open := false


func _initialize() -> void:
	_run()


func _run() -> void:
	_wipe(OS.get_cache_dir().path_join("karakter-cek"))     # left over from a run that was stopped
	var compiled := OS.get_cmdline_user_args()
	if compiled:
		for path in compiled:
			await _character(path, path.get_file())
		_fresh_import(compiled)
		_finish()
		return
	var cast: Array = Array(DirAccess.get_directories_at("res://sumber")).filter(func(id): return not id.begins_with("_"))
	var built := []
	for id in cast:
		var r := _build([id])
		_expect(r[0] == 0 and "built" in r[1], "%s builds" % id, r[1])
		if r[0] == 0:
			built.append(["res://karakter/%s/%s.scn" % [id, id], id])
	_example()
	_broken("a part is missing from the drawing", "drawing.svg", "<g id=\"sash\"", "<g id=\"sesh\"", "no <g id=\"sash\">")
	_broken("a bone is missing", "character.cfg", "an_l=[\"an_u\"", "an_x=[\"an_u\"", "\"an_l\"")
	_broken("a chain pose has too few numbers", "character.cfg", "tuft=[-18, -14]", "tuft=[-18]", "[rise] tuft")
	_broken("a tag is not closed", "drawing.svg", "</clipPath>\n<path id=\"hk_s\"", "\n<path id=\"hk_s\"", "closes nothing")
	_broken("a gradient is missing", "drawing.svg", "fill=\"url(#tenun)\"", "fill=\"url(#tenum)\"", "part \"sash\"")
	_broken("a setting is misspelled", "character.cfg", "\"stiffness\": 320.0", "\"stifness\": 320.0", "\"stifness\"")
	_broken("an effect picture is missing", "character.cfg", "\"slash2\"", "\"slash9\"", "\"slash9\"")
	_broken("the active part lies outside the attack", "character.cfg", "active=[0.2, 0.32]", "active=[0.2, 9.0]", "[attack] active")
	_broken("an own clip moves a bone that does not exist", "character.cfg", "af_h=[[0.0, 0.0], [0.34", "af_z=[[0.0, 0.0], [0.34", "[wave] af_z")
	_broken("a section name is wrong", "character.cfg", "[clip.wave]", "[wave]", "[wave]")
	var tmp := OS.get_cache_dir().path_join("karakter-cek/v1")
	for id in VERSION_1:
		var r := _build(["res://uji/v1/%s_v1" % id, "%s/%s.scn" % [tmp, id]])
		_expect(r[0] == 0, "%s from a version 1 folder still builds" % id, r[1])
		if r[0] == 0:
			built.append(["%s/%s.scn" % [tmp, id], id + " (v1 folder)"])
	for c in built:
		await _character(c[0], c[1])
	_fresh_project()
	_finish()


func _finish() -> void:
	_wipe(OS.get_cache_dir().path_join("karakter-cek"))
	print("ALL OK" if fails == 0 else "%d CHECK(S) FAILED" % fails)
	quit(mini(fails, 1))


# --- one character -----------------------------------------------------------

func _character(path: String, label: String) -> void:
	var stage := Node2D.new()
	root.add_child(stage)
	var floor_body := StaticBody2D.new()
	var flat := CollisionShape2D.new()
	flat.shape = WorldBoundaryShape2D.new()
	floor_body.add_child(flat)
	floor_body.collision_layer = 2
	stage.add_child(floor_body)
	who = load("res://addons/bonekit/character_file.gd").new().read(path) if path.ends_with(".bonekit") else load(path).instantiate()
	who.collision_mask = 2
	stage.add_child(who)
	said.clear()
	seen.clear()
	_feet.clear()
	worst = 0.0
	contacts = 0
	area_wrong = 0
	_open = false
	for s in SOUNDS:
		who.connect(s, func(): said.append(s))
	who.hit.connect(func(t): said.append("hit " + t.name))
	who.clip_finished.connect(func(c): said.append("clip_finished " + c))
	var steps: Array[StringName] = []
	who.footstep.connect(func(l): steps.append(l))
	who.move(0.0)
	await _wait(0.6)

	# Every speed from a slow walk to a full run, held; then stops and turns at speed.
	var walk := who.walk_speed
	var run := who.run_speed
	_expect(run > walk, "%s: run %d px/s is faster than walk %d px/s" % [label, run, walk], "")
	for speed: float in [0.4 * walk, walk, lerpf(walk, run, 0.2), lerpf(walk, run, 0.4), lerpf(walk, run, 0.6), lerpf(walk, run, 0.8), run]:
		who.move(speed / run, true)
		await _wait(1.1)
		if absf(who.velocity.x - speed) > 2.0:
			_expect(false, "%s holds %d px/s" % [label, speed], str(who.velocity.x))
	steps.clear()
	var airborne := 0
	var ticks := roundi(who.gaits.run.cycle * 120.0)     # two cycles
	for i in ticks:
		await _tick()
		if not _any_foot_down():
			airborne += 1
	var flight := _flight()
	if flight > 0.1:
		_expect(airborne > 0.5 * flight * ticks, "%s: the run has a flight phase (%d of %d ticks with no foot down)" % [label, airborne, ticks], "")
	var counts := {}
	for s in steps:
		counts[s] = counts.get(s, 0) + 1
	_expect(counts.size() == who.legs.size() and counts.values().min() >= 1 and counts.values().max() <= 3, "%s: footstep fires once per step and leg %s" % [label, counts], "")
	# Stops at ten different moments of the step.
	var stopped := 0
	for i in 10:
		who.move(1.0, true)
		await _wait(0.7 + 0.05 * i)
		who.move(0.0)
		await _wait(0.9)
		if who.state() == &"idle" and who.velocity.x == 0.0:
			stopped += 1
	_expect(stopped == 10, "%s: run to stop ends idle" % label, who.state())
	who.move(1.0, true)
	await _wait(0.8)
	who.move(-1.0, true)
	await _wait(0.9)
	_expect(who.facing() == -1.0 and who.velocity.x < -0.95 * run, "%s: turns round while running" % label, "")
	who.move(-1.0)
	await _wait(0.5)
	who.move(0.0)
	await _settled()
	_expect(worst < SLIDE * maxf(1.0, who.size), "%s: feet on the ground move at most %.2f px per tick over %d samples, walk to run, stop and turn" % [label, worst, contacts], worst_at)

	# Attack standing, walking, running and in the air: same signals, once, in order.
	var one := ["attack_started", "hit_started", "hit_ended", "attack_finished"]
	for how in ["standing", "walking", "running"]:
		who.move({standing = 0.0, walking = 1.0, running = 1.0}[how], how == "running")
		await _wait(0.8)
		said.clear()
		var started := who.attack()
		var again := who.attack()
		await _tick()
		var during := who.state()
		await _until(func(): return who.state() != &"attack")
		await _wait(0.1)
		_expect(started and not again and during == &"attack" and said == one, "%s: attack %s sends its signals once and in order" % [label, how], str(said))
	who.move(0.0)
	await _settled()
	said.clear()
	await _jump_to_top()
	who.attack()
	await _settled()
	_expect(said.count("landed") == 1 and said.filter(func(s): return s != "landed") == one, "%s: attack in the air, then lands" % label, str(said))
	_expect(who.state() == &"idle", "%s: idle again after the air attack" % label, who.state())

	# Hits what stands in front, once, and nothing behind. Both ways round.
	for side: float in [1.0, -1.0]:
		who.move(side * 0.3)
		await _wait(0.4)
		who.move(0.0)
		await _settled()
		# One in the middle of the hit box, one just as far behind as the box reaches forward.
		var box: Rect2 = who.actions.attack.hit
		var front := _dummy(stage, "front", who.position + box.get_center() * Vector2(side, 1.0) * who.size)
		var back := _dummy(stage, "back", who.position + Vector2(-side * maxf(box.end.x, 60.0 - box.position.x), box.get_center().y) * who.size)
		await _wait(0.1)
		said.clear()
		who.attack()
		await _settled()
		_expect(said.count("hit front") == 1 and said.count("hit back") == 0, "%s: facing %s hits only what is in front, once" % [label, "right" if side > 0 else "left"], str(said))
		front.free()
		back.free()

	# Cut an attack short at every moment. It must always close its signals and end controllable.
	var bad := ""
	var attack_ticks := _length("attack") * 60.0
	for with in ["hurt", "jump", "defeat", "run"]:
		for moment in 12:
			var wait := roundi(attack_ticks * moment / 12.0)
			said.clear()
			who.attack()
			for i in wait:
				await _tick()
			match with:
				"hurt": who.hurt()
				"jump": who.jump()
				"defeat": who.defeat()
				"run": who.move(1.0, true)
			if with == "run":
				await _wait(0.5)
				who.move(0.0)
			if with == "defeat":
				await _until(func(): return "defeat_finished" in said)
				if not who.down or who.state() != &"defeated":
					bad += " %s@%d not down" % [with, wait]
				who.revive()
			await _settled()
			var heard := said.filter(func(s): return s in one)
			if heard != one and heard != ["attack_started", "attack_finished"]:
				bad += " %s@%d %s" % [with, wait, heard]
			var wanted: Dictionary = {hurt = {"hurt_finished": 1}, jump = {"landed": 1}, defeat = {"defeat_finished": 1, "revived": 1}, run = {}}[with]
			for s in wanted:
				if said.count(s) != wanted[s]:
					bad += " %s@%d %s x%d" % [with, wait, s, said.count(s)]
			if who.state() != &"idle" or not who.can_act():
				bad += " %s@%d stuck in %s" % [with, wait, who.state()]
	_expect(bad == "", "%s: an attack cut short by hurt, jump, defeat or running never sticks (48 moments)" % label, bad)

	# Hurt and defeat by themselves, also in the air, and hurt again while hurt.
	said.clear()
	who.hurt(Vector2(-200, 0))
	var refused := not who.attack()
	await _tick()
	var hurt_state := who.state()
	who.hurt()
	await _settled()
	_expect(refused and hurt_state == &"hurt" and said == ["hurt_finished", "hurt_finished"] and who.state() == &"idle", "%s: hurt blocks acting, ends once per hit, returns to idle" % label, str(said))
	said.clear()
	await _jump_to_top()
	who.defeat()
	await _until(func(): return "defeat_finished" in said)
	who.move(1.0)
	who.attack()
	who.hurt()
	await _wait(0.5)
	_expect(who.state() == &"defeated" and who.down and said.count("defeat_finished") == 1 and said.count("hurt_finished") == 0 and not "attack_started" in said, "%s: defeated in the air falls, lies still and ignores orders" % label, str(said))
	who.move(0.0)
	who.revive()
	await _tick()
	var rising := who.state()
	await _settled()
	_expect(rising == &"get_up" and said.count("revived") == 1 and who.state() == &"idle" and who.can_act(), "%s: revive gets up and gives control back" % label, str(said))

	for clip: StringName in who.actions:
		if clip in [&"attack", &"attack_run", &"attack_air", &"hurt", &"defeated", &"get_up"]:
			continue
		said.clear()
		who.play(clip)
		await _tick()
		var playing := who.state()
		await _settled()
		who.play(clip)
		await _wait(_length(clip) / 3.0)
		who.attack()
		await _settled()
		var done := "clip_finished " + clip
		_expect(playing == clip and (said == [done, done] + one or said == [done, "attack_started", done] + one.slice(1)), "%s: own clip %s plays to its end, and gives way to an attack" % [label, clip], str(said))

	# Fifteen seconds of random orders.
	seed(7)
	said.clear()
	for i in 120:
		match randi() % 9:
			0: who.jump()
			1, 2: who.attack()
			3: who.hurt(Vector2(randf_range(-300, 300), -100))
			4: who.defeat() if randf() < 0.25 else who.move(0.0)
			5, 6: who.revive()
			_: who.move([-1.0, -0.5, 0.5, 1.0].pick_random(), randf() < 0.6)
		await _wait(randf_range(0.02, 0.22))
	who.move(0.0)
	await _until(func(): return who.grounded)
	who.revive()
	await _settled()
	_expect(who.state() == &"idle" and who.can_act() and said.count("attack_started") == said.count("attack_finished") and said.count("hit_started") == said.count("hit_ended"),
		"%s: idle again after 120 random orders, %d attacks all closed" % [label, said.count("attack_started")], "%s %s" % [who.state(), said])
	_expect(area_wrong == 0, "%s: the hit area is on only between hit_started and hit_ended" % label, str(area_wrong))
	var wanted: Array = [&"idle", &"walk", &"run", &"crouch", &"air", &"land", &"attack", &"hurt", &"defeated", &"get_up"]
	_expect(wanted.all(func(s): return seen.has(s)), "%s: reaches every state" % label, str(seen.keys()))
	stage.free()
	await physics_frame


func _dummy(stage: Node, id: String, at: Vector2) -> Area2D:
	var a := Area2D.new()
	a.name = id
	var s := CollisionShape2D.new()
	s.shape = RectangleShape2D.new()
	s.shape.size = Vector2(60, 200)
	a.add_child(s)
	a.position = at
	stage.add_child(a)
	return a


func _length(clip: StringName) -> float:
	return (who.get_node("AnimationPlayer") as AnimationPlayer).get_animation(clip).length


## Part of the run cycle in which, by its own numbers, no foot is down.
func _flight() -> float:
	var free := 0
	for i in 100:
		if who.legs.all(func(l): return fposmod(i / 100.0 - l.run.phase, 1.0) >= who.gaits.run.duty):
			free += 1
	return free / 100.0


## Waits for what a clip or a jump of any length leads to, instead of for a fixed time.
func _until(done: Callable) -> void:
	var left := PATIENCE * 60.0
	while not done.call() and left > 0.0:
		await _tick()
		left -= 1.0


## Back on its feet, idle and controllable for a quarter of a second.
func _settled() -> void:
	var calm := [0]
	await _until(func():
		calm[0] = calm[0] + 1 if who.state() == &"idle" and who.can_act() and who.grounded else 0
		return calm[0] > 15)


func _jump_to_top() -> void:
	who.jump()
	await _until(func(): return not who.grounded and who.velocity.y >= 0.0)


func _wait(seconds: float) -> void:
	for i in roundi(seconds * 60.0):
		await _tick()


func _tick() -> void:
	await physics_frame
	await process_frame
	seen[who.state()] = true
	# A foot counts as down when its ball is within 2.5 drawing units of the ground.
	var fresh := {}
	for leg in who.legs:
		var ball: Vector2 = who.get_node(leg.foot).global_transform * (leg.foot_vec as Vector2)
		var rest: float = who.global_position.y + who.get_node(leg.target).get_meta("rest").y * who.size
		if who.grounded and ball.y > rest - 2.5 * who.size and absf(who._turn) == 1.0:
			fresh[leg.name] = ball.x
			if _feet.has(leg.name) and who._steps > 0.0:
				contacts += 1
				var moved := absf(ball.x - _feet[leg.name])
				if moved > worst:
					worst = moved
					worst_at = "%s in %s at %d px/s" % [leg.name, who.state(), who.velocity.x]
	_feet = fresh
	# The physics server applies the switch at the end of the tick, so the state may trail the signal by one.
	var on: bool = who.hit_area.monitoring
	var open := said.count("hit_started") > said.count("hit_ended")
	if on != open and on != _open:
		area_wrong += 1
	_open = open


func _any_foot_down() -> bool:
	return not _feet.is_empty()


# --- building ----------------------------------------------------------------

func _expect(ok: bool, what: String, detail: String) -> void:
	print("%s  %s" % ["ok  " if ok else "FAIL", what])
	if not ok:
		fails += 1
		print("      ", detail)


func _build(args: Array) -> Array:
	return _godot(["--path", ProjectSettings.globalize_path("res://"), "-s", "alat/build.gd", "--"] + args)


func _godot(args: Array) -> Array:
	var out := []
	var code := OS.execute(OS.get_executable_path(), ["--headless"] + args, out, true)
	return [code, out[0]]


func _example() -> void:
	var example := OS.get_cache_dir().path_join("karakter-cek/contoh")
	var e := _build(["res://sumber/_contoh", example + "/contoh.scn"])
	_expect(e[0] == 0 and FileAccess.file_exists(example + "/contoh.scn"), "the example from CARA-PAKAI.md builds", e[1])
	_wipe(example)


## Builds a copy of Kirana with one thing broken, over a file that must survive.
func _broken(what: String, file: String, from: String, to: String, message: String) -> void:
	var folder := OS.get_cache_dir().path_join("karakter-cek/rusak")
	DirAccess.make_dir_recursive_absolute(folder)
	for f in ["drawing.svg", "character.cfg"]:
		var text := FileAccess.get_file_as_string("res://sumber/kirana/" + f)
		if f == file:
			if not from in text:
				_expect(false, "the test can break: " + what, "")
			text = text.replace(from, to)
		FileAccess.open(folder + "/" + f, FileAccess.WRITE).store_string(text)
	var target := folder + "/out.scn"
	FileAccess.open(target, FileAccess.WRITE).store_string("old scene")
	var r := _build([folder, target])
	var clean := FileAccess.get_file_as_string(target) == "old scene" and DirAccess.get_files_at(folder).size() == 3
	_expect(r[0] == 1 and "ERROR" in r[1] and message in r[1] and clean, "clear error and no half-written scene when " + what, r[1])
	_wipe(folder)


## Copies karakter/ into an empty project and plays a short game script there.
func _fresh_project() -> void:
	var folder := OS.get_cache_dir().path_join("karakter-cek/kosong")
	_copy("res://karakter", folder + "/karakter")
	FileAccess.open(folder + "/project.godot", FileAccess.WRITE).store_string("config_version=5\n")
	_godot(["--path", folder, "--import"])
	_games(folder, ".scn")
	_wipe(folder)


## Plays two small games with Kirana and Oren in a project that holds them as files with this ending.
func _games(folder: String, ending: String) -> void:
	FileAccess.open(folder + "/tamu.gd", FileAccess.WRITE).store_string(FileAccess.get_file_as_string("res://uji/tamu.txt").replace(".scn", ending))
	var r := _godot(["--path", folder, "--fixed-fps", "60", "-s", "tamu.gd"])
	_expect("GUEST OK" in r[1] and not "SCRIPT ERROR" in r[1], "a game script drives both characters in a fresh empty project", r[1])
	# The two example scripts, taken from the guide as they are printed there.
	for block in FileAccess.get_file_as_string("res://CARA-PAKAI.md").split("```gdscript\n").slice(1):
		var code := block.get_slice("```", 0)
		FileAccess.open(folder + "/" + code.get_slice("\n", 0).trim_prefix("# "), FileAccess.WRITE).store_string(code)
	FileAccess.open(folder + "/contoh.gd", FileAccess.WRITE).store_string(FileAccess.get_file_as_string("res://uji/contoh.txt").replace(".scn", ending))
	r = _godot(["--path", folder, "--fixed-fps", "60", "-s", "contoh.gd"])
	_expect("EXAMPLE OK" in r[1] and not "SCRIPT ERROR" in r[1], "the example scripts printed in CARA-PAKAI.md work there", r[1])


## Puts character files and the addon into an empty project, lets the editor import them, and walks each one there.
func _fresh_import(paths: PackedStringArray) -> void:
	var folder := OS.get_cache_dir().path_join("karakter-cek/impor")
	_copy("res://karakter/runtime", folder + "/karakter/runtime")
	_copy("res://addons/bonekit", folder + "/addons/bonekit")
	for path in paths:
		var id := path.get_file().get_basename()
		DirAccess.make_dir_recursive_absolute(folder + "/karakter/" + id)
		DirAccess.copy_absolute(path, "%s/karakter/%s/%s.bonekit" % [folder, id, id])
	FileAccess.open(folder + "/project.godot", FileAccess.WRITE).store_string(
		"config_version=5\n[editor_plugins]\nenabled=PackedStringArray(\"res://addons/bonekit/plugin.cfg\")\n")
	FileAccess.open(folder + "/impor.gd", FileAccess.WRITE).store_string(FileAccess.get_file_as_string("res://uji/tamu-impor.txt"))
	var i := _godot(["--path", folder, "--import"])
	var r := _godot(["--path", folder, "--fixed-fps", "60", "-s", "impor.gd"])
	_expect(r[1].count("GUEST OK") == paths.size() and not "SCRIPT ERROR" in r[1], "a fresh empty project imports the character files, which walk and strike there", i[1] + r[1])
	_games(folder, ".bonekit")
	_wipe(folder)


func _copy(from: String, to: String) -> void:
	DirAccess.make_dir_recursive_absolute(to)
	for f in DirAccess.get_files_at(from):
		DirAccess.copy_absolute(ProjectSettings.globalize_path(from + "/" + f), to + "/" + f)
	for d in DirAccess.get_directories_at(from):
		_copy(from + "/" + d, to + "/" + d)


## Also takes the hidden .godot folder of a project.
func _wipe(folder: String) -> void:
	var d := DirAccess.open(folder) if DirAccess.dir_exists_absolute(folder) else null
	if d == null:
		return
	d.include_hidden = true
	for f in d.get_files():
		d.remove(f)
	for sub in d.get_directories():
		_wipe(folder.path_join(sub))
	DirAccess.remove_absolute(folder)
