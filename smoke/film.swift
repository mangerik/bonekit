// Saves films with the packed editor on a Mac, by the names of the buttons, and opens each with AVFoundation.
//   film <Bonekit Editor.app> <thing> <picture prefix> <button>...     "save" answers the save window, "until:x" waits
//   film --plays <folder>
//   "scroll:x" turns the wheel over the list of movements until x is in sight, and presses it
import AVFoundation
import AppKit

func attribute(_ e: AXUIElement, _ name: String) -> CFTypeRef? { var v: CFTypeRef?; return AXUIElementCopyAttributeValue(e, name as CFString, &v) == .success ? v : nil }
// Each control with its words, with one question for each: see ui.swift.
func told(_ e: AXUIElement, _ deep: Int = 0) -> [(AXUIElement, [String])] {
    if deep > 40 { return [] }
    var v: CFArray?; AXUIElementCopyMultipleAttributeValues(e, ["AXChildren", "AXTitle", "AXDescription", "AXValue", "AXHelp"] as CFArray, [], &v)
    guard let a = v as? [AnyObject], a.count == 5 else { return [] }
    return [(e, a[1...].compactMap { $0 as? String }.filter { !$0.isEmpty })] + ((a[0] as? [AXUIElement]) ?? []).flatMap { told($0, deep + 1) }
}
func shot(_ name: String) { let p = Process(); p.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture"); p.arguments = ["-x", "out/\(name).png"]; try? p.run(); p.waitUntilExit() }
func fail(_ why: String) -> Never { shot("failed"); print("FAILED \(why)"); exit(1) }
let args = Array(CommandLine.arguments.dropFirst())
setbuf(stdout, nil)

if args[0] == "--plays" {
    let folder = URL(fileURLWithPath: args[1])
    for f in try! FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil).sorted(by: { $0.path < $1.path }) where f.pathExtension == "mp4" {
        let asset = AVURLAsset(url: f), done = DispatchSemaphore(value: 0)
        Task {
            let track = try await asset.loadTracks(withMediaType: .video)[0]
            let size = try await track.load(.naturalSize), long = try await asset.load(.duration).seconds, plays = try await asset.load(.isPlayable), rate = try await track.load(.nominalFrameRate)
            let reader = try AVAssetReader(asset: asset), out = AVAssetReaderTrackOutput(track: track, outputSettings: [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange])
            reader.add(out); reader.startReading(); var n = 0
            while let s = out.copyNextSampleBuffer() { if CMSampleBufferGetImageBuffer(s) != nil { n += 1 } }
            print("PLAYS on macOS: \(f.lastPathComponent), playable \(plays), \(Int(size.width)) x \(Int(size.height)), \(rate)/s, \(long) s, \(n) pictures read, status \(reader.status.rawValue)")
            let maker = AVAssetImageGenerator(asset: asset); maker.requestedTimeToleranceBefore = .zero; maker.requestedTimeToleranceAfter = .zero
            let image = try await maker.image(at: CMTime(seconds: long / 2, preferredTimescale: 600)).image
            try NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: "out/macos-\(f.deletingPathExtension().lastPathComponent).png"))
            done.signal()
        }
        if done.wait(timeout: .now() + 120) == .timedOut { print("FAILED \(f.lastPathComponent) was not read"); exit(1) }
    }
    exit(0)
}

