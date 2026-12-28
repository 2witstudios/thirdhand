// Opening an app's own list from behind and with the front lent: whether it opens, how long it stands, what that takes from the person.
// For a hosted Mac. usage: native <what it is> <pid> <log> <writer's pid> <writer's log>
import AppKit
import ApplicationServices
setbuf(stdout, nil)
guard ProcessInfo.processInfo.environment["RUNNER_ENVIRONMENT"] == "github-hosted" else { fatalError("only on a hosted machine") }
let kind = CommandLine.arguments[1], pid = pid_t(CommandLine.arguments[2])!, log = CommandLine.arguments[3], writer = pid_t(CommandLine.arguments[4])!, typed = CommandLine.arguments[5]
let app = AXUIElementCreateApplication(pid), theirs = AXUIElementCreateApplication(writer)
AXUIElementSetMessagingTimeout(app, 1.5)
func say(_ s: String) { print("\(kind) | \(s)") }
func ms() -> Double { Double(DispatchTime.now().uptimeNanoseconds) / 1e6 }
func r(_ x: Double?) -> String { x.map { String(format: "%.0f", $0) } ?? "NEVER" }
func get(_ el: AXUIElement, _ name: String) -> CFTypeRef? { var v: CFTypeRef?; AXUIElementCopyAttributeValue(el, name as CFString, &v); return v }
func text(_ el: AXUIElement, _ name: String) -> String { get(el, name) as? String ?? "" }
func kids(_ el: AXUIElement, _ name: String = "AXChildren") -> [AXUIElement] { get(el, name) as? [AXUIElement] ?? [] }
func act(_ el: AXUIElement, _ name: String) -> Int32 { AXUIElementPerformAction(el, name as CFString).rawValue }
func nap(_ ms: Double) { usleep(useconds_t(ms * 1000)) }
@discardableResult func until(_ most: Double, _ so: () -> Bool) -> Double? { let from = ms(); while ms() - from < most { if so() { return ms() - from }; usleep(500) }; return nil }
func median(_ all: [Double]) -> String { let s = all.sorted(); return s.isEmpty ? "-" : "\(r(s[s.count / 2])) (\(r(s.first!))–\(r(s.last!)))" }
func lines(_ path: String) -> [String] { ((try? String(contentsOfFile: path, encoding: .utf8)) ?? "").split(separator: "\n").map(String.init) }

// Who is in front, as macOS reports it to the main thread, and what lies where, looked at again and again.
let lock = NSLock(); var fronts: [(Double, pid_t)] = [], looks: [(at: Double, menu: Bool, over: Bool)] = [], watching = false
NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: nil) { n in
    let p = (n.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication)?.processIdentifier ?? 0; lock.withLock { fronts.append((ms(), p)) }
}
let first = NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0
func front() -> pid_t { lock.withLock { fronts.last?.1 ?? first } }
let level = Int(CGWindowLevelForKey(.popUpMenuWindow))
func look() -> (menu: Bool, over: Bool) {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[CFString: Any]] ?? []
    func at(_ p: pid_t, _ l: Int) -> Int? { all.firstIndex { $0[kCGWindowOwnerPID] as? pid_t == p && $0[kCGWindowLayer] as? Int == l } }
    return (at(pid, level) != nil, (at(pid, 0) ?? .max) < (at(writer, 0) ?? .max))
}
Thread.detachNewThread { while true { if lock.withLock({ watching }) { let l = look(); lock.withLock { looks.append((ms(), l.menu, l.over)) } }; usleep(1000) } }

