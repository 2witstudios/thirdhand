// A window like the one that asks, which writes down every event it gets and what macOS says of it.
import AppKit
let out = FileHandle(forWritingAtPath: CommandLine.arguments[1])!
func say(_ s: String) { out.write((s + "\n").data(using: .utf8)!) }
func told(_ e: NSEvent) -> String {
    guard let c = e.cgEvent else { return "\(e.type.rawValue) has no CGEvent" }
    let f = [40, 41, 42, 43, 44, 45, 50, 58, 87].map { "\($0)=\(c.getIntegerValueField(CGEventField(rawValue: UInt32($0))!))" }
    return "type \(e.type.rawValue) flags \(String(e.modifierFlags.rawValue, radix: 16)) \(f.joined(separator: " "))"
}
final class V: NSView {
    override var acceptsFirstResponder: Bool { true }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func mouseDown(with e: NSEvent) { say("down " + told(e)) }
    override func mouseUp(with e: NSEvent) { say("up " + told(e)) }
    override func keyDown(with e: NSEvent) { say("key \(e.keyCode) " + told(e)) }
    override func accessibilityPerformPress() -> Bool { say("AXPress, current event: \(NSApp.currentEvent.map(told) ?? "none")"); return true }
    override func isAccessibilityElement() -> Bool { true }
    override func accessibilityRole() -> NSAccessibility.Role? { .button }
    override func accessibilityLabel() -> String? { "probe" }
}
final class P: NSPanel { override var canBecomeKey: Bool { true } }
let app = NSApplication.shared
let policy = CommandLine.arguments[2]
app.setActivationPolicy(policy == "prohibited" ? .prohibited : .accessory)
let p = P(contentRect: NSRect(x: 300, y: 300, width: 400, height: 200), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
p.level = .screenSaver
p.contentView = V()
p.makeFirstResponder(p.contentView)
p.makeKeyAndOrderFront(nil)
p.orderFrontRegardless()
Timer.scheduledTimer(withTimeInterval: 1, repeats: false) { _ in
    say("\(policy): key \(p.isKeyWindow) visible \(p.isVisible) active \(app.isActive) front \(NSWorkspace.shared.frontmostApplication?.localizedName ?? "none")")
    say("ready")
}
app.run()
