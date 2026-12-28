// The person types in one window of a browser while something is done in another window of the same one: where their keys go, what
// the page hears, and what gives their window the keyboard back. For a hosted Mac. usage: same <Safari|Google Chrome> <log> <port> <profile>
import AppKit
import ApplicationServices
setbuf(stdout, nil)
guard ProcessInfo.processInfo.environment["RUNNER_ENVIRONMENT"] == "github-hosted" else { fatalError("only on a hosted machine") }
let kind = CommandLine.arguments[1], log = CommandLine.arguments[2], port = CommandLine.arguments[3], profile = CommandLine.arguments[4]
func say(_ s: String) { print("\(kind) | \(s)") }
func nap(_ ms: Double) { usleep(useconds_t(ms * 1000)) }
func now() -> Double { Date().timeIntervalSince1970 * 1000 }
func get(_ el: AXUIElement, _ name: String) -> CFTypeRef? { var v: CFTypeRef?; return AXUIElementCopyAttributeValue(el, name as CFString, &v) == .success ? v : nil }
func text(_ el: AXUIElement, _ name: String) -> String { get(el, name) as? String ?? "" }
func set(_ el: AXUIElement, _ name: String, _ v: CFTypeRef) -> Int32 { AXUIElementSetAttributeValue(el, name as CFString, v).rawValue }
func act(_ el: AXUIElement, _ name: String) -> Int32 { AXUIElementPerformAction(el, name as CFString).rawValue }
func rows() -> [[String: Any]] { ((try? String(contentsOfFile: log, encoding: .utf8)) ?? "").split(separator: "\n").compactMap { (try? JSONSerialization.jsonObject(with: Data($0.utf8))) as? [String: Any] } }
@discardableResult func until(_ most: Double, _ so: () -> Bool) -> Bool { let from = now(); while now() - from < most { if so() { return true }; nap(5) }; return false }
func up(_ who: String) -> Bool { rows().contains { $0["who"] as? String == who && $0["up"] != nil } }
func run(_ args: [String]) { let p = Process(); p.executableURL = URL(fileURLWithPath: "/usr/bin/open"); p.arguments = args; try! p.run(); p.waitUntilExit() }
let hid = CGEventSource(stateID: .hidSystemState)
func key(_ code: CGKeyCode, _ flags: CGEventFlags = []) { for down in [true, false] { let e = CGEvent(keyboardEventSource: hid, virtualKey: code, keyDown: down)!; e.flags = flags; e.post(tap: .cghidEventTap) } }
func show(_ page: String, new: Bool) {
    let url = "http://127.0.0.1:\(port)/\(page)"
    if kind == "Safari" { if new { key(45, .maskCommand); nap(2500) }; run(["-a", kind, url]) }
    else { run(["-n", "-a", kind, "--args", "--no-first-run", "--no-default-browser-check", "--user-data-dir=\(profile)"] + (new ? ["--new-window"] : []) + [url]) }
    if !until(40000, { up(page) }) { say("NO PAGE \(page)"); exit(1) }; nap(1500)
}
// Safari's first window comes late, and takes no page before.
if kind == "Safari" { run(["-a", kind]); nap(6000) }
show("ours", new: false); show("theirs", new: true)
let running = NSWorkspace.shared.runningApplications.filter { $0.localizedName == kind }.min { ($0.launchDate ?? .distantFuture) < ($1.launchDate ?? .distantFuture) }!
let app = AXUIElementCreateApplication(running.processIdentifier)
AXUIElementSetMessagingTimeout(app, 2)
_ = set(app, "AXEnhancedUserInterface", kCFBooleanTrue)
func windows() -> [AXUIElement] { get(app, "AXWindows") as? [AXUIElement] ?? [] }
func window(_ title: String) -> AXUIElement? { windows().first { text($0, "AXTitle").contains(title) } }
func find(_ el: AXUIElement, _ want: String, _ deep: Int = 0) -> AXUIElement? {
    if deep > 45 { return nil }
    if text(el, "AXDescription") == want || text(el, "AXTitle") == want, !["AXWindow", "AXWebArea", "AXStaticText", "AXGroup"].contains(text(el, "AXRole")) { return el }
    for c in get(el, "AXChildren") as? [AXUIElement] ?? [] { if let f = find(c, want, deep + 1) { return f } }; return nil
}
func waitFor(_ window: AXUIElement, _ want: String) -> AXUIElement { var el: AXUIElement?; until(20000) { el = find(window, want); return el != nil }; guard let el else { say("NOT FOUND \(want)"); exit(1) }; return el }
guard let ours = window("Ours"), let theirs = window("Theirs") else { say("NO TWO WINDOWS: \(windows().map { text($0, "AXTitle") })"); exit(1) }
// Side by side, so that a click of the person's always reaches their own.
func place(_ w: AXUIElement, _ x: Double) { var p = CGPoint(x: x, y: 40), s = CGSize(width: 500, height: 500); for _ in 0..<2 { _ = set(w, "AXSize", AXValueCreate(.cgSize, &s)!); _ = set(w, "AXPosition", AXValueCreate(.cgPoint, &p)!) } }
place(ours, 0); place(theirs, 505); nap(1000)
let mine = waitFor(theirs, "Mine"), controls = Dictionary(uniqueKeysWithValues: ["City", "Note", "Letter", "Buy", "News", "Large", "Volume", "Bare"].map { ($0, waitFor(ours, $0)) })
func middle(_ el: AXUIElement) -> CGPoint { var p = CGPoint.zero, s = CGSize.zero; if let v = get(el, "AXPosition") { AXValueGetValue(v as! AXValue, .cgPoint, &p) }; if let v = get(el, "AXSize") { AXValueGetValue(v as! AXValue, .cgSize, &s) }; return CGPoint(x: p.x + s.width / 2, y: p.y + s.height / 2) }
func theirClick() { let at = middle(mine); for t in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] { CGEvent(mouseEventSource: hid, mouseType: t, mouseCursorPosition: at, mouseButton: .left)?.post(tap: .cghidEventTap); nap(25) } }
func keyed() -> String { guard let w = get(app, "AXFocusedWindow") else { return "none" }; let t = text(w as! AXUIElement, "AXTitle"); return t.contains("Theirs") ? "theirs" : t.contains("Ours") ? "OURS" : t }
func focused() -> String { guard let e = get(app, "AXFocusedUIElement") else { return "none" }; let el = e as! AXUIElement; let d = text(el, "AXDescription"); return d.isEmpty ? text(el, "AXRole") : d }
say("ours at \(middle(controls["City"]!)), theirs at \(middle(mine)), front \(running.isActive)")
let yes = kCFBooleanTrue!; var n = 0
func c(_ name: String) -> AXUIElement { controls[name]! }
func put(_ name: String) -> Int32 { n += 1; return set(c(name), "AXValue", "Text \(n)" as CFString) }
let ways: [(String, () -> [Int32])] = [
    ("nothing", { [] }),
    ("City: value only", { [put("City")] }), ("Note: value only", { [put("Note")] }), ("Letter: value only", { [put("Letter")] }),
    ("City: focus only", { [set(c("City"), "AXFocused", yes)] }),
    ("City: focus, value", { [set(c("City"), "AXFocused", yes), put("City")] }),
    ("City: focus, value, focus back on their text", { [set(c("City"), "AXFocused", yes), put("City"), set(mine, "AXFocused", yes)] }),
    ("City: focus, value, their window main", { [set(c("City"), "AXFocused", yes), put("City"), set(theirs, "AXMain", yes)] }),
    ("City: focus, value, their window raised", { [set(c("City"), "AXFocused", yes), put("City"), act(theirs, "AXRaise")] }),
    ("City: focus, value, their window main, focus back", { [set(c("City"), "AXFocused", yes), put("City"), set(theirs, "AXMain", yes), set(mine, "AXFocused", yes)] }),
    ("Letter: focus, value, focus back on their text", { [set(c("Letter"), "AXFocused", yes), put("Letter"), set(mine, "AXFocused", yes)] }),
    ("Buy: press", { [act(c("Buy"), "AXPress")] }), ("News: press", { [act(c("News"), "AXPress")] }), ("Large: press", { [act(c("Large"), "AXPress")] }),
    ("Volume: value", { n += 1; return [set(c("Volume"), "AXValue", NSNumber(value: 20 + n % 50))] }), ("Volume: one step up", { [act(c("Volume"), "AXIncrement")] }), ("Bare: press", { [act(c("Bare"), "AXPress")] }),
]
for (what, does) in ways {
    // Letters, Return and Space; and once more what gives the focus.
    for round in 0..<(what.contains("focus") ? 6 : 3) {
        let code: CGKeyCode = [14, 36, 49][round % 3], name = ["letters", "Return", "Space"][round % 3]
        // Their window has the keyboard and their text the cursor, and one key shows it.
        theirClick(); nap(250); let ready = rows().count; key(0)
        guard until(3000, { rows().dropFirst(ready).contains { $0["who"] as? String == "theirs" && $0["key"] != nil } }) else { say("\(what) \(round): THEY AREN'T IN THEIR WINDOW: \(keyed())"); continue }
        nap(100); let had = rows().count, before = (keyed(), focused())
        var sent = 0, stop = false; let done = DispatchSemaphore(value: 0)
        Thread.detachNewThread { while !stop { key(code); sent += 1; nap(40) }; done.signal() }
        nap(200); let from = now(), said = does(), took = now() - from; let right = (keyed(), focused())
        nap(1000); let after = (keyed(), focused()); stop = true; done.wait(); nap(400)
        let new = rows().dropFirst(had), keys = new.filter { $0["key"] != nil }, theirsGot = keys.filter { $0["who"] as? String == "theirs" && $0["in"] as? String == "Mine" }
        let stray = keys.filter { $0["who"] as? String == "ours" }, times = stray.compactMap { $0["at"] as? Double }
        let heard = new.filter { $0["on"] != nil }.map { "\($0["on"]!) \($0["of"]!)=\(String(describing: $0["value"]!).prefix(24))" }
        var short: [String] = []; for h in heard where short.last != h { short.append(h) }
        let windows = new.compactMap { r in (r["window"] as? String).map { "\(r["who"]!) \($0)" } }
        say("\(what), \(name) \(round): said \(said) in \(String(format: "%.1f", took)) ms; lost to them \(sent - theirsGot.count) of \(sent), in our page \(stray.count)\(times.isEmpty ? "" : " over \(Int(times.last! - times.first!)) ms, first \(Int(times.first! - from)) ms after"); before \(before), at once \(right), after 1 s \(after); our text in THEIR field \(n > 0 && text(mine, "AXValue").contains("Text \(n)")); ours '\(["City", "Note", "Letter"].map { text(c($0), "AXValue").replacingOccurrences(of: "\n", with: "⏎").prefix(14) }.joined(separator: "|"))'; heard \(short.prefix(8)); \(windows)")
        if round == 0, theirsGot.count < sent {
            // How long it lasts by itself.
            let since = now(); var back = false
            while now() - since < 5000 && !back { let k = rows().count; key(14); nap(250); back = rows().dropFirst(k).contains { $0["who"] as? String == "theirs" && $0["key"] != nil } }
            say("   \(back ? "back" : "STILL AWAY") \(Int(now() - from)) ms after it")
        }
    }
}

