// For hosted machines: it takes the front, sends keys and ends apps. Two questions about the app in front:
//   1. When the app in front ends, is that told before or after the next app is in front, and is its number still there?
//   2. What can be seen of a person who calls an app: with a click, Command-Tab, or a name typed in Spotlight?
import AppKit
import ApplicationServices

setvbuf(stdout, nil, _IOLBF, 0)
let zero = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
func ms() -> Double { Double(clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - zero) / 1e6 }
let lock = NSLock()
func say(_ what: String) { let t = ms(); lock.lock(); print(String(format: "%9.1f  ", t) + what); lock.unlock() }
func called(_ a: NSRunningApplication?) -> String { a.map { "\($0.bundleIdentifier ?? "?") pid \($0.processIdentifier) over \($0.isTerminated)" } ?? "nobody" }

/// How long ago macOS last counted a letter key, a change of Shift, Command and the like, and a click.
func counted() -> String {
    [("key", CGEventType.keyDown), ("flags", .flagsChanged), ("click", .leftMouseDown)].map {
        let hid = CGEventSource.secondsSinceLastEventType(.hidSystemState, eventType: $1)
        let all = CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: $1)
        return String(format: "%@ %.0f/%.0f", $0, min(hid, 99) * 1000, min(all, 99) * 1000)
    }.joined(separator: ", ") + " ms ago"
}
func windows(of bundle: String) -> [String] {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    let pids = Set(NSRunningApplication.runningApplications(withBundleIdentifier: bundle).map { $0.processIdentifier })
    return all.filter { pids.contains($0[kCGWindowOwnerPID as String] as? pid_t ?? 0) }.map {
        let b = $0[kCGWindowBounds as String] as? [String: Double] ?? [:]
        return "level \($0[kCGWindowLayer as String] ?? "?") \(Int(b["Width"] ?? 0))x\(Int(b["Height"] ?? 0))"
    }
}
func typedInto() -> String {
    let all = AXUIElementCreateSystemWide()
    AXUIElementSetMessagingTimeout(all, 0.2)
    var v: CFTypeRef?, pid: pid_t = 0
    let e = AXUIElementCopyAttributeValue(all, "AXFocusedApplication" as CFString, &v)
    guard e == .success, let v else { return "error \(e.rawValue)" }
    AXUIElementGetPid(v as! AXUIElement, &pid)
    return NSRunningApplication(processIdentifier: pid)?.bundleIdentifier ?? "pid \(pid)"
}
let source = CGEventSource(stateID: .hidSystemState)
func send(_ key: CGKeyCode, _ down: Bool, _ flags: CGEventFlags = []) {
    let e = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: down)!
    e.flags = flags
    e.post(tap: .cghidEventTap)
    usleep(15_000)
}
func key(_ k: CGKeyCode, with mod: (CGKeyCode, CGEventFlags)? = nil) {
    if let mod { send(mod.0, true, mod.1) }
    send(k, true, mod?.1 ?? []); send(k, false, mod?.1 ?? [])
    if let mod { send(mod.0, false) }
}
let command: (CGKeyCode, CGEventFlags) = (55, .maskCommand), shift: (CGKeyCode, CGEventFlags) = (56, .maskShift)
let front = NSWorkspace.shared
func bring(_ bundle: String) -> NSRunningApplication {
    func now() -> NSRunningApplication? { NSRunningApplication.runningApplications(withBundleIdentifier: bundle).first { !$0.isTerminated } }
    if now() == nil {
        let how = NSWorkspace.OpenConfiguration(); how.activates = true
        front.openApplication(at: front.urlForApplication(withBundleIdentifier: bundle)!, configuration: how)
    }
    for i in 0..<100 {
        if let a = now(), a.isFinishedLaunching {
            if front.frontmostApplication?.processIdentifier == a.processIdentifier { return a }
            if i % 10 == 0 { a.activate(options: []) }
        }
        usleep(50_000)
    }
    say("NOT IN FRONT: \(bundle), but \(called(front.frontmostApplication))")
    return now()!
}

