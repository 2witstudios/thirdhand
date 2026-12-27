// Two programs in one, to see how macOS reports the app in front. For hosted machines: it takes the front and sends keys.
//   front host          listens as thirdhand would, and does what it reads from stdin
//   front app <name>    an app that writes down what happens to it, and does what it reads from stdin
// Both print lines of: time in ns, who, what, about whom. The clock is the same for all processes.
import AppKit
import ApplicationServices

setvbuf(stdout, nil, _IOLBF, 0)
let lock = NSLock()
func say(_ who: String, _ what: String, _ about: String = "") {
    let at = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
    lock.lock(); print("\(at)\t\(who)\t\(what)\t\(about)"); lock.unlock()
}
func name(_ app: NSRunningApplication?) -> String { app.map { $0.localizedName ?? "\($0.processIdentifier)" } ?? "nobody" }
func name(_ pid: pid_t) -> String { name(NSRunningApplication(processIdentifier: pid)) }
func commands(_ on: @escaping ([String]) -> Void) {
    Thread.detachNewThread {
        while let line = readLine() { on(line.split(separator: " ").map(String.init)) }
        exit(0)
    }
}

final class Host: NSObject {
    let space = NSWorkspace.shared
    var watching: [NSKeyValueObservation] = []
    let everything = AXUIElementCreateSystemWide()

    func start() {
        for (note, what) in [(NSWorkspace.didActivateApplicationNotification, "activated"), (NSWorkspace.didDeactivateApplicationNotification, "deactivated")] {
            space.notificationCenter.addObserver(forName: note, object: nil, queue: nil) { n in
                say("notification", what, name(n.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication))
            }
        }
        watching = [
            space.observe(\.frontmostApplication, options: [.new]) { s, _ in say("frontmost", "is", name(s.frontmostApplication)) },
            space.observe(\.menuBarOwningApplication, options: [.new]) { s, _ in say("menu bar", "is", name(s.menuBarOwningApplication)) },
        ]
        AXUIElementSetMessagingTimeout(everything, 0.2)
        // Accessibility has no event for this that covers all apps, so it is asked again and again.
        Thread.detachNewThread { [self] in
            var last = ""
            while true {
                let (now, _) = focused()
                if now != last { say("focused app", "is", now); last = now }
                usleep(2000)
            }
        }
        commands { [self] w in
            switch w[0] {
            case "front":
                let app = AXUIElementCreateApplication(pid_t(w[1])!)
                AXUIElementSetMessagingTimeout(app, 0.25)
                say("host", "asks", name(pid_t(w[1])!))
                let e = AXUIElementSetAttributeValue(app, "AXFrontmost" as CFString, kCFBooleanTrue)
                say("host", "asked", "\(e.rawValue)")
            // The other way to ask: of macOS, and not of the app.
            case "activate":
                let app = NSRunningApplication(processIdentifier: pid_t(w[1])!)
                say("host", "asks", name(app))
                say("host", "asked", "\(app?.activate(options: []) ?? false)")
            case "show":
                let e = AXUIElementSetAttributeValue(AXUIElementCreateApplication(pid_t(w[1])!), "AXHidden" as CFString, kCFBooleanFalse)
                say("host", "showed", "\(e.rawValue)")
            // Nothing waits here, so this is what a host sees that has a busy main thread.
            case "busy":
                let ms = UInt32(w[1])!
                DispatchQueue.main.async { say("host", "main thread busy"); usleep(ms * 1000); say("host", "main thread free") }
            case "look": look(w[1])
            case "key": key(CGKeyCode(w[1])!, w.count > 2 ? .maskCommand : [])
            default: say("host", "doesn't know", w[0])
            }
        }
        say("host", "ready", name(space.frontmostApplication))
    }

