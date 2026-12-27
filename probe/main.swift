// A probe for a hosted Mac. It opens browsers and clicks in them, so it runs nowhere else.
import AppKit
import ApplicationServices

setbuf(stdout, nil)
guard ProcessInfo.processInfo.environment["RUNNER_ENVIRONMENT"] == "github-hosted" else { fatalError("only on a hosted machine") }
let page = "file://" + CommandLine.arguments[1]
let app = NSApplication.shared
app.setActivationPolicy(.regular)
app.finishLaunching()
let me = getpid()
need(AXIsProcessTrusted(), "no Accessibility")
let screen = NSScreen.screens[0].frame

/// Says why, which `precondition` doesn't in a built program, and ends.
func need(_ so: Bool, _ why: @autoclosure () -> String) { if !so { print("NOT MEASURED: \(why())"); exit(1) } }

/// Waits, and lets AppKit hear what macOS says meanwhile.
func pump(_ seconds: Double) {
    let end = Date(timeIntervalSinceNow: seconds)
    repeat {
        if let e = app.nextEvent(matching: .any, until: min(end, Date(timeIntervalSinceNow: 0.004)), inMode: .default, dequeue: true) { app.sendEvent(e) }
    } while Date() < end
}
func until(_ seconds: Double, _ done: () -> Bool) -> Double? {
    let from = Date()
    repeat { if done() { return Date().timeIntervalSince(from) * 1000 }; pump(0.004) } while Date().timeIntervalSince(from) < seconds
    return nil
}
@discardableResult func run(_ path: String, _ args: [String]) -> String {
    let p = Process(), out = Pipe()
    p.executableURL = URL(fileURLWithPath: path); p.arguments = args; p.standardOutput = out; p.standardError = FileHandle.nullDevice
    try! p.run(); let said = out.fileHandleForReading.readDataToEndOfFile(); p.waitUntilExit()
    return String(decoding: said, as: UTF8.self)
}

func get(_ el: AXUIElement, _ name: String) -> CFTypeRef? { var v: CFTypeRef?; return AXUIElementCopyAttributeValue(el, name as CFString, &v) == .success ? v : nil }
func text(_ el: AXUIElement, _ name: String) -> String { get(el, name) as? String ?? "" }
func names(_ el: AXUIElement) -> [String] { var v: CFArray?; let e = AXUIElementCopyActionNames(el, &v); return e == .success ? v as? [String] ?? [] : ["error \(e.rawValue)"] }
func state(_ el: AXUIElement) -> String { get(el, "AXValue").map { "\($0)" } ?? "none" }
func centre(_ el: AXUIElement) -> CGPoint {
    var at = CGPoint.zero, size = CGSize.zero
    if let v = get(el, "AXPosition") { AXValueGetValue(v as! AXValue, .cgPoint, &at) }
    if let v = get(el, "AXSize") { AXValueGetValue(v as! AXValue, .cgSize, &size) }
    return CGPoint(x: at.x + size.width / 2, y: at.y + size.height / 2)
}

/// A browser, and its window on top.
struct Browser {
    let pid: pid_t
    var el: AXUIElement { AXUIElementCreateApplication(pid) }
    var window: AXUIElement? { (get(el, "AXWindows") as? [AXUIElement])?.first { text($0, "AXSubrole") == "AXStandardWindow" } }
    var title: String { window.map { text($0, "AXTitle") } ?? "" }
    func find(_ label: String) -> AXUIElement? {
        guard let window else { return nil }
        var next = [window], n = 0, plain: AXUIElement?
        while n < next.count, n < 6000 {
            let el = next[n]; n += 1
            if ["AXTitle", "AXDescription", "AXValue"].contains(where: { text(el, $0) == label }) {
                if text(el, "AXRole") != "AXStaticText" { return el }
                plain = plain ?? el
            }
            next += get(el, "AXChildren") as? [AXUIElement] ?? []
        }
        return plain
    }
    /// What can be seen of it, to find out why something isn't there.
    func told() -> String {
        var lines = ["in front \(front()), it is \(pid), windows by the window server \(lying())"]
        for window in get(el, "AXWindows") as? [AXUIElement] ?? [] {
            var next = [(window, 0)]
            while let (el, deep) = next.popLast(), lines.count < 150 {
                lines.append(String(repeating: " ", count: deep) + "\(text(el, "AXRole")) \(text(el, "AXSubrole")) '\(text(el, "AXTitle"))' '\(text(el, "AXDescription"))' \(state(el).prefix(60))")
                next += (get(el, "AXChildren") as? [AXUIElement] ?? []).reversed().map { ($0, deep + 1) }
            }
        }
        return lines.joined(separator: "\n")
    }
    var id: Int64 { lying().first { $0.1 == pid }?.0 ?? 0 }
}
func lying() -> [(Int64, pid_t)] {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
    return all.filter { $0["kCGWindowLayer"] as? Int == 0 && ($0["kCGWindowBounds"] as? [String: Double])?["Height"] ?? 0 > 200 }.map { ($0["kCGWindowNumber"] as! Int64, $0["kCGWindowOwnerPID"] as! pid_t) }
}
func front() -> pid_t { NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0 }
func bring(_ pid: pid_t) -> Bool {
    if pid == me { app.activate(ignoringOtherApps: true) }
    NSRunningApplication(processIdentifier: pid)?.activate(options: [])
    return until(2) { front() == pid } != nil
}
/// How many effects the page's own code has had.
func effects(_ title: String) -> Int { title.hasPrefix("F=") ? Int(title.dropFirst(2).prefix { $0.isNumber }) ?? -1 : -1 }


