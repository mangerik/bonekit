extends RefCounted
## Reads one hand-written SVG and turns each top-level <g id="..."> into a triangle mesh.
## Colours and gradients go into one small atlas texture that the meshes sample through their UVs,
## so nothing is ever redrawn when the camera zooms.

const TOLERANCE := 0.03    ## largest gap between a curve and its flattened line, in drawing units
const FRINGE := 2.0        ## width of the rim the shader fades for smooth edges, in drawing units
const PRECISE := 12.0      ## Clipper rounds its arcs to 0.25 units, so offsets run on an enlarged copy
const ATLAS_WIDTH := 256
const TILE := 128
const ROW := 3
const DRAWN := ["path", "circle", "ellipse", "rect", "polygon"]
const SHAPE_ATTRIBUTES := ["id", "d", "cx", "cy", "r", "rx", "ry", "x", "y", "width", "height", "points", "fill", "fill-opacity",
	"opacity", "stroke", "stroke-opacity", "stroke-width", "stroke-linecap", "stroke-linejoin", "transform", "clip-path"]
const INHERITED := ["fill", "fill-opacity", "stroke", "stroke-opacity", "stroke-width", "stroke-linecap", "stroke-linejoin"]

var errors: PackedStringArray = []
var grain := 1.0           ## above 1 for characters shown small: wider soft rims, and no detail finer than a pixel
var parts := {}            ## part name -> <g> element
var root := {}             ## the <svg> element itself
var _ids := {}
var _paints := {}          ## description -> atlas entry
var _part := ""
var _source := ""


func read(path: String) -> void:
	var xml := XMLParser.new()
	if xml.open(path) != OK:
		errors.append("cannot open the drawing %s" % path)
		return
	_source = FileAccess.get_file_as_string(path)
	var top := {name = "", at = {}, kids = [], line = 0}
	var stack := [top]
	while xml.read() == OK:
		if xml.get_node_type() == XMLParser.NODE_ELEMENT:
			var el := {name = xml.get_node_name(), at = {}, kids = [], line = _line(xml)}
			for i in xml.get_attribute_count():
				el.at[xml.get_attribute_name(i)] = xml.get_attribute_value(i)
			stack[-1].kids.append(el)
			if el.at.has("id"):
				if _ids.has(el.at.id):
					errors.append("drawing line %d: id \"%s\" is used twice" % [el.line, el.at.id])
				_ids[el.at.id] = el
			if not xml.is_empty():
				stack.append(el)
		elif xml.get_node_type() == XMLParser.NODE_ELEMENT_END:
			if stack.size() < 2 or stack[-1].name != xml.get_node_name():
				errors.append("drawing line %d: </%s> closes nothing" % [_line(xml), xml.get_node_name()])
				return
			stack.pop_back()
	if stack.size() != 1 or top.kids.is_empty() or top.kids[0].name != "svg":
		errors.append("the drawing is not a complete <svg> file")
		return
	root = top.kids[0]
	for el in root.kids:
		if el.name == "g" and el.at.has("id"):
			parts[el.at.id] = el


## XMLParser's own line count skips comments, so lines are counted from the text.
func _line(xml: XMLParser) -> int:
	return _source.to_utf8_buffer().slice(0, xml.get_node_offset()).count(10) + 1


## The coloured shapes of a part, back to front: [{regions, paint, alpha}].
func layers(part: String) -> Array:
	_part = part
	var out := []
	_collect(parts[part], Transform2D.IDENTITY, null, out, {})
	if out.is_empty():
		_error(parts[part], "draws nothing")
	return out


## The outline of a part: its silhouette path grown by the part's data-line width, and by `extra`.
func outline(part: String, ink: Color, extra := 0.0) -> Array:
	_part = part
	var el: Dictionary = parts[part]
	if not el.at.has("data-line"):
		return []
	var found := _silhouettes(el)
	if found.size() != 1:
		_error(el, "data-line needs exactly one path whose id ends in _s, found %d" % found.size())
		return []
	var regions := []
	for sub in _subpaths(found[0]):
		for grown in _grow(sub.points, float(el.at["data-line"]) + extra):
			if not Geometry2D.is_polygon_clockwise(grown):
				regions = _add_region(regions, Transform2D(0.0, Vector2(0, 1.5)) * grown)
	return [{regions = regions, paint = "#" + ink.to_html(false), alpha = 1.0, shape = Rect2()}]


