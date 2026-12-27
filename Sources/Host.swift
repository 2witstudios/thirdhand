import AppKit
import ApplicationServices
import Carbon.HIToolbox

/// The background app: holds the Accessibility permission, serves MCP on a socket only this user can open.
final class Host: NSObject, NSApplicationDelegate {
    private var sessions: [pid_t: Session] = [:]
    private let table = NSLock()
    /// A file, so restarting doesn't undo a stop.
    private let stopFile = home.appendingPathComponent("stopped").path
    private var hotKey: EventHotKeyRef?
    /// For tests with nobody at the screen: every question is answered no. There is no way to answer yes.
    private let refuseAll: Bool
    private static var shared: Host!

    init(refuseAll: Bool) { self.refuseAll = refuseAll }

    private var stopped: Bool {
        get { access(stopFile, F_OK) == 0 }
        set { if newValue { close(open(stopFile, O_WRONLY | O_CREAT, 0o600)) } else { unlink(stopFile) } }
    }

    func applicationWillTerminate(_: Notification) { table.lock(); sessions.values.forEach { $0.rest() }; table.unlock() }
    func applicationDidFinishLaunching(_: Notification) {
        Host.shared = self
        AXUIElementSetMessagingTimeout(AXUIElementCreateSystemWide(), 1.5)
        var spec = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        InstallEventHandler(GetApplicationEventTarget(), { _, _, _ in
            Host.shared.stopped = true
            NSSound.beep()
            return noErr
        }, 1, &spec, nil, nil)
        RegisterEventHotKey(UInt32(kVK_Escape), UInt32(controlKey | optionKey), EventHotKeyID(signature: 0x3368_6E64, id: 1),
                            GetApplicationEventTarget(), 0, &hotKey)
        do { try listen() } catch { die((error as? Fail)?.text ?? "\(error)") }
    }

