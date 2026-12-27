// Writes down what macOS says of apps: launched, in front, behind, hidden, shown, ended. With the app's age, from its own launch date.
import AppKit
setbuf(stdout, nil)
let center = NSWorkspace.shared.notificationCenter
let all: [(NSNotification.Name, String)] = [(NSWorkspace.didLaunchApplicationNotification, "launched"), (NSWorkspace.didActivateApplicationNotification, "front"),
    (NSWorkspace.didDeactivateApplicationNotification, "behind"), (NSWorkspace.didHideApplicationNotification, "hidden"),
    (NSWorkspace.didUnhideApplicationNotification, "shown"), (NSWorkspace.didTerminateApplicationNotification, "ended")]
for (name, what) in all {
    center.addObserver(forName: name, object: nil, queue: nil) { n in
        let at = Date(), app = n.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
        let row: [String: Any] = ["at": at.timeIntervalSince1970, "what": what, "app": app?.localizedName ?? "?", "pid": app?.processIdentifier ?? 0,
                                  "age": app?.launchDate.map { at.timeIntervalSince($0) } ?? -1, "hidden": app?.isHidden ?? false]
        print(String(decoding: try! JSONSerialization.data(withJSONObject: row, options: .sortedKeys), as: UTF8.self))
    }
}
NSApplication.shared.setActivationPolicy(.prohibited)
print("{\"at\": \(Date().timeIntervalSince1970), \"what\": \"watching\", \"app\": \"\", \"pid\": 0, \"age\": 0, \"hidden\": false}")
NSApplication.shared.run()