## Triangles for a list of layers. `cell` > 0 also cuts them on a grid so bones can bend them.
## `weigh` gets a drawing point and returns one weight per bone.
func mesh(layer_list: Array, tint: Color, cell: float, weigh := Callable()) -> Dictionary:
	var m := {points = PackedVector2Array(), uv = PackedVector2Array(), colors = PackedColorArray(), polygons = [], weights = []}
	for layer in layer_list:
		var box := Rect2()
		for region in layer.regions:
			var b := _bounds(region.outer)
			box = b if box.size == Vector2.ZERO else box.merge(b)
		var paint := _paint(layer.paint, layer.alpha, tint, box, layer.shape)
		if paint.is_empty():
			continue
		var seen := {}
		for region in layer.regions:
			for piece in _without_holes(region.outer, region.holes):
				for bit in _grid_cut(piece, cell):
					_triangulate(m, seen, bit, paint)
			for ring in [region.outer] + region.holes:
				_fringe(m, _densify(_ring(ring), cell), paint)
	if weigh.is_valid():
		for p in m.points.size():
			var w: Array = weigh.call(m.anchor[p] if m.has("anchor") and m.anchor.has(p) else m.points[p])
			while m.weights.size() < w.size():
				m.weights.append(PackedFloat32Array())
			for i in w.size():
				m.weights[i].append(w[i])
	m.erase("anchor")
	return m


## Draws every colour used so far. UVs are pixels, so adding rows never moves the old ones.
func atlas() -> ImageTexture:
	var img := Image.create_empty(ATLAS_WIDTH, nearest_po2(maxi(_height, 1)), false, Image.FORMAT_RGBA8)
	for key in _paints:
		var p: Dictionary = _paints[key]
		for y in p.rect.size.y:
			for x in p.rect.size.x:
				var t: float
				if p.radial:
					var at: Vector2 = p.box.position + Vector2(clampi(x - 1, 0, TILE - 3), clampi(y - 1, 0, TILE - 3)) / float(TILE - 3) * p.box.size
					t = (at - p.from).length() / p.radius
				else:
					t = x / float(ATLAS_WIDTH - 1)
				img.set_pixel(p.rect.position.x + x, p.rect.position.y + y, _stop_color(p.stops, t) * p.tint)
	return ImageTexture.create_from_image(img)


## One part as a standalone SVG, for the few places that need a picture. Crops to data-box.
func picture(part: String) -> String:
	var el: Dictionary = parts[part]
	var box := str(el.at.get("data-box", ""))
	var start := _source.find("<g id=\"%s\"" % part)
	if _numbers(box).size() != 4 or start < 0:
		_part = part
		_error(el, "needs data-box=\"x y width height\", and id as its first attribute")
		return ""
	return "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"%s\" width=\"%s\" height=\"%s\">%s</svg>" % [
		box, _numbers(box)[2], _numbers(box)[3], _source.substr(start, _source.find("</g>", start) + 4 - start)]


# --- reading elements --------------------------------------------------------

func _error(el: Dictionary, text: String) -> void:
	errors.append("part \"%s\" (drawing line %d): %s" % [_part, el.line, text])


func _silhouettes(el: Dictionary) -> Array:
	var out := []
	for kid in el.kids:
		if kid.name == "path" and str(kid.at.get("id", "")).ends_with("_s"):
			out.append(kid)
		out += _silhouettes(kid)
	return out


