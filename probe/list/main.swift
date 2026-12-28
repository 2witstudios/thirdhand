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
guard let web = find("AXWebArea", ""), let reset = find("AXButton", "reset") else { say("NO PAGE"); exit(1) }
func list(_ id: String) -> AXUIElement { find("AXPopUpButton", id)! }
func fresh() { behind(); _ = act(reset, "AXPress"); nap(250) }
func shown(_ el: AXUIElement) -> String { let v = text(el, "AXValue"); return v.isEmpty ? text(el, "AXTitle") : v }
behind()
say("in front: \(front() == pid ? "the page" : "Finder")")

// 1. What can be read while it is shut.
for id in ["plan", "group"] {
    let el = list(id)
    say("1 \(id): actions \(actions(el)); settable \(names(el).filter { takes(el, $0) }); parameterized \(asks(el))")
    for n in names(el) { let (e, v) = ask(el, n); say("1 \(id): \(n) = \(e == 0 ? brief(v) : "error \(e)")") }
    for n in ["AXVisibleChildren", "AXContents", "AXSelectedChildren", "AXLinkedUIElements", "AXOwns", "AXMenu", "AXShownMenuUIElement", "AXAllowedValues", "AXValueDescription", "AXRows", "AXOptions", "AXChildrenInNavigationOrder"] where !names(el).contains(n) { let (e, v) = ask(el, n); if e == 0 { say("1 \(id): unlisted \(n) = \(brief(v))") } }
    func tree(_ e: AXUIElement, _ d: Int) { if d > 4 { return }; for c in kids(e).prefix(12) { say("1 \(id): \(String(repeating: "  ", count: d))child \(text(c, "AXRole")) title '\(text(c, "AXTitle"))' value '\(brief(get(c, "AXValue")))' actions \(actions(c)) settable \(names(c).filter { takes(c, $0) })"); tree(c, d + 1) } }
    tree(el, 0)
    for from in [el, web] {
        var v: CFTypeRef?; let a = AXUIElementCopyParameterizedAttributeValue(from, "AXTextMarkerRangeForUIElement" as CFString, el, &v).rawValue
        guard a == 0, let v else { say("1 \(id): text marker range from \(text(from, "AXRole")): error \(a)"); continue }
        for n in ["AXStringForTextMarkerRange", "AXAttributedStringForTextMarkerRange", "AXLengthForTextMarkerRange"] { var s: CFTypeRef?; let e = AXUIElementCopyParameterizedAttributeValue(from, n as CFString, v, &s).rawValue; say("1 \(id): \(n) from \(text(from, "AXRole")): \(e) \(brief(s))") }
    }
}
say("1 web area: \(names(web).joined(separator: " ")) | \(asks(web).joined(separator: " "))")
for word in ["Enterprise", "Lima"] {
    for limit in [["AXSearchKey": "AXAnyTypeSearchKey"], ["AXSearchKey": "AXControlSearchKey"]] {
        let q: [String: Any] = ["AXDirection": "AXDirectionNext", "AXImmediateDescendantsOnly": false, "AXResultsLimit": 50, "AXVisibleOnly": false, "AXSearchText": word].merging(limit) { $1 }
        var v: CFTypeRef?; let e = AXUIElementCopyParameterizedAttributeValue(web, "AXUIElementsForSearchPredicate" as CFString, q as CFDictionary, &v).rawValue
        say("1 search \(word) by \(limit.values.first!): \(e) \(brief(v))")
    }
}
if let whole = get(web, "AXValue") { say("1 web area's value: \(brief(whole))") }

// 2. The value set, or an option pressed, while it is shut.
func tried(_ what: String, _ id: String, _ does: (AXUIElement) -> Int32?) {
    fresh(); let el = list(id), known = rows().count, was = shown(el)
    guard let said = does(el) else { say("2 \(what): nothing to do it with"); return }
    nap(500); say("2 \(what): said \(said), shows '\(was)' -> '\(shown(list(id)))', open \(menuOpen()), front \(front() == pid ? "PAGE" : "Finder") | page: \(heard(known))")
    if menuOpen() { key(53, nil); nap(400) }
}
tried("AXValue = Team", "plan") { set($0, "AXValue", "Team" as CFString) }
tried("AXValue = 1", "plan") { set($0, "AXValue", 1 as CFNumber) }
tried("AXIncrement", "plan") { act($0, "AXIncrement") }
tried("AXPress on the first thing inside", "plan") { kids($0).first.map { act($0, "AXPress") } }
tried("AXPick on it", "plan") { kids($0).first.map { act($0, "AXPick") } }
tried("AXSelected on the last thing inside", "plan") { kids($0).last.map { set($0, "AXSelected", kCFBooleanTrue) } }
tried("AXSelectedChildren", "plan") { el in kids(el).last.map { set(el, "AXSelectedChildren", [$0] as CFArray) } }

