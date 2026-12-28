// first-answer <name> <process> <windows> <process of the person's app>: how soon an app answers once it has come forward.
// Waits up to 3 s for the first answer, whatever it is asked. Prints a row of a table for each way and question. Only on a hosted Mac.
import AppKit
guard ProcessInfo.processInfo.environment["RUNNER_ENVIRONMENT"] == "github-hosted" else { fatalError("only on a hosted machine") }
setvbuf(stdout, nil, _IOLBF, 0)
let name = CommandLine.arguments[1], pid = pid_t(CommandLine.arguments[2])!, wanted = Int(CommandLine.arguments[3])!, other = pid_t(CommandLine.arguments[4])!
let me = NSApplication.shared; me.setActivationPolicy(.accessory)
AXUIElementSetMessagingTimeout(AXUIElementCreateSystemWide(), 3)
let app = AXUIElementCreateApplication(pid)
func now() -> Double { Double(DispatchTime.now().uptimeNanoseconds) / 1e6 }
func turn(_ ms: Double, until done: () -> Bool = { false }) { let end = now() + ms; while now() < end && !done() { RunLoop.main.run(mode: .default, before: Date(timeIntervalSinceNow: 0.001)) } }

func get(_ e: AXUIElement, _ what: String) -> CFTypeRef? { var out: CFTypeRef?; return AXUIElementCopyAttributeValue(e, what as CFString, &out) == .success ? out : nil }
func many(_ e: AXUIElement, _ what: String) -> [AXUIElement] { get(e, what) as? [AXUIElement] ?? [] }
func text(_ e: AXUIElement, _ what: String) -> String { get(e, what) as? String ?? "" }
func number(_ e: AXUIElement) -> Int? { (get(e, "AXValue") as? NSNumber)?.intValue }
func windows() -> [AXUIElement] { many(app, "AXWindows") }

// Who came forward, and what the app announces.
let lock = NSLock(); var came: [pid_t: Double] = [:], said: [String: Double] = [:]
NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main) {
    let a = $0.userInfo![NSWorkspace.applicationUserInfoKey] as! NSRunningApplication; lock.withLock { came[a.processIdentifier] = now() }
}
var observer: AXObserver?
AXObserverCreate(pid, { _, _, what, _ in lock.withLock { if said[what as String] == nil { said[what as String] = now() } } }, &observer)
let announced = ["AXApplicationActivated", "AXFocusedWindowChanged", "AXMainWindowChanged", "AXFocusedUIElementChanged", "AXWindowCreated"]
for what in announced { AXObserverAddNotification(observer!, app, what as CFString, nil) }
CFRunLoopAddSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(observer!), .defaultMode)