func _collect(el: Dictionary, xf: Transform2D, clip: Variant, out: Array, style: Dictionary) -> void:
	if el.name in ["clipPath", "defs", "title", "desc", "linearGradient", "radialGradient"]:
		return
	if el.name == "use":
		var target: Variant = _ids.get(str(el.at.get("href", el.at.get("xlink:href", ""))).trim_prefix("#"))
		if target == null:
			_error(el, "<use> points at a missing id")
			return
		var moved := xf * _transform(el) * Transform2D(0.0, Vector2(float(el.at.get("x", "0")), float(el.at.get("y", "0"))))
		_collect(target, moved, clip, out, style)
		return
	if el.name != "g" and not el.name in DRAWN:
		_error(el, "<%s> is not supported, draw it as a path" % el.name)
		return
	for a: String in el.at:
		if not a.begins_with("data-") and not a in SHAPE_ATTRIBUTES:
			_error(el, "attribute %s is not supported on <%s>" % [a, el.name])
	xf = xf * _transform(el)
	if el.at.has("clip-path"):
		var target: Variant = _ids.get(_url(el.at["clip-path"]))
		if target == null:
			_error(el, "clip-path points at a missing id")
			return
		var shape := []
		for kid in target.kids:
			var source: Variant = _ids.get(str(kid.at.get("href", "")).trim_prefix("#")) if kid.name == "use" else kid
			if source == null or not source.name in DRAWN:
				_error(el, "the clip-path needs a path, or <use> of one")
				return
			for sub in _subpaths(source):
				shape = _add_region(shape, xf * _transform(kid) * (sub.points as PackedVector2Array))
		clip = shape if clip == null else _intersect(clip, shape)
	style = style.duplicate()
	for a in INHERITED:
		if el.at.has(a):
			style[a] = el.at[a]
	# shortcut: a group's opacity is applied to each shape, so overlapping shapes inside it show through each other
	style.opacity = style.get("opacity", 1.0) * float(el.at.get("opacity", "1"))
	if el.name == "g":
		for kid in el.kids:
			_collect(kid, xf, clip, out, style)
		return
	var alpha: float = style.opacity
	var subs := _subpaths(el)
	if style.get("fill", "#000000") != "none":
		var regions := []
		for sub in subs:
			if sub.points.size() > 2:
				regions = _add_region(regions, xf * (sub.points as PackedVector2Array))
		_emit(out, regions, clip, style.get("fill", "#000000"), alpha * float(style.get("fill-opacity", "1")))
	if style.get("stroke", "none") != "none":
		var regions := []
		for sub in subs:
			regions = _join(regions, _stroke(xf * (sub.points as PackedVector2Array), sub.closed, float(style.get("stroke-width", "1")) * xf.get_scale().x,
				style.get("stroke-linecap", "butt"), style.get("stroke-linejoin", "miter")))
		_emit(out, regions, clip, style.stroke, alpha * float(style.get("stroke-opacity", "1")))


func _emit(out: Array, regions: Array, clip: Variant, paint: String, alpha: float) -> void:
	var box := Rect2()
	for region in regions:
		box = _bounds(region.outer) if box.size == Vector2.ZERO else box.merge(_bounds(region.outer))
	if clip != null:
		regions = _intersect(regions, clip)
	if regions:
		out.append({regions = regions, paint = paint, alpha = alpha, shape = box})


func _url(text: String) -> String:
	return text.trim_prefix("url(#").trim_suffix(")")


func _numbers(text: String) -> PackedFloat64Array:
	var out := PackedFloat64Array()
	for m in _regex("[-+]?(?:\\d+\\.?\\d*|\\.\\d+)(?:[eE][-+]?\\d+)?").search_all(text):
		out.append(float(m.get_string()))
	return out


var _regexes := {}
func _regex(pattern: String) -> RegEx:
	if not _regexes.has(pattern):
		_regexes[pattern] = RegEx.create_from_string(pattern)
	return _regexes[pattern]


func _transform(el: Dictionary) -> Transform2D:
	var xf := Transform2D.IDENTITY
	for m in _regex("(\\w+)\\(([^)]*)\\)").search_all(el.at.get("transform", "")):
		var n := _numbers(m.get_string(2))
		match [m.get_string(1), n.size()]:
			["translate", 1]: xf = xf * Transform2D(0.0, Vector2(n[0], 0))
			["translate", 2]: xf = xf * Transform2D(0.0, Vector2(n[0], n[1]))
			["scale", 1]: xf = xf * Transform2D().scaled(Vector2(n[0], n[0]))
			["scale", 2]: xf = xf * Transform2D().scaled(Vector2(n[0], n[1]))
			["rotate", 1]: xf = xf * Transform2D(deg_to_rad(n[0]), Vector2.ZERO)
			["rotate", 3]: xf = xf * Transform2D(0.0, Vector2(n[1], n[2])) * Transform2D(deg_to_rad(n[0]), Vector2.ZERO) * Transform2D(0.0, -Vector2(n[1], n[2]))
			_: _error(el, "transform \"%s\" is not supported" % m.get_string())
	return xf