/// What a click counts as, how far apart its parts are, and how soon the pointer goes back. In milliseconds.
struct Kind { let source: CGEventSourceStateID, gap: Double, back: Double }
let sources: [(String, CGEventSourceStateID)] = [("hardware", .hidSystemState), ("session", .combinedSessionState), ("private", .privateState)]
func since(_ t: CGEventType) -> Double { CGEventSource.secondsSinceLastEventType(.hidSystemState, eventType: t) * 1000 }
func post(_ kind: CGEventType, _ at: CGPoint, _ source: CGEventSource?) {
    let e = CGEvent(mouseEventSource: source, mouseType: kind, mouseCursorPosition: at, mouseButton: .left)!
    if kind != .mouseMoved { e.setIntegerValueField(.mouseEventClickState, value: 1) }
    e.post(tap: .cghidEventTap)
}
func heard(_ t: String) -> Int { Int(t.components(separatedBy: "C=").last!.prefix { $0.isNumber }) ?? -1 }
func label(_ el: AXUIElement) -> String { "\(text(el, "AXRole")) '\(text(el, "AXTitle"))\(text(el, "AXDescription"))'" }
/// What lies at this point by the app's own word, and how many steps up from there the control is.
func hit(_ b: Browser, _ at: CGPoint, _ el: AXUIElement) -> (String, Int?, Double) {
    let from = DispatchTime.now().uptimeNanoseconds
    var found: AXUIElement?
    let e = AXUIElementCopyElementAtPosition(b.el, Float(at.x), Float(at.y), &found)
    let took = Double(DispatchTime.now().uptimeNanoseconds - from) / 1e6
    guard let found else { return ("nothing, error \(e.rawValue)", nil, took) }
    var next: AXUIElement? = found, steps = 0
    while let n = next, steps < 30 { if CFEqual(n, el) { return (label(found), steps, took) }; next = get(n, "AXParent").map { $0 as! AXUIElement }; steps += 1 }
    return (label(found), nil, took)
}
let mine = NSWindow(contentRect: NSRect(x: screen.width - 200, y: 60, width: 190, height: 260), styleMask: [.titled], backing: .buffered, defer: false)
mine.isReleasedWhenClosed = false

