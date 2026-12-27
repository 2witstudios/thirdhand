import AppKit
import ApplicationServices

/// What thirdhand knows about one running app. All use goes through `lock`: one agent per app at a time.
final class Session {
    let app: NSRunningApplication
    let ax: AXUIElement
    let lock = NSLock()
    private var refs: [El: Int] = [:]
    private var byRef: [Int: Node] = [:]
    private var next = 1
    private(set) var lines: [String] = []
    private(set) var nodes: [Node] = []
    private(set) var truncated = false
    /// What the pop-up just clicked offers.
    var offered: String?
    /// When each open document was last written, as of just before the last step.
    var written: [String: Date] = [:]
    /// When the person last got their own app back from this one.
    var handedBack = Date.distantPast
    /// The file open in the front window.
    var document: String? { AX.windows(ax).first.flatMap { URL(string: AX.string($0, "AXDocument"))?.path } }

    init(_ app: NSRunningApplication) {
        self.app = app
        ax = AXUIElementCreateApplication(app.processIdentifier)
        // Electron builds its tree only when asked.
        AXUIElementSetAttributeValue(ax, "AXManualAccessibility" as CFString, kCFBooleanTrue)
    }

    /// Chrome and its relatives leave their pages out until asked by another name. Asked once a run: it slows
    /// them a little, and window managers move their windows less smoothly, so it is undone when thirdhand quits.
    private var asked = false
    func wake() throws {
        guard !asked, Guard.chromium.contains(where: { (app.bundleIdentifier ?? "").lowercased().hasPrefix($0) }) else { return }
        asked = true
        // Someone else, such as VoiceOver, has asked already: not ours to undo.
        if AX.get(ax, "AXEnhancedUserInterface") as? Bool == true { return }
        AXUIElementSetAttributeValue(ax, "AXEnhancedUserInterface" as CFString, kCFBooleanTrue) // reports an error and works
        woke = true
        // The page comes a second or two later, in pieces. Just started on a slow machine, it takes more than four.
        let end = Date().addingTimeInterval(10)
        var size = 0
        while Date() < end {
            usleep(100_000); try read()
            let now = nodes.contains { $0.page } ? nodes.count : 0
            if now > 0, now == size { return }
            size = now
        }
    }
    private var woke = false
    func rest() { if woke { AXUIElementSetAttributeValue(ax, "AXEnhancedUserInterface" as CFString, kCFBooleanFalse) } }

    private let rows = Rows()

    /// `light`: table rows out of view are taken as they were.
    func read(light: Bool = false, limit: Int = 4000) throws {
        rows.light = light
        if !light { rows.held = [:] }
        var found: [Node] = [], visited = 0
        let windows = AX.windows(ax)
        for w in windows { AX.walk(w, limit: limit, into: &found, visited: &visited, rows: rows) }
        truncated = visited >= limit
        var keep: [El: Int] = [:], refNodes: [Int: Node] = [:], text: [String] = []
        for n in found {
            var line = String(repeating: " ", count: min(n.depth, 12))
            if n.actionable {
                let r = refs[n.el] ?? { defer { next += 1 }; return next }()
                keep[n.el] = r
                refNodes[r] = n
                line += "[e\(r)] "
            }
            line += Session.describe(n)
            text.append(line)
        }
        refs = keep; byRef = refNodes; nodes = found; lines = text
    }

    static func describe(_ n: Node) -> String {
        let role = n.role.replacingOccurrences(of: "AX", with: "").lowercased()
        func clip(_ s: String) -> String {
            let one = s.replacingOccurrences(of: "\n", with: "⏎")
            return one.count > 160 ? one.prefix(160) + "…" : one
        }
        var s = role == "statictext" ? "text" : role
        if !n.label.isEmpty { s += " \"\(clip(n.label))\"" }
        if n.secure { s += " (password)" }
        else if ["AXCheckBox", "AXRadioButton", "AXSwitch"].contains(n.role) { s += n.value == "1" ? " on" : n.value == "0" ? " off" : " mixed" }
        else if !n.value.isEmpty, n.value != n.label { s += " = \"\(clip(n.value))\"" }
        if !n.enabled { s += " disabled" }
        if n.selected { s += " selected" }
        return s
    }