## The element as flattened lines: [{points, closed}].
func _subpaths(el: Dictionary) -> Array:
	var a: Dictionary = el.at
	match el.name:
		"circle", "ellipse":
			var r := Vector2(float(a.get("r", a.get("rx", "0"))), float(a.get("r", a.get("ry", "0"))))
			var pts := PackedVector2Array()
			var steps := clampi(ceili(PI / acos(1.0 - TOLERANCE * grain / maxf(maxf(r.x, r.y), 1.0))), 12, 256)
			for i in steps:
				pts.append(Vector2(float(a.get("cx", "0")), float(a.get("cy", "0"))) + Vector2.from_angle(TAU * i / steps) * r)
			return [{points = pts, closed = true}]
		"rect":
			var r := Rect2(float(a.get("x", "0")), float(a.get("y", "0")), float(a.get("width", "0")), float(a.get("height", "0")))
			return [{points = PackedVector2Array([r.position, Vector2(r.end.x, r.position.y), r.end, Vector2(r.position.x, r.end.y)]), closed = true}]
		"polygon":
			var n := _numbers(a.get("points", ""))
			var pts := PackedVector2Array()
			for i in range(0, n.size() - 1, 2):
				pts.append(Vector2(n[i], n[i + 1]))
			return [{points = pts, closed = true}]
	return _path(el)


func _path(el: Dictionary) -> Array:
	var out := []
	var pts := PackedVector2Array()
	var at := Vector2.ZERO
	var start := Vector2.ZERO
	var handle := Vector2.ZERO      # last control point, for S and T
	var last := ""
	for m in _regex("([a-zA-Z])([^a-zA-Z]*(?:[eE][-+]?\\d+[^a-zA-Z]*)*)").search_all(el.at.get("d", "")):
		var cmd := m.get_string(1)
		var up := cmd.to_upper()
		var n := _arc_numbers(m.get_string(2)) if up == "A" else _numbers(m.get_string(2))
		var need: int = {M = 2, L = 2, H = 1, V = 1, C = 6, S = 4, Q = 4, T = 2, A = 7, Z = 0}.get(up, -1)
		if need < 0 or (need == 0 and n.size() > 0) or (need > 0 and (n.is_empty() or n.size() % need != 0)):
			_error(el, "path command %s has the wrong numbers" % cmd)
			return []
		if up == "Z":
			if pts.size() > 1:
				out.append({points = _clean(pts), closed = true})
			pts = PackedVector2Array([start])
			at = start
			last = up
			continue
		for i in range(0, n.size(), need):
			var from := at if cmd != up else Vector2.ZERO
			match up:
				"M", "L":
					at = from + Vector2(n[i], n[i + 1])
					if up == "M" and i == 0:
						if pts.size() > 1:
							out.append({points = _clean(pts), closed = false})
						pts = PackedVector2Array()
						start = at
					pts.append(at)
				"H":
					at.x = from.x + n[i]
					pts.append(at)
				"V":
					at.y = from.y + n[i]
					pts.append(at)
				"C", "S":
					var c1 := (2.0 * at - handle if last in ["C", "S"] else at) if up == "S" else from + Vector2(n[i], n[i + 1])
					var k := i + (0 if up == "S" else 2)
					handle = from + Vector2(n[k], n[k + 1])
					var to := from + Vector2(n[k + 2], n[k + 3])
					_curve(pts, at, c1, handle, to)
					at = to
				"Q", "T":
					handle = (2.0 * at - handle if last in ["Q", "T"] else at) if up == "T" else from + Vector2(n[i], n[i + 1])
					var k := i + (0 if up == "T" else 2)
					var to := from + Vector2(n[k], n[k + 1])
					_curve(pts, at, at.lerp(handle, 2.0 / 3.0), to.lerp(handle, 2.0 / 3.0), to)
					at = to
				"A":
					var to := from + Vector2(n[i + 5], n[i + 6])
					_arc(pts, at, Vector2(absf(n[i]), absf(n[i + 1])), deg_to_rad(n[i + 2]), n[i + 3] != 0.0, n[i + 4] != 0.0, to)
					at = to
			last = up
	if pts.size() > 1:
		out.append({points = _clean(pts), closed = false})
	return out