func clicks(_ b: Browser) {
    print("\n== source | gap | back after | took | after, median and longest | page heard no click | macOS's count of the last click just after the first of them: least and most ms | the same of movement | pointer back")
    for (name, state0) in sources { for (gap, back) in [(0.0, 0.0), (15, 0), (15, 50)] {
        var after: [Double] = [], deaf = 0, down: [Double] = [], moved: [Double] = [], home = 0, why = ""
        for n in 0..<30 {
            mine.makeKeyAndOrderFront(nil); if !bring(me) { why += "\n  \(n): our window wasn't in front" }; pump(0.05)
            guard let el = ["Own two", "Own one"].lazy.compactMap({ b.find($0) }).first(where: { state($0) != "1" }) else { why += "\n  \(n): neither is off"; continue }
            let pointer = CGEvent(source: nil)!.location, was = b.title, came = Date()
            if !bring(b.pid) { why += "\n  \(n): the browser didn't come" }
            let ready = Date().timeIntervalSince(came) * 1000, at = centre(el), under = hit(b, at, el), top = lying().first?.1 == b.pid
            let source = CGEventSource(stateID: state0), from = Date()
            for kind in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] { post(kind, at, source); if gap > 0 { usleep(UInt32(gap * 1000)) } }
            if back > 0 { usleep(UInt32(back * 1000)) }
            CGWarpMouseCursorPosition(pointer); CGAssociateMouseAndMouseCursorPosition(1)
            usleep(5000); let ago = Date().timeIntervalSince(from) * 1000
            down.append(since(.leftMouseDown) - ago); moved.append(since(.mouseMoved) - ago)
            let took = until(1) { state(el) == "1" }
            if let took { after.append(took) } else { why += "\n  \(n): MISSED, came in \(Int(ready)) ms, its window on top: \(top), under the point \(under.0) \(under.1.map(String.init) ?? "not it"), clicks heard \(heard(b.title) - heard(was)), front now \(front() == b.pid)" }
            if heard(b.title) == heard(was) { deaf += 1 }
            let now = CGEvent(source: nil)!.location; if hypot(now.x - pointer.x, now.y - pointer.y) <= 1 { home += 1 }
        }
        after.sort()
        let t = after.isEmpty ? "never" : String(format: "%.0f, %.0f ms", after[after.count / 2], after.last!)
        print("\(name) | \(Int(gap)) | \(Int(back)) | \(after.count) of 30 | \(t) | \(deaf) | \(String(format: "%.0f to %.0f", down.min() ?? -1, down.max() ?? -1)) | \(String(format: "%.0f to %.0f", moved.min() ?? -1, moved.max() ?? -1)) | \(home)\(why)")
    } }
}
let kinds = ["Native one", "Native check", "Button own", "Role own", "Link here", "Shadow radio", "Shadow button", "Shadow tab", "Shadow tick", "Shadow native", "Own one", "Own two"]
func hits(_ b: Browser, _ what: String) {
    print("\n== \(what): label | names | scrolled | under its middle | steps up to it | ms")
    for name in kinds {
        guard let el = b.find(name) else { print("\(name) | NOT FOUND"); continue }
        let said = AXUIElementPerformAction(el, "AXScrollToVisible" as CFString).rawValue; let first = centre(el); pump(0.2); let at = centre(el), h = hit(b, at, el)
        print("\(name) | \(names(el).joined(separator: " ")) | \(said), \(first == at ? "still" : "moved on") at \(Int(at.x)),\(Int(at.y)) | \(h.0) | \(h.1.map(String.init) ?? "NOT IT") | \(String(format: "%.1f", h.2))")
    }
}
func opened(_ bundle: String) -> Browser {
    var pid: pid_t = 0
    need(until(30) { pid = NSRunningApplication.runningApplications(withBundleIdentifier: bundle).first?.processIdentifier ?? 0; return pid != 0 } != nil, "\(bundle) didn't start")
    let b = Browser(pid: pid)
    // As the hands ask for a page: again every 4 s, since a browser that is starting forgets. Chrome waits after each time, so
    // not more often.
    var asked = Date.distantPast
    need(until(40) {
        if Date().timeIntervalSince(asked) > 4 { asked = Date(); AXUIElementSetAttributeValue(b.el, "AXEnhancedUserInterface" as CFString, kCFBooleanTrue) }
        pump(0.5)
        return b.title.hasPrefix("F=") && b.find("Own two") != nil
    } != nil, "no page in \(bundle):\n\(b.told())")
    return b
}
func tab(_ url: String) { run("/usr/bin/curl", ["-s", "-X", "PUT", "http://127.0.0.1:9333/json/new?" + url]) }


run("/usr/bin/open", ["-n", "-g", "-a", "Google Chrome", "--args", "--no-first-run", "--no-default-browser-check", "--user-data-dir=" + NSTemporaryDirectory() + "names",
    "--remote-debugging-port=9333", "--window-position=0,30", "--window-size=760,\(Int(screen.height) - 60)", page])
let chrome = opened("com.google.Chrome")
hits(chrome, "as it is, from behind")
clicks(chrome)
for (hash, what) in [("long", "a long page"), ("zoom", "a page at 150 %"), ("sticky", "a bar over the top half"), ("cover", "all covered")] {
    tab(page + "%23" + hash)
    _ = until(10) { chrome.title.hasPrefix("F=0") }; pump(1)
    hits(chrome, what)
}
NSRunningApplication(processIdentifier: chrome.pid)?.forceTerminate()
