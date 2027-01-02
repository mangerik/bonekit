import CoreGraphics
let pid = Int(CommandLine.arguments[1])!
let all = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as? [[String: Any]] ?? []
for w in all where w[kCGWindowOwnerPID as String] as? Int == pid {
	print("window:", w[kCGWindowLayer as String] ?? "", w[kCGWindowIsOnscreen as String] ?? "not on the screen", w[kCGWindowBounds as String] ?? "")
}
