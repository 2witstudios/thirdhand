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
    var actionable: Bool { actionableRoles.contains(role) }
}

let actionableRoles: Set<String> = [
    "AXButton", "AXCheckBox", "AXRadioButton", "AXPopUpButton", "AXMenuButton", "AXTextField",
    "AXTextArea", "AXComboBox", "AXSlider", "AXLink", "AXRow", "AXMenuItem", "AXDisclosureTriangle",
    "AXIncrementor", "AXImage", "AXColorWell", "AXSwitch",
]
let textRoles: Set<String> = ["AXTextField", "AXTextArea", "AXComboBox"]

private let readAttrs = [
    "AXRole", "AXSubrole", "AXTitle", "AXDescription", "AXValue", "AXEnabled", "AXSelected",
    "AXPlaceholderValue", "AXHelp", "AXChildren",
] as CFArray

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

    /// Every meaningful element of a window, in reading order. One IPC round trip per element.
    /// `menus`: whether a control's menu is open; apps keep listing its items after it closes.
    /// `under`: the label of the control this is inside, so its own text isn't repeated.
    static func walk(_ root: AXUIElement, limit: Int, into out: inout [Node], visited: inout Int, menus: Bool, under: String = "", depth: Int = 0) {
        guard visited < limit, depth < 60 else { return }
        visited += 1
        var raw: CFArray?
        guard AXUIElementCopyMultipleAttributeValues(root, readAttrs, AXCopyMultipleAttributeOptions(), &raw) == .success,
              let v = raw as? [Any], v.count == 10 else { return }
        let role = v[0] as? String ?? ""
        let secure = (v[1] as? String) == "AXSecureTextField"
        let title = text(v[2]), desc = text(v[3])
        let value = secure ? "" : text(v[4])
        var label = title.isEmpty ? desc : title
        if label.isEmpty { label = text(v[7]) }
        if label.isEmpty { label = text(v[8]) }
        var kids = v[9] as? [AXUIElement] ?? []
        if role == "AXTable" || role == "AXOutline" {
            let rows = elements(root, "AXVisibleRows")
            if !rows.isEmpty { kids = rows }
        }
        if role == "AXMenu", !menus { return }
        if role == "AXStaticText", !under.isEmpty, under.contains(value.isEmpty ? label : value) { return }
        let at = out.count
        let node = Node(el: El(ax: root), role: role, label: label, value: value,
                        enabled: (v[5] as? Bool) ?? true, selected: (v[6] as? Bool) ?? false,
                        secure: secure, depth: depth)
        let shown = node.actionable || !label.isEmpty || (role == "AXStaticText" && !value.isEmpty)
        if shown { out.append(node) }
        if role == "AXMenuBar" || role == "AXScrollBar" { return }
        for k in kids { walk(k, limit: limit, into: &out, visited: &visited, menus: menus, under: node.actionable && !label.isEmpty ? label : under, depth: shown ? depth + 1 : depth) }
        // A row has no name of its own: use the text inside it.
        if shown, node.actionable, label.isEmpty, value.isEmpty, at < out.count {
            let inner = out[(at + 1)...].map { $0.label.isEmpty ? $0.value : $0.label }.filter { !$0.isEmpty }
            if !inner.isEmpty {
                out[at] = Node(el: node.el, role: role, label: inner.prefix(4).joined(separator: " · "), value: "",
                               enabled: node.enabled, selected: node.selected, secure: secure, depth: depth)
            }
        }
    }
}
