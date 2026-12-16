extends RefCounted
## Turns the clip sections of a character into Animations. Knows channels and curves, nothing about any one character.
##
## Channels: <bone> (degrees from rest), <bone>.pos, <bone>.scale, <leg>.foot, <leg>.roll, <chain>, <part>.show (one-shots only),
## and the face values below.
## A channel value is one of
##   a constant                          12.0, Vector2(3, 0), or one number per bone for a chain
##   keys                                [[second, value, easing into this key], ...]
##   a wave                              {base=0.0, sin=[[amount, times per clip, delay], ...], cos=..., breath=[[amount, delay]], bump=[[amount, at, width]]}
##   keys with blinks (lid)              {keys=[...], blink=[0.6, 2.1]}
## For a chain, amount, delay, at and key times may be [first bone, extra per bone].
## Waves in walk and run count per cycle of steps; keys always use seconds.

const FACE := {look = Vector2.ZERO, lid = 0.14, lid_bend = 0.0, brow = 0.0, mouth = 0.0, pupil = 1.0}
## Played by the AnimationTree; each of these keys every channel.
const CLIPS := ["idle", "walk", "run", "brake", "crouch", "rise", "top", "fall", "land"]
## One-shots laid over them by the character script. A character may add its own as [clip.name].
const ACTIONS := ["attack", "attack_run", "attack_air", "hurt", "defeated", "get_up"]
const LENGTH := {idle = 5.0, crouch = 0.2, rise = 1.0, top = 1.0, fall = 1.0, land = 0.75, brake = 1.0,
	attack = 0.5, attack_run = 0.5, attack_air = 0.45, hurt = 0.45, defeated = 1.0, get_up = 0.8}
const LOOPED := ["idle", "walk", "run", "brake", "rise", "top", "fall"]
const GAITS := ["walk", "run"]
const SETTINGS := ["length", "stride", "cycle", "duty", "loops"]
const ACTION_SETTINGS := ["length", "fade_in", "fade_out", "active", "hit", "fresh"]
const WAVE := ["base", "sin", "cos", "breath", "bump"]

var errors: PackedStringArray = []
var chains := {}           ## chain -> its bones
var rest := {}             ## channel -> resting value
var paths := {}            ## channel -> NodePath
var origins := {}          ## channel -> value added to position channels
var tracks := {}           ## clip -> channel of each track, filled by build()
var gaits := {}            ## walk and run -> stride, cycle, duty, loops


func build(sections: Dictionary) -> AnimationLibrary:
	var lib := AnimationLibrary.new()
	for clip: String in sections:
		var data: Dictionary = sections[clip]
		var looped := clip in CLIPS
		var length: float = gaits[clip].cycle * gaits[clip].loops if clip in GAITS else float(data.get("length", LENGTH.get(clip, 1.0)))
		var times: float = gaits[clip].loops if clip in GAITS else 1.0
		var lists := {}
		for channel: String in data:
			if channel in (SETTINGS if looped else ACTION_SETTINGS):
				continue
			if not chains.has(channel) and not rest.has(channel):
				errors.append("[%s] %s: no such bone, chain, leg, part or face value" % [clip, channel])
				continue
			if looped and channel.ends_with(".show"):
				errors.append("[%s] %s: parts can only be shown or hidden in one-shot clips" % [clip, channel])
				continue
			_expand(lists, clip, channel, data[channel], length, times)
		lib.add_animation(clip, _animation(clip, length, lists))
	return lib


func _expand(lists: Dictionary, clip: String, channel: String, value: Variant, length: float, times: float) -> void:
	var bones: Array = chains.get(channel, [channel])
	var chain := chains.has(channel)
	for i in bones.size():
		var where := "[%s] %s" % [clip, channel]
		var id: String = bones[i]
		if value is Dictionary and value.has("keys"):
			lists[id] = _blinks(value.keys, value.get("blink", []))
		elif value is Dictionary:
			for k in value:
				if not k in WAVE:
					errors.append("%s: unknown wave setting \"%s\"" % [where, k])
					return
			var base: Variant = value.get("base", rest[id])
			if chain and base is Array:
				if base.size() != bones.size():
					errors.append("%s: base needs %d numbers, one per bone" % [where, bones.size()])
					return
				base = base[i]
			if not _same_kind(rest[id], base):
				errors.append("%s: base has the wrong kind of value" % where)
				return
			lists[id] = _sample(length, (24 if chain or clip == "idle" else 12) * int(maxf(times, 1.0)), func(t): return _wave(value, base, t * times, i))
		elif value is Array and value and value[0] is Array:
			var list := []
			for key in value:
				var v: Variant = key[1]
				if chain:
					if not v is Array or v.size() != bones.size():
						errors.append("%s: the key at %s needs %d numbers, one per bone" % [where, key[0], bones.size()])
						return
					v = v[i]
				if not _same_kind(rest[id], v):
					errors.append("%s: the key at %s has the wrong kind of value" % [where, key[0]])
					return
				var when: float = _at(key[0], i)
				if when > length + 0.001 or (list and when < list[-1][0]):
					errors.append("%s: key time %s is out of order or past the clip's %.2f s" % [where, when, length])
					return
				list.append([when, v] + key.slice(2))
			lists[id] = list
		else:
			var v: Variant = value
			if chain:
				if not v is Array or v.size() != bones.size():
					errors.append("%s: needs %d numbers, one per bone" % [where, bones.size()])
					return
				v = v[i]
			if not _same_kind(rest[id], v):
				errors.append("%s: wrong kind of value" % where)
				return
			lists[id] = [[0.0, v]]