    /// A target is a ref from the last read (`e12`) or a control's exact label (`"Save"`).
    func find(_ target: String) throws -> Node {
        if target.hasPrefix("e"), let r = Int(target.dropFirst()) {
            guard let n = byRef[r] else { throw Fail("\(target) isn't on screen; read again") }
            return n
        }
        try read(light: true)
        func plain(_ s: String) -> String { s.lowercased().replacingOccurrences(of: "…", with: "").replacingOccurrences(of: "...", with: "").trimmingCharacters(in: .whitespaces.union(CharacterSet(charactersIn: ":"))) }
        let want = plain(target)
        let hits = nodes.filter { $0.actionable && plain($0.label) == want }
        if hits.count == 1 { return hits[0] }
        if hits.isEmpty {
            let near = nodes.filter { $0.actionable && $0.label.lowercased().contains(want) }.prefix(5)
            let hint = near.map { "e\(refs[$0.el] ?? 0) \(Session.describe($0))" }.joined(separator: "; ")
            throw Fail("no control labelled \"\(target)\"" + (hint.isEmpty ? "" : ". Close: \(hint)"))
        }
        throw Fail("\(hits.count) controls labelled \"\(target)\": "
            + hits.prefix(6).map { "e\(refs[$0.el] ?? 0) \(Session.describe($0))" }.joined(separator: "; ") + ". Use a ref")
    }

    /// How a control that holds a setting looks now, or nil for others, passwords, and controls that are gone.
    func setting(_ el: El) -> String? {
        var found: [Node] = [], visited = 0
        AX.walk(el.ax, limit: 1, into: &found, visited: &visited, rows: Rows())
        guard let n = found.first, !n.secure, textRoles.contains(n.role) || numberRoles.contains(n.role)
            || ["AXCheckBox", "AXRadioButton", "AXSwitch", "AXPopUpButton"].contains(n.role) else { return nil }
        return Session.describe(n)
    }
    func shows(_ el: El) -> Bool { nodes.contains { $0.el == el } }

    func contains(_ text: String) -> Bool {
        let t = text.lowercased()
        return nodes.contains { !$0.secure && ($0.label.lowercased().contains(t) || $0.value.lowercased().contains(t)) }
    }

    /// Re-read until two reads agree, so the answer isn't a half-drawn window. Given what the window
    /// showed before the last step, first wait for that step to show: another look costs an agent a second or more.
    func settle(_ seconds: Double = 0.4, after old: [String]? = nil) throws {
        try read(light: true)
        let patience = Date().addingTimeInterval(0.8)
        let files = old == nil ? [:] : written
        while let old, lines == old, files == AX.documents(ax), Date() < patience { usleep(25_000); try read(light: true) }
        // "Loading…", "Checking…": the app says it isn't done.
        let seen = Set(old ?? lines), busy = Date().addingTimeInterval(3)
        while Date() < busy, zip(lines, nodes).contains(where: { $1.role == "AXStaticText" && ($1.value.isEmpty ? $1.label : $1.value).hasSuffix("…") && !seen.contains($0) }) {
            usleep(40_000); try read(light: true)
        }
        let end = Date().addingTimeInterval(seconds)
        while Date() < end {
            let before = lines
            usleep(25_000)
            try read(light: true)
            if lines == before { return }
        }
    }

