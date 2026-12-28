// What can be known and done with a page's own <select> while it is shut, and what opening it costs. For a hosted Mac.
// usage: list <what it is> <pid> <log>
import AppKit
import ApplicationServices
setbuf(stdout, nil)
guard ProcessInfo.processInfo.environment["RUNNER_ENVIRONMENT"] == "github-hosted" else { fatalError("only on a hosted machine") }
let kind = CommandLine.arguments[1], pid = pid_t(CommandLine.arguments[2])!, log = CommandLine.arguments[3]
let app = AXUIElementCreateApplication(pid)
AXUIElementSetMessagingTimeout(app, 1.5)
func say(_ s: String) { print("\(kind) | \(s)") }
func ms() -> Double { Double(DispatchTime.now().uptimeNanoseconds) / 1e6 }
func r(_ x: Double) -> String { String(format: "%.1f", x) }
func ask(_ el: AXUIElement, _ name: String) -> (Int32, CFTypeRef?) { var v: CFTypeRef?; let e = AXUIElementCopyAttributeValue(el, name as CFString, &v); return (e.rawValue, v) }
func get(_ el: AXUIElement, _ name: String) -> CFTypeRef? { ask(el, name).1 }
func text(_ el: AXUIElement, _ name: String) -> String { get(el, name) as? String ?? "" }
func kids(_ el: AXUIElement, _ name: String = "AXChildren") -> [AXUIElement] { get(el, name) as? [AXUIElement] ?? [] }
func names(_ el: AXUIElement) -> [String] { var n: CFArray?; AXUIElementCopyAttributeNames(el, &n); return n as? [String] ?? [] }
func asks(_ el: AXUIElement) -> [String] { var n: CFArray?; AXUIElementCopyParameterizedAttributeNames(el, &n); return n as? [String] ?? [] }
func actions(_ el: AXUIElement) -> [String] { var n: CFArray?; AXUIElementCopyActionNames(el, &n); return n as? [String] ?? [] }
func takes(_ el: AXUIElement, _ name: String) -> Bool { var b = DarwinBoolean(false); return AXUIElementIsAttributeSettable(el, name as CFString, &b) == .success && b.boolValue }
func set(_ el: AXUIElement, _ name: String, _ v: CFTypeRef) -> Int32 { AXUIElementSetAttributeValue(el, name as CFString, v).rawValue }
func act(_ el: AXUIElement, _ name: String) -> Int32 { AXUIElementPerformAction(el, name as CFString).rawValue }
func nap(_ ms: Double) { usleep(useconds_t(ms * 1000)) }
@discardableResult func until(_ most: Double, _ so: () -> Bool) -> Double? { let from = ms(); while ms() - from < most { if so() { return ms() - from }; usleep(1000) }; return nil }
func brief(_ v: CFTypeRef?) -> String {
    guard let v else { return "-" }
    if CFGetTypeID(v) == AXUIElementGetTypeID() { return "<\(text(v as! AXUIElement, "AXRole")) '\(text(v as! AXUIElement, "AXTitle"))'>" }
    if let a = v as? [AXUIElement] { return "[\(a.prefix(12).map { brief($0) }.joined(separator: ", "))\(a.count > 12 ? " … \(a.count)" : "")]" }
    return String("\(v)".replacingOccurrences(of: "\n", with: " ").prefix(120))
}
func find(_ role: String, _ id: String) -> AXUIElement? {
    var left = 9000
    func go(_ el: AXUIElement, _ deep: Int) -> AXUIElement? {
        left -= 1; if left < 0 || deep > 45 { return nil }
        if text(el, "AXRole") == role, id.isEmpty || text(el, "AXDOMIdentifier") == id { return el }
        for c in kids(el) { if let f = go(c, deep + 1) { return f } }
        return nil
    }
    for w in kids(app, "AXWindows") { if let f = go(w, 0) { return f } }
    return nil
}
func rows() -> [[String: Any]] { ((try? String(contentsOfFile: log, encoding: .utf8)) ?? "").split(separator: "\n").compactMap { try? JSONSerialization.jsonObject(with: Data($0.utf8)) as? [String: Any] } }
func heard(_ known: Int) -> String { rows().dropFirst(known).map { "\($0["what"] ?? "") \($0["control"] ?? "") \($0["value"] ?? "")" }.joined(separator: "; ") }
let level = Int(CGWindowLevelForKey(.popUpMenuWindow))
func menuOpen() -> Bool {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[CFString: Any]] ?? []
    return all.contains { $0[kCGWindowOwnerPID] as? pid_t == pid && $0[kCGWindowLayer] as? Int == level }
}
func front() -> pid_t { RunLoop.main.run(until: Date().addingTimeInterval(0.001)); return NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0 }
let finder = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.finder")[0]
func behind() { finder.activate(options: []); until(3000) { front() == finder.processIdentifier }; nap(150) }
func ahead() -> Double? { NSRunningApplication(processIdentifier: pid)?.activate(options: []); return until(2000) { front() == pid } }
let source = CGEventSource(stateID: .privateState)
let codes: [Character: CGKeyCode] = ["a": 0, "s": 1, "d": 2, "f": 3, "h": 4, "g": 5, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11, "q": 12, "w": 13, "e": 14, "r": 15, "y": 16, "t": 17, "1": 18, "2": 19, "3": 20, "4": 21, "o": 31, "u": 32, "i": 34, "p": 35, "l": 37, "j": 38, "k": 40, "n": 45, "m": 46, " ": 49]
func key(_ code: CGKeyCode, _ c: String?) {
    for down in [true, false] {
        let e = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down)!; e.flags = []
        if let c { let u = Array(c.utf16); e.keyboardSetUnicodeString(stringLength: u.count, unicodeString: u) }
        e.postToPid(pid); nap(down ? 8 : 5)
    }
}
func type(_ s: String, _ gap: Double = 0) { for c in s.lowercased() { key(codes[c] ?? 0, String(c)); if gap > 0 { nap(gap) } } }

