import AppKit
import ApplicationServices

/// macOS tells which window of the screen an accessibility element is only this way.
@_silgen_name("_AXUIElementGetWindow") private func number(_ window: AXUIElement, _ out: UnsafeMutablePointer<CGWindowID>) -> AXError

/// What lies on the screen, as the window server has it: apps are not asked.
enum Screen {
    struct Window: Hashable { let id: CGWindowID, pid: pid_t }

    private static func shown() -> [(window: Window, level: Int)] {
        let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[CFString: Any]] ?? []
        return all.compactMap {
            guard let id = $0[kCGWindowNumber] as? CGWindowID, let pid = $0[kCGWindowOwnerPID] as? pid_t, let level = $0[kCGWindowLayer] as? Int else { return nil }
            return (Window(id: id, pid: pid), level)
        }
    }

    static func menuOpen(_ pid: pid_t) -> Bool { shown().contains { $0.window.pid == pid && $0.level == CGWindowLevelForKey(.popUpMenuWindow) } }

    /// The windows over the app's own, front first.
    static func over(_ pid: pid_t) -> [Window] { shown().filter { $0.level == 0 }.map(\.window).prefix { $0.pid != pid } + [] }

    /// Puts these windows over the app's own again, in this order. False if they aren't in it within half a second, or don't stay so for a tenth.
    /// `hand` is where the person's pointer was before: if it moved and another of their windows is on top, they clicked it, and the order is theirs.
    @discardableResult static func putBack(_ windows: [Window], over pid: pid_t, hand: CGPoint? = nil) -> Bool {
        func chosen() -> Bool { hand != nil && Front.pointer != hand && over(pid).first.map { $0 != windows.first && windows.contains($0) } == true }
        /// Those of them that are still there. What the person opened meanwhile is theirs to place.
        func back() -> Bool {
            let there = Set(shown().map(\.window.id))
            return over(pid).filter(windows.contains) == windows.filter { there.contains($0.id) }
        }
        if !chosen(), !back() { raise(windows, over: pid, unless: chosen) }
        // A raise can still be on its way when the order looks right.
        var since: Date?
        return wait(0.5) {
            if chosen() { return true }
            if !back() { since = nil } else if since == nil { since = Date() }
            return since.map { Date().timeIntervalSince($0) >= 0.1 } ?? false
        }
    }

    /// Only a window's own app can raise it, and each does so when it gets to it. In front, a window goes to the top. Any other app's lands
    /// just under the top one, whatever it is called over. So the top one goes first, and the rest from the lowest up.
    /// A second window of the app in front must not be raised by itself: it would have the keyboard until the top one is raised again.
    /// Activating that app once more, with all its windows, brings them up as they lie, and the keyboard stays.
    private static func raise(_ windows: [Window], over pid: pid_t, unless chosen: () -> Bool) {
        guard let top = windows.first else { return }
        lift(top) { over(pid).first == top }
        let own = windows.filter { $0.pid == top.pid }, last = windows.lastIndex { $0.pid == top.pid }!
        let under = { (w: Window) in lift(w) { over(pid).starts(with: [top, w]) } }
        windows[(last + 1)...].reversed().forEach(under)
        // Whoever else has the front by now got it from the person. An app too busy to say isn't asked for more.
        if own.count > 1, !chosen(), AX.get(AXUIElementCreateApplication(top.pid), "AXFrontmost") as? Bool == true {
            NSRunningApplication(processIdentifier: top.pid)?.activate(options: .activateAllWindows)
            wait(0.15) { Set(own).isSubset(of: over(pid)) }
        }
        windows[..<last].filter { $0.pid != top.pid }.reversed().forEach(under)
    }

    private static func lift(_ w: Window, _ done: () -> Bool) {
        guard let it = AX.elements(AXUIElementCreateApplication(w.pid), "AXWindows").first(where: { var id = CGWindowID(); return number($0, &id) == .success && id == w.id }) else { return }
        AXUIElementPerformAction(it, "AXRaise" as CFString)
        wait(0.15, done)
    }

    /// Closes the app's open menu.
    static func shut(_ menu: AXUIElement?, _ pid: pid_t) {
        if let menu { AXUIElementPerformAction(menu, "AXCancel" as CFString) }
        // Chrome's menus don't take that.
        if wait(menu == nil ? 0 : 0.4, { !menuOpen(pid) }) { return }
        for down in [true, false] { CGEvent(keyboardEventSource: CGEventSource(stateID: .privateState), virtualKey: 53, keyDown: down)?.postToPid(pid) }
        wait(1) { !menuOpen(pid) }
    }

    @discardableResult static func wait(_ seconds: Double, _ done: () -> Bool) -> Bool {
        let end = Date().addingTimeInterval(seconds)
        while !done() { if Date() > end { return false }; usleep(1_000) }
        return true
    }
}

/// A process beside this one. An open list has the person's keyboard, so if we end in the middle, killed or not, it closes the list
/// and puts their windows back. `thirdhand tidy` is that process: it hears of each list before it opens, and learns of our end when its input does.
final class Helper {
    private var process: Process?, input = Pipe(), output = Pipe()

    /// Starting it takes a while, so this comes before the wait for a pause.
    func ready() throws {
        if process?.isRunning != true { try start() }
        guard tell("") else { process = nil; throw Fail("the helper that would close the list isn't running, so it wasn't opened") }
    }
    /// Answers once it knows, so no list opens without it.
    func about(_ pid: pid_t, _ windows: [Screen.Window]) throws {
        let line = ([String(pid)] + windows.map { "\($0.id):\($0.pid)" }).joined(separator: " ")
        try ready()
        guard tell(line) else { process = nil; throw Fail("the helper that would close the list isn't running, so it wasn't opened") }
    }
    func over() { _ = tell("") }

    private func tell(_ line: String) -> Bool {
        guard (try? input.fileHandleForWriting.write(contentsOf: Data((line + "\n").utf8))) != nil else { return false }
        return !output.fileHandleForReading.availableData.isEmpty
    }
    private func start() throws {
        signal(SIGPIPE, SIG_IGN)
        let p = Process(); input = Pipe(); output = Pipe()
        p.executableURL = Bundle.main.executableURL; p.arguments = ["tidy"]; p.standardInput = input; p.standardOutput = output
        try p.run(); process = p
    }

    static func serve() -> Never {
        var open: (pid: pid_t, windows: [Screen.Window])?
        while let line = readLine() {
            let words = line.split(separator: " ")
            open = words.first.flatMap { pid_t($0) }.map { pid in
                (pid, words.dropFirst().compactMap { let n = $0.split(separator: ":"); return Screen.Window(id: CGWindowID(n[0])!, pid: pid_t(n[1])!) })
            }
            print("known"); fflush(stdout)
        }
        if let (pid, windows) = open {
            if Screen.menuOpen(pid) { Screen.shut(menu(AXUIElementCreateApplication(pid), 0), pid) }
            Screen.putBack(windows, over: pid)
        }
        exit(0)
    }
    private static func menu(_ el: AXUIElement, _ depth: Int) -> AXUIElement? {
        guard depth < 60, AX.string(el, "AXRole") != "AXMenuBar" else { return nil }
        for k in AX.elements(el, "AXChildren") {
            if AX.string(k, "AXRole") == "AXMenu", !AX.elements(k, "AXChildren").isEmpty { return k }
            if let m = menu(k, depth + 1) { return m }
        }
        return nil
    }
}
