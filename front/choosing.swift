// For hosted machines only: it takes the front and sends keys. A person holds Command-Tab open, or has Mission Control open,
// while another app has the front by our doing. What becomes of what they are choosing if the front is given back then?
// Each way is compared with the same keys and nothing done by us.
import AppKit
import ApplicationServices

guard ProcessInfo.processInfo.environment["RUNNER_ENVIRONMENT"] == "github-hosted" else { fatalError("only on a hosted machine") }
setvbuf(stdout, nil, _IOLBF, 0)
func ms() -> Double { Double(clock_gettime_nsec_np(CLOCK_UPTIME_RAW)) / 1e6 }
func wait(_ ms: Int) { usleep(UInt32(ms) * 1000) }
let space = NSWorkspace.shared, lock = NSLock()
let theirs = "com.apple.TextEdit", lent = "com.apple.calculator", before = "com.apple.Dictionary"
var inFront = "nobody", came: [(Double, String)] = []
func front() -> String { lock.lock(); defer { lock.unlock() }; return inFront }
func short(_ s: String) -> String { [theirs: "theirs", lent: "lent", before: "before"][s] ?? s }

/// What the Dock shows above the apps' windows: the switcher, or Mission Control.
func dock() -> [String] {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    return all.compactMap {
        guard $0[kCGWindowOwnerName as String] as? String == "Dock" else { return nil }
        let b = $0[kCGWindowBounds as String] as? [String: Double] ?? [:]
        return "\($0[kCGWindowLayer as String] ?? "?")/\(Int(b["Width"] ?? 0))x\(Int(b["Height"] ?? 0))"
    }.sorted()
}
func open(_ bundle: String) {
    let how = NSWorkspace.OpenConfiguration(); how.activates = true
    space.openApplication(at: space.urlForApplication(withBundleIdentifier: bundle)!, configuration: how)
}
func bring(_ bundle: String) {
    for i in 0..<100 where front() != bundle { if i % 20 == 0 { open(bundle) }; wait(50) }
}
/// As thirdhand asks for it.
func ask(_ bundle: String) -> Bool {
    NSRunningApplication.runningApplications(withBundleIdentifier: bundle).first?.activate(options: []) ?? false
}
let source = CGEventSource(stateID: .hidSystemState)
func send(_ key: CGKeyCode, _ down: Bool, _ flags: CGEventFlags = []) {
    let e = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: down)!
    e.flags = flags
    e.post(tap: .cghidEventTap)
}
func tap(_ key: CGKeyCode, _ flags: CGEventFlags = []) { send(key, true, flags); wait(50); send(key, false, flags) }

enum Does { case nothing, givesBack, lends }
/// One try. Says what the Dock showed before we did anything, 100 and 500 ms after, and who was in front at each moment.
func once(tab: Bool, lentBefore: Bool, does: Does) -> (open: Bool, stays: Bool, end: String, line: String) {
    bring(before); wait(200); bring(theirs); wait(500)
    let still = dock()
    if lentBefore { _ = ask(lent); for _ in 0..<100 where front() != lent { wait(10) }; wait(200) }
    let start = front()
    lock.lock(); came = []; lock.unlock()
    let from = ms()
    if tab { send(55, true, .maskCommand); wait(40); tap(48, .maskCommand) } else { send(59, true, .maskControl); wait(40); tap(126, [.maskControl, .maskSecondaryFn, .maskNumericPad]); send(59, false) }
    wait(700)
    let shown = dock(), at = ms()
    var said = "-"
    switch does { case .nothing: break; case .givesBack: said = "\(ask(theirs))"; case .lends: said = "\(ask(lent))" }
    wait(100); let soon = dock(); wait(400); let later = dock(), held = front()
    if tab { send(55, false) } else { tap(53) }
    wait(900)
    let end = front(), after = dock()
    if !tab && after != still { tap(53); wait(900) }
    lock.lock(); let heard = came.map { String(format: "%+.0f %@", $0.0 - at, short($0.1)) }.joined(separator: ", "); lock.unlock()
    let open = shown != still
    return (open, later != still, short(end), "start \(short(start)), asked at \(Int(at - from)) \(said), dock \(still) > \(shown) > \(soon) > \(later) > \(after); held \(short(held)), end \(short(end)); came: \(heard)")
}
func drive() -> Never {
    print("may: accessibility \(AXIsProcessTrusted()), macOS \(ProcessInfo.processInfo.operatingSystemVersionString)")
    let ways: [(String, Bool, Bool, Does)] = [
        ("tab: nobody else in between", true, false, .nothing), ("tab: lent, nothing given back", true, true, .nothing),
        ("tab: lent, given back while they choose", true, true, .givesBack), ("tab: lent while they choose", true, false, .lends),
        ("mission: nobody else in between", false, false, .nothing), ("mission: lent, nothing given back", false, true, .nothing),
        ("mission: lent, given back while they choose", false, true, .givesBack), ("mission: lent while they choose", false, false, .lends),
    ]
    var sums: [String: (tries: Int, open: Int, stays: Int, ends: [String: Int])] = [:]
    // Round by round, so that a machine that gets slower does so for all of them.
    for _ in 0..<10 { for (name, tab, lentBefore, does) in ways {
        let t = once(tab: tab, lentBefore: lentBefore, does: does)
        print("\(name) | \(t.line)")
        var s = sums[name] ?? (0, 0, 0, [:])
        s.tries += 1; s.open += t.open ? 1 : 0; s.stays += t.open && t.stays ? 1 : 0; s.ends[t.end, default: 0] += 1
        sums[name] = s
    } }
    print("\n== sums")
    for (name, _, _, _) in ways { let s = sums[name]!
        print("\(name): \(s.tries) tries, open in \(s.open), still open 0.5 s later in \(s.stays), at the end in front: \(s.ends)") }
    exit(0)
}
let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
inFront = space.frontmostApplication?.bundleIdentifier ?? "nobody"
space.notificationCenter.addObserver(forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: nil) { n in
    let a = (n.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication)?.bundleIdentifier ?? "?"
    lock.lock(); inFront = a; came.append((ms(), a)); lock.unlock()
}
Thread.detachNewThread { drive() }
app.run()