// The person is in another app, and comes back about when something is done here: by the app switcher or with a click in their window.
let finder = NSWorkspace.shared.runningApplications.first { $0.bundleIdentifier == "com.apple.finder" }!
let steps = ways.filter { ["City: focus only", "City: focus, value", "City: focus, value, focus back on their text", "City: value only", "News: press"].contains($0.0) }
for (what, does) in steps { for how in ["switches", "clicks"] { for after in [-100.0, -50, 0, 50, 100, 500, 2000] {
    theirClick(); nap(200); finder.activate(options: []); until(2000) { finder.isActive }; nap(300)
    let had = rows().count, at = now() + 200; var said: [Int32] = [], sent = 0
    let done = DispatchSemaphore(value: 0)
    Thread.detachNewThread { nap(at - now()); said = does(); done.signal() }
    nap(max(0, at + after - (how == "clicks" ? 25 : 0) - now()))
    if how == "clicks" { theirClick() } else { running.activate(options: []) }
    for _ in 0..<15 { key(14); sent += 1; nap(40) }
    done.wait(); nap(300)
    let keys = rows().dropFirst(had).filter { $0["key"] != nil }, got = keys.filter { $0["who"] as? String == "theirs" }.count, stray = keys.filter { $0["who"] as? String == "ours" }.count
    say("back \(how) \(Int(after)) ms after | \(what): said \(said); of \(sent): \(got) theirs, \(stray) IN OURS, \(sent - got - stray) neither; at the end \(keyed()), \(focused()); our text in THEIR field \(n > 0 && text(mine, "AXValue").contains("Text \(n)"))")
} } }
