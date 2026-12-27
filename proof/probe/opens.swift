// What happens to the front when TextEdit opens a file from behind, and which way of giving it back works.
import AppKit
typealias Ask = @convention(c) (UnsafeMutableRawPointer) -> Int32
typealias Pid = @convention(c) (UnsafeMutableRawPointer, UnsafeMutablePointer<pid_t>) -> Int32
let lib = dlopen("/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices", RTLD_NOW)
let front = unsafeBitCast(dlsym(lib, "GetFrontProcess"), to: Ask.self), pidOf = unsafeBitCast(dlsym(lib, "GetProcessPID"), to: Pid.self)
let psnOf = unsafeBitCast(dlsym(lib, "GetProcessForPID"), to: (@convention(c) (pid_t, UnsafeMutableRawPointer) -> Int32).self)
let setFront = unsafeBitCast(dlsym(dlopen("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight", RTLD_NOW), "_SLPSSetFrontProcessWithOptions"), to: (@convention(c) (UnsafeMutableRawPointer, UInt32, UInt32) -> Int32).self)
func truth() -> pid_t { var p: [UInt32] = [0, 0], pid: pid_t = 0; p.withUnsafeMutableBytes { b in if front(b.baseAddress!) == 0 { _ = pidOf(b.baseAddress!, &pid) } }; return pid }
func asked() -> pid_t { DispatchQueue.main.sync { NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0 } }
func apps(_ id: String) -> [NSRunningApplication] { DispatchQueue.main.sync { NSRunningApplication.runningApplications(withBundleIdentifier: id) } }
func name(_ p: pid_t) -> String { DispatchQueue.main.sync { NSRunningApplication(processIdentifier: p)?.localizedName } ?? "\(p)" }
func run(_ path: String, _ args: String...) { let p = Process(); p.executableURL = URL(fileURLWithPath: path); p.arguments = args; try? p.run(); p.waitUntilExit() }
func since(_ t: CGEventType) -> Int { Int(CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: t)) } // thirdhand takes a recent one for the person choosing an app
func list(_ a: AXUIElement) -> [AXUIElement] {
    var v: CFTypeRef?; AXUIElementCopyAttributeValue(a, "AXWindows" as CFString, &v)
    // Finder lists its desktop among its windows.
    return (v as? [AXUIElement] ?? []).filter { var r: CFTypeRef?; AXUIElementCopyAttributeValue($0, "AXRole" as CFString, &r); return r as? String == "AXWindow" }
}
func windows(_ a: AXUIElement) -> Int { list(a).count }
func closeWindows(_ a: AXUIElement) {
    for w in list(a) { var b: CFTypeRef?; if AXUIElementCopyAttributeValue(w, "AXCloseButton" as CFString, &b) == .success { AXUIElementPerformAction(b as! AXUIElement, "AXPress" as CFString) } }
}
/// The second judge: what `lsappinfo front` says.
func lsappinfo() -> String {
    let p = Process(), pipe = Pipe(); p.executableURL = URL(fileURLWithPath: "/bin/sh"); p.standardOutput = pipe
    p.arguments = ["-c", "lsappinfo info -only name \"$(lsappinfo front)\""]; try? p.run(); let d = pipe.fileHandleForReading.readDataToEndOfFile(); p.waitUntilExit()
    return String(decoding: d, as: UTF8.self).components(separatedBy: "\"").dropLast().last ?? "?"
}
var start = Date(); func ms() -> Int { Int(Date().timeIntervalSince(start) * 1000) }
/// Changes of the front for a while, from both sources; ends early once `until` holds.
func follow(_ seconds: Double, until: pid_t? = nil) -> Bool {
    var a = truth(), b = asked(); let end = Date().addingTimeInterval(seconds)
    while Date() < end {
        let x = truth(), y = asked()
        if x != a { a = x; print("  \(ms()) ms: front is \(name(x))") }
        if y != b { b = y; print("  \(ms()) ms: NSWorkspace says \(name(y))") }
        if let until, x == until { return true }
        usleep(1000)
    }
    return until == nil || truth() == until
}
Thread.detachNewThread {
    freopen(CommandLine.arguments[1], "w", stdout); setvbuf(stdout, nil, _IOLBF, 0); print("Accessibility: \(AXIsProcessTrusted())")
    let finder = apps("com.apple.finder")[0], f = finder.processIdentifier, ax = AXUIElementCreateApplication(f)
    let note = "/tmp/proof-note.txt"; try! "one".write(toFile: note, atomically: true, encoding: .utf8)
    let ways: [(String, () -> String)] = [
        ("AXFrontmost", { "\(AXUIElementSetAttributeValue(ax, "AXFrontmost" as CFString, kCFBooleanTrue).rawValue)" }),
        ("activate()", { "\(DispatchQueue.main.sync { finder.activate(options: []) })" }),
        // Apple's cooperative activation. Only the app in front can yield, so this asks without its leave.
        ("activate(from:)", { apps("com.apple.TextEdit").first.map { t in "\(DispatchQueue.main.sync { finder.activate(from: t, options: []) })" } ?? "no TextEdit" }),
        // yabai, when it has no window left to go to.
        ("_SLPSSetFrontProcessWithOptions, no windows", { var psn: [UInt32] = [0, 0]; return psn.withUnsafeMutableBytes { b in psnOf(f, b.baseAddress!) == 0 ? "\(setFront(b.baseAddress!, 0, 0x400))" : "no process number" } }),
        // AltTab, for an app without a window.
        ("NSWorkspace.openApplication", { let d = DispatchSemaphore(value: 0); var said = "no answer"
            NSWorkspace.shared.openApplication(at: finder.bundleURL!, configuration: .init()) { a, e in said = e.map { "\($0)" } ?? "ok"; d.signal() }; _ = d.wait(timeout: .now() + 2); return said }),
        // Safari MCP: the other way round.
        ("hiding TextEdit", { "\(apps("com.apple.TextEdit").first?.hide() ?? false)" })]
    let editor = { apps("com.apple.TextEdit").first }, finderApp = "/System/Library/CoreServices/Finder.app"
    // 1. Does TextEdit come forward by itself? With a file and without, not running before, Finder as a new machine has it.
    for n in 0..<12 {
        editor()?.forceTerminate(); usleep(600_000)
        let file = n % 2 == 0; start = Date()
        print("- opening TextEdit \(file ? "with a file" : "alone"), front before: \(name(truth())), Finder's windows: \(windows(ax)), last click \(since(.leftMouseDown)) s ago, last modifier key \(since(.flagsChanged)) s ago")
        if file { run("/usr/bin/open", "-g", "-a", "/System/Applications/TextEdit.app", note) } else { run("/usr/bin/open", "-g", "-a", "/System/Applications/TextEdit.app") }
        _ = follow(1.2); print("  TextEdit \(file ? "with a file" : "alone") \(truth() == f ? "stayed behind" : "came forward: \(name(truth())) in front")")
    }
    // 2. Which way gives the front back to Finder? TextEdit has a window and is brought forward each time.
    if editor() == nil || windows(AXUIElementCreateApplication(editor()!.processIdentifier)) == 0 { run("/usr/bin/open", "-g", "-a", "/System/Applications/TextEdit.app", note); usleep(1_000_000) }
    let text = editor()!.processIdentifier, textAX = AXUIElementCreateApplication(text)
    var score: [String: (worked: Int, of: Int, agreed: Int, said: Set<String>, slowest: Int)] = [:]
    func round(_ way: (String, () -> String), _ window: Bool) {
        if window { if windows(ax) == 0 { run("/usr/bin/open", finderApp); usleep(600_000) } } else if windows(ax) > 0 { closeWindows(ax); usleep(500_000) }
        AXUIElementSetAttributeValue(textAX, "AXFrontmost" as CFString, kCFBooleanTrue)
        let end = Date().addingTimeInterval(1); while truth() != text, Date() < end { usleep(2000) }
        usleep(100_000)
        let key = "\(window ? "Finder with a window" : "Finder without one"): \(way.0)"; var s = score[key] ?? (0, 0, 0, [], 0)
        guard truth() == text, (windows(ax) > 0) == window else { print("  not tried: front \(name(truth())), Finder's windows \(windows(ax)), for \(key)"); return }
        start = Date(); s.said.insert(way.1()); let limit = Date().addingTimeInterval(0.5)
        while truth() != f, Date() < limit { usleep(1000) }
        let took = ms(); usleep(60_000)
        let worked = truth() == f; s.of += 1; if worked { s.worked += 1; s.slowest = max(s.slowest, took) }
        if (lsappinfo() == "Finder") == worked { s.agreed += 1 }
        score[key] = s
    }
    for _ in 0..<10 { for window in [false, true] { for way in [ways[0], ways[1], ways[3]] { round(way, window) } } }
    for _ in 0..<3 { for way in [ways[2], ways[4], ways[5]] { round(way, false); editor()?.unhide() } }
    for (k, s) in score.sorted(by: { $0.key < $1.key }) { print("= \(k): \(s.worked) of \(s.of), slowest \(s.slowest) ms, answered \(s.said.sorted().joined(separator: "/")), lsappinfo agreed \(s.agreed) times") }
    exit(0)
}
NSApplication.shared.setActivationPolicy(.accessory); NSApplication.shared.run()
