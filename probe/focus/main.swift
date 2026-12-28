// Whether what is done to a control moves the cursor away from the person, and whether it can be put back. For a hosted Mac.
// usage: focus <what it is> <pid> <log>
import AppKit
import ApplicationServices
setbuf(stdout, nil)
guard ProcessInfo.processInfo.environment["RUNNER_ENVIRONMENT"] == "github-hosted" else { fatalError("only on a hosted machine") }
let kind = CommandLine.arguments[1], pid = pid_t(CommandLine.arguments[2])!, log = CommandLine.arguments[3]
let app = AXUIElementCreateApplication(pid)
func get(_ el: AXUIElement, _ name: String) -> CFTypeRef? { var v: CFTypeRef?; return AXUIElementCopyAttributeValue(el, name as CFString, &v) == .success ? v : nil }
func text(_ el: AXUIElement, _ name: String) -> String { get(el, name) as? String ?? "" }
func set(_ el: AXUIElement, _ name: String, _ v: CFTypeRef) -> Int32 { AXUIElementSetAttributeValue(el, name as CFString, v).rawValue }
func press(_ el: AXUIElement) -> Int32 { AXUIElementPerformAction(el, "AXPress" as CFString).rawValue }
func name(_ el: AXUIElement) -> String {
    for n in ["AXTitle", "AXDescription", "AXPlaceholderValue"] { let t = text(el, n); if !t.isEmpty { return t } }
    if let l = get(el, "AXTitleUIElement") { let l = l as! AXUIElement; return text(l, "AXValue") + text(l, "AXTitle") }
    return ""
}
func find(_ roles: [String], _ want: String) -> AXUIElement? {
    var left = 6000
    func go(_ el: AXUIElement, _ deep: Int) -> AXUIElement? {
        left -= 1; if left < 0 || deep > 45 { return nil }
        let role = text(el, "AXRole")
        if roles.contains(role) {
            if name(el).hasPrefix(want) || text(el, "AXValue").hasPrefix(want) { return el }
            if role == "AXRow" { func has(_ e: AXUIElement, _ d: Int) -> Bool { text(e, "AXValue").hasPrefix(want) || d < 5 && (get(e, "AXChildren") as? [AXUIElement] ?? []).contains { has($0, d + 1) } }; if has(el, 0) { return el } }
        }
        for c in get(el, "AXChildren") as? [AXUIElement] ?? [] { if let f = go(c, deep + 1) { return f } }
        return nil
    }
    return go(app, 0)
}
func nap(_ ms: Int) { usleep(useconds_t(ms * 1000)) }
let source = CGEventSource(stateID: .hidSystemState)
func key(_ code: CGKeyCode) { for down in [true, false] { let e = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down); e?.flags = []; e?.post(tap: .cghidEventTap); nap(20) } ; nap(60) }
func click(_ el: AXUIElement) {
    var p = CGPoint.zero, s = CGSize.zero
    if let v = get(el, "AXPosition") { AXValueGetValue(v as! AXValue, .cgPoint, &p) }
    if let v = get(el, "AXSize") { AXValueGetValue(v as! AXValue, .cgSize, &s) }
    let at = CGPoint(x: p.x + s.width / 2, y: p.y + s.height / 2)
    for t in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] { CGEvent(mouseEventSource: source, mouseType: t, mouseCursorPosition: at, mouseButton: .left)?.post(tap: .cghidEventTap); nap(30) }
}
func focus() -> AXUIElement? { get(app, "AXFocusedUIElement").map { $0 as! AXUIElement } }
func range(_ el: AXUIElement?) -> String {
    guard let el, let v = get(el, "AXSelectedTextRange") else { return "-" }
    var r = CFRange(); AXValueGetValue(v as! AXValue, .cfRange, &r); return "\(r.location)+\(r.length)"
}
func who(_ el: AXUIElement?) -> String { el.map { "\(text($0, "AXRole")) '\(name($0))' at \(range($0))" } ?? "nothing" }
func rows() -> [String] { ((try? String(contentsOfFile: log, encoding: .utf8)) ?? "").split(separator: "\n").map(String.init).filter { !$0.contains("\"mouse\"") && !$0.contains("\"key\"") } }

AXUIElementSetAttributeValue(app, "AXManualAccessibility" as CFString, kCFBooleanTrue)
AXUIElementSetAttributeValue(app, "AXEnhancedUserInterface" as CFString, kCFBooleanTrue)
let fields = ["AXTextField", "AXTextArea"]
var full: AXUIElement?
for _ in 0..<60 { full = find(fields, "Full name"); if full != nil { break }; nap(250) }
guard let full, let email = find(fields, "Email") else { print("\(kind): NO FIELD"); exit(1) }
NSRunningApplication(processIdentifier: pid)?.activate(options: [])
nap(800)
print("== \(kind), in front: \(NSWorkspace.shared.frontmostApplication?.processIdentifier == pid)")
var n = 0
let web = find(["AXWebArea"], "") != nil
let does: [(String, () -> Int32)] = [
    ("nothing", { 0 }),
    ("value only", { n += 1; return set(email, "AXValue", "only\(n)" as CFString) }),
    ("cursor, then value", { n += 1; _ = set(email, "AXFocused", kCFBooleanTrue); return set(email, "AXValue", "both\(n)" as CFString) }),
    ("press a checkbox", { find(["AXCheckBox"], "Newsletter").map(press) ?? 99 }),
    ("press a button", { find(["AXButton"], "Save").map(press) ?? 99 }),
    ("choose a row", { web ? (find(["AXStaticText", "AXOption", "AXGroup"], "Parcel 1003").map(press) ?? 99) : (find(["AXRow"], "Parcel 1003").map { set($0, "AXSelected", kCFBooleanTrue) } ?? 99) }),
    ("press a menu item", { find(["AXMenuItem"], "Refresh").map(press) ?? 99 }),
]
for (what, does) in does {
    for back in [false, true] {
        NSRunningApplication(processIdentifier: pid)?.activate(options: [])
        click(full); nap(150)
        // Their text is "ab", with the cursor between the two.
        for _ in 0..<12 { key(51) }; for _ in 0..<12 { key(117) }
        key(0); key(11); key(123); nap(100)
        let was = focus(), at = was.flatMap { get($0, "AXSelectedTextRange") }
        let before = who(was), known = rows().count
        let said = does(); nap(350)
        let after = who(focus()), moved = !(was != nil && focus() != nil && CFEqual(was!, focus()!))
        var put = ""
        if back, let was {
            let a = set(was, "AXFocused", kCFBooleanTrue), b = at.map { set(was, "AXSelectedTextRange", $0) } ?? 99
            nap(100); put = ", put back (\(a), \(b)): \(who(focus()))"
        }
        key(8); nap(200) // their next key, a c
        print("\(kind) | \(what): said \(said) | before \(before) | after \(after)\(moved ? " MOVED" : "")\(put) | then c: Full name '\(text(full, "AXValue"))' Email '\(text(email, "AXValue"))' | the app: \(rows().dropFirst(known).map { r in String(r.prefix(400)).replacingOccurrences(of: "\"app\":", with: "") })")
    }
}