func _same_kind(a: Variant, b: Variant) -> bool:
	return b is Vector2 if a is Vector2 else (b is float or b is int)


# --- curves ------------------------------------------------------------------

func _wave(w: Dictionary, base: Variant, t: float, i: int) -> Variant:
	var v: Variant = base
	for s in w.get("sin", []):
		v += _at(s[0], i) * sin(TAU * (s[1] * t - _at(s[2] if s.size() > 2 else 0.0, i)))
	for s in w.get("cos", []):
		v += _at(s[0], i) * cos(TAU * (s[1] * t - _at(s[2] if s.size() > 2 else 0.0, i)))
	for s in w.get("breath", []):
		var b: float = t - _at(s[1] if s.size() > 1 else 0.0, i)
		v += _at(s[0], i) * (0.5 - 0.5 * cos(TAU * (2.0 * b - 0.08 * sin(TAU * 2.0 * b))))
	for s in w.get("bump", []):
		v += _at(s[0], i) * exp(-pow((t - _at(s[1], i)) / s[2], 2.0) * 2.0)
	return v


func _at(v: Variant, i: int) -> Variant:
	return v[0] + v[1] * i if v is Array else v


## Samples fn(0..1) into evenly spaced keys. The marker makes the track flow instead of easing pose to pose.
func _sample(length: float, keys: int, fn: Callable) -> Array:
	var out := []
	for i in keys + 1:
		out.append([length * i / keys, fn.call(float(i) / keys)])
	return ["flow", out]


func _blinks(keys: Array, at: Array) -> Array:
	var value := func(t: float) -> float:
		for i in keys.size():
			if t <= keys[i][0]:
				return keys[0][1] if i == 0 else remap(t, keys[i - 1][0], keys[i][0], keys[i - 1][1], keys[i][1])
		return keys[-1][1]
	var out := keys.filter(func(k): return not at.any(func(b): return k[0] >= b and k[0] <= b + 0.22))
	for b: float in at:
		out += [[b, value.call(b)], [b + 0.07, 1.0], [b + 0.11, 1.0], [b + 0.22, value.call(b + 0.22)]]
	out.sort_custom(func(a, b): return a[0] < b[0])
	return out


# --- tracks ------------------------------------------------------------------

## The AnimationTree clips key every channel, so blends never inherit a stale pose. One-shots key only what they change.
func _animation(clip: String, length: float, lists: Dictionary) -> Animation:
	var a := Animation.new()
	var loop := clip in LOOPED
	a.length = length
	a.loop_mode = Animation.LOOP_LINEAR if loop else Animation.LOOP_NONE
	tracks[clip] = []
	for c: String in (rest if clip in CLIPS else lists):
		if clip in CLIPS and c.ends_with(".show"):
			continue
		var track := a.add_track(Animation.TYPE_VALUE)
		tracks[clip].append(c)
		a.track_set_path(track, paths[c])
		var list: Array = lists.get(c, [[0.0, rest[c]]])
		var flow: bool = list[0] is String
		if flow:
			list = list[1]
		a.track_set_interpolation_type(track, Animation.INTERPOLATION_CUBIC if flow else Animation.INTERPOLATION_LINEAR)
		for i in list.size():
			# Godot stores the easing on the key a segment starts from; the data gives it on the key it arrives at.
			var ease_to: float = list[i + 1][2] if i + 1 < list.size() and list[i + 1].size() > 2 else (-1.8 if loop and not flow else 1.0)
			var v: Variant = list[i][1]
			if origins.has(c):
				v = origins[c] + v
			elif rest[c] is float and not FACE.has(c) and not c.ends_with(".show"):
				v = deg_to_rad(v)
			a.track_insert_key(track, list[i][0], v, ease_to)
	return a