## Arc flags may be written without spaces ("a3 3 0 106 0"), so they are read one digit at a time.
func _arc_numbers(text: String) -> PackedFloat64Array:
	var out := PackedFloat64Array()
	var number := "\\s*,?\\s*([-+]?(?:\\d+\\.?\\d*|\\.\\d+))"
	for m in _regex(number + number + number + "\\s*,?\\s*([01])\\s*,?\\s*([01])" + number + number).search_all(text):
		for i in range(1, 8):
			out.append(float(m.get_string(i)))
	return out


func _curve(pts: PackedVector2Array, a: Vector2, b: Vector2, c: Vector2, d: Vector2) -> void:
	var bow := maxf((a - 2.0 * b + c).length(), (b - 2.0 * c + d).length())
	var steps := clampi(ceili(sqrt(0.75 * bow / (TOLERANCE * grain))), 1, 64)
	for i in range(1, steps + 1):
		pts.append(a.bezier_interpolate(b, c, d, float(i) / steps))


func _arc(pts: PackedVector2Array, from: Vector2, r: Vector2, tilt: float, large: bool, sweep: bool, to: Vector2) -> void:
	if r.x == 0.0 or r.y == 0.0 or from == to:
		pts.append(to)
		return
	var half := ((from - to) / 2.0).rotated(-tilt)
	r *= maxf(1.0, (half / r).length())
	var k := sqrt(maxf(0.0, 1.0 / (half / r).length_squared() - 1.0)) * (-1.0 if large == sweep else 1.0)
	var c := Vector2(r.x * half.y / r.y, -r.y * half.x / r.x) * k
	var a0 := ((half - c) / r).angle()
	var turn := fposmod(((-half - c) / r).angle() - a0, TAU)
	if not sweep:
		turn -= TAU
	var mid := c.rotated(tilt) + (from + to) / 2.0
	var steps := maxi(2, ceili(absf(turn) / (2.0 * acos(1.0 - TOLERANCE * grain / maxf(maxf(r.x, r.y), 1.0)))))
	for i in range(1, steps):
		pts.append(mid + (Vector2.from_angle(a0 + turn * i / steps) * r).rotated(tilt))
	pts.append(to)


func _clean(pts: PackedVector2Array) -> PackedVector2Array:
	var out := PackedVector2Array()
	for p in pts:
		if out.is_empty() or out[-1].distance_squared_to(p) > 1e-6:
			out.append(p)
	return out


## The same for a closed line, whose last point may also repeat its first.
func _ring(pts: PackedVector2Array) -> PackedVector2Array:
	pts = _clean(pts)
	while pts.size() > 1 and pts[0].distance_squared_to(pts[-1]) < 1e-6:
		pts.remove_at(pts.size() - 1)
	return pts


# --- areas: [{outer, holes}] -------------------------------------------------

## Outer rings run one way and holes the other, so the same rule finds "outside" for both.
func _wind(pts: PackedVector2Array, hole: bool) -> PackedVector2Array:
	if Geometry2D.is_polygon_clockwise(pts) != hole:
		pts.reverse()
	return pts


func _regions(rings: Array) -> Array:
	var out := []
	for ring in rings:
		if ring.size() > 2 and not Geometry2D.is_polygon_clockwise(ring):
			out.append({outer = ring, holes = []})
	for ring in rings:
		if ring.size() > 2 and Geometry2D.is_polygon_clockwise(ring):
			for region in out:
				if Geometry2D.is_point_in_polygon(ring[0], region.outer):
					region.holes.append(ring)
					break
	return out


