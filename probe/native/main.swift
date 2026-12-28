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


/// One press, from behind. Shut as soon as its options are read and it is on the screen.
struct Opening { var read: Double?, seen: Double?, gone: Double?, names = 0, said: Int32 = 0, there: Double?, told: Double?, answered: Double?, right: Double? }
func open(_ el: AXUIElement) -> Opening {
    var o = Opening(); let t = ms(); DispatchQueue.global(qos: .userInteractive).async { _ = act(el, "AXPress") }
    until(1500) { if o.there == nil, menu(el) != nil { o.there = ms() - t }; if o.read == nil { let i = items(el); if !i.isEmpty { o.read = ms() - t; o.names = i.count } }; if o.seen == nil, look().menu { o.seen = ms() - t }; return o.read != nil && o.seen != nil }
    if let m = menu(el) { o.told = ms() - t; o.said = act(m, "AXCancel"); o.answered = ms() - t }
    if until(500, { !look().menu }) == nil { escape(); until(1000) { !look().menu } }
    if !look().menu { o.gone = ms() - t }
    if look().over { kids(theirs, "AXWindows").forEach { _ = act($0, "AXRaise") }; until(500) { !look().over } }; if !look().over { o.right = ms() - t }
    return o
}
struct Trial { var o = Opening(), stood = 0.0, over = 0.0, fronts = 0, lost = 0, inForm = 0, what: [String] = [], took = 0.0, focus = "", first: Double? }
/// `keys` are sent from another thread once the list is asked for.
func trial(_ name: String, onList: Bool, keys: @escaping (Double) -> [Int64]) -> Trial {
    person(); let write = field()!; AXUIElementSetAttributeValue(write, "AXValue" as CFString, "" as CFString); AXUIElementSetAttributeValue(write, "AXFocused" as CFString, kCFBooleanTrue); nap(80)
    let el = find(name)!, had = Set(lines(typed)); var x = Trial()
    let done = DispatchSemaphore(value: 0); var sent: [Int64] = []
    lock.withLock { looks = []; fronts = fronts.suffix(1); watching = true }; let known = lines(log).count
    if onList { let t = ms(); AXUIElementSetAttributeValue(el, "AXFocused" as CFString, kCFBooleanTrue); x.took = ms() - t; x.focus = focus() }
    let t = ms(); Thread.detachNewThread { sent = keys(t); done.signal() }
    x.o = open(el); nap(200); lock.withLock { watching = false }; done.wait(); nap(300)
    let l = lock.withLock { looks }
    if let a = l.first(where: { $0.menu }), let b = l.last(where: { $0.menu }) { x.stood = b.at - a.at }
    if let a = l.first(where: { $0.over }), let b = l.last(where: { $0.over }) { x.over = b.at - a.at; x.first = a.at - t }
    x.fronts = lock.withLock { fronts.dropFirst().count }
    let got = Set(lines(typed)).subtracting(had); x.lost = sent.filter { !got.contains("\($0)") }.count
    let since = lines(log).dropFirst(known); x.inForm = since.filter { $0.hasPrefix("key") }.count; x.what = since.filter { !$0.hasPrefix("key") && $0 != "left the field" }
    return x
}
func tree(_ e: AXUIElement, _ d: Int) { if d > 14 { return }; var p = CGPoint.zero; if let v = get(e, "AXPosition") { AXValueGetValue(v as! AXValue, .cgPoint, &p) }; say("\(String(repeating: " ", count: d))\(text(e, "AXRole"))/\(text(e, "AXSubrole")) '\(text(e, "AXTitle"))' '\(text(e, "AXDescription"))' '\(text(e, "AXIdentifier"))' \(get(e, "AXValue").map { "\($0)" } ?? "") at \(Int(p.x)),\(Int(p.y))"); kids(e).prefix(8).forEach { tree($0, d + 1) } }
func whereIsIt() {
    person(); let el = find("Plan")!; DispatchQueue.global().async { _ = act(el, "AXPress") }; let came = until(2000) { look().menu }; nap(150)
    say("its menu window after \(r(came)); the focus is on \(focus())")
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[CFString: Any]] ?? []
    for w in all where w[kCGWindowOwnerPID] as? pid_t == pid {
        var b = CGRect.zero; _ = (w[kCGWindowBounds] as? NSDictionary).map { b = CGRect(dictionaryRepresentation: $0)! }; say("window on level \(w[kCGWindowLayer] ?? "?"): \(b)")
        if (w[kCGWindowLayer] as? Int) == level { for (what, root) in [("app", app), ("system", AXUIElementCreateSystemWide())] { for y in [0.15, 0.4, 0.7] {
            var hit: AXUIElement?; let e = AXUIElementCopyElementAtPosition(root, Float(b.midX), Float(b.minY + b.height * y), &hit)
            var chain: [String] = [], at = hit; while let a = at, chain.count < 9 { chain.append("\(text(a, "AXRole")) '\(text(a, "AXTitle"))\(text(a, "AXDescription"))'"); at = get(a, "AXParent").map { $0 as! AXUIElement } }
            say("hit by \(what) at \(y): \(e.rawValue) \(chain.joined(separator: " < "))")
        } } }
    }
    say("the app's children while it is open:"); kids(app).forEach { tree($0, 1) }; say("inside the pop-up:"); tree(el, 1)
    if let m = menu(el) { say("AXCancel \(act(m, "AXCancel"))") }; if until(300, { !look().menu }) == nil { say("AXCancel on the pop-up \(act(el, "AXCancel"))"); if until(400, { !look().menu }) == nil { escape(); say("Escape: gone after \(r(until(1500) { !look().menu }))") } }
}
/// What macOS gives as the time of a key: when the event was made, or when it was posted. And which part of a late one is late.
func keyTimes() {
    func n() -> UInt32 { CGEventSource.counterForEventType(.hidSystemState, eventType: .keyDown) }
    func last() -> Double { ms() - CGEventSource.secondsSinceLastEventType(.hidSystemState, eventType: .keyDown) * 1000 }
    func ticks() -> UInt64 { mach_absolute_time() }
    var base = mach_timebase_info_data_t(); mach_timebase_info(&base)
    func f(_ x: [Double]) -> String { let s = x.sorted(); return s.isEmpty ? "none" : String(format: "%.2f (%.2f to %.2f, 95%% %.2f)", s[s.count / 2], s.first!, s.last!, s[s.count * 95 / 100]) }
    for (name, wait, how, count) in [("posted at once", 0.0, 0, 200), ("held back 120 ms, time left as made", 120, 0, 40), ("held back 120 ms, time set to when it was made", 120, 1, 40), ("held back 120 ms, time set to when it is posted", 120, 2, 40), ("time set to 120 ms ago, posted at once", 0, 3, 40)] {
        person(); nap(300)
        var make: [Double] = [], post: [Double] = [], count1: [Double] = [], fromMade: [Double] = [], fromPosted: [Double] = [], own: [Double] = [], never = 0, slow: [String] = []
        for i in 0..<count {
            let a = ms(), had = n(); let e = CGEvent(keyboardEventSource: hid, virtualKey: 7, keyDown: true)!; let b = ms(); e.flags = []; e.setIntegerValueField(.eventSourceUserData, value: Int64(8_000_000_000 + i))
            own.append(Double(e.timestamp) / 1e6 - b)
            if how == 1 { e.timestamp = CGEventTimestamp(b * 1e6) }; if wait > 0 { nap(wait) }
            if how == 2 { e.timestamp = CGEventTimestamp(ms() * 1e6) }; if how == 3 { e.timestamp = CGEventTimestamp((ms() - 120) * 1e6) }
            let c = ms(); e.post(tap: .cghidEventTap); let d = ms()
            if until(500, { n() != had }) != nil { let at = ms(), l = last(); make.append(b - a); post.append(d - c); count1.append(at - d); fromMade.append(l - b); fromPosted.append(l - c); if at - a - wait > 10 { slow.append(String(format: "made %.1f, posted %.1f, counted %.1f, macOS's time is %.1f after posting began", b - a, d - c, at - d, l - c)) } } else { never += 1 }
            let up = CGEvent(keyboardEventSource: hid, virtualKey: 7, keyDown: false)!; up.flags = []; up.post(tap: .cghidEventTap); nap(20)
        }
        say("key time, \(name): \(count) keys, never counted \(never)")
        say("   ms: to make \(f(make)); to post \(f(post)); from posted to counted \(f(count1))")
        say("   macOS's time of the last key: \(f(fromMade)) after it was made, \(f(fromPosted)) after posting began; the event's own time as made \(f(own))")
        slow.forEach { say("   slow: \($0)") }
    }
}
func all() {
    until(20000) { find("Plan") != nil && find("Many") != nil }; guard find("Plan") != nil else { say("NO LISTS"); return }
    if kind == "Plain" { keyTimes() }
    for name in ["Plan", "Many"] {
        let x = (0..<30).map { _ in trial(name, onList: false) { _ in [] } }
        say("\(name), no keys: read \(x.filter { $0.o.read != nil }.count) of \(x.count), shut \(x.filter { $0.o.gone != nil }.count), front changed in \(x.filter { $0.fronts > 0 }.count), options \(Set(x.map { $0.o.names }))")
        say("   ms from the press: its window over theirs \(median(x.compactMap { $0.first })), list seen \(median(x.compactMap { $0.o.seen })), menu there for Accessibility \(median(x.compactMap { $0.o.there })), options read \(median(x.compactMap { $0.o.read })), told to shut \(median(x.compactMap { $0.o.told })), answered \(median(x.compactMap { $0.o.answered })), gone \(median(x.compactMap { $0.o.gone })), order right \(median(x.compactMap { $0.o.right }))")
        say("   ms: stood \(median(x.map { $0.stood })), over their window \(median(x.map { $0.over }))")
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
DispatchQueue.global(qos: .userInteractive).async { all(); exit(0) }
nsapp.run()
