extends SceneTree
## Turns old Godot ConfigFile data into the TOML the Rust compiler reads. Needed once per character.
##   godot --headless --path . -s alat/format-lama/ke_toml.gd -- <character folder>          writes character.toml beside character.cfg
##   godot --headless --path . -s alat/format-lama/ke_toml.gd -- <old.cfg> <new.toml>
## Comments and the order of everything stay. Vector2, Rect2 and Color become plain lists of numbers.


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if args.is_empty() or (args.size() == 1 and args[0].ends_with(".cfg")):
		print("usage: godot --headless --path . -s alat/format-lama/ke_toml.gd -- <character folder> | <old.cfg> <new.toml>")
		quit(2)
		return
	var from := args[0] if args.size() > 1 else args[0].path_join("character.cfg")
	var to := args[1] if args.size() > 1 else args[0].path_join("character.toml")
	var text := _converted(from)
	var file := FileAccess.open(to, FileAccess.WRITE) if text else null
	if file == null:
		printerr("ERROR: %s was not converted to %s" % [from, to])
		quit(1)
		return
	file.store_string(text)
	print("wrote ", to)
	quit()


func _converted(path: String) -> String:
	var cfg := ConfigFile.new()
	if cfg.load(path) != OK:
		return ""
	var out: PackedStringArray = []
	var tables: PackedStringArray = []     # groups of entries, which TOML wants after the plain values of their section
	var section := ""
	var found := 0
	var lines := FileAccess.get_file_as_string(path).strip_edges(false).split("\n")
	var i := 0
	while i < lines.size():
		var line := lines[i].strip_edges()
		i += 1
		if line.is_empty():
			out.append("")
		elif line.begins_with(";"):
			out.append("#" + RegEx.create_from_string("(?:Vector2|Rect2|Color)\\(([^)]*)\\)").sub(line.substr(1), "[$1]", true))
		elif line.begins_with("["):
			_end_section(out, tables)
			section = line.trim_prefix("[").get_slice("]", 0)
			out.append("[%s]" % section)
		else:
			var key := line.get_slice("=", 0).strip_edges()
			var value := line
			while _open(value) and i < lines.size():
				value += lines[i]
				i += 1
			if not cfg.has_section_key(section, key):
				printerr("ERROR: %s line %d is not understood: %s" % [path, i, line])
				return ""
			found += 1
			var v: Variant = cfg.get_value(section, key)
			if v is Dictionary and v.values().all(func(entry): return entry is Dictionary):
				tables.append_array(["", "[%s.%s]" % [section, _key(key)]])
				for id in v:
					tables.append("%s = %s" % [_key(id), _toml(v[id])])
			else:
				out.append("%s = %s" % [_key(key), _toml(v)])
	_end_section(out, tables)
	var expected := 0
	for s in cfg.get_sections():
		expected += cfg.get_section_keys(s).size()
	if found != expected:
		printerr("ERROR: %s has %d entries, %d were converted" % [path, expected, found])
		return ""
	return "\n".join(out) + "\n"


func _end_section(out: PackedStringArray, tables: PackedStringArray) -> void:
	if tables:
		while out[-1].is_empty():
			out.remove_at(out.size() - 1)
		out.append_array(tables)
		out.append("")
		tables.clear()


## True while a value still has brackets to close.
func _open(text: String) -> bool:
	var depth := 0
	var quoted := false
	for c in text:
		if c == "\"":
			quoted = not quoted
		elif not quoted:
			depth += int(c in "[{(") - int(c in "]})")
	return depth > 0


func _key(key: String) -> String:
	return key if RegEx.create_from_string("^[A-Za-z0-9_-]+$").search(key) else JSON.stringify(key)


func _toml(v: Variant) -> String:
	match typeof(v):
		TYPE_DICTIONARY:
			return "{ %s }" % ", ".join(v.keys().map(func(k): return "%s = %s" % [_key(k), _toml(v[k])]))
		TYPE_ARRAY:
			return "[%s]" % ", ".join(v.map(_toml))
		TYPE_STRING:
			return JSON.stringify(v)
		TYPE_VECTOR2, TYPE_RECT2, TYPE_COLOR:
			return "[%s]" % var_to_str(v).get_slice("(", 1).trim_suffix(")")
		TYPE_BOOL, TYPE_INT, TYPE_FLOAT:
			return var_to_str(v)
	printerr("ERROR: a %s cannot be written as TOML" % type_string(typeof(v)))
	return "?"
