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
    var observers: [AXObserver] = []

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
        let told: [(NSNotification.Name, String)] = [
            (NSWorkspace.didLaunchApplicationNotification, "launched"), (NSWorkspace.didTerminateApplicationNotification, "ended"),
            (NSWorkspace.didHideApplicationNotification, "hidden"), (NSWorkspace.didUnhideApplicationNotification, "shown"),
            (NSWorkspace.screensDidSleepNotification, "displays sleep"), (NSWorkspace.screensDidWakeNotification, "displays wake"),
            (NSWorkspace.sessionDidResignActiveNotification, "session left"), (NSWorkspace.sessionDidBecomeActiveNotification, "session back"),
            (NSWorkspace.activeSpaceDidChangeNotification, "another space"),
        ]
        for (note, what) in told {
            space.notificationCenter.addObserver(forName: note, object: nil, queue: nil) { n in
                let app = n.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
                say("notification", what, app == nil ? "" : name(app))
            }
        }
        // Not in Apple's documentation.
        for n in ["com.apple.screenIsLocked", "com.apple.screenIsUnlocked", "com.apple.screensaver.didstart", "com.apple.screensaver.didstop"] {
            DistributedNotificationCenter.default().addObserver(forName: .init(n), object: nil, queue: nil) { _ in say("distributed", n) }
        }
        if CommandLine.arguments.contains("windows") { Thread.detachNewThread { [self] in screen() } }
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
            // Forward without its windows, by the window server's own call.
            case "quiet":
                say("host", "asks", name(pid_t(w[1])!))
                say("host", "asked", quiet(pid_t(w[1])!))
            case "order": say("host", "order", order())
            case "list": Thread.detachNewThread { [self] in list(pid_t(w[1])!) }
            // From when on it answers again, asked every few milliseconds.
            case "answers":
                let app = AXUIElementCreateApplication(pid_t(w[1])!)
                AXUIElementSetMessagingTimeout(app, 0.02)
                var v: CFTypeRef?, tries = 0
                while AXUIElementCopyAttributeValue(app, "AXWindows" as CFString, &v) != .success, tries < 400 { tries += 1; usleep(2000) }
                say("host", tries < 400 ? "answered" : "never answered", name(pid_t(w[1])!))
            case "show":
                let e = AXUIElementSetAttributeValue(AXUIElementCreateApplication(pid_t(w[1])!), "AXHidden" as CFString, kCFBooleanFalse)
                say("host", "showed", "\(e.rawValue)")
            case "hide": say("host", "hides", "\(NSRunningApplication(processIdentifier: pid_t(w[1])!)?.hide() ?? false)")
            case "axhide":
                let e = AXUIElementSetAttributeValue(AXUIElementCreateApplication(pid_t(w[1])!), "AXHidden" as CFString, kCFBooleanTrue)
                say("host", "hides", "\(e.rawValue)")
            case "listen": DispatchQueue.main.async { [self] in listen(pid_t(w[1])!) }
            case "open":
                let how = NSWorkspace.OpenConfiguration()
                how.activates = false
                let app = URL(fileURLWithPath: w[1])
                if w.count > 2 { space.open([URL(fileURLWithPath: w[2])], withApplicationAt: app, configuration: how) { a, _ in say("host", "opened", name(a)) } }
                else { space.openApplication(at: app, configuration: how) { a, _ in say("host", "opened", name(a)) } }
            case "question":
                Thread.detachNewThread {
                    var answer: CFOptionFlags = 0
                    say("host", "question")
                    CFUserNotificationDisplayAlert(2, 0, nil, nil, nil, "A question" as CFString, nil, "Yes" as CFString, "No" as CFString, nil, &answer)
                    say("host", "question over")
                }
            case "lock": key(12, [.maskCommand, .maskControl])
            // Nothing waits here, so this is what a host sees that has a busy main thread.
            case "busy":
                let ms = UInt32(w[1])!
                DispatchQueue.main.async { say("host", "main thread busy"); usleep(ms * 1000); say("host", "main thread free") }
            case "find": save = item(pid_t(w[1])!); say("host", "found", "\(save != nil)")
            case "enabled": say("host", "enabled", "\(enabled())")
            case "touch":
                var v: CFTypeRef?
                if w[1] == "AXChildren" {
                    var up: CFTypeRef?
                    AXUIElementCopyAttributeValue(save!, "AXParent" as CFString, &up)
                    AXUIElementCopyAttributeValue(up as! AXUIElement, "AXChildren" as CFString, &v)
                } else { AXUIElementCopyAttributeValue(save!, w[1] as CFString, &v) }
                say("host", "touched", "\(v != nil)")
            case "poll":
                let end = Date().addingTimeInterval(2.5)
                while !enabled(), Date() < end { usleep(5000) }
                say("host", enabled() ? "now enabled" : "never enabled")
            case "choose": say("host", "chosen", "\(AXUIElementPerformAction(save!, "AXPress" as CFString).rawValue)")
            case "keys":
                for down in [true, false] {
                    let e = CGEvent(keyboardEventSource: CGEventSource(stateID: .privateState), virtualKey: 1, keyDown: down)
                    e?.flags = .maskCommand
                    e?.postToPid(pid_t(w[1])!)
                }
            case "look": look(w[1])
            case "key": key(CGKeyCode(w[1])!, w.count > 2 ? .maskCommand : [])
            default: say("host", "doesn't know", w[0])
            }
        }
        say("host", "ready", name(space.frontmostApplication))
    }

    /// What is on the screen, looked at again and again: against this the announcements are measured.
    func screen() {
        var last: [Int: String] = [:], state = ""
        while true {
            let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
            var now: [Int: String] = [:]
            for w in list { now[w[kCGWindowNumber as String] as? Int ?? 0] = "\(w[kCGWindowOwnerName as String] ?? "?")@\(w[kCGWindowLayer as String] ?? "?")" }
            for (n, who) in now where last[n] == nil { say("window", "came", who) }
            for (n, who) in last where now[n] == nil { say("window", "went", who) }
            last = now
            let d = CGSessionCopyCurrentDictionary() as? [String: Any]
            let s = "locked=\(d?["CGSSessionScreenIsLocked"] ?? 0) asleep=\(CGDisplayIsAsleep(CGMainDisplayID()))"
            if s != state { say("state", "is", s); state = s }
            usleep(2000)
        }
    }

    /// Hears of an app's windows from Accessibility.
    func listen(_ pid: pid_t) {
        var o: AXObserver?
        let e = AXObserverCreate(pid, { _, element, what, _ in
            var role: CFTypeRef?
            AXUIElementCopyAttributeValue(element, kAXSubroleAttribute as CFString, &role)
            say("event", what as String, "\(role as? String ?? "")")
        }, &o)
        guard let o else { return say("host", "can't listen", "\(e.rawValue)") }
        for n in ["AXWindowCreated", "AXFocusedWindowChanged", "AXMainWindowChanged", "AXSheetCreated"] {
            AXObserverAddNotification(o, AXUIElementCreateApplication(pid), n as CFString, nil)
        }
        CFRunLoopAddSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(o), .commonModes)
        observers.append(o)
        say("host", "listens")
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

    var save: AXUIElement?
    func get(_ e: AXUIElement, _ name: String) -> CFTypeRef? { var v: CFTypeRef?; AXUIElementCopyAttributeValue(e, name as CFString, &v); return v }
    func enabled() -> Bool { get(save!, "AXEnabled") as? Bool ?? false }
    /// File > Save, by names only.
    func item(_ pid: pid_t) -> AXUIElement? {
        var at = get(AXUIElementCreateApplication(pid), "AXMenuBar") as! AXUIElement?
        for title in ["File", "", "Save"] {
            let inside = at.flatMap { get($0, "AXChildren") as? [AXUIElement] } ?? []
            at = title.isEmpty ? inside.first : inside.first { get($0, "AXTitle") as? String == title }
        }
        return at
    }

    func quiet(_ pid: pid_t) -> String {
        typealias Front = @convention(c) (UnsafeMutablePointer<UInt64>, UInt32, UInt32) -> Int32
        typealias Serial = @convention(c) (pid_t, UnsafeMutablePointer<UInt64>) -> Int32
        guard let sky = dlopen("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight", RTLD_NOW),
              let front = dlsym(sky, "_SLPSSetFrontProcessWithOptions"), let of = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "GetProcessForPID") else { return "no such call" }
        var serial: UInt64 = 0
        _ = unsafeBitCast(of, to: Serial.self)(pid, &serial)
        return "\(unsafeBitCast(front, to: Front.self)(&serial, 0, 0x400))"
    }

    func windows() -> [(String, Int, pid_t)] {
        (CGWindowListCopyWindowInfo(.optionOnScreenOnly, 0) as? [[String: Any]] ?? []).map {
            ($0["kCGWindowOwnerName"] as? String ?? "?", $0["kCGWindowLayer"] as? Int ?? 0, $0["kCGWindowOwnerPID"] as? pid_t ?? 0)
        }
    }
    /// Whose ordinary windows lie there, the front one first.
    func order() -> String { windows().filter { $0.1 == 0 }.map(\.0).joined(separator: " ") }

    /// Opens the list in the app's window, says how the windows lie then, and shuts it.
    func list(_ pid: pid_t) {
        guard let window = (get(AXUIElementCreateApplication(pid), "AXWindows") as? [AXUIElement])?.first,
              let list = (get(window, "AXChildren") as? [AXUIElement])?.first(where: { get($0, "AXRole") as? String == "AXPopUpButton" }) else { return say("host", "list", "none") }
        Thread.detachNewThread { AXUIElementPerformAction(list, "AXPress" as CFString); say("host", "list answered") }
        let open = { [self] in windows().contains { $0.1 == 101 && $0.2 == pid } }
        let end = Date().addingTimeInterval(0.6)
        while !open(), Date() < end { usleep(3000) }
        say("host", "list", open() ? "open, over " + order() : "never open")
        if let menu = (get(list, "AXChildren") as? [AXUIElement])?.first { AXUIElementPerformAction(menu, "AXCancel" as CFString) }
        let shut = Date().addingTimeInterval(0.6)
        while open(), Date() < shut { usleep(3000) }
        say("host", "list over", open() ? "still open" : "shut")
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

final class App: NSObject, NSApplicationDelegate, NSMenuItemValidation {
    func validateMenuItem(_: NSMenuItem) -> Bool { NSApp.isActive }
    @objc func save() { say(me, "saved") }
    let me = CommandLine.arguments[2]
    var window: NSWindow!, panel: Panel!

    func applicationDidFinishLaunching(_: Notification) {
        let x: CGFloat = me == "One" ? 60 : me == "Two" ? 260 : 460
        window = NSWindow(contentRect: NSRect(x: x, y: 200, width: 300, height: 200), styleMask: [.titled], backing: .buffered, defer: false)
        window.title = me
        let plan = NSPopUpButton(frame: NSRect(x: 20, y: 20, width: 120, height: 26), pullsDown: false)
        plan.addItems(withTitles: ["Free", "Team"])
        window.contentView!.addSubview(plan)
        panel = Panel(contentRect: NSRect(x: 400, y: 500, width: 300, height: 60), styleMask: [.nonactivatingPanel, .titled], backing: .buffered, defer: false)
        panel.level = .floating
        let center = NotificationCenter.default
        for (n, what) in [(NSApplication.didBecomeActiveNotification, "active"), (NSApplication.didResignActiveNotification, "not active")] {
            center.addObserver(forName: n, object: nil, queue: nil) { [me] _ in say(me, what) }
        }
        for (n, what) in [(NSWindow.didBecomeKeyNotification, "has the keyboard"), (NSWindow.didResignKeyNotification, "lost the keyboard")] {
            center.addObserver(forName: n, object: nil, queue: nil) { [self] w in say(me, what, w.object as? NSWindow === panel ? "panel" : "window") }
        }
        NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [me] e in if e.modifierFlags.contains(.command) { return e }; say(me, "got a key", "\(e.keyCode)"); return nil }
        let bar = NSMenu(), file = NSMenu(title: "File")
        for menu in [NSMenu(title: me), file] { bar.addItem(withTitle: menu.title, action: nil, keyEquivalent: "").submenu = menu }
        file.addItem(withTitle: "Save", action: #selector(save), keyEquivalent: "s").target = self
        NSApp.mainMenu = bar
        window.orderBack(nil)
        commands { [self] w in RunLoop.main.perform(inModes: [.common]) { self.does(w) }; CFRunLoopWakeUp(CFRunLoopGetMain()) }
        say(me, "ready", "\(getpid())")
    }

    /// A timer and not the main queue, which stands still while a dialog runs from it.
    func after(_ s: Double, _ then: @escaping () -> Void) { RunLoop.main.add(Timer(timeInterval: s, repeats: false) { _ in then() }, forMode: .common) }

    func does(_ w: [String]) {
        say(me, "does", w.joined(separator: " "))
        switch w[0] {
        case "activate": NSApp.activate(ignoringOtherApps: true); window.makeKeyAndOrderFront(nil)
        case "panel": panel.makeKeyAndOrderFront(nil)
        case "close": panel.orderOut(nil)
        case "hang": usleep(UInt32(w[1])! * 1000); say(me, "back")
        case "hide": NSApp.hide(nil)
        case "window":
            let w = NSWindow(contentRect: NSRect(x: 300, y: 300, width: 200, height: 100), styleMask: [.titled], backing: .buffered, defer: false)
            w.isReleasedWhenClosed = false
            w.makeKeyAndOrderFront(nil)
            after(0.4) { w.close() }
        case "sheet":
            let s = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 200, height: 80), styleMask: [.titled], backing: .buffered, defer: false)
            s.isReleasedWhenClosed = false
            window.beginSheet(s)
            after(0.6) { self.window.endSheet(s) }
        case "alert":
            let a = NSAlert()
            a.messageText = "An alert"
            after(0.5) { a.buttons[0].performClick(nil) }
            a.runModal()
        case "files":
            let p = NSOpenPanel()
            p.begin { _ in }
            after(1.5) { p.cancel(nil) }
        case "quit": NSApp.terminate(nil)
        default: say(me, "doesn't know", w[0])
        }
    }
}

var kept: AnyObject?
// One that is no app to macOS, which asks for the front in another way.
if CommandLine.arguments.contains("bare") {
    let h = Host(); kept = h; h.start()
    while true { RunLoop.main.run(mode: .default, before: .distantFuture) }
}
let app = NSApplication.shared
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
