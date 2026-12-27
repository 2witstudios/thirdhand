import AppKit
import ApplicationServices

/// An accessibility element usable as a dictionary key, so a control keeps its ref between reads.
struct El: Hashable {
    let ax: AXUIElement
    static func == (a: El, b: El) -> Bool { CFEqual(a.ax, b.ax) }
    func hash(into h: inout Hasher) { h.combine(CFHash(ax)) }
}

struct Node {
    let el: El
    let role: String
    let label: String
    let value: String
    let enabled: Bool
    let selected: Bool
    let secure: Bool
    let depth: Int
    /// Inside a web page.
    var page = false
    /// A file or folder in one of the system's windows for choosing one. The app calls its name a text field.
    var file = false
    var actionable: Bool { actionableRoles.contains(role) }
}

let actionableRoles: Set<String> = [
    "AXButton", "AXCheckBox", "AXRadioButton", "AXPopUpButton", "AXMenuButton", "AXTextField",
    "AXTextArea", "AXComboBox", "AXSlider", "AXLink", "AXRow", "AXMenuItem", "AXDisclosureTriangle",
    "AXIncrementor", "AXImage", "AXColorWell", "AXSwitch", "AXOption",
]
/// Take a number, as a text field takes text.
let numberRoles: Set<String> = ["AXSlider", "AXIncrementor"]
/// Controls whose name is only in their subrole.
private let bySubrole = ["AXCloseButton": "close window", "AXIncrementArrow": "increase", "AXDecrementArrow": "decrease"]
let textRoles: Set<String> = ["AXTextField", "AXTextArea", "AXComboBox"]

private let readAttrs = [
    "AXRole", "AXSubrole", "AXTitle", "AXDescription", "AXValue", "AXEnabled", "AXSelected",
    "AXPlaceholderValue", "AXHelp", "AXChildren", "AXIdentifier",
] as CFArray

/// What table rows held when last read. Between steps only the visible ones are read again:
/// an app answers about 1 ms per element, so a long table costs most of a second.
final class Rows {
    var held: [El: [Node]] = [:]
    var light = false
    /// A sheet in focus is a window of its own, and its window's child as well. Told once is enough.
    var sheet: El?
}

enum AX {
    static func get(_ el: AXUIElement, _ name: String) -> CFTypeRef? {
        var out: CFTypeRef?
        return AXUIElementCopyAttributeValue(el, name as CFString, &out) == .success ? out : nil
    }
    static func elements(_ el: AXUIElement, _ name: String) -> [AXUIElement] {
        (get(el, name) as? [AXUIElement]) ?? []
    }
    static func string(_ el: AXUIElement, _ name: String) -> String { text(get(el, name)) }

    static func text(_ any: Any?) -> String {
        if let s = any as? String { return s }
        if let s = any as? NSAttributedString { return s.string }
        if let n = any as? NSNumber { return n.stringValue }
        return ""
    }

    static func name(_ el: AXUIElement) -> String {
        for a in ["AXTitle", "AXDescription", "AXValue", "AXHelp"] { let t = string(el, a); if !t.isEmpty { return t } }
        return ""
    }
    static func inside(_ el: AXUIElement, _ role: String) -> Bool {
        var at = el
        for _ in 0..<60 {
            if string(at, "AXRole") == role { return true }
            guard let up = get(at, "AXParent") else { return false }
            at = up as! AXUIElement
        }
        return false
    }

    static func actions(_ el: AXUIElement) -> [String] {
        var out: CFArray?
        return AXUIElementCopyActionNames(el, &out) == .success ? (out as? [String]) ?? [] : []
    }

    static func settable(_ el: AXUIElement, _ name: String) -> Bool {
        var out: DarwinBoolean = false
        return AXUIElementIsAttributeSettable(el, name as CFString, &out) == .success && out.boolValue
    }

    static func windows(_ app: AXUIElement) -> [AXUIElement] {
        let all = elements(app, "AXWindows")
        // The focused window first: it is the one a goal usually means.
        guard let f = get(app, "AXFocusedWindow") else { return all }
        let focused = f as! AXUIElement
        return [focused] + all.filter { !CFEqual($0, focused) }
    }

    /// The files open in an app's windows, and when each was last written. Apps don't reliably say
    /// whether a document has unsaved changes; the file does.
    static func documents(_ app: AXUIElement) -> [String: Date] {
        var out: [String: Date] = [:]
        for w in windows(app) {
            guard let url = URL(string: string(w, "AXDocument")), url.isFileURL,
                  let at = try? FileManager.default.attributesOfItem(atPath: url.path)[.modificationDate] as? Date else { continue }
            out[url.path] = at
        }
        return out
    }

    /// The system's windows for opening and saving files, and the only fields in them that take text besides a search:
    /// a path, and what a new file will be called. Every other one is the name of a file that is there.
    static let fileWindows: Set<String> = ["open-panel", "save-panel"]
    private static let fileFields: Set<String> = ["saveAsNameTextField", "PathTextField"]
    /// What stands over an app's window and wants an answer first.
    static func sheet(_ app: AXUIElement) -> AXUIElement? {
        for w in windows(app) {
            if fileWindows.contains(string(w, "AXIdentifier")) { return w }
            if let s = elements(w, "AXChildren").first(where: { string($0, "AXRole") == "AXSheet" }) { return s }
        }
        return nil
    }