    func click(_ n: Node, action wanted: String? = nil) throws {
        guard n.enabled else { throw Fail("\(Session.describe(n)) is disabled") }
        let have = AX.actions(n.el.ax)
        if wanted == nil, textRoles.contains(n.role), Session.takesText(n) {
            guard AXUIElementSetAttributeValue(n.el.ax, "AXFocused" as CFString, kCFBooleanTrue) == .success
            else { throw Fail("couldn't focus \(Session.describe(n))") }
            return
        }
        if wanted == nil, !n.page, n.role == "AXPopUpButton" || n.role == "AXMenuButton" {
            let names = try options(n)
            if !names.isEmpty { offered = "\(Session.describe(n)) offers: \(names.joined(separator: ", ")). Pick one with `choose`" }
            return
        }
        for a in wanted.map({ [$0] }) ?? ["AXPress", "AXPick"] where have.contains(a) {
            let r = AXUIElementPerformAction(n.el.ax, a as CFString)
            // A button that opens a modal answers late: the caller sees the result in the next read.
            if r == .success || r == .cannotComplete { return }
            throw Fail("\(a) on \(Session.describe(n)) failed (\(r.rawValue))")
        }
        if wanted == nil, AXUIElementSetAttributeValue(n.el.ax, "AXSelected" as CFString, kCFBooleanTrue) == .success { return }
        throw Fail("\(Session.describe(n)) can't be clicked in the background (it offers: \(have.joined(separator: ", ")))")
    }

    /// Sliders and steppers: set outright if the app allows it, else step there.
    private func set(_ n: Node, to text: String) throws {
        guard let want = Double(text) else { throw Fail("\(Session.describe(n)) takes a number") }
        guard n.enabled else { throw Fail("\(Session.describe(n)) is disabled") }
        func now() -> Double { (AX.get(n.el.ax, "AXValue") as? NSNumber)?.doubleValue ?? .nan }
        func bound(_ a: String) -> Double? { (AX.get(n.el.ax, a) as? NSNumber)?.doubleValue }
        if let lo = bound("AXMinValue"), let hi = bound("AXMaxValue"), lo < hi, want < lo || want > hi { throw Fail("it goes from \(lo.formatted()) to \(hi.formatted())") }
        AXUIElementSetAttributeValue(n.el.ax, "AXValue" as CFString, NSNumber(value: want))
        for _ in 0..<200 {
            let was = now()
            if was == want { return }
            let up = want > was
            guard AXUIElementPerformAction(n.el.ax, (up ? "AXIncrement" : "AXDecrement") as CFString) == .success else { break }
            let end = Date().addingTimeInterval(0.3)
            while now() == was, Date() < end { usleep(5_000) }
            // No movement, or a step too coarse to land on it.
            if now() == was || (up ? now() > want : now() < want) { break }
        }
        guard now() == want else { throw Fail("\(Session.describe(n)) stopped at \(now().formatted())") }
    }

    /// Pages call a list that only opens a combo box too.
    private static func takesText(_ n: Node) -> Bool { !n.page || AX.get(n.el.ax, "AXEditableAncestor") != nil }

    /// A rich text box shows a value it is given without telling its page, which would then save nothing.
    /// Key presses do tell it. Only such a box has its text as children.
    private func typeByKeys(_ n: Node, _ text: String) throws {
        AXUIElementPerformAction(n.el.ax, "AXPress" as CFString)
        let end = Date().addingTimeInterval(1)
        while AX.get(n.el.ax, "AXFocused") as? Bool != true, Date() < end { usleep(5_000) }
        guard AX.get(n.el.ax, "AXFocused") as? Bool == true else { throw Fail("couldn't focus \(Session.describe(n))") }
        // Chrome drops key presses for characters such as emoji. Then the box is given its value,
        // and a space typed and taken back has it tell the page.
        let whole = text.allSatisfy { $0.utf16.count == 1 }
        if !whole { AXUIElementSetAttributeValue(n.el.ax, "AXValue" as CFString, text as CFString); usleep(100_000) }
        for c in whole ? text : " \u{8}" {
            // Plain Return sends in many boxes.
            let newline = c == "\n", back = c == "\u{8}", source = CGEventSource(stateID: .privateState), units = Array(String(c).utf16)
            for down in [true, false] {
                guard let e = CGEvent(keyboardEventSource: source, virtualKey: newline ? 36 : back ? 51 : 0, keyDown: down) else { throw Fail("no key event") }
                e.flags = newline ? .maskShift : []
                if !newline, !back { e.keyboardSetUnicodeString(stringLength: units.count, unicodeString: units) }
                e.postToPid(app.processIdentifier)
            }
            usleep(1_500)
        }
    }