func find(_ name: String) -> AXUIElement? {
    func go(_ el: AXUIElement, _ deep: Int) -> AXUIElement? {
        if deep > 25 { return nil }
        if ["AXPopUpButton", "AXMenuButton", "AXButton"].contains(text(el, "AXRole")) {
            let linked = get(el, "AXTitleUIElement").map { text($0 as! AXUIElement, "AXValue") } ?? ""
            if [text(el, "AXTitle"), text(el, "AXDescription"), linked].contains(where: { $0.hasPrefix(name) }) || name == "Plan" && plans.contains(shown(el)) || name == "Many" && shown(el).hasPrefix("Item ") { return el }
        }
        for c in kids(el) { if let f = go(c, deep + 1) { return f } }
        return nil
    }
    for w in kids(app, "AXWindows") { if let f = go(w, 0) { return f } }
    return nil
}
let plans = ["Free", "Team", "Business", "Enterprise"]
func shown(_ el: AXUIElement) -> String { let v = text(el, "AXValue"); return v.isEmpty ? text(el, "AXTitle") : v }
func menu(_ el: AXUIElement) -> AXUIElement? { kids(el).first { text($0, "AXRole") == "AXMenu" } ?? kids(app).first { text($0, "AXRole") == "AXMenu" } }
func items(_ el: AXUIElement) -> [AXUIElement] { menu(el).map { kids($0).filter { !text($0, "AXTitle").isEmpty } } ?? [] }
let source = CGEventSource(stateID: .privateState), hid = CGEventSource(stateID: .hidSystemState)
func escape() { for down in [true, false] { let e = CGEvent(keyboardEventSource: source, virtualKey: 53, keyDown: down)!; e.flags = []; e.postToPid(pid) } }
func theirKey(_ code: CGKeyCode, _ n: Int64) { for down in [true, false] { let e = CGEvent(keyboardEventSource: hid, virtualKey: code, keyDown: down)!; e.flags = []; e.setIntegerValueField(.eventSourceUserData, value: n); e.post(tap: .cghidEventTap) } }
func theirCommand(_ code: CGKeyCode, _ n: Int64) { for down in [true, false] { let e = CGEvent(keyboardEventSource: hid, virtualKey: code, keyDown: down)!; e.flags = .maskCommand; e.setIntegerValueField(.eventSourceUserData, value: n); e.post(tap: .cghidEventTap) } }
func person() {
    NSRunningApplication(processIdentifier: writer)?.activate(options: []); if front() != writer { until(2000) { front() == writer } }
    if look().over { kids(theirs, "AXWindows").forEach { _ = act($0, "AXRaise") }; until(500) { !look().over } }
    nap(250)
}

struct Opening { var ready = 0.0, seen: Double?, read: Double?, gone: Double?, items: [AXUIElement] = [], names: [String] = [], presses = 0, backFront: Double?, order: Double? }
func open(_ el: AXUIElement, lent: Bool, during: (() -> Void)? = nil) -> Opening {
    var o = Opening(); let t = ms()
    if lent { NSRunningApplication(processIdentifier: pid)?.activate(options: []); until(1000) { front() == pid } }
    o.ready = ms() - t
    // It answers only once the list is shut. An app behind can miss the first press.
    for most in [700.0, 1500] where !look().menu {
        o.presses += 1; DispatchQueue.global().async { _ = act(el, "AXPress") }
        until(most) { o.items = items(el); return !o.items.isEmpty || look().menu }
    }
    if o.items.isEmpty { until(500) { o.items = items(el); return !o.items.isEmpty } }
    if !o.items.isEmpty { o.read = ms() - t }
    o.names = o.items.map { text($0, "AXTitle") }
    if o.presses > 0 { until(300) { look().menu } }
    if let during { during() } else if let m = menu(el) { _ = act(m, "AXCancel") }
    if until(during == nil ? 400 : 300, { !look().menu }) == nil { if let m = menu(el) { _ = act(m, "AXCancel") }; if until(400, { !look().menu }) == nil { escape(); until(1000) { !look().menu } } }
    let shut = ms()
    if lent { NSRunningApplication(processIdentifier: writer)?.activate(options: []) }
    // The app may lie over their window now. Their app raises it again.
    if look().over { if !lent || until(100, { !look().over }) == nil { kids(theirs, "AXWindows").forEach { _ = act($0, "AXRaise") }; until(500) { !look().over } } }
    if !look().over { o.order = ms() - shut }
    if front() != writer { until(1000) { front() == writer } }
    if front() == writer { o.backFront = ms() - shut }
    return o
}

