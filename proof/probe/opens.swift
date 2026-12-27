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
func windows(_ a: AXUIElement) -> Int { var v: CFTypeRef?; AXUIElementCopyAttributeValue(a, "AXWindows" as CFString, &v); return (v as? [AXUIElement])?.count ?? -1 }
func closeWindows(_ a: AXUIElement) {
    var v: CFTypeRef?; AXUIElementCopyAttributeValue(a, "AXWindows" as CFString, &v)
    for w in v as? [AXUIElement] ?? [] { var b: CFTypeRef?; if AXUIElementCopyAttributeValue(w, "AXCloseButton" as CFString, &b) == .success { AXUIElementPerformAction(b as! AXUIElement, "AXPress" as CFString) } }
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
    for n in 0..<15 {
        // First Finder is as a new machine has it, and any window it gets is closed again. The last three times it has one.
        let window = n >= 12
        for a in apps("com.apple.TextEdit") { a.forceTerminate() }
        if !window { closeWindows(ax) }; usleep(700_000); if window { run("/usr/bin/open", "/System/Library/CoreServices/Finder.app"); usleep(700_000) }
        start = Date(); print("- opening \(n + 1), front before: \(name(truth())), Finder's windows: \(windows(ax)), last click \(since(.leftMouseDown)) s ago, last cmd, shift or the like \(since(.flagsChanged)) s ago")
        let how = true ? "open -g" : "NSWorkspace, activates = false"
        if true { run("/usr/bin/open", "-g", "-a", "/System/Applications/TextEdit.app", note) } else {
            let c = NSWorkspace.OpenConfiguration(); c.activates = false; let done = DispatchSemaphore(value: 0)
            NSWorkspace.shared.open([URL(fileURLWithPath: note)], withApplicationAt: URL(fileURLWithPath: "/System/Applications/TextEdit.app"), configuration: c) { _, e in if let e { print("  \(e)") }; done.signal() }
            _ = done.wait(timeout: .now() + 5)
        }
        print("  \(ms()) ms: opened by \(how)"); _ = follow(1.2); print("  \(how) \(truth() == f ? "kept it behind" : "left \(name(truth())) in front")")
        // Each opening begins with another way, so that none always comes first.
        for k in 0..<ways.count where truth() != f {
            let (way, go) = ways[(n + k) % ways.count]; let at = ms(), said = go(); print("  \(at) ms: \(way) answered \(said); worked: \(follow(0.5, until: f)) by \(ms()) ms"); _ = follow(0.3)
        }
        print("  at the end: \(name(truth())), Finder's windows: \(windows(ax)), NSWorkspace says \(name(asked()))")
    }
    exit(0)
}
NSApplication.shared.setActivationPolicy(.accessory); NSApplication.shared.run()