    func type(_ n: Node, _ text: String) throws {
        if numberRoles.contains(n.role) { return try set(n, to: text) }
        guard textRoles.contains(n.role) else { throw Fail("\(Session.describe(n)) isn't a text field") }
        guard !n.secure else { throw Fail("thirdhand doesn't type passwords; ask the person") }
        guard n.enabled else { throw Fail("\(Session.describe(n)) is disabled") }
        AXUIElementSetAttributeValue(n.el.ax, "AXFocused" as CFString, kCFBooleanTrue)
        let r = AXUIElementSetAttributeValue(n.el.ax, "AXValue" as CFString, text as CFString)
        guard r == .success else { throw Fail("couldn't type into \(Session.describe(n)) (\(r.rawValue))") }
        func now(_ want: String, _ seconds: Double) -> String {
            // A page answers a moment later.
            let end = Date().addingTimeInterval(n.page ? seconds : 0)
            var held = AX.string(n.el.ax, "AXValue")
            while held != want, Date() < end { usleep(10_000); held = AX.string(n.el.ax, "AXValue") }
            return held
        }
        var shown = now(text, 1)
        if n.page, !text.isEmpty, !AX.elements(n.el.ax, "AXChildren").isEmpty {
            AXUIElementSetAttributeValue(n.el.ax, "AXValue" as CFString, "" as CFString); _ = now("", 1)
            try typeByKeys(n, text); shown = now(text, 2)
        }
        // Pages keep a space at the end as one that doesn't break.
        guard shown.replacingOccurrences(of: "\u{a0}", with: " ") == text else { throw Fail("typed, but the field now holds \"\(shown.prefix(80))\"") }
    }

    /// The one option with these whole words in it: "42" for "Build 42". Only the words asked for were judged, so never one that needs asking about.
    static func partly(_ asked: String, _ options: [String]) -> Int? {
        func words(_ s: String) -> String { " " + s.lowercased().components(separatedBy: CharacterSet.alphanumerics.inverted).filter { !$0.isEmpty }.joined(separator: " ") + " " }
        let want = words(asked), hits = options.indices.filter { words(options[$0]).contains(want) }
        guard want != "  ", hits.count == 1, !Guard.risky(options[hits[0]]), !Guard.commits(options[hits[0]]), !Guard.vague(options[hits[0]]) else { return nil }
        return hits[0]
    }

    /// While an app has a menu open, macOS gives it the keyboard, even from behind, and afterwards types what
    /// the person typed into the field in focus. So wait for a pause, and put that field right if keys came anyway.
    private func holdingKeys(_ body: () throws -> Void) rethrows {
        let end = Date().addingTimeInterval(3)
        while Front.typing, Date() < end { usleep(20_000) }
        let field = AX.get(ax, "AXFocusedUIElement").map { $0 as! AXUIElement }.flatMap { textRoles.contains(AX.string($0, "AXRole")) && AX.string($0, "AXSubrole") != "AXSecureTextField" ? $0 : nil }
        let held = field.map { AX.string($0, "AXValue") }, keys = Front.keys
        let theirs = Held()
        defer {
            usleep(50_000)
            theirs.passOn()
            if let field, let held, AX.string(field, "AXValue") != held {
                let end = Date().addingTimeInterval(0.7)
                while Front.keys == keys, Date() < end { usleep(20_000) }
                // No key was pressed: the app changed it, as when a template is chosen.
                if Front.keys != keys { AXUIElementSetAttributeValue(field, "AXValue" as CFString, held as CFString) }
            }
        }
        try body()
    }

