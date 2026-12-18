extends RefCounted
## Sums up the frame times a measuring scene collected, in ms.


static func summary(frames: PackedFloat64Array) -> String:
	if frames.is_empty():
		return "no frames measured"
	var sorted := frames.duplicate()
	sorted.sort()
	var n := sorted.size()
	var sum := 0.0
	for f in sorted:
		sum += f
	var worst := sorted.slice(maxi(0, n - 5))
	worst.reverse()
	# At 60 Hz a frame on time takes 16.7 ms give or take a little; only past 25 ms was a refresh of the screen really missed.
	return "%d frames: average %.2f ms, median %.2f ms, 99%% under %.2f ms, worst five %s ms, over 16.7 ms: %s, over 25 ms: %s, over 33 ms: %s" % [
		n, sum / n, sorted[n / 2], sorted[int(n * 0.99)], ", ".join(Array(worst).map(func(f): return "%.1f" % f)),
		_share(sorted, 16.7), _share(sorted, 25.0), _share(sorted, 33.0)]


static func _share(frames: PackedFloat64Array, limit: float) -> String:
	var over := Array(frames).filter(func(f): return f > limit).size()
	return "%d (%.1f%%)" % [over, 100.0 * over / frames.size()]
