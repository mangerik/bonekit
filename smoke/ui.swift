// ui <pid> rect <name> | drag <x> <y> <x> <y> | double <x> <y> | slow <name> | quick <name> | names | click <name> | hover <name> | move <x> <y> | type <text> | escape | all: the controls of the editor as the system lists them, with the mouse of this machine. Only for a machine of GitHub.
import AppKit
let words = CommandLine.arguments, pid = pid_t(words[1])!
if words[2] == "wide" { print(Int(NSScreen.main!.frame.width)); exit(0) }
if words[2] == "down" || words[2] == "up" { CGEvent(mouseEventSource: nil, mouseType: words[2] == "down" ? .leftMouseDown : .leftMouseUp, mouseCursorPosition: CGEvent(source: nil)!.location, mouseButton: .left)!.post(tap: .cghidEventTap); usleep(80_000); exit(0) }
if words[2] == "chord" { for down in [true, false] { let e = CGEvent(keyboardEventSource: nil, virtualKey: CGKeyCode(words[3])!, keyDown: down)!; e.flags = words[4] == "main" ? .maskCommand : words[4] == "shift" ? .maskShift : []; e.post(tap: .cghidEventTap); usleep(60_000) }; usleep(300_000); exit(0) }
if words[2] == "move" { let down = CGEventSource.buttonState(.combinedSessionState, button: .left); CGEvent(mouseEventSource: nil, mouseType: down ? .leftMouseDragged : .mouseMoved, mouseCursorPosition: CGPoint(x: Double(words[3])!, y: Double(words[4])!), mouseButton: .left)!.post(tap: .cghidEventTap); usleep(60_000); exit(0) }
let app = AXUIElementCreateApplication(pid)
func get(_ e: AXUIElement, _ what: String) -> CFTypeRef? { var v: CFTypeRef?; return AXUIElementCopyAttributeValue(e, what as CFString, &v) == .success ? v : nil }
func all(_ e: AXUIElement, _ deep: Int = 0) -> [AXUIElement] { deep > 40 ? [] : [e] + ((get(e, "AXChildren") as? [AXUIElement]) ?? []).flatMap { all($0, deep + 1) } }
func name(_ e: AXUIElement) -> String { for k in ["AXTitle", "AXDescription", "AXValue"] { if let s = get(e, k) as? String, !s.isEmpty { return s } }; return "" }
func mouse(_ kind: CGEventType, _ at: CGPoint) { CGEvent(mouseEventSource: nil, mouseType: kind, mouseCursorPosition: at, mouseButton: .left)!.post(tap: .cghidEventTap); usleep(150_000) }
if words[2] == "move" { mouse(.mouseMoved, CGPoint(x: Double(words[3])!, y: Double(words[4])!)); exit(0) }
func press(_ code: CGKeyCode, _ text: String = "") { for down in [true, false] { let e = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down)!; e.flags = []; if !text.isEmpty { let u = Array(text.utf16); e.keyboardSetUnicodeString(stringLength: u.count, unicodeString: u) }; e.post(tap: .cghidEventTap); usleep(40_000) } }
if words[2] == "all" { for down in [true, false] { let e = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: down)!; e.flags = .maskCommand; e.post(tap: .cghidEventTap); usleep(80_000) }; sleep(1); exit(0) }
if words[2] == "return" { press(36); sleep(1); exit(0) }
if words[2] == "escape" { press(53); sleep(1); exit(0) }
if words[2] == "type" { for c in words[3] { press(0, String(c)) }; sleep(1); exit(0) }
func at(_ i: Int) -> CGPoint { CGPoint(x: Double(words[i])!, y: Double(words[i + 1])!) }
if words[2] == "drag" {
	let a = at(3), b = at(5); mouse(.mouseMoved, a); sleep(1); mouse(.leftMouseDown, a)
	for i in 1...8 { let t = Double(i) / 8; mouse(.leftMouseDragged, CGPoint(x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t)) }
	mouse(.leftMouseUp, b); sleep(2); print("dragged: \(words[3...])"); exit(0)
}
if words[2] == "joint" {
	let i = NSBitmapImageRep(data: try! Data(contentsOf: URL(fileURLWithPath: words[3])))!, k = Double(i.pixelsWide) / NSScreen.main!.frame.width; var a = Int.max, b = Int.max, c = -1, d = -1, p = [Int](repeating: 0, count: 5)
	for y in 0..<i.pixelsHigh { for x in 0..<i.pixelsWide { i.getPixel(&p, atX: x, y: y); if p[0] == 0xE9, p[1] == 0xEE, p[2] == 0xF2 { a = min(a, x); b = min(b, y); c = max(c, x); d = max(d, y) } } }
	if c < 0 { exit(1) }; let h = Double(d - b); print(Int((Double(a + c) / 2 - 0.2975 * h) / k), Int((Double(b) + 0.4437 * h) / k)); exit(0)
}
if words[2] == "double" { let a = at(3); mouse(.mouseMoved, a); sleep(1); for n in [1, 2] { for k in [CGEventType.leftMouseDown, .leftMouseUp] { let e = CGEvent(mouseEventSource: nil, mouseType: k, mouseCursorPosition: a, mouseButton: .left)!; e.setIntegerValueField(.mouseEventClickState, value: Int64(n)); e.post(tap: .cghidEventTap); usleep(50_000) } }; sleep(2); exit(0) }
// The same list with one question for each control in place of up to seven: the editor answers one in each picture that it draws, and without a graphics card that is slow.
func seen(_ e: AXUIElement, _ deep: Int = 0) -> [(AXUIElement, String, String, CGPoint?, CGSize?)] {
	if deep > 40 { return [] }
	var v: CFArray?; AXUIElementCopyMultipleAttributeValues(e, ["AXChildren", "AXRole", "AXTitle", "AXDescription", "AXValue", "AXPosition", "AXSize"] as CFArray, [], &v)
	guard let a = v as? [AnyObject], a.count == 7 else { return [] }
	var at = CGPoint.zero, size = CGSize.zero
	let p = CFGetTypeID(a[5]) == AXValueGetTypeID() && AXValueGetValue(a[5] as! AXValue, .cgPoint, &at), s = CFGetTypeID(a[6]) == AXValueGetTypeID() && AXValueGetValue(a[6] as! AXValue, .cgSize, &size)
	return [(e, a[1] as? String ?? "", a[2...4].compactMap { $0 as? String }.first { !$0.isEmpty } ?? "", p ? at : nil, s ? size : nil)] + ((a[0] as? [AXUIElement]) ?? []).flatMap { seen($0, deep + 1) }
}
if words[2] == "rects" { for (_, role, name, a, b) in seen(app) where !name.isEmpty { if let a, let b { print([role, name.replacingOccurrences(of: "\n", with: " ").replacingOccurrences(of: "\t", with: " "), String(Int(a.x)), String(Int(a.y)), String(Int(b.width)), String(Int(b.height))].joined(separator: "\t")) } }; exit(0) }
if words[2] == "names" { for e in all(app) where !name(e).isEmpty { print(get(e, "AXRole") as? String ?? "", "|", name(e), "|", get(e, "AXValue") ?? "" as CFString) }; exit(0) }
if words[2] == "rects-old" { for e in all(app) where !name(e).isEmpty { if let p = get(e, "AXPosition"), let s = get(e, "AXSize") { var a = CGPoint.zero, b = CGSize.zero; AXValueGetValue(p as! AXValue, .cgPoint, &a); AXValueGetValue(s as! AXValue, .cgSize, &b); print([get(e, "AXRole") as? String ?? "", name(e).replacingOccurrences(of: "\n", with: " ").replacingOccurrences(of: "\t", with: " "), String(Int(a.x)), String(Int(a.y)), String(Int(b.width)), String(Int(b.height))].joined(separator: "\t")) } }; exit(0) }
let high = NSScreen.main!.frame.height; var turns = 0
for _ in 0..<60 {
	if let hit = seen(app).first(where: { $0.2 == words[3] }), let at = hit.3, let size = hit.4 {
		let middle = CGPoint(x: at.x + size.width / 2, y: at.y + size.height / 2)
		if words[2] == "rect" { print(Int(at.x), Int(at.y), Int(size.width), Int(size.height)); exit(0) }
		// The start screen may be longer than the window: what lies outside is scrolled into it.
		if words[2] != "find", words[3].hasPrefix("Take ") || words[3] == "All 19" || words[3] == "Make your own", turns < 12, middle.y > high - 90 || middle.y < 30 {
			turns += 1; mouse(.mouseMoved, CGPoint(x: NSScreen.main!.frame.width * 0.6, y: high * 0.6))
			CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: middle.y > 200 ? -120 : 120, wheel2: 0, wheel3: 0)!.post(tap: .cghidEventTap); sleep(1); continue
		}
		if words[2] != "find" { mouse(.mouseMoved, middle); sleep(1) }
		if words[2] == "slow" { mouse(.leftMouseDown, middle); usleep(1_500_000); mouse(.leftMouseUp, middle); sleep(2) }
		if words[2] == "quick" { for (k, p) in [(CGEventType.leftMouseDown, middle), (.leftMouseUp, middle), (.mouseMoved, CGPoint(x: 5, y: 600))] { CGEvent(mouseEventSource: nil, mouseType: k, mouseCursorPosition: p, mouseButton: .left)!.post(tap: .cghidEventTap) }; sleep(2) }
		if words[2] == "click" { mouse(.leftMouseDown, middle); mouse(.leftMouseUp, middle); sleep(2) }
		print("\(words[2]): \(words[3]) at \(Int(middle.x)) \(Int(middle.y))"); exit(0)
	}
	sleep(1)
}
print("nothing is called \(words[3]); trusted: \(AXIsProcessTrusted()); there are: \(all(app).map(name))"); exit(1)
