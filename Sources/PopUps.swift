import AppKit
import ApplicationServices

/// Chooses in one app's pop-ups while the person works in front. An open list has their keyboard, even from behind, and brings its
/// window over theirs. So a page's list is told its option by typing it, and stays closed. An app's own list is opened once, in a pause,
/// read and shut again. After that its items can be pressed while it is shut.
final class PopUps {
    private struct Item { let el: AXUIElement, name: String, enabled: Bool }
    private let pid: pid_t, ax: AXUIElement
    private var opened: [El: [AXUIElement]] = [:]
    private var typed = Date.distantPast
    private static let helper = Helper()
    /// One list at a time, whoever opens it: there is one keyboard, and one helper.
    private static let one = NSLock()
    /// What the agent should know of how it went, whether it worked or not.
    private var remarks: [String] = []
    func told() -> [String] { defer { remarks = [] }; return remarks }
    /// Throws when the step has to stop.
    private var halt: () throws -> Void = {}

    init(_ pid: pid_t, _ ax: AXUIElement) { self.pid = pid; self.ax = ax }

    func choose(_ n: Node, _ option: String, _ halt: @escaping () throws -> Void) throws {
        self.halt = halt
        guard n.enabled else { throw Fail("\(Session.describe(n)) is disabled") }
        if n.page { try type(n, option) } else { try press(n, option) }
    }

    /// Tells the options to an agent that doesn't know them. Of a page's list, too, only opening it tells them.
    func offer(_ n: Node, _ halt: @escaping () throws -> Void) throws {
        self.halt = halt
        remarks.append("\(Session.describe(n)) offers: \(try open(n).map(\.name).filter { !$0.isEmpty }.joined(separator: ", ")). Pick one with `choose`")
    }

    /// A page's own list. Any other pop-up on a page is a button that brings up more of the page.
    /// While it is shut, it has the option it shows as its only child, and no menu.
    static func isList(_ n: Node) -> Bool { !n.page || AX.elements(n.el.ax, "AXChildren").contains { ["AXMenu", "AXMenuItem"].contains(AX.string($0, "AXRole")) } }
    private static func menu(of n: Node) -> AXUIElement? { AX.elements(n.el.ax, "AXChildren").first { AX.string($0, "AXRole") == "AXMenu" } }
    private func shown(_ n: Node) -> String { AX.string(n.el.ax, "AXValue") }

    // MARK: an app's own list

    private func press(_ n: Node, _ option: String) throws {
        let held = shown(n)
        // An item is a place in the list, so its name is read anew each time.
        func items() -> [Item] { (opened[n.el] ?? []).map(item) }
        func exact(_ all: [Item]) -> Item? { all.first { $0.name.lowercased() == option.lowercased() } }
        var all = items(), it = exact(all)
        if it == nil {
            all = try open(n)
            it = exact(all) ?? PopUps.partly(option, all.map(\.name)).map { all[$0] }
        }
        guard let it else { throw Fail("no option \"\(option)\"; there are: \(all.map(\.name).filter { !$0.isEmpty }.joined(separator: ", "))") }
        guard it.enabled else { throw Fail("the option \"\(it.name)\" is disabled") }
        // Since it was read, the list may have changed.
        guard let now = items().first(where: { $0.name == it.name }) else { throw Fail("the list changed, and \"\(it.name)\" is gone; try again") }
        AXUIElementPerformAction(now.el, "AXPress" as CFString)
        // A control that opens a menu of commands shows none of its items.
        guard all.contains(where: { $0.name == held }) else { return }
        if !Screen.wait(1, { shown(n) == it.name }) { throw Fail("chose \"\(it.name)\", but it shows \"\(shown(n))\"" + putBack(n, held) { self.pressShut(n, held) }) }
    }
    private func item(_ el: AXUIElement) -> Item { Item(el: el, name: AX.name(el), enabled: AX.get(el, "AXEnabled") as? Bool ?? true) }
    private func pressShut(_ n: Node, _ name: String) {
        if let it = opened[n.el]?.first(where: { AX.name($0) == name }) { AXUIElementPerformAction(it, "AXPress" as CFString) }
    }

