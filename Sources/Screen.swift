import AppKit
import ApplicationServices

/// macOS tells which window of the screen an accessibility element is only this way.
@_silgen_name("_AXUIElementGetWindow") private func number(_ window: AXUIElement, _ out: UnsafeMutablePointer<CGWindowID>) -> AXError

/// What lies on the screen, as the window server has it: apps are not asked.
enum Screen {
    struct Window: Equatable { let id: CGWindowID, pid: pid_t }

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

    /// Puts these windows over the app's own again, in this order, and looks whether they are. If not, once more. False if they still aren't.
    /// `hand` is where the person's pointer was before: if it moved and another of their windows is on top, they clicked it, and the order is theirs.
    @discardableResult static func putBack(_ windows: [Window], over pid: pid_t, hand: CGPoint? = nil) -> Bool {
        func chosen() -> Bool { hand != nil && Front.pointer != hand && over(pid).first.map { $0 != windows.first && windows.contains($0) } == true }
        /// Those of them that are still there. What the person opened meanwhile is theirs to place.
        func back() -> Bool {
            let there = Set(shown().map(\.window.id))
            return over(pid).filter(windows.contains) == windows.filter { there.contains($0.id) }
        }
        trace("wanted", windows, pid)
        for n in 1...2 where !chosen() && !back() { trace("try \(n)", windows, pid); raise(windows, over: pid); wait(0.3, back) }
        let well = chosen() || back(); trace("done, \(well), chosen \(chosen())", windows, pid)
        for ms in [100, 500, 1500] { DispatchQueue.global().asyncAfter(deadline: .now() + .milliseconds(ms)) { trace("\(ms) ms later", windows, pid) } }
        return well
    }

    /// Only a window's own app can raise it, and each does so when it gets to it.
    private static func raise(_ windows: [Window], over pid: pid_t) {
        guard let first = windows.first else { return }
        // One of an app that isn't in front goes no higher than under those of the app that is, so these go first.
        for w in (windows.filter { $0.pid != first.pid } + windows.filter { $0.pid == first.pid }).reversed() {
            guard let it = AX.elements(AXUIElementCreateApplication(w.pid), "AXWindows").first(where: { var id = CGWindowID(); return number($0, &id) == .success && id == w.id }) else { trace("\(w.id):\(w.pid) is not among its app's windows", windows, pid); continue }
            let answer = AXUIElementPerformAction(it, "AXRaise" as CFString).rawValue; trace("AXRaise \(w.id):\(w.pid) answers \(answer)", windows, pid)
            for ms in [50, 100, 300] { DispatchQueue.global(qos: .userInteractive).asyncAfter(deadline: .now() + .milliseconds(ms)) { trace("  \(w.id) + \(ms) ms", windows, pid) } }
            let there = wait(0.15) { over(pid).contains(w) }; trace("\(w.id) over the app: \(there)", windows, pid)
        }
    }

    private static let writing = DispatchQueue(label: "trace")
    /// For the probe only: the order of these windows and the app's, front first, with the time.
    static func trace(_ what: String, _ windows: [Window], _ pid: pid_t) {
        let at = Date().timeIntervalSince1970, order = shown().filter { $0.level == 0 && ($0.window.pid == pid || windows.contains($0.window)) }.map { $0.window.pid == pid ? "APP" : "\($0.window.id):\($0.window.pid)" }.joined(separator: " > ")
        writing.async {
            let line = Data("\(String(format: "%.3f", at)) \(what) | \(order)\n".utf8), to = URL(fileURLWithPath: "/tmp/putback.txt")
            if let f = try? FileHandle(forWritingTo: to) { f.seekToEndOfFile(); f.write(line); try? f.close() } else { try? line.write(to: to) }
        }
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

    /// Answers once it knows, so no list opens without it.
    func about(_ pid: pid_t, _ windows: [Screen.Window]) throws {
        let line = ([String(pid)] + windows.map { "\($0.id):\($0.pid)" }).joined(separator: " ")
        if process?.isRunning != true { try start() }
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
