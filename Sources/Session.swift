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
    private(set) lazy var popUps = PopUps(app.processIdentifier, ax)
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
        rows.sheet = windows.first.flatMap { AX.string($0, "AXRole") == "AXSheet" ? El(ax: $0) : nil }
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

    func click(_ n: Node, action wanted: String? = nil, _ halt: @escaping () throws -> Void) throws {
        guard n.enabled else { throw Fail("\(Session.describe(n)) is disabled") }
        if n.file { return try select(n, halt) }
        let have = AX.actions(n.el.ax)
        if wanted == nil, textRoles.contains(n.role), Session.takesText(n) {
            guard AXUIElementSetAttributeValue(n.el.ax, "AXFocused" as CFString, kCFBooleanTrue) == .success
            else { throw Fail("couldn't focus \(Session.describe(n))") }
            return
        }
        if wanted == nil, n.role == "AXPopUpButton" || n.role == "AXMenuButton", PopUps.isList(n) { return try popUps.offer(n, halt) }
        for a in wanted.map({ [$0] }) ?? ["AXPress", "AXPick"] where have.contains(a) {
            let r = AXUIElementPerformAction(n.el.ax, a as CFString)
            // A button that opens a modal answers late: the caller sees the result in the next read.
            if r == .success || r == .cannotComplete { return }
            throw Fail("\(a) on \(Session.describe(n)) failed (\(r.rawValue))")
        }
        if wanted == nil, AXUIElementSetAttributeValue(n.el.ax, "AXSelected" as CFString, kCFBooleanTrue) == .success { return }
        throw Fail("\(Session.describe(n)) can't be clicked in the background (it offers: \(have.joined(separator: ", ")))")
    }

    /// A file in the system's window for choosing one. Its list says that this failed when it worked, so only what is
    /// selected afterwards counts.
    private func select(_ n: Node, _ halt: () throws -> Void) throws {
        var one = n.el.ax
        for _ in 0..<6 {
            if AX.settable(one, "AXSelected") {
                AXUIElementSetAttributeValue(one, "AXSelected" as CFString, kCFBooleanTrue)
                return try hold(n, halt) { AX.get(one, "AXSelected") as? Bool == true }
            }
            guard let up = AX.get(one, "AXParent") else { break }
            let list = up as! AXUIElement
            if AX.settable(list, "AXSelectedChildren") {
                AXUIElementSetAttributeValue(list, "AXSelectedChildren" as CFString, [one] as CFArray)
                return try hold(n, halt) { let now = AX.elements(list, "AXSelectedChildren"); return now.count == 1 && CFEqual(now[0], one) }
            }
            one = list
        }
        throw Fail("\(Session.describe(n)) can't be selected in this view of the window")
    }
    private func hold(_ n: Node, _ halt: () throws -> Void, _ so: () -> Bool) throws {
        let end = Date().addingTimeInterval(1)
        while !so() {
            guard Date() < end else { throw Fail("the window doesn't show \(Session.describe(n)) as selected") }
            try halt(); usleep(20_000)
        }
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

    /// Why a key can't be sent now. The app's menu bar would take what is meant for the window in front of its own.
    func deaf(to chord: String) -> String? {
        guard let sheet = AX.sheet(ax) else { return nil }
        if AX.fileWindows.contains(AX.string(sheet, "AXIdentifier")) {
            return "a window for choosing a file is open, and keys don't reach it from behind. Nothing was pressed. Click a file or a button in it"
        }
        guard let item = shortcut(chord) else { return nil }
        return "a sheet is open, and \(chord) is “\(AX.string(item, "AXTitle"))” in the app's menu, so it may not reach the sheet. Nothing was pressed. Use the sheet's own controls"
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

let keyCodes: [String: CGKeyCode] = {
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
