// For one run: what tells a page that is to come from Safari's start page, which has none. `probe <pid>`
import ApplicationServices
import Foundation

let app = AXUIElementCreateApplication(pid_t(CommandLine.arguments[1])!)
func get(_ e: AXUIElement, _ name: String) -> AnyObject? {
    var v: AnyObject?
    return AXUIElementCopyAttributeValue(e, name as CFString, &v) == .success ? v : nil
}
func text(_ e: AXUIElement, _ name: String) -> String { get(e, name).map { "\($0)" } ?? "-" }
var newTab: AXUIElement?
func walk(_ e: AXUIElement, _ deep: Int, _ out: inout [String]) {
    let role = text(e, "AXRole")
    if role == "AXWebArea" {
        out.append("PAGE loaded=\(text(e, "AXLoaded")) progress=\(text(e, "AXLoadingProgress"))")
        return
    }
    if role == "AXButton" || role == "AXProgressIndicator" || role == "AXTextField" {
        let id = text(e, "AXIdentifier"), called = text(e, "AXDescription")
        if called == "New Tab" || id == "NewTabButton" { newTab = e }
        if id != "-" || role != "AXButton" { out.append("\(role) id=\(id) \(called)") }
    }
    if deep < 14 { for c in (get(e, "AXChildren") as? [AXUIElement]) ?? [] { walk(c, deep + 1, &out) } }
}
let from = Date()
var last = ""
func look(until: Double) {
    while Date().timeIntervalSince(from) < until {
        var out: [String] = []
        if let w = get(app, "AXFocusedWindow") ?? (get(app, "AXWindows") as? [AnyObject])?.first {
            walk(w as! AXUIElement, 0, &out)
        }
        let now = out.joined(separator: "; ")
        if now != last { print("       probe \(Int(Date().timeIntervalSince(from) * 1000)) ms: \(now)") }
        last = now
        usleep(100_000)
    }
}
look(until: 14)
print("       probe: a new tab: \(newTab.map { AXUIElementPerformAction($0, "AXPress" as CFString).rawValue } ?? -1)")
look(until: 18)