    /// Opens the list, reads it and shuts it, with the helper beside it, and puts the person's windows and typing right.
    private func open(_ n: Node) throws -> [Item] {
        while !PopUps.one.lock(before: Date().addingTimeInterval(0.2)) { try halt() }
        defer { PopUps.one.unlock() }
        for _ in 0..<3 { if let all = try read(n) { return all } }
        throw Fail("the person's hands moved each time \(Session.describe(n)) was opened, so it was shut unread; try again")
    }

    /// One opening. Nil if the person's hand began to move before the list was read: a click follows, and has to find their window.
    private func read(_ n: Node) throws -> [Item]? {
        // All that takes time comes before the press, and then a last look: a key or a click may have come meanwhile.
        try PopUps.helper.ready(); defer { PopUps.helper.over() }
        let start = Date(), end = start.addingTimeInterval(10)
        var paused: (found: Bool, waited: Double), theirs: [Screen.Window], hand: CGPoint, field: (AXUIElement, String)?, keys: UInt32, last: Double
        repeat {
            paused = (try pause(until: end), Date().timeIntervalSince(start))
            (theirs, hand, field, keys) = (Screen.over(pid), Front.pointer, inFocus(), Front.keys)
            try PopUps.helper.about(pid, theirs)
            last = Front.still
        } while Date() < end.addingTimeInterval(1) && (Front.pointer != hand || last < (paused.found ? 1 : 0.15))
        var brokenOff = false
        func items() -> [Item] { PopUps.menu(of: n).map { AX.elements($0, "AXChildren") }?.map(item) ?? [] }
        var all: [Item] = [], began = Date(), closed = Date(), pressed: [(at: Date, still: Double)] = []
        // It answers only once the list is shut. An app behind sometimes misses the first press.
        for seconds in [0.7, 1.5] where !Screen.menuOpen(pid) {
            pressed.append((Date(), pressed.isEmpty ? last : Front.still))
            DispatchQueue.global().async { AXUIElementPerformAction(n.el.ax, "AXPress" as CFString) }
            Screen.wait(seconds) { Screen.menuOpen(pid) }
        }
        began = Date()
        // Not seen, and yet it may be there: another process can draw it.
        if Screen.menuOpen(pid) || !items().isEmpty {
            // A page's closed list has only the option it shows.
            var size = 0
            Screen.wait(0.5) {
                brokenOff = Front.pointer != hand
                if brokenOff { return true }
                all = items(); defer { size = all.count }
                return all.contains { !$0.name.isEmpty } && (!n.page || all.count > 1 && all.count == size)
            }
            Screen.shut(PopUps.menu(of: n), pid)
            closed = Date()
        }
        putRight(field, keys)
        guard brokenOff || !all.isEmpty else { throw Fail("\(Session.describe(n)) opened no list") }
        func ms(_ s: Double) -> String { "\(Int(s * 1000)) ms" }
        remarks.append("the list of \(Session.describe(n)) was open for \(ms(closed.timeIntervalSince(began))). Waited \(ms(paused.waited)) for a pause"
            + (paused.found ? "" : " and took a short one, as the person didn't stop typing")
            + pressed.map { "; pressed \(ms($0.still)) into it, \(ms(began.timeIntervalSince($0.at))) before the list was there" }.joined())
        if !Screen.putBack(theirs, over: pid, hand: hand) { remarks.append("the person's windows are not in the order they were in before it") }
        if brokenOff { return nil }
        if !n.page { opened[n.el] = all.map(\.el) }
        return all
    }

    /// Waits until the person's hands are still. If they never are, a shorter pause has to do: not found.
    private func pause(until end: Date) throws -> Bool {
        var hand = Front.pointer, moved = Date.distantPast
        func still() -> Double {
            if Front.pointer != hand { hand = Front.pointer; moved = Date() }
            return min(Front.still, Date().timeIntervalSince(moved))
        }
        while still() < 1 {
            try halt()
            let late = Date().timeIntervalSince(end)
            if late > 0, still() > 0.15 || late > 1 { return false }
            usleep(5_000)
        }
        return true
    }

