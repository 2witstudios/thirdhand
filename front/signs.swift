// For hosted machines: it takes the front and sends keys. Can a person's switch to an app be told from our own doing
// without listening to any key? `watch` only asks macOS, as thirdhand would, and is given no permission. `drive` acts as
// the person (Command-Tab, Spotlight, a launcher of another maker) and as us (an app comes forward while they type).
import AppKit
import ApplicationServices

setvbuf(stdout, nil, _IOLBF, 0)
func ms() -> Double { Double(clock_gettime_nsec_np(CLOCK_UPTIME_RAW)) / 1e6 }
let lock = NSLock()
func say(_ what: String) { let t = ms(); lock.lock(); print(String(format: "%.1f ", t) + what); lock.unlock() }
let space = NSWorkspace.shared
func since(_ kind: CGEventType) -> Double { min(CGEventSource.secondsSinceLastEventType(.hidSystemState, eventType: kind), 99) * 1000 }

/// The windows that float above all apps' own and are large enough to be a launcher or the app switcher.
func floating() -> [String] {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    return all.compactMap {
        let b = $0[kCGWindowBounds as String] as? [String: Double] ?? [:]
        let (w, h) = (Int(b["Width"] ?? 0), Int(b["Height"] ?? 0)), level = $0[kCGWindowLayer as String] as? Int ?? 0
        guard level > 0, w >= 100, h >= 40 else { return nil }
        let owner = ($0[kCGWindowOwnerName as String] as? String ?? "?").replacingOccurrences(of: " ", with: "_")
        return "\(owner)/\(level)/\(w)x\(h)/\($0[kCGWindowAlpha as String] ?? "?")"
    }.sorted()
}

func watch() -> Never {
    say("may: accessibility \(AXIsProcessTrusted()), listen \(CGPreflightListenEventAccess()), screen \(CGPreflightScreenCaptureAccess())")
    NSApplication.shared.setActivationPolicy(.prohibited)
    space.notificationCenter.addObserver(forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: nil) { n in
        let a = n.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
        let counts = String(format: "flags %.0f down %.0f up %.0f click %.0f", since(.flagsChanged), since(.keyDown), since(.keyUp), since(.leftMouseDown))
        let held = CGEventSource.flagsState(.hidSystemState).intersection([.maskCommand, .maskShift, .maskAlternate, .maskControl]).rawValue >> 16
        let from = ms(), seen = floating()
        say("CAME \(a?.bundleIdentifier ?? "?") \(counts) held \(held) took \(String(format: "%.1f", ms() - from)) floats \(seen.joined(separator: " "))")
    }
    Thread.detachNewThread {
        var last: [String] = [], costs: [Double] = []
        while true {
            let from = ms(), now = floating()
            costs.append(ms() - from)
            if now != last { say("FLOATS \(now.joined(separator: " "))"); last = now }
            if costs.count == 500 { say(String(format: "COST median %.2f worst %.2f", costs.sorted()[250], costs.max()!)); costs = [] }
            usleep(10_000)
        }
    }
    NSApplication.shared.run()
    exit(0)
}

/// A launcher of another maker: a panel that takes the keys without its app coming forward, and opens an app on Return.
final class Panel: NSPanel { override var canBecomeKey: Bool { true } }
func launcher() -> Never {
    let app = NSApplication.shared
    app.setActivationPolicy(.accessory)
    let panel = Panel(contentRect: NSRect(x: 300, y: 400, width: 600, height: 60), styleMask: [.nonactivatingPanel, .borderless], backing: .buffered, defer: false)
    panel.level = .floating
    let field = NSTextField(frame: NSRect(x: 10, y: 10, width: 580, height: 40))
    panel.contentView!.addSubview(field)
    signal(SIGUSR1, SIG_IGN)
    let call = DispatchSource.makeSignalSource(signal: SIGUSR1, queue: .main)
    call.setEventHandler { field.stringValue = ""; panel.makeKeyAndOrderFront(nil); panel.makeFirstResponder(field) }
    call.resume()
    NSEvent.addLocalMonitorForEvents(matching: .keyDown) { e in
        guard e.keyCode == 36 else { return e }
        panel.orderOut(nil)
        open(calculator)
        return nil
    }
    app.run()
    exit(0)
}