    /// What a pop-up offers. Its menu is closed again: left open, it would keep the person's keyboard.
    private func options(_ n: Node) throws -> [String] {
        var seen: [String] = []
        holdingKeys {
            AXUIElementPerformAction(n.el.ax, "AXPress" as CFString)
            let end = Date().addingTimeInterval(2)
            while Date() < end {
                if let menu = menu(of: n) {
                    seen = AX.elements(menu, "AXChildren").map { AX.string($0, "AXTitle") }.filter { !$0.isEmpty }
                    if !seen.isEmpty { AXUIElementPerformAction(menu, "AXCancel" as CFString); closed(n); return }
                }
                usleep(20_000)
            }
        }
        return seen
    }
    private func menu(of n: Node) -> AXUIElement? { AX.elements(n.el.ax, "AXChildren").first { AX.string($0, "AXRole") == "AXMenu" } }
    /// A menu that is still closing swallows the next choice, though the control already shows this one.
    private func closed(_ n: Node) { let end = Date().addingTimeInterval(1); while menu(of: n) != nil, Date() < end { usleep(15_000) } }

    func choose(_ n: Node, _ option: String) throws {
        if n.page { try pick(n, option) } else { try holdingKeys { try pick(n, option) } }
    }

    private func pick(_ n: Node, _ option: String) throws {
        // Pressing an open menu would close it. A page's list has a menu even when closed.
        let held = AX.string(n.el.ax, "AXValue"), open = !n.page && menu(of: n) != nil
        if !open { AXUIElementPerformAction(n.el.ax, "AXPress" as CFString) }
        let began = Date(), end = began.addingTimeInterval(2)
        var seen: [String] = [], again = false
        func take(_ i: Int, _ items: [AXUIElement]) throws {
            AXUIElementPerformAction(items[i], "AXPress" as CFString)
            if !n.page { closed(n) }
            // A control that opens a menu of commands shows none of its items.
            let now = AX.string(n.el.ax, "AXValue")
            if !n.page, seen.contains(held), now != seen[i] { throw Fail("chose \"\(seen[i])\", but it still shows \"\(now)\"") }
        }
        repeat {
            // A background app sometimes misses the first press.
            if !again, Date().timeIntervalSince(began) > 0.7 { again = true; AXUIElementPerformAction(n.el.ax, "AXPress" as CFString) }
            for menu in AX.elements(n.el.ax, "AXChildren") where AX.string(menu, "AXRole") == "AXMenu" {
                let items = AX.elements(menu, "AXChildren")
                seen = items.map { n.page ? AX.name($0) : AX.string($0, "AXTitle") }
                if let i = seen.firstIndex(where: { $0.lowercased() == option.lowercased() }) {
                    return try take(i, items)
                }
                // A page's closed list has only the chosen option.
                if n.page, items.count < 2, Date() < end { continue }
                if let i = Session.partly(option, seen) {
                    return try take(i, items)
                }
                if !items.isEmpty {
                    AXUIElementPerformAction(menu, "AXCancel" as CFString)
                    if !n.page { closed(n) }
                    throw Fail("no option \"\(option)\"; there are: \(seen.filter { !$0.isEmpty }.joined(separator: ", "))")
                }
            }
            usleep(20_000)
        } while Date() < end
        throw Fail("\(Session.describe(n)) opened no menu")
    }

    func menuItem(_ path: String) throws -> AXUIElement {
        guard let bar = AX.get(ax, "AXMenuBar") else { throw Fail("the app has no menu bar") }
        var at = bar as! AXUIElement
        for part in path.components(separatedBy: ">").map({ $0.trimmingCharacters(in: .whitespaces) }) {
            var kids = AX.elements(at, "AXChildren")
            if kids.count == 1, AX.string(kids[0], "AXRole") == "AXMenu" { kids = AX.elements(kids[0], "AXChildren") }
            func plain(_ s: String) -> String { s.lowercased().replacingOccurrences(of: "...", with: "…") }
            guard let k = kids.first(where: { plain(AX.string($0, "AXTitle")) == plain(part) }) else {
                let names = kids.map { AX.string($0, "AXTitle") }.filter { !$0.isEmpty }
                throw Fail("no menu item \"\(part)\"; there are: \(names.joined(separator: ", "))")
            }
            at = k
        }
        return at
    }