    /// Every meaningful element of a window, in reading order. One IPC round trip per element.
    /// `under`: the label of the control this is inside, so its own text isn't repeated.
    static func walk(_ root: AXUIElement, limit: Int, into out: inout [Node], visited: inout Int, rows cache: Rows, under: String = "", depth: Int = 0, page: Bool = false, parent: String = "", files: Bool = false) {
        guard visited < limit, depth < 60 else { return }
        if let told = cache.sheet, told.ax !== root, told == El(ax: root) { return }
        visited += 1
        var raw: CFArray?
        guard AXUIElementCopyMultipleAttributeValues(root, readAttrs, AXCopyMultipleAttributeOptions(), &raw) == .success,
              let v = raw as? [Any], v.count == 11 else { return }
        var role = v[0] as? String ?? ""
        let page = page || role == "AXWebArea"
        let subrole = v[1] as? String ?? "", choices = "a page's list to choose from"
        // Chrome calls the options of a page's own list plain text, and may put a group around them. Only a list to
        // choose from has no subrole: one that is there to be read says so.
        if page, role == "AXStaticText", parent == choices { role = "AXOption" }
        let id = text(v[10]), files = files || fileWindows.contains(id)
        // As an icon, a file is a picture that has its name for an identifier.
        let icon = role == "AXImage" && !id.isEmpty && [v[2], v[3]].contains { text($0) == id }
        let file = files && (icon || textRoles.contains(role) && subrole != "AXSearchField" && !fileFields.contains(id))
        if file { role = "AXRow" }
        let own = page && (role == "AXList" && subrole.isEmpty || role == "AXGroup" && parent == choices) ? choices : role
        let secure = subrole == "AXSecureTextField"
        if ["AXMinimizeButton", "AXZoomButton", "AXFullScreenButton"].contains(subrole) { return }
        let title = text(v[2]), desc = text(v[3])
        // A heading's value is its level.
        var value = secure || role == "AXHeading" ? "" : text(v[4])
        var label = title.isEmpty ? desc : title
        if label.isEmpty { label = text(v[7]) }
        if label.isEmpty { label = text(v[8]) }
        if label.isEmpty { label = bySubrole[subrole] ?? "" }
        // A page gives an option's words as its value.
        if file && label.isEmpty || file && !icon || page && label.isEmpty && (role == "AXOption" || role == "AXMenuItem") { label = value; value = "" }
        var kids = v[9] as? [AXUIElement] ?? [], table = false, shownRows: Set<El> = []
        if role == "AXTable" || role == "AXOutline" {
            // All rows, not just those scrolled into view: paging through a list costs an agent a turn a page.
            let rows = elements(root, "AXRows"), seen = elements(root, "AXVisibleRows")
            table = !rows.isEmpty; shownRows = Set(seen.map(El.init))
            if rows.count <= 300 { if !rows.isEmpty { kids = rows } }
            else {
                let from = seen.first.flatMap { f in rows.firstIndex { CFEqual($0, f) } } ?? 0, to = min(from + 300, rows.count)
                kids = Array(rows[from..<to])
                out.append(Node(el: El(ax: root), role: "AXStaticText", label: "", value: "table of \(rows.count) rows; these are \(from + 1) to \(to)", enabled: true, selected: false, secure: false, depth: depth))
            }
        }
        // Apps list a control's menu after it closes. A page's own menus are there only while they show.
        if role == "AXMenu", !page || parent == "AXPopUpButton" { return }
        if role == "AXStaticText", !under.isEmpty, under.contains(value.isEmpty ? label : value) { return }
        let at = out.count
        let node = Node(el: El(ax: root), role: role, label: label, value: value,
                        enabled: (v[5] as? Bool) ?? true, selected: (v[6] as? Bool) ?? false,
                        secure: secure, depth: depth, page: page, file: file)
        let shown = node.actionable || !label.isEmpty || (role == "AXStaticText" && !value.isEmpty)
        if shown { out.append(node) }
        if role == "AXMenuBar" || role == "AXScrollBar" { return }
        for k in kids {
            let key = El(ax: k)
            if table, cache.light, !shownRows.contains(key), let was = cache.held[key] { out.append(contentsOf: was); continue }
            let from = out.count
            walk(k, limit: limit, into: &out, visited: &visited, rows: cache, under: (node.actionable || role == "AXHeading") && !label.isEmpty ? label : under, depth: shown ? depth + 1 : depth, page: page, parent: own, files: files)
            if table { cache.held[key] = Array(out[from...]) }
        }
        // A row has no name of its own: use the text inside it.
        if shown, node.actionable, label.isEmpty, value.isEmpty, at < out.count {
            let words = out[(at + 1)...].map { $0.label.isEmpty ? $0.value : $0.label }.filter { !$0.isEmpty }, inner = words.prefix(8)
            if !inner.isEmpty {
                out[at] = Node(el: node.el, role: role, label: inner.joined(separator: " · "), value: "",
                               enabled: node.enabled, selected: node.selected, secure: secure, depth: depth, page: page, file: file)
                // Said once is enough.
                if words.count <= 8 { out.removeAll(after: at) { $0.role == "AXStaticText" } }
            }
        }
    }
}

private extension Array {
    mutating func removeAll(after i: Int, where drop: (Element) -> Bool) {
        let kept = self[(i + 1)...].filter { !drop($0) }
        replaceSubrange((i + 1)..., with: kept)
    }
}