for a in ["AXManualAccessibility", "AXEnhancedUserInterface"] { AXUIElementSetAttributeValue(app, a as CFString, kCFBooleanTrue) }
until(20000) { find("AXPopUpButton", "plan") != nil && find("AXPopUpButton", "goes") != nil }
guard let web = find("AXWebArea", ""), let reset = find("AXButton", "reset") else {
    // What is there instead (Safari on macOS 26 had no page in the first run).
    func tree(_ e: AXUIElement, _ d: Int) { if d > 9 { return }; say("\(String(repeating: " ", count: d))\(text(e, "AXRole")) '\(text(e, "AXTitle"))' \(brief(get(e, "AXValue")))"); for c in kids(e).prefix(12) { tree(c, d + 1) } }
    say("NO PAGE; its windows \(kids(app, "AXWindows").count)"); kids(app, "AXWindows").forEach { tree($0, 0) }; exit(1)
}
func list(_ id: String) -> AXUIElement { find("AXPopUpButton", id)! }
func fresh() { behind(); _ = act(reset, "AXPress"); nap(250) }
func shown(_ el: AXUIElement) -> String { let v = text(el, "AXValue"); return v.isEmpty ? text(el, "AXTitle") : v }
behind()
say("in front: \(front() == pid ? "the page" : "Finder")")

func inside(_ el: AXUIElement) -> (AXUIElement?, [AXUIElement]) {
    for c in kids(el) where text(c, "AXRole") == "AXMenu" { let i = kids(c); if !i.isEmpty { return (c, i) } }
    let i = kids(el).filter { text($0, "AXRole") == "AXMenuItem" }; return (nil, i.count > 1 ? i : [])
}

let writer = pid_t(CommandLine.arguments[4])!, heardKeys = CommandLine.arguments[5]
func person() { NSRunningApplication(processIdentifier: writer)?.activate(options: []); until(3000) { front() == writer }; nap(200) }
func start(_ el: AXUIElement) { DispatchQueue.global().async { _ = act(el, "AXPress") } }
func escape() { for down in [true, false] { let e = CGEvent(keyboardEventSource: source, virtualKey: 53, keyDown: down)!; e.flags = []; e.postToPid(pid) } }
func press(_ id: String) { if let b = find("AXButton", id) { _ = act(b, "AXPress"); nap(300) } }
func again() { person(); press("reset"); nap(200) }
func flat(_ el: AXUIElement, _ d: Int = 0) -> [AXUIElement] { let k = kids(el); return k.isEmpty || d > 5 ? [el] : k.flatMap { flat($0, d + 1) } }
func title(_ el: AXUIElement) -> String { let t = text(el, "AXTitle"); return t.isEmpty ? text(el, "AXValue") : t }