## Adds one ring of a path: a ring inside another that runs the other way is a hole, anything else joins.
func _add_region(regions: Array, ring: PackedVector2Array) -> Array:
	if ring.size() < 3:
		return regions
	var flip := Geometry2D.is_polygon_clockwise(ring)
	for region in regions:
		if region.get("flip", flip) != flip and Geometry2D.is_point_in_polygon(ring[0], region.outer):
			region.holes.append(_wind(ring, true))
			return regions
	return _join(regions, [{outer = _wind(ring, false), holes = [], flip = flip}])


func _join(regions: Array, more: Array) -> Array:
	for add in more:
		var i := 0
		while i < regions.size():
			var r: Dictionary = regions[i]
			if r.holes.is_empty() and add.holes.is_empty() and _bounds(r.outer).intersects(_bounds(add.outer)):
				var both := _regions(Geometry2D.merge_polygons(r.outer, add.outer))
				if both.size() == 1:
					both[0].flip = add.get("flip", false)
					add = both[0]
					regions.remove_at(i)
					i = 0
					continue
			i += 1
		regions.append(add)
	return regions


func _intersect(regions: Array, clip: Array) -> Array:
	var out := []
	for region in regions:
		for c in clip:
			var now := _regions(Geometry2D.intersect_polygons(region.outer, c.outer))
			for hole in region.holes + c.holes:
				now = _subtract(now, hole)
			out += now
	return out


func _subtract(regions: Array, hole: PackedVector2Array) -> Array:
	var out := []
	for region in regions:
		var now := _regions(Geometry2D.clip_polygons(region.outer, hole))
		for r in now:
			r.holes += region.holes
		out += now
	return out


## Splits an area with holes into plain polygons by cutting through the middle of each hole.
func _without_holes(outer: PackedVector2Array, holes: Array) -> Array:
	if holes.is_empty():
		return [outer]
	var box := _bounds(outer).grow(10.0)
	var x := _bounds(holes[0]).get_center().x
	var out := []
	for half in [Rect2(box.position, Vector2(x - box.position.x, box.size.y)), Rect2(x, box.position.y, box.end.x - x, box.size.y)]:
		for piece in Geometry2D.intersect_polygons(outer, _corners(half)):
			for rest in Geometry2D.clip_polygons(piece, holes[0]):
				var inside := holes.slice(1).filter(func(h): return not Geometry2D.intersect_polygons(rest, h).is_empty())
				out += _without_holes(rest, inside)
	return out


func _grow(pts: PackedVector2Array, by: float) -> Array:
	var out := []
	for ring in Geometry2D.offset_polygon(_wind(Transform2D().scaled(Vector2.ONE * PRECISE) * pts, false), by * PRECISE, Geometry2D.JOIN_ROUND):
		out.append(_clean(Transform2D().scaled(Vector2.ONE / PRECISE) * ring))
	return out


func _stroke(pts: PackedVector2Array, closed: bool, width: float, cap: String, join: String) -> Array:
	var ends: int = Geometry2D.END_JOINED if closed else {butt = Geometry2D.END_BUTT, square = Geometry2D.END_SQUARE}.get(cap, Geometry2D.END_ROUND)
	var out := []
	for ring in Geometry2D.offset_polyline(Transform2D().scaled(Vector2.ONE * PRECISE) * pts, width * PRECISE / 2.0,
			Geometry2D.JOIN_MITER if join == "miter" else Geometry2D.JOIN_ROUND, ends):
		out.append(_clean(Transform2D().scaled(Vector2.ONE / PRECISE) * ring))
	return _regions(out)


func _bounds(pts: PackedVector2Array) -> Rect2:
	var r := Rect2(pts[0], Vector2.ZERO)
	for p in pts:
		r = r.expand(p)
	return r


func _corners(r: Rect2) -> PackedVector2Array:
	return PackedVector2Array([r.position, Vector2(r.position.x, r.end.y), r.end, Vector2(r.end.x, r.position.y)])


# --- triangles ---------------------------------------------------------------

