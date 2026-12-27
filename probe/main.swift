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

let labels = ["Native one", "Native two", "Native check", "Refusing check", "Button own", "Button none", "Link here", "Link without address", "Div own", "Role own", "Role none", "Button in group", "Role in group",
    "Role deep in group", "Role in group without focus", "Text in group", "Link in group", "Tab in group", "Option in group", "Tick in group", "Switch in group", "Radio in group", "Radio own", "Shadow own", "Minus one", "Dot by label", "Dot by hidden span", "Shadow radio", "Shadow button", "Shadow tab", "Shadow tick", "Shadow native", "Own one", "Own two"]

/// What each names, and what comes of asking for AXPress.
func press(_ b: Browser, _ what: String, _ labels: [String], times: Int) {
    print("\n== \(what): label | role | names | AXPress answered | had an effect, of \(times) | clicks the page heard")
    for label in labels {
        guard let first = b.find(label) else { print("\(label) | NOT FOUND"); continue }
        var all = [first]
        if text(first, "AXRole") == "AXStaticText", let up = get(first, "AXParent") { all.append(up as! AXUIElement) }
        for (n, el) in all.enumerated() {
            let named = names(el).joined(separator: " "); var took = 0, clicks = 0, said: [Int32] = []
            for _ in 0..<times {
                let before = b.title; let c = { (t: String) in Int(t.components(separatedBy: "C=").last!.prefix { $0.isNumber }) ?? 0 }
                said.append(AXUIElementPerformAction(el, "AXPress" as CFString).rawValue)
                if until(0.4, { effects(b.title) > effects(before) }) != nil { took += 1 }
                clicks += c(b.title) - c(before)
            }
            print("\(label)\(n == 1 ? " (what it is in)" : "") | \(text(el, "AXRole")) | \(named) | \(Set(said).map(String.init).joined(separator: " ")) | \(took) | \(clicks)")
        }
    }
}

enum Way: String, CaseIterable {
    case event = "behind, made as AppKit's event for that window", sky = "behind, the same by SkyLight", plain = "behind, posted to the process", fields = "behind, with the window's number", asked = "behind, moved there first, with the window's number"
    case lent = "in front, posted to the process with the window's number", hardware = "in front, as from the hardware", lentEvent = "in front, made as AppKit's event, posted to the process"
    var behind: Bool { ![.lent, .hardware, .lentEvent].contains(self) }
}
typealias SkyPost = @convention(c) (pid_t, CGEvent) -> Void
let skyPost: SkyPost? = dlopen("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight", RTLD_NOW).flatMap { dlsym($0, "SLEventPostToPid") }.map { unsafeBitCast($0, to: SkyPost.self) }
print("SkyLight's call is \(skyPost == nil ? "missing" : "there")")
func click(_ b: Browser, _ at: CGPoint, _ way: Way) {
    let source = CGEventSource(stateID: .hidSystemState), id = b.id
    if way == .event || way == .sky || way == .lentEvent {
        let bounds = (CGWindowListCopyWindowInfo([.optionIncludingWindow], CGWindowID(id)) as? [[String: Any]])?.first?["kCGWindowBounds"] as? [String: Double] ?? [:]
        let inside = NSPoint(x: at.x - (bounds["X"] ?? 0), y: (bounds["Height"] ?? 0) - (at.y - (bounds["Y"] ?? 0)))
        for (n, kind) in [NSEvent.EventType.mouseMoved, .leftMouseDown, .leftMouseUp].enumerated() {
            let made = NSEvent.mouseEvent(with: kind, location: inside, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: Int(id), context: nil, eventNumber: n, clickCount: n == 0 ? 0 : 1, pressure: kind == .leftMouseDown ? 1 : 0)
            guard let e = made?.cgEvent else { print("no event"); return }
            e.location = at
            e.setIntegerValueField(.mouseEventWindowUnderMousePointer, value: id)
            e.setIntegerValueField(.mouseEventWindowUnderMousePointerThatCanHandleThisEvent, value: id)
            if way == .sky, let post = skyPost { post(b.pid, e) } else { e.postToPid(b.pid) }
            pump(0.015)
        }
        return
    }
    var kinds: [CGEventType] = [.leftMouseDown, .leftMouseUp]
    if way == .asked || way == .hardware { kinds.insert(.mouseMoved, at: 0) }
    for kind in kinds {
        let e = CGEvent(mouseEventSource: source, mouseType: kind, mouseCursorPosition: at, mouseButton: .left)!
        if kind != .mouseMoved { e.setIntegerValueField(.mouseEventClickState, value: 1) }
        if way != .plain && way != .hardware {
            e.setIntegerValueField(.mouseEventWindowUnderMousePointer, value: id)
            e.setIntegerValueField(.mouseEventWindowUnderMousePointerThatCanHandleThisEvent, value: id)
        }
        way == .hardware ? e.post(tap: .cghidEventTap) : e.postToPid(b.pid)
        pump(0.015)
    }
}