// All its windows, and a control that shows whether a press was done.
me.finishLaunching(); turn(200)
if name == "settle" {
    // What an app that was never started here asks first. Says what every window is, and answers it, so that its projects can open.
    let answers = ["Not Now", "Skip", "Continue", "Trust and Open", "Don’t Install", "Close", "OK", "Done"]
    func inside(_ e: AXUIElement, _ depth: Int = 0) -> [AXUIElement] { depth > 12 ? [] : [e] + many(e, "AXChildren").prefix(60).flatMap { inside($0, depth + 1) } }
    let end = now() + 60_000; var pressed = 0, told = Set<String>()
    while now() < end && pressed < 6 {
        var did = false
        for w in windows() {
            let kind = text(w, "AXSubrole"), all = Array(inside(w).prefix(600)), sheet = all.contains { text($0, "AXRole") == "AXSheet" }
            let buttons = all.filter { text($0, "AXRole") == "AXButton" }, words = all.compactMap { e in ["AXStaticText", "AXTextArea"].contains(text(e, "AXRole")) ? text(e, "AXValue").prefix(120) : nil }
            let line = "  window: \(kind) “\(text(w, "AXTitle"))”\(sheet ? " with a sheet" : ""); buttons \(buttons.map { text($0, "AXTitle") + "/" + text($0, "AXDescription") }.prefix(14)); says \(words.prefix(10))"
            if told.insert(line).inserted { print(line) }
            if kind == "AXStandardWindow" && !sheet { continue }
            if let (b, a) = answers.lazy.compactMap({ a in buttons.first { text($0, "AXTitle") == a }.map { ($0, a) } }).first {
                print("  pressed “\(a)”: \(AXUIElementPerformAction(b, "AXPress" as CFString).rawValue)"); pressed += 1; did = true; turn(3000); break
            }
        }
        if !did { if pressed > 0 || windows().contains(where: { text($0, "AXSubrole") == "AXStandardWindow" }) { break }; turn(3000) }
    }
    print("  settled after \(pressed) answers: \(windows().map { text($0, "AXSubrole") + " " + text($0, "AXTitle") })"); exit(0)
}
let patience = now() + 60_000; while windows().count < wanted && now() < patience { turn(500) }
turn(4000)
var held: AXUIElement?, could: [AXUIElement] = [], opener: AXUIElement?, field: AXUIElement?, looked = 0
func find(_ e: AXUIElement, _ depth: Int) {
    looked += 1; if depth > 14 || looked > 3000 || could.count >= 8 && field != nil { return }
    let role = text(e, "AXRole")
    // Not a radio button: a second press on it changes nothing.
    if could.count < 8, role == "AXCheckBox", number(e) != nil {
        var names: CFArray?; if AXUIElementCopyActionNames(e, &names) == .success, (names as? [String] ?? []).contains("AXPress") { could.append(e) }
    }
    if role == "AXButton", text(e, "AXTitle") == "Opens a window" { opener = e }
    if field == nil, ["AXTextField", "AXTextArea", "AXStaticText"].contains(role) { field = e }
    many(e, "AXChildren").forEach { find($0, depth + 1) }
}
if let first = windows().first(where: { text($0, "AXSubrole") == "AXStandardWindow" }) { find(first, 0) }
/// Whether a press shows, and the next one takes it back.
func shows(_ e: AXUIElement) -> Bool {
    for _ in 0..<2 {
        guard let was = number(e) else { return false }
        AXUIElementPerformAction(e, "AXPress" as CFString); let end = now() + 1500
        while number(e) == was && now() < end { turn(10) }
        if number(e) == nil || number(e) == was { return false }
        turn(300)
    }
    return true
}
held = could.first(where: shows)
print("- \(name): \(windows().count) windows of \(wanted); of \(could.count) controls tried one that shows a press and takes it back: \(held.map { text($0, "AXRole") + " " + text($0, "AXSubrole") } ?? "no control that can be pressed and shows it"), \(field.map { text($0, "AXRole") } ?? "nothing to read")")

/// Asks again until there is an answer, up to 3 s. Nothing if there was none.
func first(_ ask: () -> Bool) -> Double? { let t = now(); while now() - t < 3000 { if ask() { return now() - t }; usleep(500) }; return nil }
typealias Answer = (first: Double?, done: Double?)
let questions: [(String, () -> Answer)] = [
    ("list of windows", { (first { !windows().isEmpty }, nil) }),
    ("a held control", { let e = held ?? field; return (e.map { e in first { get(e, "AXValue") != nil || get(e, "AXRole") != nil } } ?? nil, nil) }),
    ("press on it", {
        guard let held, let was = number(held) else { return (nil, nil) }
        let t = now(); let code = AXUIElementPerformAction(held, "AXPress" as CFString); let back = now() - t
        while now() - t < 3000 { if let v = number(held), v != was { return (code == .success ? back : nil, now() - t) }; usleep(500) }
        return (code == .success ? back : nil, nil)
    }),
    ("opens a window", {
        guard let opener else { return (nil, nil) }
        let t = now(); let code = AXUIElementPerformAction(opener, "AXPress" as CFString); let back = now() - t
        while now() - t < 3000 { if let at = lock.withLock({ said["AXWindowCreated"] }) { return (code == .success ? back : nil, at - t) }; usleep(500) }
        return (code == .success ? back : nil, nil)
    }),
]

func ticks() -> [Double] { var a = [Double](repeating: 0, count: 3); getloadavg(&a, 3); return a }
/// The same small work each time: tells one machine from another.
func work() -> Double { let t = now(); var x = 1.0; for n in 1...3_000_000 { x += sin(Double(n)) / x }; let d = now() - t; return x == 0 ? 0 : d }