func tries() {
    say("trusted: \(AXIsProcessTrusted())")
    for (way, end) in [
        ("asked to quit", { (a: NSRunningApplication) in _ = a.terminate() }), ("forced to quit", { _ = $0.forceTerminate() }),
        ("killed", { kill($0.processIdentifier, SIGKILL) }),
    ] {
        for _ in 0..<5 {
            _ = bring("com.apple.TextEdit")
            let a = bring("com.apple.calculator")
            usleep(300_000)
            say("== \(way): pid \(a.processIdentifier)")
            end(a)
            usleep(900_000)
        }
    }
    _ = bring("com.apple.TextEdit")
    key(45, with: command)
    usleep(1_500_000)
    say("== a letter"); key(0); usleep(100_000); say("counted: \(counted())"); usleep(1_200_000)
    say("== a capital"); key(0, with: shift); usleep(100_000); say("counted: \(counted())"); usleep(1_200_000)
    _ = bring("com.apple.finder"); _ = bring("com.apple.TextEdit"); usleep(1_200_000)
    say("== Command-Tab"); key(48, with: command); usleep(100_000); say("counted: \(counted())"); usleep(1_200_000)
    say("== Command-C"); key(8, with: command); usleep(100_000); say("counted: \(counted())"); usleep(1_200_000)
    for word in ["calculator", "calculator", "finder"] {
        _ = bring("com.apple.TextEdit"); usleep(1_500_000)
        say("== Spotlight, \(word); its windows before: \(windows(of: "com.apple.Spotlight"))")
        var over = false, last = ""
        Thread.detachNewThread {
            while !over {
                let now = "keyboard \(typedInto()), front \(front.frontmostApplication?.bundleIdentifier ?? "nobody"), Spotlight's windows \(windows(of: "com.apple.Spotlight"))"
                if now != last { say(now); last = now }
                usleep(10_000)
            }
        }
        key(49, with: command)
        usleep(1_500_000)
        let keys: [Character: CGKeyCode] = ["a": 0, "c": 8, "d": 2, "e": 14, "f": 3, "i": 34, "l": 37, "n": 45, "o": 31, "r": 15, "t": 17, "u": 32]
        for c in word { key(keys[c]!) }
        say("typed; counted: \(counted())")
        usleep(1_800_000)
        say("Return")
        key(36)
        usleep(2_500_000)
        over = true
        key(53)
        usleep(200_000)
    }
    exit(0)
}

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let center = front.notificationCenter
for (note, what) in [(NSWorkspace.didActivateApplicationNotification, "ACTIVATED"), (NSWorkspace.didTerminateApplicationNotification, "ENDED")] {
    center.addObserver(forName: note, object: nil, queue: nil) { n in
        let a = n.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
        let gone = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.calculator").map { "\($0.processIdentifier) over \($0.isTerminated)" }
        say("\(what) \(called(a)); calculators: \(gone); counted: \(counted())")
    }
}
// Only whether one of them is held, and never a letter.
let ears = NSEvent.addGlobalMonitorForEvents(matching: .flagsChanged) { e in
    say("heard: held \(e.modifierFlags.intersection([.command, .option, .control, .shift]).rawValue >> 16)")
}
say("listens for Command and the like: \(ears != nil)")
// Command-Tab and Command-Space are macOS's own: does a listener hear of them at all? Two sorts of listener, both only
// listening. Of every other key only that there was one.
func sort(_ code: Int64, _ command: Bool) -> String { command && code == 48 ? "COMMAND-TAB" : command && code == 49 ? "COMMAND-SPACE" : "another key" }
let keys = NSEvent.addGlobalMonitorForEvents(matching: .keyDown) { e in
    say("monitor: \(sort(Int64(e.keyCode), e.modifierFlags.contains(.command)))")
}
let tap = CGEvent.tapCreate(tap: .cgSessionEventTap, place: .headInsertEventTap, options: .listenOnly, eventsOfInterest: 1 << CGEventType.keyDown.rawValue, callback: { _, type, e, _ in
    if type == .keyDown { say("tap: \(sort(e.getIntegerValueField(.keyboardEventKeycode), e.flags.contains(.maskCommand)))") } else { say("tap: event \(type.rawValue)") }
    return Unmanaged.passUnretained(e)
}, userInfo: nil)
say("listens for keys: monitor \(keys != nil), tap \(tap != nil)")
if let tap { CFRunLoopAddSource(CFRunLoopGetMain(), CFMachPortCreateRunLoopSource(nil, tap, 0), .commonModes) }
Thread.detachNewThread { tries() }
app.run()