print("trusted \(AXIsProcessTrusted())")
let configuration = NSWorkspace.OpenConfiguration(); configuration.arguments = [args[1]]; configuration.createsNewApplicationInstance = true
var app: NSRunningApplication?
NSWorkspace.shared.openApplication(at: URL(fileURLWithPath: args[0]), configuration: configuration) { a, e in app = a; if let e { print("open: \(e)") } }
for _ in 0..<60 where app == nil { RunLoop.main.run(until: Date() + 0.5) }
guard let app else { fail("it did not start") }
sleep(8); app.activate(); sleep(2)
let root = AXUIElementCreateApplication(app.processIdentifier)
func find(_ name: String, whole: Bool) -> AXUIElement? { told(root).first { $0.1.contains { whole ? $0 == name : $0.contains(name) } }?.0 }
func until(_ name: String, _ seconds: Double, whole: Bool = false) -> AXUIElement { let end = Date() + seconds; while Date() < end { if let e = find(name, whole: whole) { return e }; usleep(300_000) }; print(Set(told(root).flatMap(\.1)).sorted().joined(separator: " | ")); fail("never: \(name)") }
func key(_ code: CGKeyCode, _ flags: CGEventFlags = []) { for down in [true, false] { let e = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down)!; e.flags = flags; e.post(tap: .cghidEventTap); usleep(60_000) } }
func click(_ e: AXUIElement) {
    var p = CGPoint.zero, s = CGSize.zero
    AXValueGetValue(attribute(e, "AXPosition") as! AXValue, .cgPoint, &p); AXValueGetValue(attribute(e, "AXSize") as! AXValue, .cgSize, &s)
    let at = CGPoint(x: p.x + s.width / 2, y: p.y + s.height / 2)
    for kind in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] { CGEvent(mouseEventSource: nil, mouseType: kind, mouseCursorPosition: at, mouseButton: .left)!.post(tap: .cghidEventTap); usleep(kind == .mouseMoved ? 500_000 : 120_000) }
}
var n = 0
for step in args.dropFirst(3) {
    if step.hasPrefix("until:") { _ = until(String(step.dropFirst(6)), 300); print("SEEN \(step.dropFirst(6))") }
    else if step.hasPrefix("save:") {
        click(until("Save the film", 60, whole: true)); sleep(3)
        // On a Mac without a graphics card the save window can take longer than that, and a key pressed before it is lost.
        let end = Date() + 180; while find("Save As:", whole: false) == nil && Date() < end { usleep(500_000) }
        print("SAVE WINDOW \(find("Save As:", whole: false) != nil)"); sleep(2)
        NSPasteboard.general.clearContents(); NSPasteboard.general.setString(String(step.dropFirst(5)), forType: .string)
        key(0, .maskCommand); usleep(300_000); key(9, .maskCommand); sleep(1); shot("\(args[2])-save"); key(36); sleep(1)
    } else if step.hasPrefix("take:") {
        // The save window keeps the name that the editor proposes: the film is waited for in Documents and gets its own name.
        let from = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Documents"), end = Date() + 300; var film: URL?
        while film == nil && Date() < end { film = (try? FileManager.default.contentsOfDirectory(at: from, includingPropertiesForKeys: nil))?.first { $0.pathExtension == "mp4" && !$0.lastPathComponent.hasPrefix(".") }; usleep(500_000) }
        guard let film else { fail("no film for \(step)") }
        sleep(2); try! FileManager.default.moveItem(at: film, to: URL(fileURLWithPath: "out/my films ñ/\(step.dropFirst(5)).mp4")); print("SAVED \(film.lastPathComponent) as \(step.dropFirst(5))")
    } else if step.hasPrefix("scroll:") {
        let name = String(step.dropFirst(7))
        func middle(_ e: AXUIElement) -> CGPoint { var p = CGPoint.zero, s = CGSize.zero; AXValueGetValue(attribute(e, "AXPosition") as! AXValue, .cgPoint, &p); AXValueGetValue(attribute(e, "AXSize") as! AXValue, .cgSize, &s); return CGPoint(x: p.x + s.width / 2, y: p.y + s.height / 2) }
        for _ in 0..<40 {
            let shape = middle(until("9:16", 30, whole: true)), e = find(name, whole: true); var turn: Int32 = -40
            if let e { let y = middle(e).y; if y >= shape.y - 162 && y <= shape.y - 48 { break }; turn = Int32(max(-400, min(400, shape.y - 105 - y))) }
            CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: CGPoint(x: shape.x + 60, y: shape.y - 100), mouseButton: .left)!.post(tap: .cghidEventTap); usleep(200_000)
            CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: turn, wheel2: 0, wheel3: 0)!.post(tap: .cghidEventTap); usleep(500_000)
        }
        click(until(name, 10, whole: true))
    } else if step.hasPrefix("card:") {
        // The cards of a game character begin below what it has already: the wall is turned until the whole card is above the Dock.
        let name = String(step.dropFirst(5)), high = NSScreen.main!.frame.height
        for _ in 0..<30 {
            var p = CGPoint.zero, s = CGSize.zero, last = CGPoint(x: -1, y: -1)
            while p != last { last = p; let e = until(name, 60, whole: true); AXValueGetValue(attribute(e, "AXPosition") as! AXValue, .cgPoint, &p); AXValueGetValue(attribute(e, "AXSize") as! AXValue, .cgSize, &s); usleep(400_000) }
            if p.y + s.height < high - 90 { break }
            CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: CGPoint(x: NSScreen.main!.frame.width * 0.6, y: high * 0.55), mouseButton: .left)!.post(tap: .cghidEventTap); usleep(200_000)
            CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: -80, wheel2: 0, wheel3: 0)!.post(tap: .cghidEventTap); usleep(500_000)
        }
        click(until(name, 10, whole: true))
    } else if step == "keys:save" { key(1, .maskCommand); sleep(2)
    } else if step == "Film" { _ = until("ilm", 60); click(find("Film", whole: true) ?? until("Save as a film", 5, whole: true)) }
    else { click(until(step, 60, whole: true)) }
    sleep(1); n += 1; shot("\(args[2])-\(n)")
}
app.forceTerminate()
print("RESULT \(args[2]) ok")