struct Trial { var o = Opening(), stood = 0.0, seen: Double?, away = 0.0, over = 0.0, lost = 0, inForm = 0, inField = 0, chose: [String] = [], fronts = 0 }
/// While the person presses a key each 10 ms, or not at all.
func trial(_ name: String, lent: Bool, off: Bool, typing: Bool) -> Trial {
    person(); let write = field()
    if let write { AXUIElementSetAttributeValue(write, "AXValue" as CFString, "" as CFString); AXUIElementSetAttributeValue(write, "AXFocused" as CFString, off ? kCFBooleanFalse : kCFBooleanTrue); nap(60) }
    let el = find(name)!, had = Set(lines(typed)), known = lines(log).count
    var on = typing, n = Int64.random(in: 1...1_000_000) * 1000; var sent: [Int64] = []; let done = DispatchSemaphore(value: 0)
    if typing { Thread.detachNewThread { while on { n += 1; sent.append(n); theirKey(7, n); nap(10) }; done.signal() } }
    nap(200); lock.withLock { looks = []; fronts = fronts.suffix(1); watching = true }
    let t = ms(); var x = Trial(); x.o = open(el, lent: lent); nap(150)
    lock.withLock { watching = false }; nap(150); on = false; if typing { done.wait() }; nap(300)
    let l = lock.withLock { looks }, f = lock.withLock { fronts }
    if let a = l.first(where: { $0.menu }), let b = l.last(where: { $0.menu }) { x.seen = a.at - t; x.stood = b.at - a.at }
    if let a = l.first(where: { $0.over }), let b = l.last(where: { $0.over }) { x.over = b.at - a.at }
    x.fronts = f.dropFirst().count
    if let a = f.dropFirst().first(where: { $0.1 == pid }) { x.away = (f.last { $0.1 == writer && $0.0 > a.0 }?.0 ?? ms()) - a.0 }
    let got = Set(lines(typed)).subtracting(had); x.lost = sent.filter { !got.contains("\($0)") }.count
    let since = lines(log).dropFirst(known); x.inForm = since.filter { $0.hasPrefix("key") }.count; x.inField = since.filter { $0.hasPrefix("field") }.count; x.chose = since.filter { $0.hasPrefix("chose") }
    return x
}