    private func listen() throws {
        try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        if let fd = connectSocket() { close(fd); exit(0) } // another one already serves
        unlink(socketPath)
        let fd = socket(AF_UNIX, SOCK_STREAM, 0)
        var addr = socketAddress()
        let ok = withUnsafePointer(to: &addr) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { Darwin.bind(fd, $0, socklen_t(MemoryLayout<sockaddr_un>.size)) } }
        guard ok == 0, chmod(socketPath, 0o600) == 0, Darwin.listen(fd, 32) == 0 else { throw Fail("can't listen on \(socketPath)") }
        Thread.detachNewThread {
            while true {
                let c = accept(fd, nil, nil)
                guard c >= 0 else { usleep(10_000); continue }
                var uid: uid_t = 0, gid: gid_t = 0
                guard getpeereid(c, &uid, &gid) == 0, uid == getuid() else { close(c); continue }
                Thread.detachNewThread { Connection(c, self).serve() }
            }
        }
    }

    // MARK: for the person

    func control(_ what: String) throws -> String {
        switch what {
        case "status":
            return "accessibility: \(AXIsProcessTrusted() ? "granted" : "missing (run `thirdhand setup`)")\n"
                + "stopped: \(stopped ? "yes (`thirdhand resume` asks you)" : "no")\nstop key: ctrl+option+escape"
        case "setup":
            let opts = [kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String: true] as CFDictionary
            return AXIsProcessTrustedWithOptions(opts) ? "accessibility: granted" : "Turn on \"thirdhand\" in System Settings › Privacy & Security › Accessibility."
        case "stop": stopped = true; return "stopped"
        case "resume":
            guard stopped else { return "not stopped" }
            guard confirm("Let agents use your apps again?", "You stopped thirdhand.") else { throw Fail("the person kept it stopped") }
            stopped = false
            return "resumed"
        case "quit": DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { NSApp.terminate(nil) }; return "bye"
        default: throw Fail("unknown command")
        }
    }

    // MARK: tools

    func tool(_ name: String, _ args: [String: Any], _ call: Call) -> (String, failed: Bool) {
        let began = Date()
        var out: String, failed = false
        do {
            try halt(call)
            guard AXIsProcessTrusted() else { throw Fail("thirdhand needs the Accessibility permission: ask the person to run `thirdhand setup`") }
            let app = args["app"] as? String ?? ""
            if name == "act" {
                guard !app.isEmpty, let steps = args["steps"] as? [Any], !steps.isEmpty else { throw Fail("`act` needs `app` and `steps`") }
                let plan = try steps.map(Step.init) // a typo fails before anything is clicked
                out = try with(try session(app), call) { try self.act($0, plan, call) }
            } else {
                out = app.isEmpty ? apps() : try look(app, file: args["file"] as? String, filter: args["filter"] as? String, call)
            }
        } catch { failed = true; out = (error as? Fail)?.text ?? "\(error)" }
        log(name, args, failed, Date().timeIntervalSince(began))
        return (out, failed)
    }

    /// What was asked, never the text typed.
    private func log(_ name: String, _ args: [String: Any], _ failed: Bool, _ took: Double) {
        let verbs = (args["steps"] as? [[String: Any]] ?? []).map { $0["do"] as? String ?? "?" }
        let row: [String: Any] = ["at": ISO8601DateFormatter().string(from: Date()), "tool": name, "app": args["app"] as? String ?? "", "steps": verbs, "ok": !failed, "ms": Int(took * 1000)]
        guard var d = try? JSONSerialization.data(withJSONObject: row, options: .sortedKeys) else { return }
        d.append(10)
        let fd = open(home.appendingPathComponent("log.jsonl").path, O_WRONLY | O_CREAT | O_APPEND, 0o600)
        if fd >= 0 { writeAll(fd, d); close(fd) }
    }

    private func halt(_ call: Call) throws {
        if stopped { throw Fail("stopped by the person; don't retry until they resume") }
        if call.cancelled { throw Fail("cancelled") }
    }

    /// AppKit refreshes this list only as the main run loop turns, so ask there.
    private func running() -> [NSRunningApplication] {
        DispatchQueue.main.sync { NSWorkspace.shared.runningApplications }.filter { $0.activationPolicy != .prohibited }
    }
    private func find(_ name: String) -> NSRunningApplication? {
        let want = name.lowercased()
        // Two copies of an app share a name; the list gives their process numbers.
        if let pid = pid_t(want) { return running().first { $0.processIdentifier == pid } }
        return running().first { $0.localizedName?.lowercased() == want || $0.bundleIdentifier?.lowercased() == want
            || $0.bundleURL?.deletingPathExtension().lastPathComponent.lowercased() == want }
    }

    private func apps() -> String {
        let all = running().filter { $0.activationPolicy == .regular }
        return all.map { a in
            let twin = all.contains { $0 != a && $0.localizedName == a.localizedName }
            return "\(a.localizedName ?? "?")\t\(a.bundleIdentifier ?? "")\(twin ? "\tone of several: use \(a.processIdentifier) as the app" : "")"
                + (Guard.blocks(id: a.bundleIdentifier, name: a.localizedName) ? "\toff limits" : "") + (a.isActive ? "\tin front" : "")
        }.sorted().joined(separator: "\n")
    }

    private func session(_ name: String) throws -> Session {
        guard let app = find(name) else { throw Fail("\"\(name)\" isn't running; `look` opens it") }
        guard !Guard.blocks(id: app.bundleIdentifier, name: app.localizedName) else { throw Fail("\(name) is off limits to agents") }
        table.lock(); defer { table.unlock() }
        if let s = sessions[app.processIdentifier] { return s }
        sessions = sessions.filter { !$0.value.app.isTerminated }
        let s = Session(app)
        sessions[app.processIdentifier] = s
        return s
    }

    /// One agent per app at a time.
    private func with(_ s: Session, _ call: Call, _ body: (Session) throws -> String) throws -> String {
        let end = Date().addingTimeInterval(60)
        while !s.lock.lock(before: Date().addingTimeInterval(0.2)) {
            try halt(call)
            guard Date() < end else { throw Fail("another agent is using \(s.app.localizedName ?? "this app")") }
        }
        defer { s.lock.unlock() }
        return try body(s)
    }

    /// Open an app, or a file in it, without bringing it forward. Checked before anything starts.
    private func launch(_ name: String, _ file: String?) throws {
        let app = find(name)
        guard let path = app?.bundleURL?.path ?? NSWorkspace.shared.urlForApplication(withBundleIdentifier: name)?.path ?? NSWorkspace.shared.fullPath(forApplication: name)
        else { throw Fail("no app called \"\(name)\"") }
        let url = URL(fileURLWithPath: path), bundle = Bundle(url: url)
        guard !Guard.blocks(id: bundle?.bundleIdentifier, name: url.deletingPathExtension().lastPathComponent) else { throw Fail("\(name) is off limits to agents") }
        guard app != nil || Guard.installed(url) else { throw Fail("\(name) isn't in an Applications folder, so it won't be opened") }
        var args = ["-g", "-a", path]
        if let file {
            guard file.hasPrefix("/"), access(file, R_OK) == 0 else { throw Fail("no readable file at \(file); give its absolute path") }
            args.append(file)
        }
        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/usr/bin/open")
        p.arguments = args
        p.standardError = FileHandle.nullDevice
        try p.run(); p.waitUntilExit()
        guard p.terminationStatus == 0 else { throw Fail("couldn't open \(name)") }
    }

    private func look(_ name: String, file: String?, filter: String?, _ call: Call) throws -> String {
        let opened = file != nil || find(name) == nil, front = Front()
        if opened {
            try launch(name, file)
            let end = Date().addingTimeInterval(8)
            while true {
                try halt(call)
                if let s = try? session(name), !AX.windows(s.ax).isEmpty,
                   file == nil || AX.windows(s.ax).contains(where: { URL(string: AX.string($0, "AXDocument"))?.resolvingSymlinksInPath().path == URL(fileURLWithPath: file!).resolvingSymlinksInPath().path }) { break }
                // Not every app says which file a window shows.
                if Date() > end { if file != nil, find(name) != nil { break }; return "open, with no window yet" }
                usleep(40_000)
            }
        }
        return try with(try session(name), call) { s in
            // Some apps come forward as they start, asked not to or not.
            if opened { front.keep(from: s); try s.settle(1) } else { try s.read() }
            try s.wake()
            if opened { front.keep(from: s) }
            if s.lines.isEmpty { return "(no window, or the app shows nothing to accessibility)" }
            var shown = s.lines
            if let q = filter?.lowercased(), !q.isEmpty {
                shown = s.lines.filter { $0.lowercased().contains(q) }
                if shown.isEmpty { return "nothing matches \"\(q)\" (\(s.lines.count) lines in all)" + s.unready }
            }
            return Host.fence(s, shown, "look with a `filter`") + (s.truncated ? "\n(cut short: the window is very large; use `filter`)" : "")
        }
    }

    private func act(_ s: Session, _ plan: [Step], _ call: Call) throws -> String {
        try s.read(light: true)
        try s.wake()
        let before = Set(s.lines), count = s.lines.count
        var old = s.lines
        let files = AX.documents(s.ax)
        s.written = files
        let last = plan.lastIndex { $0.verb != "wait" && $0.verb != "front" }
        let front = Front()
        var held = false
        defer { front.keep(from: s) }
        /// What the app said after each step, since a message can be gone again by the end.
        var heard: [(Int, String)] = []
        /// The controls steps changed, as each left them: by the end they may be out of view, on another tab.
        var set: [(step: Int, el: El, now: String)] = [], touched: (Int, El)?
        func note() {
            if let (i, el) = touched, let now = s.setting(el) { set.append((i, el, now)) }
            touched = nil
        }
        /// Both, in the order they happened. What the window shows at the end needs no telling.
        func recap() -> String {
            let shown = Set(texts()), said = heard.filter { !shown.contains($0.1) }, unseen = set.filter { !s.shows($0.el) }.map { ($0.step, $0.now) }
            return Host.recap((said + unseen).enumerated().sorted { ($0.element.0, $0.offset) < ($1.element.0, $1.offset) }.map(\.element))
        }
        func texts() -> [String] { s.nodes.filter { $0.role == "AXStaticText" && !$0.secure }.map { $0.value.isEmpty ? $0.label : $0.value } }
        /// What the window said before the last step that did something: tells a `wait` whether the app has answered.
        var unanswered = Set(texts())
        for (i, step) in plan.enumerated() {
            do {
                try halt(call)
                let acts = ["click", "open", "press", "menu"].contains(step.verb), more = i < plan.count - 1
                if i == last && i > 0 || acts && more { try s.read(light: true) }
                note()
                let node = try aim(step, s, call)
                // What the window shows from here on is the app's answer. Until its control was found, a page may still have been on its way.
                if i == last { old = s.lines; if i > 0 { s.written = AX.documents(s.ax) } }
                let said = acts && more ? Set(texts()) : [], was = s.lines
                if acts, more { unanswered = said }
                // Nothing needs the front while waiting, and a wait can be long.
                if step.verb == "front" { held = true } else if step.verb == "wait" { held = false; front.keep(from: s) }
                if let el = try run(step, node, s, call, before: unanswered) { touched = (i + 1, el) }
                if !held { front.keep(from: s) }
                heard += s.popUps.told().map { (i + 1, $0) }
                if acts, more {
                    // Before typing into what may be a new page or a cleared form, let the app finish with the last one.
                    if ["type", "choose"].contains(plan[i + 1].verb) { try s.settle(after: was) } else { try s.read(light: true) }
                    for t in texts() where !said.contains(t) && !t.hasSuffix("…") { heard.append((i + 1, t)) }
                }
            } catch let f as Fail {
                heard += s.popUps.told().map { (i + 1, $0) }
                try? s.settle(); try? s.read()
                throw Fail(recap() + "step \(i + 1) (\(step.described)) failed: \(f.text)\n\(i) of \(plan.count) steps done. Window now:\n" + Host.fence(s, s.lines, "look with a `filter`"))
            }
        }
        try s.settle(after: last == plan.count - 1 ? old : nil)
        try s.read()
        let changed = s.lines.filter { !before.contains($0) }
        var head = "ok, \(plan.count) step\(plan.count == 1 ? "" : "s"). "
        if changed.isEmpty { head += s.lines.count == count ? "Nothing visible changed. " : "Some things went away; nothing new. " }
        for (path, at) in AX.documents(s.ax).sorted(by: { $0.key < $1.key }) {
            if files[path] != at { head += "Saved to \(path). " }
            else if path == s.document { head += "\(path) was not written in this call. " }
        }
        head += recap()
        // A small window is cheaper to show whole than to have the agent ask for it.
        if s.lines.count <= 40 { return head + "Window now:\n" + Host.fence(s, s.lines, "") }
        return changed.isEmpty ? head + s.unready : head + "New or changed:\n" + Host.fence(s, changed, "look with a `filter` for the rest")
    }

    private static func recap(_ all: [(Int, String)]) -> String {
        let gone = all.suffix(20)
        if gone.isEmpty { return "" }
        return "\nAlong the way:\n<window>\n" + gone.map { "after step \($0.0): \(clean(String($0.1.prefix(200)).replacingOccurrences(of: "\n", with: "⏎")))" }.joined(separator: "\n") + "\n</window>\n"
    }
    private static func clean(_ s: String) -> String { s.replacingOccurrences(of: "<(?=/?window)", with: "‹", options: [.regularExpression, .caseInsensitive]) }

    /// Window text, marked as the app's and not the user's. The text can't close the mark early.
    private static func fence(_ s: Session, _ lines: [String], _ advice: String) -> String {
        // Long windows would cost an agent more to read than the task is worth.
        var size = 0
        let shown = lines.prefix { size += $0.count + 1; return size <= 16_000 }
        let body = clean(shown.joined(separator: "\n"))
        let name = (s.app.localizedName ?? "?").filter { !"<>\"\n".contains($0) }
        return "<window app=\"\(name)\">\n\(body)\n</window>" + (shown.count < lines.count ? "\n(\(lines.count - shown.count) more lines; \(advice))" : "") + s.unready
    }

    /// All that comes before a step itself: its control found, and the person asked. Afterwards `s` shows the window as it is now.
    private func aim(_ step: Step, _ s: Session, _ call: Call) throws -> Node? {
        let node = ["click", "open", "type", "choose"].contains(step.verb) ? try find(step.target, s, call) : nil
        if step.verb == "press" { if let why = s.deaf(to: step.target) { throw Fail(why) }; try s.read(light: true) }
        if let why = Guard.reason(step, s, node: node) { try ask(s, why, call); try s.read(light: true) }
        return node
    }

    private func run(_ step: Step, _ node: Node?, _ s: Session, _ call: Call, before: Set<String>) throws -> El? {
        switch step.verb {
        case "click", "open": try s.click(node!, action: step.verb == "open" ? "AXOpen" : nil) { try self.halt(call) }
        case "type": try s.type(node!, step.text)
        case "choose" where Files.takes(node!, s.ax): try Files.choose(step.text, with: node!, s.ax) { try self.halt(call) }
        case "choose": try s.popUps.choose(node!, step.text) { try self.halt(call) }
        case "front": try bringForward(s, call)
        case "press":
            if s.shortcut(step.target) != nil { try choose(step, s, call) { try s.shortcut(step.target) ?? { throw Fail("its menu item went away") }() } }
            else { try s.press(step.target) }
        case "menu": try choose(step, s, call) { try s.menuItem(step.target) }
        case "wait":
            let end = Date().addingTimeInterval(step.seconds)
            var was: [String] = [], since = Date()
            while true {
                try s.read(light: true)
                if s.contains(step.target) { return nil }
                try halt(call)
                if s.lines != was { was = s.lines; since = Date() }
                // The app has answered with something else and gone quiet: waiting on won't help.
                let new = s.nodes.filter { $0.role == "AXStaticText" }.map { $0.value.isEmpty ? $0.label : $0.value }.filter { !before.contains($0) }
                if !new.isEmpty, !new.contains(where: { $0.hasSuffix("…") }), Date().timeIntervalSince(since) > max(1, step.seconds / 4) { throw Fail("the window settled without it") }
                guard Date() < end else { throw Fail("it never appeared") }
                usleep(25_000)
            }
        default: break
        }
        return node?.el
    }

    /// A step may name a control that the one before it is still bringing up.
    private func find(_ target: String, _ s: Session, _ call: Call) throws -> Node {
        let end = Date().addingTimeInterval(0.6)
        while true {
            do { return try s.find(target) }
            catch let f as Fail {
                guard f.text.hasPrefix("no control"), Date() < end else { throw f }
                try halt(call); usleep(30_000)
            }
        }
    }

    /// Once the person pauses typing. Answers with what was in front before.
    @discardableResult private func bringForward(_ s: Session, _ call: Call) throws -> Front {
        let end = Date().addingTimeInterval(10)
        while Front.typing || questioning {
            guard questioning || Date() < end else { throw Fail("it needs the app in front, and the person is typing. Try again in a few seconds") }
            try halt(call); usleep(20_000)
        }
        let front = Front()
        try s.bringForward()
        return front
    }

    private func choose(_ step: Step, _ s: Session, _ call: Call, _ item: () throws -> AXUIElement) throws {
        var it = try item()
        func on() -> Bool { (AX.get(it, "AXEnabled") as? Bool) ?? true }
        // Just sent to the background, an app still calls its items enabled for about a second, and ignores them.
        if !on() || Date().timeIntervalSince(s.handedBack) < 2, !Front.has(s) {
            // Many apps enable Save and the like only in front.
            let front = try bringForward(s, call)
            defer { front.giveBack(from: s) }
            it = try item()
            // Asked in the background, an app keeps its "disabled" answer for about a second.
            let end = Date().addingTimeInterval(1.5)
            while !on(), Date() < end { try halt(call); usleep(20_000); it = try item() }
            guard on() else { throw Fail("that menu item is disabled") }
            AXUIElementPerformAction(it, "AXPress" as CFString)
            return
        }
        guard on() else { throw Fail("that menu item is disabled") }
        AXUIElementPerformAction(it, "AXPress" as CFString)
    }

    // MARK: asking the person

    /// Questions on screen. While there is one, macOS lets no other app come forward.
    private var questions = 0
    private var questioning: Bool { table.lock(); defer { table.unlock() }; return questions > 0 }

    /// Not on the main thread, which has to stay free for the stop key. The question goes away with the request it is about.
    private func confirm(_ title: String, _ text: String, over: () -> Bool = { false }) -> Bool {
        if refuseAll { return false }
        table.lock(); questions += 1; table.unlock()
        defer { table.lock(); questions -= 1; table.unlock() }
        let what = [kCFUserNotificationAlertHeaderKey: title, kCFUserNotificationAlertMessageKey: text,
                    kCFUserNotificationDefaultButtonTitleKey: "Don’t Allow", kCFUserNotificationAlternateButtonTitleKey: "Allow"] as CFDictionary
        var failed: Int32 = 0
        guard let q = CFUserNotificationCreate(nil, 60, CFOptionFlags(kCFUserNotificationCautionAlertLevel), &failed, what), failed == 0 else { return false }
        var flags: CFOptionFlags = 0
        let end = Date().addingTimeInterval(61)
        while CFUserNotificationReceiveResponse(q, 0.2, &flags) != 0 {
            if over() || Date() > end { CFUserNotificationCancel(q); return false }
        }
        return (flags & 3) == CFOptionFlags(kCFUserNotificationAlternateResponse)
    }

    /// No answer in a minute is a no.
    private func ask(_ s: Session, _ what: String, _ call: Call) throws {
        let app = s.app.localizedName ?? "the app"
        let window = AX.windows(s.ax).first.map { AX.string($0, "AXTitle") } ?? ""
        let text = what + (window.isEmpty ? "" : "\nWindow: \(window.prefix(100))") + (call.client.isEmpty ? "" : "\nAsked by: \(call.client)")
        let yes = confirm("Let an agent do this in \(app)?", text) { call.cancelled || self.stopped }
        try halt(call)
        guard yes else { throw Fail("the person didn't allow \(what); don't try another way") }
    }
}