    /// The app's field in focus, and what is in it. Keys pressed while a list is open go to the app, which afterwards types them there.
    private func inFocus() -> (AXUIElement, String)? {
        AX.get(ax, "AXFocusedUIElement").map { $0 as! AXUIElement }.flatMap { textRoles.contains(AX.string($0, "AXRole")) && AX.string($0, "AXSubrole") != "AXSecureTextField" ? ($0, AX.string($0, "AXValue")) : nil }
    }
    private func putRight(_ field: (el: AXUIElement, held: String)?, _ keys: UInt32) {
        usleep(50_000)
        guard let field, AX.string(field.el, "AXValue") != field.held else { return }
        // No key was pressed: the app changed it itself.
        if Screen.wait(0.7, { Front.keys != keys }) { AXUIElementSetAttributeValue(field.el, "AXValue" as CFString, field.held as CFString) }
    }

    // MARK: a page's list

    private func type(_ n: Node, _ option: String) throws {
        guard PopUps.isList(n) else { throw Fail("\(Session.describe(n)) isn't a list of the browser's own: click it, then click the option") }
        let held = shown(n)
        if held.lowercased() == option.lowercased() { return }
        try keys(n, option)
        if Screen.wait(1, { shown(n).lowercased() == option.lowercased() }) { return }
        // The first one that begins with what was typed.
        if shown(n) != held || held.lowercased().hasPrefix(option.lowercased()), PopUps.partly(option, [shown(n)]) == 0 { remarks.append("chose \"\(shown(n))\""); return }
        throw Fail("no option that can be chosen begins with \"\(option)\"; click \(Session.describe(n)) to see them" + putBack(n, held) { try? self.keys(n, held) })
    }

    private func keys(_ n: Node, _ text: String) throws {
        // For a second Chrome adds a letter to those before it.
        while Date() < typed.addingTimeInterval(1.2) { try halt(); usleep(5_000) }
        AXUIElementSetAttributeValue(n.el.ax, "AXFocused" as CFString, kCFBooleanTrue)
        guard Screen.wait(1, { AX.get(n.el.ax, "AXFocused") as? Bool == true }) else { throw Fail("couldn't focus \(Session.describe(n))") }
        defer { typed = Date() }
        let source = CGEventSource(stateID: .privateState)
        for c in text.lowercased() {
            let units = Array(String(c).utf16)
            for down in [true, false] {
                guard let e = CGEvent(keyboardEventSource: source, virtualKey: c == " " ? 49 : keyCodes[String(c)] ?? 0, keyDown: down) else { throw Fail("no key event") }
                e.flags = []; e.keyboardSetUnicodeString(stringLength: units.count, unicodeString: units); e.postToPid(pid)
                usleep(down ? 8_000 : 5_000)
            }
        }
    }

    // MARK: either

    /// After a wrong choice, once: the old one again, and what to say of it. Never where either is something the person is asked about.
    private func putBack(_ n: Node, _ held: String, _ again: () -> Void) -> String {
        let now = shown(n)
        if now == held { return "" }
        guard !held.isEmpty, ![now, held].contains(where: { Guard.risky($0) || Guard.commits($0) }) else { return ". It took that by mistake, and it wasn't put back" }
        again()
        return Screen.wait(1) { shown(n) == held } ? ". Put back to \"\(held)\"" : ". It couldn't be put back to \"\(held)\""
    }

    /// The one option with these whole words in it: "42" for "Build 42". Only the words asked for were judged, so never one that needs asking about.
    private static func partly(_ asked: String, _ options: [String]) -> Int? {
        func words(_ s: String) -> String { " " + s.lowercased().components(separatedBy: CharacterSet.alphanumerics.inverted).filter { !$0.isEmpty }.joined(separator: " ") + " " }
        let want = words(asked), hits = options.indices.filter { words(options[$0]).contains(want) }
        guard want != "  ", hits.count == 1, !Guard.risky(options[hits[0]]), !Guard.commits(options[hits[0]]), !Guard.vague(options[hits[0]]) else { return nil }
        return hits[0]
    }
}