let mine = NSWindow(contentRect: .zero, styleMask: [.titled], backing: .buffered, defer: false)
mine.isReleasedWhenClosed = false
/// Chooses one and the other in turn, up to 15 times. After none of 5 it is clear.
func clicks(_ b: Browser, _ what: String, _ pair: [String]) {
    print("\n== \(what): way | their window | took | after, median and longest | the front moved | the pointer moved | the browser's window came over theirs")
    for way in Way.allCases {
        for covers in [false, true] {
            mine.setFrame(covers ? NSRect(x: 0, y: 0, width: 760, height: screen.height - 40) : NSRect(x: screen.width - 200, y: 60, width: 190, height: 260), display: true)
            var after: [Double] = [], n = 0, fronts = 0, pointers = 0, overs = 0, why = ""
            while n < 15, !(n >= 5 && after.isEmpty) {
                n += 1
                mine.makeKeyAndOrderFront(nil)
                if !bring(me) { why += " their app wasn't in front;" }
                mine.orderFrontRegardless(); pump(0.1)
                // Whichever of the two is off.
                guard let el = pair.lazy.compactMap({ b.find($0) }).first(where: { state($0) != "1" }) else { why += " neither is off;"; continue }
                let pointer = CGEvent(source: nil)!.location
                if !way.behind { if !bring(b.pid) { why += " the browser didn't come;" } }
                click(b, centre(el), way)
                let took = until(1) { state(el) == "1" }
                if let took { after.append(took) }
                if way.behind {
                    if front() != me { fronts += 1 }
                    let order = lying().map(\.1).filter { $0 == me || $0 == b.pid }
                    if order.first != me { overs += 1 }
                }
                let now = CGEvent(source: nil)!.location
                if hypot(now.x - pointer.x, now.y - pointer.y) > 1 { pointers += 1 }
                if way == .hardware { CGWarpMouseCursorPosition(pointer) }
            }
            after.sort()
            let times = after.isEmpty ? "never" : String(format: "%.0f, %.0f ms", after[after.count / 2], after.last!)
            print("\(way.rawValue) | \(covers ? "over it" : "beside it") | \(after.count) of \(n) | \(times) | \(fronts) | \(pointers) | \(way.behind ? "\(overs)" : "-")\(why)")
        }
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
print("screen \(screen.size), window \(chrome.id)")
press(chrome, "Chrome, our page", labels, times: 3)

// Asking for the names just before each press: what it costs.
for label in ["Button own", "Native check", "Own two"] {
    let el = chrome.find(label)!
    let took = (0..<200).map { _ -> Double in let from = DispatchTime.now().uptimeNanoseconds; _ = names(el); return Double(DispatchTime.now().uptimeNanoseconds - from) / 1e6 }.sorted()
    print(String(format: "names of \(label): median %.2f ms, longest %.2f ms of 200", took[100], took[199]))
}
// What the tick says after a press, on one that lets it be and one that refuses.
for label in ["Native check", "Refusing check"] {
    for _ in 0..<5 {
        let el = chrome.find(label)!, was = state(el), said = AXUIElementPerformAction(el, "AXPress" as CFString).rawValue
        let from = Date(); var seen: [String] = []
        while Date().timeIntervalSince(from) < 1.5 { let s = state(el); if seen.last?.hasSuffix(" " + s) != true { seen.append(String(format: "%.1f ms: ", Date().timeIntervalSince(from) * 1000) + s) }; pump(0.001) }
        print("\(label): was \(was), answered \(said), then \(seen.joined(separator: ", "))")
    }
}
clicks(chrome, "Chrome, our page", ["Own two", "Own one"])
for root in ["document", "body"] {
    tab(page + "%23" + root)
    _ = until(10) { chrome.title.hasPrefix("F=0") }; pump(1)
    press(chrome, "Chrome, one listener on the \(root)", ["Button own", "Button none", "Role none", "Role own", "Native check", "Own two"], times: 2)
}
tab("chrome://settings/onStartup")
let first = "Continue where you left off"
if until(20, { pump(0.3); return chrome.find(first) != nil }) == nil { print("NOT MEASURED: Chrome's settings, \(chrome.title)") } else {
    pump(1)
    var next = [chrome.window!], n = 0, radios: [AXUIElement] = []
    while n < next.count, n < 6000 { let el = next[n]; n += 1; if text(el, "AXRole") == "AXRadioButton", !text(el, "AXDescription").isEmpty || !text(el, "AXTitle").isEmpty { radios.append(el) }; next += get(el, "AXChildren") as? [AXUIElement] ?? [] }
    let named = { (el: AXUIElement) in let t = text(el, "AXTitle"); return t.isEmpty ? text(el, "AXDescription") : t }
    for el in radios { print("\(named(el)) | \(text(el, "AXRole")) \(text(el, "AXSubrole")) | \(names(el).joined(separator: " ")) | \(state(el))") }
    let el = chrome.find(first)!; print("AXPress: \(AXUIElementPerformAction(el, "AXPress" as CFString).rawValue)"); pump(1); print("then \(state(el))")
    if let other = radios.map(named).first(where: { $0 != first && $0.hasPrefix("Open the") }) { clicks(chrome, "Chrome's settings", [first, other]) } else { print("NOT MEASURED: no other radio") }
}
NSRunningApplication(processIdentifier: chrome.pid)?.forceTerminate()

run("/usr/bin/open", ["-g", "-a", "Safari", page])
press(opened("com.apple.Safari"), "Safari, our page", labels, times: 2)
NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.Safari").forEach { $0.forceTerminate() }