func all() {
    until(20000) { find("Plan") != nil && find("Many") != nil }
    guard let plan = find("Plan"), find("Many") != nil else {
        func tree(_ e: AXUIElement, _ d: Int) { if d > 12 { return }; say("\(String(repeating: " ", count: d))\(text(e, "AXRole")) '\(text(e, "AXTitle"))' '\(text(e, "AXDescription"))' \(get(e, "AXValue").map { "\($0)" } ?? "")"); kids(e).prefix(12).forEach { tree($0, d + 1) } }
        say("NO LISTS"); kids(app, "AXWindows").forEach { tree($0, 0) }; return
    }
    person(); say("in front: \(front() == writer ? "their app" : "\(front())"), over it: \(look().over); Plan is a \(text(plan, "AXRole")), shut it has \(items(plan).map { text($0, "AXTitle") })")
    for name in ["Plan", "Many"] { for (lent, off) in [(false, false), (false, true), (true, false), (true, true)] where name == "Plan" || !off {
        let x = (0..<(name == "Plan" ? 15 : 8)).map { _ in trial(name, lent: lent, off: off, typing: true) }
        let ok = x.filter { $0.o.read != nil }
        say("\(name), \(lent ? "front lent" : "from behind")\(off ? ", focus taken off the field first" : ""): read \(ok.count) of \(x.count) with \(Set(ok.map { $0.o.names.count }).sorted()) options, second press needed \(x.filter { $0.o.presses > 1 }.count), left open \(x.filter { $0.o.order == nil }.count)")
        say("   ms: seen after \(median(x.compactMap { $0.seen })), read after \(median(ok.compactMap { $0.o.read })), stood \(median(x.map { $0.stood })), the form over their window \(median(x.map { $0.over })), order right again after shutting \(median(x.compactMap { $0.o.order }))")
        say("   front: changed in \(x.filter { $0.fronts > 0 }.count), away \(median(x.map { $0.away })) ms | keys lost, one each 10 ms: \(median(x.map { Double($0.lost) })), to the form \(x.map { $0.inForm }.reduce(0, +)), INTO ITS FIELD \(x.map { $0.inField }.reduce(0, +)) in \(x.filter { $0.inField > 0 }.count) openings, chosen by them \(x.flatMap { $0.chose })")
    } }
    // Whether a kept option arrives once the list is shut, and what it does to the front and the person's keys.
    for lent in [false, true] {
        var right = 0, wrong: [String] = [], took: [Double] = [], changed = 0
        for n in 0..<8 {
            person(); let el = find("Plan")!, o = open(el, lent: lent); nap(200); let want = plans[(n + 1) % 4], known = lines(log).count, was = lock.withLock { fronts.count }
            guard let i = o.names.firstIndex(of: want) else { wrong.append("\(want) not in \(o.names)"); continue }
            let t = ms(), e = act(o.items[i], "AXPress"), came = until(1500) { lines(log).dropFirst(known).contains { $0.hasPrefix("chose") } }; if came != nil { took.append(ms() - t) }; nap(200)
            let told = Array(lines(log).dropFirst(known)); if lock.withLock({ fronts.count }) != was { changed += 1 }
            if told == ["chose Plan \(want)"], shown(find("Plan")!) == want { right += 1 } else { wrong.append("\(want): said \(e), app \(told), shows \(shown(find("Plan")!)), its name now '\(text(o.items[i], "AXTitle"))'") }
        }
        say("chosen while shut, opened \(lent ? "with the front lent" : "from behind"): right \(right) of 8, after \(median(took)) ms, the front changed \(changed); wrong: \(wrong)")
    }
    // What one key of theirs does in the open list, and one just before it is asked for.
    for lent in [false, true] { for (name, code) in [("t", CGKeyCode(17)), ("Return", 36), ("Space", 49), ("Down, Return", 125)] {
        var said: [String] = []
        for _ in 0..<3 {
            person(); let el = find("Plan")!, was = shown(el), known = lines(log).count, had = Set(lines(typed)), n = Int64.random(in: 1...1_000_000) * 1000
            _ = open(el, lent: lent) { theirKey(code, n); nap(30); if name.hasPrefix("Down") { theirKey(36, n + 1); nap(30) } }
            nap(300); said.append("\(was)→\(shown(find("Plan")!)), app \(lines(log).dropFirst(known).filter { !$0.hasPrefix("key") }), their app got it \(Set(lines(typed)).subtracting(had).contains("\(n)"))")
        }
        say("their \(name) into the list, \(lent ? "front lent" : "from behind"): \(said)")
    } }
    for lent in [false, true] {
        var right = 0; for _ in 0..<5 { person(); let was = shown(find("Plan")!); let n = Int64.random(in: 1...1_000_000) * 1000; let had = Set(lines(typed)); theirKey(36, n); _ = open(find("Plan")!, lent: lent); nap(250); if shown(find("Plan")!) == was, Set(lines(typed)).subtracting(had).contains("\(n)") { right += 1 } }
        say("their Return just before it is asked for, \(lent ? "front lent" : "from behind"): theirs and nothing chosen \(right) of 5")
    }
}
// Where one key of theirs goes while the front is lent for 150 ms and nothing else is done, and what keeps it out.
final class Holds: NSPanel { override var canBecomeKey: Bool { true } }
let nsapp = NSApplication.shared; nsapp.setActivationPolicy(.accessory)
let holds = Holds(contentRect: NSRect(x: 40, y: 40, width: 40, height: 40), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false); holds.level = .screenSaver
var held = 0; NSEvent.addLocalMonitorForEvents(matching: .keyDown) { _ in held += 1; return nil }
func field() -> AXUIElement? {
    func go(_ el: AXUIElement, _ d: Int) -> AXUIElement? { if d > 25 { return nil }; if text(el, "AXRole") == "AXTextField" { return el }; for c in kids(el) { if let f = go(c, d + 1) { return f } }; return nil }
    for w in kids(app, "AXWindows") { if let f = go(w, 0) { return f } }; return nil
}
func focus() -> String { get(app, "AXFocusedUIElement").map { text($0 as! AXUIElement, "AXRole") } ?? "nothing" }
func whileLent() {
    guard let f = field() else { say("no field"); return }
    let board = NSPasteboard.general, keys: [(String, CGKeyCode, Bool)] = [("x", 7, false), ("Return", 36, false), ("Space", 49, false), ("Tab", 48, false), ("Escape", 53, false), ("Delete", 51, false), ("Cmd+C", 8, true), ("Cmd+V", 9, true)]
    for way in ["just lent", "focus taken off the field first", "focus put on the list first", "a window of ours has the keyboard, before", "a window of ours has the keyboard, after"] {
        var notes: [String] = []
        for (name, code, command) in keys {
            var seen: [String: Int] = [:], put = ""
            for _ in 0..<3 {
                AXUIElementSetAttributeValue(f, "AXValue" as CFString, "abc" as CFString)
                // As a form is left: the cursor is in the field, all of it chosen.
                NSRunningApplication(processIdentifier: pid)?.activate(options: []); until(1500) { front() == pid }; AXUIElementSetAttributeValue(f, "AXFocused" as CFString, kCFBooleanTrue); nap(60)
                var all = CFRange(location: 0, length: 3); AXUIElementSetAttributeValue(f, "AXSelectedTextRange" as CFString, AXValueCreate(.cfRange, &all)!)
                person(); board.clearContents(); board.setString("PASTED", forType: .string); let count = board.changeCount
                if way.contains("off the field") { let e = AXUIElementSetAttributeValue(f, "AXFocused" as CFString, kCFBooleanFalse).rawValue; nap(20); put = " (said \(e), focus on \(focus()))" }
                if way.contains("on the list") { let e = AXUIElementSetAttributeValue(find("Plan")!, "AXFocused" as CFString, kCFBooleanTrue).rawValue; nap(20); put = " (said \(e), focus on \(focus()))" }
                if way.hasSuffix("before") { DispatchQueue.main.sync { holds.orderFrontRegardless(); holds.makeKey() }; nap(30) }
                let known = lines(log).count, had = Set(lines(typed)), was = held, choice = shown(find("Plan")!), n = Int64.random(in: 1...1_000_000) * 1000
                NSRunningApplication(processIdentifier: pid)?.activate(options: []); until(1000) { front() == pid }
                if way.hasSuffix("after") { DispatchQueue.main.sync { holds.orderFrontRegardless(); holds.makeKey() }; nap(20) }
                nap(40); command ? theirCommand(code, n) : theirKey(code, n); nap(110)
                NSRunningApplication(processIdentifier: writer)?.activate(options: []); DispatchQueue.main.sync { holds.orderOut(nil) }; until(1000) { front() == writer }; nap(200)
                var what: [String] = []
                if Set(lines(typed)).subtracting(had).contains("\(n)") { what.append("THEIR APP") }
                let told = lines(log).dropFirst(known).filter { !$0.hasPrefix("key") }; if lines(log).dropFirst(known).contains(where: { $0.hasPrefix("key") }) { what.append("the form's window") }
                what += told; let v = text(f, "AXValue"); if v != "abc" { what.append("field '\(v)'") }; if shown(find("Plan")!) != choice { what.append("list \(shown(find("Plan")!))") }
                if held != was { what.append("our window") }; if board.changeCount != count { what.append("clipboard '\(board.string(forType: .string) ?? "")'") }
                seen[what.isEmpty ? "nowhere" : what.joined(separator: " + "), default: 0] += 1
            }
            notes.append("\(name)\(put): \(seen.map { "\($0.value)× \($0.key)" }.sorted().joined(separator: ", "))")
        }
        say("lent, \(way):"); notes.forEach { say("   \($0)") }
    }
}
DispatchQueue.global(qos: .userInteractive).async { all(); whileLent(); exit(0) }
nsapp.run()