    func focused() -> (String, UInt64) {
        let t = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
        var v: CFTypeRef?, pid: pid_t = 0
        let e = AXUIElementCopyAttributeValue(everything, kAXFocusedApplicationAttribute as CFString, &v)
        if e == .success { AXUIElementGetPid(v as! AXUIElement, &pid) }
        return (e == .success ? name(pid) : "error \(e.rawValue)", clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - t)
    }

    /// Everything the system says at one time.
    func look(_ why: String) {
        say("look", why, "frontmost=\(name(space.frontmostApplication)) menubar=\(name(space.menuBarOwningApplication))")
        let (app, took) = focused()
        say("look", why, "focused=\(app) took \(took / 1000) us")
        let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
        let top = windows.prefix(6).map { "\($0[kCGWindowOwnerName as String] ?? "?")@\($0[kCGWindowLayer as String] ?? "?")" }
        say("look", why, "windows=" + top.joined(separator: ","))
    }

    /// A key as the keyboard sends it: whoever has the keyboard gets it.
    func key(_ code: CGKeyCode, _ flags: CGEventFlags) {
        let from = CGEventSource(stateID: .hidSystemState)
        say("host", "key", "\(code)")
        for down in [true, false] {
            let e = CGEvent(keyboardEventSource: from, virtualKey: code, keyDown: down)
            e?.flags = flags
            e?.post(tap: .cghidEventTap)
        }
    }
}

final class Panel: NSPanel { override var canBecomeKey: Bool { true } }

final class App: NSObject, NSApplicationDelegate {
    let me = CommandLine.arguments[2]
    var window: NSWindow!, panel: Panel!

    func applicationDidFinishLaunching(_: Notification) {
        let x: CGFloat = me == "One" ? 60 : me == "Two" ? 260 : 460
        window = NSWindow(contentRect: NSRect(x: x, y: 200, width: 300, height: 200), styleMask: [.titled], backing: .buffered, defer: false)
        window.title = me
        panel = Panel(contentRect: NSRect(x: 400, y: 500, width: 300, height: 60), styleMask: [.nonactivatingPanel, .titled], backing: .buffered, defer: false)
        panel.level = .floating
        let center = NotificationCenter.default
        for (n, what) in [(NSApplication.didBecomeActiveNotification, "active"), (NSApplication.didResignActiveNotification, "not active")] {
            center.addObserver(forName: n, object: nil, queue: nil) { [me] _ in say(me, what) }
        }
        for (n, what) in [(NSWindow.didBecomeKeyNotification, "has the keyboard"), (NSWindow.didResignKeyNotification, "lost the keyboard")] {
            center.addObserver(forName: n, object: nil, queue: nil) { [self] w in say(me, what, w.object as? NSWindow === panel ? "panel" : "window") }
        }
        NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [me] e in say(me, "got a key", "\(e.keyCode)"); return nil }
        window.orderBack(nil)
        commands { [self] w in DispatchQueue.main.async { self.does(w) } }
        say(me, "ready", "\(getpid())")
    }

    func does(_ w: [String]) {
        say(me, "does", w.joined(separator: " "))
        switch w[0] {
        case "activate": NSApp.activate(ignoringOtherApps: true); window.makeKeyAndOrderFront(nil)
        case "panel": panel.makeKeyAndOrderFront(nil)
        case "close": panel.orderOut(nil)
        case "hang": usleep(UInt32(w[1])! * 1000); say(me, "back")
        case "hide": NSApp.hide(nil)
        case "quit": NSApp.terminate(nil)
        default: say(me, "doesn't know", w[0])
        }
    }
}

let app = NSApplication.shared
var kept: AnyObject?
if CommandLine.arguments[1] == "host" {
    app.setActivationPolicy(.prohibited)
    let h = Host(); kept = h; h.start()
} else {
    let a = App(); kept = a
    app.delegate = a
    // The last one is like Spotlight: it has no place in the Dock and no menu bar.
    app.setActivationPolicy(a.me == "Launcher" ? .accessory : .regular)
}
app.run()