/// Brings an app forward, and says when macOS said so.
func forward(_ p: pid_t, by: String) -> Double? {
    lock.withLock { came[p] = nil }
    if by == "click", let w = windows().first(where: { text($0, "AXSubrole") == "AXStandardWindow" }), let position = get(w, "AXPosition"), let size = get(w, "AXSize") {
        var at = CGPoint.zero, big = CGSize.zero; AXValueGetValue(position as! AXValue, .cgPoint, &at); AXValueGetValue(size as! AXValue, .cgSize, &big)
        let there = CGPoint(x: at.x + big.width * 0.5, y: at.y + 7); turn(30)
        for kind in [CGEventType.leftMouseDown, .leftMouseUp] { CGEvent(mouseEventSource: nil, mouseType: kind, mouseCursorPosition: there, mouseButton: .left)?.post(tap: .cghidEventTap); usleep(20_000) }
    } else { NSRunningApplication(processIdentifier: p)?.activate() }
    turn(3000) { lock.withLock { came[p] != nil } }
    return lock.withLock { came[p] }
}
func ask(_ question: @escaping () -> Answer) -> Answer {
    // Beside the main thread, so that announcements are heard meanwhile.
    var got: Answer?; Thread { let a = question(); lock.withLock { got = a } }.start()
    turn(7000) { lock.withLock { got != nil } }; return lock.withLock { got } ?? (nil, nil)
}
func say(_ x: [Double?]) -> String {
    let s = x.compactMap { $0 }.sorted(), none = x.count - s.count
    if s.isEmpty { return x.isEmpty ? "–" : "never (\(none))" }
    return String(format: "%.1f / %.1f / %.1f", s[s.count / 2], s[s.count * 9 / 10], s.last!) + (none > 0 ? ", never \(none)" : "")
}
func row(_ way: String, _ question: String, _ answers: [Answer], _ heard: [[String: Double]], _ lost: Int) {
    let news = announced.dropLast().map { n in let x = heard.compactMap { $0[n] }; return x.isEmpty ? "no" : "\(x.count): \(say(x))" }
    print("| \(name) | \(wanted) | \(way) | \(question) | \(answers.count)\(lost > 0 ? ", \(lost) never came" : "") | \(say(answers.map(\.first))) | \(["press on it", "opens a window"].contains(question) ? say(answers.map(\.done)) : "") | \(news.joined(separator: " | ")) |")
}

let before = (ticks()[0], work())
_ = forward(other, by: "us"); turn(1500)
for (question, does) in questions where !(question == "press on it" && held == nil) && !(question == "opens a window" && opener == nil) {
    // From behind, with nothing lent.
    var answers: [Answer] = []
    for _ in 0..<8 { lock.withLock { said = [:] }; answers.append(ask(does)); turn(question == "opens a window" ? 700 : 250) }
    row("behind", question, answers, [], 0)
    for (way, times) in [("lent", question == "list of windows" ? 12 : 8), ("lent, in front 1 s ago", question == "opens a window" || question == "press on it" ? 0 : 6), ("a click", question == "opens a window" || question == "press on it" ? 0 : 6)] where times > 0 {
        var answers: [Answer] = [], heard: [[String: Double]] = [], lost = 0
        for _ in 0..<times {
            _ = forward(other, by: "us"); turn(2000)
            if way.contains("ago") { _ = forward(pid, by: "us"); turn(400); _ = forward(other, by: "us"); turn(1000) }
            lock.withLock { said = [:] }
            guard let at = forward(pid, by: way == "a click" ? "click" : "us") else { lost += 1; continue }
            answers.append(ask(does)); turn(150)
            heard.append(lock.withLock { said.mapValues { $0 - at } })
        }
        row(way, question, answers, heard, lost)
    }
}
_ = forward(other, by: "us")
print(String(format: "  the machine: load %.2f before and %.2f after, the same small work %.0f and %.0f ms", before.0, ticks()[0], before.1, work()))

// What couldn't be measured makes the run red, or it would pass for measured.
if windows().count < wanted { print("MISSING: only \(windows().count) windows of \(wanted)"); exit(3) }
if held == nil { print("MISSING: no control shows its press, so there is no row for it"); exit(3) }