// A. Where the open list is told, and what each thing of it says.
do {
    again(); let el = list("group"); start(el); let seen = until(1500) { menuOpen() }; nap(150)
    say("A menu window after \(seen.map(r) ?? "NEVER"), the app's children \(kids(app).map { text($0, "AXRole") }), focused \(brief(get(app, "AXFocusedUIElement")))")
    var p = CGPoint.zero, s = CGSize.zero
    if let v = get(el, "AXPosition") { AXValueGetValue(v as! AXValue, .cgPoint, &p) }; if let v = get(el, "AXSize") { AXValueGetValue(v as! AXValue, .cgSize, &s) }
    var found: AXUIElement?
    for (what, from) in [("app", app), ("system", AXUIElementCreateSystemWide())] { for dy in [0.5, 1.5, 3.0] {
        var hit: AXUIElement?; let e = AXUIElementCopyElementAtPosition(from, Float(p.x + 20), Float(p.y + s.height * dy), &hit).rawValue
        var chain: [String] = [], at = hit
        for _ in 0..<6 { guard let a = at else { break }; chain.append("\(text(a, "AXRole")) '\(title(a))'"); if text(a, "AXRole") == "AXMenu" { found = a }; at = get(a, "AXParent").map { $0 as! AXUIElement } }
        say("A hit by \(what) at \(dy): \(e) \(chain.joined(separator: " < "))")
    } }
    if let f = get(app, "AXFocusedUIElement") { var at: AXUIElement? = (f as! AXUIElement); for _ in 0..<6 { guard let a = at else { break }; if text(a, "AXRole") == "AXMenu" { found = a }; at = get(a, "AXParent").map { $0 as! AXUIElement } } }
    if let m = found ?? inside(el).0 {
        say("A the menu: parent \(brief(get(m, "AXParent"))), actions \(actions(m)), in the app's children \(kids(app).contains { CFEqual($0, m) })")
        for o in flat(m).prefix(8) { say("A   \(text(o, "AXRole")) '\(title(o))' enabled \(brief(get(o, "AXEnabled"))) actions \(actions(o)) under '\(get(o, "AXParent").map { title($0 as! AXUIElement) } ?? "")'") }
        let e = act(m, "AXCancel"), gone = until(800) { !menuOpen() }; say("A AXCancel: said \(e), gone after \(gone.map(r) ?? "NEVER")")
    } else { say("A no menu found") }
    if menuOpen() { let t = ms(); escape(); let gone = until(1500) { !menuOpen() }; say("A Escape: gone after \(gone.map(r) ?? "NEVER") (\(r(ms() - t)))") }
    nap(300)
}

// Opens it, waits until its options are told, and keeps them.
func menu(_ el: AXUIElement) -> AXUIElement? {
    if let m = inside(el).0 { return m }
    if let m = kids(app).first(where: { text($0, "AXRole") == "AXMenu" }), !kids(m).isEmpty { return m }
    guard kind == "Safari" else { return nil }
    if let f = get(app, "AXFocusedUIElement") { var at: AXUIElement? = (f as! AXUIElement); for _ in 0..<4 { guard let a = at else { break }; if text(a, "AXRole") == "AXMenu" { return a }; at = get(a, "AXParent").map { $0 as! AXUIElement } } }
    var p = CGPoint.zero, hit: AXUIElement?; if let v = get(el, "AXPosition") { AXValueGetValue(v as! AXValue, .cgPoint, &p) }
    AXUIElementCopyElementAtPosition(app, Float(p.x + 20), Float(p.y + 8), &hit)
    for _ in 0..<4 { guard let a = hit else { break }; if text(a, "AXRole") == "AXMenu" { return a }; hit = get(a, "AXParent").map { $0 as! AXUIElement } }
    return nil
}
struct Kept { var options: [AXUIElement] = [], names: [String] = [], read = 0.0, shut: Double?, how = "" }
func keep(_ id: String, lent: Bool) -> Kept {
    let el = list(id); var k = Kept(); if lent { _ = ahead() }
    let t = ms(); start(el); var m: AXUIElement?
    until(1200) { m = menu(el); return m != nil }
    if let m { k.options = flat(m); k.names = k.options.map(title) }
    k.read = ms() - t
    if kind == "Safari", let m { k.how = "AXCancel \(act(m, "AXCancel"))"; if until(300, { !menuOpen() }) == nil { k.how += ", Escape"; escape() } } else { k.how = "Escape"; escape() }
    if lent { NSRunningApplication(processIdentifier: writer)?.activate(options: []) }
    k.shut = until(1500) { !menuOpen() }.map { _ in ms() - t }
    return k
}

