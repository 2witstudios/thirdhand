// What a pop-up and its neighbours say of themselves. A probe for a hosted Mac.
import AppKit
import ApplicationServices
setbuf(stdout, nil)
guard ProcessInfo.processInfo.environment["RUNNER_ENVIRONMENT"] == "github-hosted" else { fatalError("only on a hosted machine") }
let app = AXUIElementCreateApplication(pid_t(CommandLine.arguments[1])!)
func get(_ el: AXUIElement, _ name: String) -> CFTypeRef? { var v: CFTypeRef?; return AXUIElementCopyAttributeValue(el, name as CFString, &v) == .success ? v : nil }
func short(_ v: CFTypeRef?) -> String {
    guard let v else { return "-" }
    if CFGetTypeID(v) == AXUIElementGetTypeID() { let e = v as! AXUIElement; return "<\(short(get(e, "AXRole"))) '\(short(get(e, "AXValue")))' '\(short(get(e, "AXTitle")))' '\(short(get(e, "AXDescription")))'>" }
    if let a = v as? [AXUIElement], !a.isEmpty { return "[" + a.prefix(3).map { short($0) }.joined(separator: ", ") + "]" }
    return String("\(v)".prefix(80))
}
func place(_ el: AXUIElement) -> String {
    var p = CGPoint.zero, s = CGSize.zero
    if let v = get(el, "AXPosition") { AXValueGetValue(v as! AXValue, .cgPoint, &p) }
    if let v = get(el, "AXSize") { AXValueGetValue(v as! AXValue, .cgSize, &s) }
    return "\(Int(p.x)),\(Int(p.y)) \(Int(s.width))x\(Int(s.height))"
}
func walk(_ el: AXUIElement, _ deep: Int) {
    let role = short(get(el, "AXRole"))
    print(String(repeating: " ", count: deep) + role + " title '\(short(get(el, "AXTitle")))' at \(place(el)) description '\(short(get(el, "AXDescription")))' value '\(short(get(el, "AXValue")))'")
    if ["AXPopUpButton", "AXStaticText", "AXCheckBox"].contains(role) {
        var names: CFArray?; AXUIElementCopyAttributeNames(el, &names)
        for n in names as? [String] ?? [] where !["AXRole", "AXParent", "AXWindow", "AXTopLevelUIElement", "AXChildren", "AXPosition", "AXSize", "AXFrame", "AXRoleDescription"].contains(n) { let v = short(get(el, n)); if v != "-" { print(String(repeating: " ", count: deep + 4) + "\(n) = \(v)") } }
    }
    if deep < 12, role != "AXMenuBar" { for c in get(el, "AXChildren") as? [AXUIElement] ?? [] { walk(c, deep + 1) } }
}
for _ in 0..<40 where (get(app, "AXWindows") as? [AXUIElement] ?? []).isEmpty { usleep(250_000) }
usleep(1_000_000)
var seen: CFTypeRef?
print("trusted \(AXIsProcessTrusted()), windows: \(AXUIElementCopyAttributeValue(app, "AXWindows" as CFString, &seen).rawValue)")
for w in get(app, "AXWindows") as? [AXUIElement] ?? [] { walk(w, 0) }
