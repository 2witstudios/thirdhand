// What the session says of itself when nobody is in front, and when the screen is locked. Only names of keys and these
// two values are written: the rest is about the person who is signed in.
import AppKit

setvbuf(stdout, nil, _IOLBF, 0)
var from = DispatchTime.now()
func ms() -> String { String(format: "%6.1f ms", Double(DispatchTime.now().uptimeNanoseconds - from.uptimeNanoseconds) / 1e6) }
func session() -> String {
    let asked = DispatchTime.now()
    guard let said = CGSessionCopyCurrentDictionary() as? [String: Any] else { return "nothing" }
    let took = Double(DispatchTime.now().uptimeNanoseconds - asked.uptimeNanoseconds) / 1e6
    if took > 5 { print("\(ms()) the session took \(took) ms to answer") }
    func of(_ key: String) -> String { said[key].map { "\($0)" } ?? "absent" }
    return "on console \(of("kCGSSessionOnConsoleKey")), locked \(of("CGSSessionScreenIsLocked"))"
}
NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: nil) { n in
    let app = n.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
    print("\(ms()) in front: \(app?.bundleIdentifier ?? "none")")
}
DistributedNotificationCenter.default().addObserver(forName: .init("com.apple.screenIsLocked"), object: nil, queue: nil) { _ in
    print("\(ms()) com.apple.screenIsLocked")
}
/// Watches from a thread of its own, as the hands ask from one, while the main thread hears the notifications.
func watch(_ what: String, _ seconds: Double, _ does: () -> Void) {
    print("== \(what)")
    from = .now()
    var on = true
    let done = DispatchSemaphore(value: 0)
    Thread.detachNewThread {
        var last = ""
        while on {
            let now = session()
            if now != last { print("\(ms()) \(now)"); last = now }
            usleep(2000)
        }
        done.signal()
    }
    does()
    print("\(ms()) done")
    RunLoop.main.run(until: Date(timeIntervalSinceNow: seconds))
    on = false
    done.wait()
}
func edit() -> NSRunningApplication? {
    let how = NSWorkspace.OpenConfiguration()
    var app: NSRunningApplication?
    NSWorkspace.shared.openApplication(at: URL(fileURLWithPath: "/System/Applications/TextEdit.app"), configuration: how) { a, _ in app = a }
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 3))
    return app
}
print("keys: \(((CGSessionCopyCurrentDictionary() as? [String: Any]) ?? [:]).keys.sorted())")
for n in 1...5 {
    guard let app = edit() else { print("TextEdit didn't start"); continue }
    watch("the app in front is quit, \(n)", 3) { print("asked: \(app.terminate())") }
}
let lock = dlsym(dlopen("/System/Library/PrivateFrameworks/login.framework/login", RTLD_NOW), "SACLockScreenImmediate")
guard let lock else { print("no call to lock"); exit(1) }
watch("the screen is locked", 8) { print("lock: \(unsafeBitCast(lock, to: (@convention(c) () -> Int32).self)())") }
print("keys: \(((CGSessionCopyCurrentDictionary() as? [String: Any]) ?? [:]).keys.sorted())")
