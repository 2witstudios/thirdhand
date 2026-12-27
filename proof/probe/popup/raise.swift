// Which windows an app that isn't in front can raise, and over whose.   popup lift <pid> [main]   popup order   popup click <x> <y>
import AppKit

func order() { say(["order": onScreen().filter { $0.layer == 0 }.map { Int($0.pid) }, "in front": Int(front())]) }
/// As the prototype does it. `main` also asks for the window to be the app's main one first.
func lift(_ pid: pid_t, main: Bool) {
    let app = AXUIElementCreateApplication(pid); guard let w = (get(app, "AXWindows") as? [AXUIElement])?.first else { return say(["answer": "no window"]) }
    let set = main ? AXUIElementSetAttributeValue(w, "AXMain" as CFString, kCFBooleanTrue).rawValue : 0, began = Date(), answer = press(w, "AXRaise")
    say(["answer": "\(answer)", "main": Int(set), "ms": Int(Date().timeIntervalSince(began) * 1000)])
}
func click(_ x: Double, _ y: Double) {
    for kind in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] { CGEvent(mouseEventSource: source, mouseType: kind, mouseCursorPosition: CGPoint(x: x, y: y), mouseButton: .left)!.post(tap: .cghidEventTap); usleep(60_000) }
}
