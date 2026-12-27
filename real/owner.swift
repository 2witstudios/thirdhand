// Asks for Touch ID or the password, from a program that never comes to the front, and says what became of it.
import AppKit
import LocalAuthentication
setvbuf(stdout, nil, _IOLBF, 0)
let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let c = LAContext()
var why: NSError?
print("can: \(c.canEvaluatePolicy(.deviceOwnerAuthentication, error: &why)) \(why.map { "\($0.domain) \($0.code) \($0.localizedDescription)" } ?? "")")
c.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: "allow an agent to click “Delete” in Photos") { ok, e in
    print("said: \(ok) \((e as NSError?).map { "\($0.code) \($0.localizedDescription)" } ?? "")"); exit(0)
}
func windows() -> [[String: Any]] { (CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]]) ?? [] }
let before = Set(windows().map { $0[kCGWindowNumber as String] as! Int })
Timer.scheduledTimer(withTimeInterval: 2, repeats: false) { _ in
    for w in windows() where !before.contains(w[kCGWindowNumber as String] as! Int) {
        print("window: \(w[kCGWindowOwnerName as String] ?? "?") pid \(w[kCGWindowOwnerPID as String] ?? 0) level \(w[kCGWindowLayer as String] ?? "?") \(w[kCGWindowBounds as String] ?? "")".replacingOccurrences(of: "\n", with: ""))
    }
    print("front: \(NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? "none")"); print("ready")
}
Timer.scheduledTimer(withTimeInterval: 14, repeats: false) { _ in print("nothing in time"); c.invalidate(); exit(0) }
app.run()
