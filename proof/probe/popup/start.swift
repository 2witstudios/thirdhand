// Starting an app without it coming forward.   popup start <hides true|false> <app> [url]     popup shown <bundle id>
import AppKit

func start(_ hides: Bool, _ app: String, _ url: String?) {
    let c = NSWorkspace.OpenConfiguration(), done = DispatchSemaphore(value: 0); c.activates = false; c.hides = hides; c.promptsUserIfNeeded = false
    let at = URL(fileURLWithPath: app); var failed: Error?
    let end = { (_: NSRunningApplication?, e: Error?) in failed = e; done.signal() }
    if let url { NSWorkspace.shared.open([URL(string: url)!], withApplicationAt: at, configuration: c, completionHandler: end) } else { NSWorkspace.shared.openApplication(at: at, configuration: c, completionHandler: end) }
    say(["answered": done.wait(timeout: .now() + 20) == .success, "error": failed.map { "\($0)" } ?? ""])
}
func shown(_ id: String) {
    let all = NSRunningApplication.runningApplications(withBundleIdentifier: id)
    say(["running": all.count, "hidden": all.map(\.isHidden), "windows on screen": all.map { a in onScreen().filter { $0.pid == a.processIdentifier && $0.layer == 0 }.count }, "in front": all.contains { $0.processIdentifier == front() }])
}