    func bringForward() throws {
        AXUIElementSetAttributeValue(ax, "AXFrontmost" as CFString, kCFBooleanTrue)
        let end = Date().addingTimeInterval(2)
        while Date() < end {
            if Front.has(self) { usleep(60_000); return }
            usleep(15_000)
        }
        throw Fail("macOS didn't bring the app forward")
    }

    /// The menu item a shortcut stands for: judged like choosing it, and it works in the background, where keys often don't.
    func shortcut(_ chord: String) -> AXUIElement? {
        let parts = chord.lowercased().components(separatedBy: "+")
        guard let key = parts.last, key.count == 1, parts.contains("cmd") || parts.contains("command"), let bar = AX.get(ax, "AXMenuBar") else { return nil }
        // Accessibility's own bits: 1 shift, 2 option, 4 control.
        var want = 0
        if parts.contains("shift") { want |= 1 }
        if parts.contains("opt") || parts.contains("option") || parts.contains("alt") { want |= 2 }
        if parts.contains("ctrl") || parts.contains("control") { want |= 4 }
        func search(_ el: AXUIElement, _ depth: Int) -> AXUIElement? {
            for k in AX.elements(el, "AXChildren") {
                if AX.string(k, "AXMenuItemCmdChar").lowercased() == key, (AX.get(k, "AXMenuItemCmdModifiers") as? Int ?? 0) == want { return k }
                if depth < 5, let t = search(k, depth + 1) { return t }
            }
            return nil
        }
        return search(bar as! AXUIElement, 0)
    }

    func press(_ chord: String) throws {
        var flags: CGEventFlags = []
        var key: CGKeyCode?
        for p in chord.lowercased().components(separatedBy: "+") {
            switch p {
            case "cmd", "command": flags.insert(.maskCommand)
            case "shift": flags.insert(.maskShift)
            case "opt", "option", "alt": flags.insert(.maskAlternate)
            case "ctrl", "control": flags.insert(.maskControl)
            default:
                guard let c = keyCodes[p] else { throw Fail("unknown key \"\(p)\"") }
                key = c
            }
        }
        guard let key else { throw Fail("no key in \"\(chord)\"") }
        for down in [true, false] {
            guard let e = CGEvent(keyboardEventSource: nil, virtualKey: key, keyDown: down) else { throw Fail("no key event") }
            e.flags = flags
            e.postToPid(app.processIdentifier)
        }
    }
}

private let keyCodes: [String: CGKeyCode] = {
    var m: [String: CGKeyCode] = [
        "return": 36, "enter": 36, "tab": 48, "space": 49, "delete": 51, "backspace": 51, "escape": 53, "esc": 53,
        "left": 123, "right": 124, "down": 125, "up": 126, "home": 115, "end": 119, "pageup": 116, "pagedown": 121,
    ]
    let letters: [(String, CGKeyCode)] = [
        ("a", 0), ("s", 1), ("d", 2), ("f", 3), ("h", 4), ("g", 5), ("z", 6), ("x", 7), ("c", 8), ("v", 9), ("b", 11),
        ("q", 12), ("w", 13), ("e", 14), ("r", 15), ("y", 16), ("t", 17), ("1", 18), ("2", 19), ("3", 20), ("4", 21),
        ("6", 22), ("5", 23), ("=", 24), ("9", 25), ("7", 26), ("-", 27), ("8", 28), ("0", 29), ("o", 31), ("u", 32),
        ("i", 34), ("p", 35), ("l", 37), ("j", 38), ("k", 40), (",", 43), ("/", 44), ("n", 45), ("m", 46), (".", 47),
    ]
    for (k, c) in letters { m[k] = c }
    return m
}()
