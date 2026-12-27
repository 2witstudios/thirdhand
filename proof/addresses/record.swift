// What a browser's own record says of its pages, a JSON line whenever that changes.
//   record <pid> <seconds> [all]     with `all`, every named thing outside the pages too
//   record press <pid> <title>       presses the first item of its menu bar with this in its title
import AppKit
import ApplicationServices

func get(_ e: AXUIElement, _ n: String) -> CFTypeRef? { var v: CFTypeRef?; return AXUIElementCopyAttributeValue(e, n as CFString, &v) == .success ? v : nil }
func str(_ e: AXUIElement, _ n: String) -> String { let v = get(e, n); return v as? String ?? (v as? URL)?.absoluteString ?? (v as? NSNumber)?.stringValue ?? "" }
func kids(_ e: AXUIElement) -> [AXUIElement] { get(e, "AXChildren") as? [AXUIElement] ?? [] }

final class Record {
    var pages: [[String: Any]] = [], fields: [[String: Any]] = [], others: [String] = [], left = 6000
    func read(_ e: AXUIElement, _ around: [Int], _ all: Bool) {
        left -= 1; guard left > 0 else { return }
        let role = str(e, "AXRole"); var around = around
        if role == "AXMenuBar" { return }
        if role == "AXWebArea" {
            pages.append(["url": str(e, "AXURL"), "document": str(e, "AXDocument"), "name": str(e, "AXTitle") + str(e, "AXDescription"), "in": around.last ?? -1, "holds": ""]); around.append(pages.count - 1)
        } else if role == "AXHeading" || role == "AXStaticText", let page = around.last {
            let t = str(e, "AXValue") + str(e, "AXTitle"), had = pages[page]["holds"] as! String
            if had.count < 90, !t.isEmpty, !had.contains(t) { pages[page]["holds"] = String((had.isEmpty ? t : had + " | " + t).prefix(90)) }
        }
        if ["AXTextField", "AXTextArea", "AXComboBox"].contains(role) {
            let by = get(e, "AXTitleUIElement").map { str($0 as! AXUIElement, "AXValue") } ?? ""
            fields.append(["role": role, "title": str(e, "AXTitle"), "description": str(e, "AXDescription"), "titled by": by, "value": str(e, "AXValue"), "page": around.last ?? -1])
        }
        if all, around.isEmpty { let n = ["AXTitle", "AXDescription", "AXValue"].map { str(e, $0) }.filter { !$0.isEmpty }; if !n.isEmpty { others.append("\(role): \(n.joined(separator: " / ").prefix(120))") } }
        for k in kids(e) { read(k, around, all) }
    }
}

let a = CommandLine.arguments
if a[1] == "press" {
    func find(_ e: AXUIElement, _ depth: Int) -> AXUIElement? { if depth > 1, str(e, "AXTitle").contains(a[3]) { return e }; for k in kids(e) { if let f = find(k, depth + 1) { return f } }; return nil }
    let bar = get(AXUIElementCreateApplication(pid_t(a[2])!), "AXMenuBar") as! AXUIElement
    if let item = find(bar, 0) { print("enabled \(str(item, "AXEnabled")), pressed: \(AXUIElementPerformAction(item, "AXPress" as CFString).rawValue)") } else { print("no such item") }
    exit(0)
}
let app = AXUIElementCreateApplication(pid_t(a[1])!), began = Date(), all = a.count > 3
AXUIElementSetMessagingTimeout(app, 2)
var last = ""
repeat {
    // Chrome and Edge show no page until asked.
    AXUIElementSetAttributeValue(app, "AXEnhancedUserInterface" as CFString, kCFBooleanTrue)
    var windows: [[String: Any]] = []
    for w in get(app, "AXWindows") as? [AXUIElement] ?? [] {
        let r = Record(); r.read(w, [], all)
        windows.append(["title": str(w, "AXTitle"), "document": str(w, "AXDocument"), "pages": r.pages, "fields": r.fields, "others": r.others])
    }
    let now = String(data: try! JSONSerialization.data(withJSONObject: windows, options: [.sortedKeys, .withoutEscapingSlashes]), encoding: .utf8)!
    if now != last { print("{\"ms\": \(Int(Date().timeIntervalSince(began) * 1000)), \"windows\": \(now)}"); fflush(stdout); last = now }
    usleep(50_000)
} while Date().timeIntervalSince(began) < Double(a[2])!