let calculator = "com.apple.calculator", editor = "com.apple.TextEdit"
func open(_ bundle: String) {
    let how = NSWorkspace.OpenConfiguration(); how.activates = true
    space.openApplication(at: space.urlForApplication(withBundleIdentifier: bundle)!, configuration: how)
}
// What macOS reported last. `frontmostApplication` can keep an old answer for 10 s if another thread than the main one asks.
var inFront = "nobody"
func front() -> String { lock.lock(); defer { lock.unlock() }; return inFront }
func bring(_ bundle: String) {
    for i in 0..<100 where front() != bundle { if i % 20 == 0 { open(bundle) }; usleep(50_000) }
    if front() != bundle { say("NOT IN FRONT \(bundle) but \(front())") }
}
let source = CGEventSource(stateID: .hidSystemState)
func send(_ key: CGKeyCode, _ down: Bool, _ flags: CGEventFlags = []) {
    let e = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: down)!
    e.flags = flags
    e.post(tap: .cghidEventTap)
}
func wait(_ ms: Int) { usleep(UInt32(ms) * 1000) }
/// Pressed for about as long as a person does.
func key(_ k: CGKeyCode, with mod: (CGKeyCode, CGEventFlags)? = nil, hold: Int? = nil) {
    if let mod { send(mod.0, true, mod.1); wait(.random(in: 30...60)) }
    send(k, true, mod?.1 ?? []); wait(.random(in: 40...70)); send(k, false, mod?.1 ?? [])
    if let mod { wait(hold ?? .random(in: 20...60)); send(mod.0, false) }
}
let command: (CGKeyCode, CGEventFlags) = (55, .maskCommand), shift: (CGKeyCode, CGEventFlags) = (56, .maskShift)
let letters: [CGKeyCode] = [0, 8, 2, 14, 3, 34, 37, 45, 31, 15, 17, 32]
let word: [CGKeyCode] = [8, 0, 37, 8, 32, 37, 0, 17, 31, 15] // calculator

func ready() { bring(calculator); wait(150); bring(editor); wait(700) }
/// One try is over when the app has come, or after the time it is given.
func over(_ what: String, _ time: Int) {
    let end = ms() + Double(time)
    while front() != calculator, ms() < end { wait(10) }
    say("END \(what) front \(front())")
    wait(400)
}
func drive() -> Never {
    say("may: accessibility \(AXIsProcessTrusted())")
    let other = pid_t(CommandLine.arguments[2])!
    for hold in [0, 20, 80] { for _ in 0..<6 {
        ready(); say("TRY real tab-\(hold)")
        key(48, with: command, hold: hold); over("tab", 1500)
    } }
    for _ in 0..<5 {
        ready(); say("TRY real spotlight")
        key(49, with: command); wait(700)
        for c in word { key(c); wait(50) }
        wait(900); key(36); over("spotlight", 3000)
        if front() != calculator { key(53); wait(200); key(53) }
    }
    for _ in 0..<5 {
        ready(); say("TRY real launcher")
        kill(other, SIGUSR1); wait(400)
        for _ in 0..<4 { key(letters.randomElement()!); wait(60) }
        key(36); over("launcher", 2000)
    }
    let ways: [(String, () -> Void)] = [
        ("letters", { key(letters.randomElement()!); wait(.random(in: 40...120)) }),
        ("capitals", { key(letters.randomElement()!, with: Int.random(in: 0..<4) == 0 ? shift : nil); wait(.random(in: 40...120)) }),
        ("save", { key(1, with: command); wait(.random(in: 100...500)) }),
        ("copy", { key(8, with: command); wait(.random(in: 100...500)) }),
        ("in-spotlight", { key(letters.randomElement()!); wait(.random(in: 40...120)) }),
        ("in-launcher", { key(letters.randomElement()!); wait(.random(in: 40...120)) }),
    ]
    for (way, act) in ways { for _ in 0..<(way.hasPrefix("in-") ? 8 : way == "letters" ? 6 : 15) {
        ready()
        if way == "in-spotlight" { key(49, with: command); wait(700) }
        if way == "in-launcher" { kill(other, SIGUSR1); wait(400) }
        say("TRY ours \(way)")
        let stop = DispatchSemaphore(value: 0), stopped = DispatchSemaphore(value: 0)
        Thread.detachNewThread { while stop.wait(timeout: .now()) == .timedOut { act() }; stopped.signal() }
        wait(.random(in: 500...1100))
        open(calculator); over(way, 2000)
        stop.signal(); stopped.wait()
        if way.hasPrefix("in-") { key(53); wait(200); key(53); wait(200) }
    } }
    say("DONE")
    exit(0)
}
switch CommandLine.arguments.dropFirst().first {
case "watch": watch()
case "launcher": launcher()
default:
    // Who is in front is told to the main thread, so that one has to be free.
    let app = NSApplication.shared
    app.setActivationPolicy(.prohibited)
    inFront = space.frontmostApplication?.bundleIdentifier ?? "nobody"
    space.notificationCenter.addObserver(forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: nil) { n in
        let a = n.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
        lock.lock(); inFront = a?.bundleIdentifier ?? "?"; lock.unlock()
    }
    Thread.detachNewThread { drive() }
    app.run()
}
