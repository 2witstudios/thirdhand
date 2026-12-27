// How far NSWorkspace's answer, read as thirdhand reads it, is behind the window server's.
import AppKit
typealias Psn = (UInt32, UInt32)
let lib = dlopen("/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices", RTLD_NOW)
let front = unsafeBitCast(dlsym(lib, "GetFrontProcess"), to: (@convention(c) (UnsafeMutableRawPointer) -> Int32).self)
let pidOf = unsafeBitCast(dlsym(lib, "GetProcessPID"), to: (@convention(c) (UnsafeMutableRawPointer, UnsafeMutablePointer<pid_t>) -> Int32).self)
func truth() -> pid_t { var p: [UInt32] = [0, 0], pid: pid_t = 0; _ = p.withUnsafeMutableBytes { b in front(b.baseAddress!) == 0 ? pidOf(b.baseAddress!, &pid) : -1 }; return pid }
func asked() -> pid_t { DispatchQueue.main.sync { NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0 } }
func pid(_ id: String) -> pid_t { NSRunningApplication.runningApplications(withBundleIdentifier: id).first!.processIdentifier }
Thread.detachNewThread {
    freopen(CommandLine.arguments[1], "w", stdout)
    let two = [pid("com.apple.finder"), pid("com.apple.TextEdit")]; var lag: [Double] = [], wrong = 0
    for n in 0..<40 {
        let to = two[(n + 1) % 2]; AXUIElementSetAttributeValue(AXUIElementCreateApplication(to), "AXFrontmost" as CFString, kCFBooleanTrue)
        let end = Date().addingTimeInterval(2); var real: Date?, said: Date?
        while Date() < end, real == nil || said == nil {
            if real == nil, truth() == to { real = Date() }
            if said == nil, asked() == to { said = Date() }
            usleep(500)
        }
        if let real, let said { lag.append(said.timeIntervalSince(real) * 1000) } else { wrong += 1; print("change \(n): window server \(real != nil), NSWorkspace \(said != nil)") }
        usleep(150_000)
    }
    lag.sort(); print("fresh: \(lag.count) changes, NSWorkspace later by ms: median \(lag.isEmpty ? -1 : lag[lag.count / 2]), most \(lag.last ?? -1); never seen \(wrong)"); exit(0)
}
NSApplication.shared.setActivationPolicy(.accessory); NSApplication.shared.run()