// B. The page changes the list between reading and pressing. The option wanted is the third: Enterprise.
for (what, id) in [("nothing", ""), ("renamed to 'Delete all'", "rename"), ("order changed", "reorder"), ("all replaced", "replace"), ("removed", "remove")] {
    again(); let k = keep("plan", lent: true); nap(500); let late = menuOpen(); if late { escape(); nap(400) }
    if !id.isEmpty { press(id) }
    guard k.options.count > 2 else { say("B \(what): no options, \(k.names)"); continue }
    let o = k.options[2], known = rows().count
    let says = names(o).compactMap { n -> String? in let (e, v) = ask(o, n); return e == 0 && !["AXWindow", "AXTopLevelUIElement", "AXPosition", "AXSize", "AXFrame"].contains(n) && !brief(v).isEmpty ? "\(n)=\(brief(v))" : nil }
    let el = list("plan"), listNow = brief(get(el, "AXChildren"))
    let e = act(o, "AXPress"); nap(500)
    say("B \(what): read \(k.names) after \(r(k.read)), shut by \(k.how) after \(k.shut.map(r) ?? "NEVER"), came up later \(late); pressed '\(k.names[2])': said \(e), shows '\(shown(list("plan")))', open \(menuOpen()) | page: \(heard(known)) | the kept one says \(says.joined(separator: " ")) | list has \(listNow)")
    if menuOpen() { escape(); nap(400) }
}
for (id, n) in [("alike", 5), ("group", 3), ("alike", 0)] {
    again(); let k = keep(id, lent: true); nap(500); let known = rows().count
    guard k.options.count > n else { say("B \(id) option \(n): only \(k.names)"); continue }
    let e = act(k.options[n], "AXPress"); nap(500); say("B \(id) '\(k.names[n])' of \(k.names), enabled \(brief(get(k.options[n], "AXEnabled"))): said \(e), shows '\(shown(list(id)))' | page: \(heard(known))"); if menuOpen() { escape(); nap(400) }
}

// C. How many of the person's keys it takes, one each 10 ms.
func typing(_ what: String, _ does: () -> String) {
    again(); let before = Set((try? String(contentsOfFile: heardKeys, encoding: .utf8))?.split(separator: "\n") ?? [])
    var on = true, n = Int64.random(in: 1...1_000_000) * 1000; let first = n, done = DispatchSemaphore(value: 0); var at: [Int64: Double] = [:]
    let hid = CGEventSource(stateID: .hidSystemState)
    Thread.detachNewThread {
        while on { n += 1; at[n] = ms(); for down in [true, false] { let e = CGEvent(keyboardEventSource: hid, virtualKey: 7, keyDown: down)!; e.flags = []; e.setIntegerValueField(.eventSourceUserData, value: n); e.post(tap: .cghidEventTap) }; nap(10) }
        done.signal()
    }
    nap(300); let known = rows().count, t = ms(), said = does(), took = ms() - t; nap(500); on = false; done.wait(); nap(400)
    let got = Set((try? String(contentsOfFile: heardKeys, encoding: .utf8))?.split(separator: "\n") ?? []).subtracting(before)
    let lost = at.keys.sorted().filter { !got.contains(Substring("\($0)")) }
    say("C \(what): \(lost.count) of \(n - first) keys lost\(lost.isEmpty ? "" : ", from \(r(at[lost.first!]! - t)) to \(r(at[lost.last!]! - t)) ms"), it took \(r(took)) | \(said) | page: \(heard(known).prefix(300))")
    if menuOpen() { escape(); nap(400) }
}
typing("nothing done") { nap(300); return "" }
for lent in [false, true] { for id in ["plan", "plan", "plan", "long"] {
    typing("\(id), opened \(lent ? "with the front lent" : "from behind"), read and shut") { let k = keep(id, lent: lent); return "\(k.names.count) options after \(r(k.read)), shut after \(k.shut.map(r) ?? "NEVER") by \(k.how), shows '\(shown(list(id)))'" }
} }
do {
    again(); let k = keep("plan", lent: true); nap(500)
    if k.options.count > 1 { typing("a kept option pressed while shut") { let e = act(k.options[1], "AXPress"); let came = until(1000) { shown(list("plan")) == k.names[1] }; return "said \(e), shown after \(came.map(r) ?? "NEVER"), focus \(brief(get(app, "AXFocusedUIElement")))" } }
}
if kind == "Safari" { for lent in [false, true] { typing("Team pressed while open, \(lent ? "front lent" : "from behind")") {
    if lent { _ = ahead() }; let el = list("plan"); start(el); var m: AXUIElement?; until(1200) { m = menu(el); return m != nil }
    guard let m, flat(m).count > 1 else { return "no menu" }
    let e = act(flat(m)[1], "AXPress"), gone = until(1000) { !menuOpen() }; if lent { person() }; nap(200)
    return "said \(e), gone after \(gone.map(r) ?? "NEVER"), shows '\(shown(list("plan")))'"
} } }