// 3. Focus from behind, and the option typed at the shut list.
func typed(_ id: String, _ option: String, _ gap: Double = 0, from: String? = nil) {
    fresh(); let el = list(id)
    if let from { let f = set(el, "AXFocused", kCFBooleanTrue); nap(100); type(from); nap(1500); _ = f }
    let known = rows().count, was = shown(el), t = ms()
    let said = set(el, "AXFocused", kCFBooleanTrue), at = until(1000) { get(el, "AXFocused") as? Bool == true }
    type(option, gap); let sent = ms()
    let came = until(1000) { shown(el).lowercased() == option.lowercased() }
    let took = ms() - t; nap(600)
    say("3 '\(option)' at \(id)\(gap > 0 ? ", \(Int(gap)) ms apart" : ""): focus \(said) after \(at.map(r) ?? "never"), sent in \(r(sent - t)), shown \(came == nil ? "NEVER" : "after \(r(took))") | '\(was)' -> '\(shown(list(id)))', open \(menuOpen()), front \(front() == pid ? "PAGE" : "Finder") | page: \(heard(known))")
    if menuOpen() { key(53, nil); nap(400) }
}
for _ in 0..<3 { typed("plan", "Enterprise") }
typed("plan", "Team", 200); typed("alike", "Build 43"); typed("alike", "Build 43", 200); typed("alike", "Build 4", from: "zebra"); typed("alike", "Bundle"); typed("alike", "Bust")
typed("plan", "Quartz"); typed("plan", "Enterprize"); typed("group", "Lima"); typed("group", "Oslo"); typed("long", "Country 173"); typed("goes", "Awful")

// 4. Opening it: from behind, and with the front lent. Read, shut again.
struct Opened { var line = "", options: [AXUIElement] = [], menu: AXUIElement? }
func inside(_ el: AXUIElement) -> (AXUIElement?, [AXUIElement]) {
    for c in kids(el) where text(c, "AXRole") == "AXMenu" { let i = kids(c); if !i.isEmpty { return (c, i) } }
    let i = kids(el).filter { text($0, "AXRole") == "AXMenuItem" }; return (nil, i.count > 1 ? i : [])
}
func open(_ id: String, _ way: String, lent: Bool, then: (Opened) -> String) {
    fresh(); let el = list(id), known = rows().count, before = brief(get(app, "AXFocusedUIElement")), t = ms()
    let came = lent ? ahead() : nil
    if lent && came == nil { say("4 \(id) \(way): the front never came"); return }
    let asked = ms(); var answer: Int32 = -99, answered = 0.0
    DispatchQueue.global().async {
        if way == "click" {
            var p = CGPoint.zero, s = CGSize.zero
            if let v = get(el, "AXPosition") { AXValueGetValue(v as! AXValue, .cgPoint, &p) }; if let v = get(el, "AXSize") { AXValueGetValue(v as! AXValue, .cgSize, &s) }
            for k in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] { CGEvent(mouseEventSource: source, mouseType: k, mouseCursorPosition: CGPoint(x: p.x + s.width / 2, y: p.y + s.height / 2), mouseButton: .left)?.post(tap: .cghidEventTap); nap(15) }
        } else { answer = act(el, way) }
        answered = ms()
    }
    var got = Opened(), seen: Double?, read: Double?
    let end = ms() + 1500
    while ms() < end, read == nil {
        if seen == nil, menuOpen() { seen = ms() - asked }
        let (m, i) = inside(el)
        if !i.isEmpty { got.menu = m; got.options = i; read = ms() - asked }
        usleep(1000)
    }
    let list = got.options.map { text($0, "AXTitle").isEmpty ? shown($0) : text($0, "AXTitle") }, named = ms() - asked
    if seen == nil, menuOpen() { seen = ms() - asked }
    let extra = then(got)
    var how = "by itself"
    if menuOpen() {
        how = "AXCancel"; if let m = got.menu { _ = act(m, "AXCancel") }
        if until(100, { !menuOpen() }) == nil { how = "Escape"; key(53, nil); if until(1000, { !menuOpen() }) == nil { how = "NOT" } }
    }
    let shut = ms() - asked
    if lent { behind() }
    say("4 \(id) \(way)\(lent ? ", front lent (came \(r(came!)))" : ", from behind"): menu window \(seen.map(r) ?? "NEVER"), options \(read.map(r) ?? "NEVER"), their names \(r(named)) \(list.prefix(9))\(list.count > 9 ? " of \(list.count)" : ""), shut \(how) after \(r(shut)), answer \(answer) \(answered > 0 ? r(answered - asked) : "none")\(extra)")
    nap(500)
    let old = got.options.last
    say("4   then: shows '\(shown(el))', menu still \(menuOpen()), focus \(before) -> \(brief(get(app, "AXFocusedUIElement"))), inside now \(brief(get(el, "AXChildren"))), a kept option says '\(old.map { text($0, "AXTitle") } ?? "-")' front \(front() == pid ? "PAGE" : "Finder") | page: \(heard(known)) (all \(r(ms() - t)))")
    if let old, extra.isEmpty { let k = rows().count, e = act(old, "AXPress"); nap(400); say("4   kept option pressed while shut: said \(e), shows '\(shown(el))', open \(menuOpen()) | page: \(heard(k))"); if menuOpen() { key(53, nil); nap(400) } }
}
open("plan", "AXPress", lent: false) { _ in "" }
open("plan", "AXShowMenu", lent: false) { _ in "" }
for id in ["plan", "plan", "plan", "group", "long", "long"] { open(id, "AXPress", lent: true) { _ in "" } }
open("plan", "click", lent: true) { _ in "" }
for lent in [true, false] { for (id, n) in [("plan", 1), ("plan", 2), ("long", 172)] { open(id, "AXPress", lent: lent) { o in
    guard o.options.count > n else { return ", no option to press" }
    let t = ms(), e = act(o.options[n], "AXPress"), said = ms() - t, gone = until(1000) { !menuOpen() }
    return ", pressed option \(n + 1): said \(e) after \(r(said)), menu gone after \(gone.map(r) ?? "NEVER")"
} } }