func _grid_cut(piece: PackedVector2Array, cell: float) -> Array:
	if cell <= 0.0:
		return [piece]
	var out := []
	var box := _bounds(piece)
	for x in range(floori(box.position.x / cell), ceili(box.end.x / cell)):
		for strip in Geometry2D.intersect_polygons(piece, _corners(Rect2(x * cell, box.position.y - 1.0, cell, box.size.y + 2.0))):
			var b := _bounds(strip)
			for y in range(floori(b.position.y / cell), ceili(b.end.y / cell)):
				out += Geometry2D.intersect_polygons(strip, _corners(Rect2(x * cell, y * cell, cell, cell)))
	return out


func _area(pts: PackedVector2Array) -> float:
	var sum := 0.0
	for i in pts.size():
		sum += pts[i - 1].cross(pts[i])
	return absf(sum) / 2.0


func _triangulate(m: Dictionary, seen: Dictionary, pts: PackedVector2Array, paint: Dictionary) -> void:
	pts = _ring(pts)
	if pts.size() < 3 or _area(pts) < 0.002:
		return
	var tris := Geometry2D.triangulate_polygon(pts)
	if tris.is_empty():
		for convex in Geometry2D.decompose_polygon_in_convex(pts):
			for i in range(2, convex.size()):
				_add_triangle(m, seen, [convex[0], convex[i - 1], convex[i]], paint)
		if Geometry2D.decompose_polygon_in_convex(pts).is_empty():
			errors.append("part \"%s\": a shape near (%d, %d) crosses itself, redraw that path without crossing lines" % [_part, pts[0].x, pts[0].y])
		return
	for i in range(0, tris.size(), 3):
		_add_triangle(m, seen, [pts[tris[i]], pts[tris[i + 1]], pts[tris[i + 2]]], paint)


func _add_triangle(m: Dictionary, seen: Dictionary, corners: Array, paint: Dictionary) -> void:
	var tri := PackedInt32Array()
	for p: Vector2 in corners:
		var key := Vector2i(roundi(p.x * 1000.0), roundi(p.y * 1000.0))
		if not seen.has(key):
			seen[key] = m.points.size()
			_vertex(m, p, p, 1.0, paint)
		tri.append(seen[key])
	if tri[0] != tri[1] and tri[1] != tri[2] and tri[0] != tri[2]:
		m.polygons.append(tri)


## A rim around a ring. Vertex alpha runs 1 to 0 across it; the shader turns that into a one-pixel soft edge.
func _fringe(m: Dictionary, ring: PackedVector2Array, paint: Dictionary) -> void:
	var first: int = m.points.size()
	var n := ring.size()
	if not m.has("anchor"):
		m.anchor = {}
	for i in n:
		var p := ring[i]
		var a := (p - ring[i - 1]).normalized()
		var b := (ring[(i + 1) % n] - p).normalized()
		var out := Vector2(a.y, -a.x) + Vector2(b.y, -b.x)
		out = out.normalized() if out.length() > 0.01 else a
		var miter := minf(1.0 / maxf(out.dot(Vector2(a.y, -a.x)), 0.01), 2.5)
		_vertex(m, p, p, 1.0, paint)
		m.anchor[m.points.size()] = p      # the rim bends with the edge it belongs to
		_vertex(m, p + out * FRINGE * grain * miter, p, 0.0, paint)
	for i in n:
		var j := (i + 1) % n
		m.polygons.append(PackedInt32Array([first + 2 * i, first + 2 * j, first + 2 * j + 1]))
		m.polygons.append(PackedInt32Array([first + 2 * i, first + 2 * j + 1, first + 2 * i + 1]))


func _densify(ring: PackedVector2Array, cell: float) -> PackedVector2Array:
	if cell <= 0.0:
		return ring
	var out := PackedVector2Array()
	for i in ring.size():
		var a := ring[i]
		var b := ring[(i + 1) % ring.size()]
		var cuts := [0.0]
		for axis in 2:
			if absf(b[axis] - a[axis]) > 1e-6:
				for k in range(ceili(minf(a[axis], b[axis]) / cell), floori(maxf(a[axis], b[axis]) / cell) + 1):
					cuts.append((k * cell - a[axis]) / (b[axis] - a[axis]))
		cuts.sort()
		for t in cuts:
			out.append(a.lerp(b, t))
	return _ring(out)


