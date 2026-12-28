// `Listens <file>`: writes down each lock, screen saver and sleep of the display that macOS tells an ordinary program of, and when.
import AppKit
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
FileManager.default.createFile(atPath: CommandLine.arguments[1], contents: nil)
let file = FileHandle(forWritingAtPath: CommandLine.arguments[1])!
let note: (Notification) -> Void = { told in
    let at = Int(Date().timeIntervalSince1970 * 1000)
    file.write("\(at) \(told.name.rawValue)\n".data(using: .utf8)!)
}
let everywhere = DistributedNotificationCenter.default()
for name in ["screenIsLocked", "screenIsUnlocked", "screenLockUIIsShown", "screenLockUIIsHidden", "screensaver.didstart", "screensaver.willstop", "screensaver.didstop"] {
    everywhere.addObserver(forName: Notification.Name("com.apple." + name), object: nil, queue: nil, using: note)
}
let here = NSWorkspace.shared.notificationCenter
for name in [NSWorkspace.screensDidSleepNotification, NSWorkspace.screensDidWakeNotification, NSWorkspace.willSleepNotification, NSWorkspace.didWakeNotification, NSWorkspace.sessionDidResignActiveNotification, NSWorkspace.sessionDidBecomeActiveNotification] {
    here.addObserver(forName: name, object: nil, queue: nil, using: note)
}
file.write("0 listens\n".data(using: .utf8)!)
app.run()