func _vertex(m: Dictionary, p: Vector2, paint_at: Vector2, cover: float, paint: Dictionary) -> void:
	m.points.append(p)
	m.uv.append(_uv(paint, paint_at))
	m.colors.append(Color(1, 1, 1, cover))


# --- paint atlas -------------------------------------------------------------

var _height := 0
var _tiles := 0
var _tile_y := 0


func _paint(fill: String, alpha: float, tint: Color, box: Rect2, shape: Rect2) -> Dictionary:
	var key := "%s %s %s" % [fill, alpha, tint.to_html()]
	var grad: Variant = null
	if fill.begins_with("url("):
		grad = _ids.get(_url(fill))
		if grad == null or not grad.name in ["linearGradient", "radialGradient"]:
			errors.append("part \"%s\": gradient %s is missing" % [_part, fill])
			return {}
		if grad.at.has("gradientTransform") or grad.at.has("href"):
			errors.append("part \"%s\": gradient %s uses gradientTransform or href, write its points out instead" % [_part, fill])
			return {}
	elif not Color.html_is_valid(fill):
		errors.append("part \"%s\": colour \"%s\" is not a #RRGGBB value" % [_part, fill])
		return {}
	var radial: bool = grad != null and grad.name == "radialGradient"
	var per_shape: bool = grad != null and grad.at.get("gradientUnits", "objectBoundingBox") != "userSpaceOnUse"
	if radial:
		key += str(box)
	if per_shape:
		key += str(shape)
	if _paints.has(key):
		return _paints[key]
	var p := {radial = radial, tint = Color(tint, tint.a * alpha), box = box, from = Vector2.ZERO, to = Vector2.ZERO, stops = []}
	if grad == null:
		p.stops = [[0.0, Color.html(fill)]]
	else:
		var a: Dictionary = grad.at
		for s in grad.kids:
			p.stops.append([float(s.at.get("offset", "0")), Color(Color.html(s.at.get("stop-color", "#000000")), float(s.at.get("stop-opacity", "1")))])
		if radial:
			p.from = Vector2(float(a.get("cx", "0")), float(a.get("cy", "0")))
			p.radius = float(a.get("r", "1"))
		else:
			p.from = Vector2(float(a.get("x1", "0")), float(a.get("y1", "0")))
			p.to = Vector2(float(a.get("x2", "0")), float(a.get("y2", "0")))
		if per_shape:
			if radial:
				errors.append("part \"%s\": radial gradient %s needs gradientUnits=\"userSpaceOnUse\"" % [_part, fill])
				return {}
			p.from = shape.position + p.from * shape.size
			p.to = shape.position + p.to * shape.size
	if radial:
		if _tiles % 2 == 0:
			_tile_y = _height
			_height += TILE
		p.rect = Rect2i((_tiles % 2) * TILE, _tile_y, TILE, TILE)
		_tiles += 1
	else:
		p.rect = Rect2i(0, _height, ATLAS_WIDTH, ROW)
		_height += ROW
	_paints[key] = p
	return p


func _uv(p: Dictionary, at: Vector2) -> Vector2:
	if p.radial:
		return Vector2(p.rect.position) + Vector2(1.5, 1.5) + (at - p.box.position) / p.box.size * (TILE - 3)
	var along: Vector2 = p.to - p.from
	var t: float = 0.5 if along == Vector2.ZERO else (at - p.from).dot(along) / along.length_squared()
	return Vector2(0.5 + t * (ATLAS_WIDTH - 1), p.rect.position.y + ROW / 2.0)


func _stop_color(stops: Array, t: float) -> Color:
	for i in stops.size():
		if t <= stops[i][0]:
			if i == 0:
				return stops[0][1]
			return stops[i - 1][1].lerp(stops[i][1], (t - stops[i - 1][0]) / maxf(stops[i][0] - stops[i - 1][0], 1e-6))
	return stops[-1][1]
