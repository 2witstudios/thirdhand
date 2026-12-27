// Stands in for the person: types into its own window while an agent works behind it, then says what it typed and what arrived.
// A person doesn't stop when their window loses the keyboard for a moment, so neither does this; but it posts none once another app is in front.
import AppKit

let seconds = Double(CommandLine.arguments[1])!, gap = Double(CommandLine.arguments[2])!, pause = Double(CommandLine.arguments[3])!
let words = Array("the quick brown fox jumps over the lazy dog ")

final class Witness: NSObject, NSApplicationDelegate {
    let field = NSTextView(frame: NSRect(x: 0, y: 0, width: 420, height: 120))
    var window: NSWindow!, typed = "", away = 0
    func applicationDidFinishLaunching(_: Notification) {
        window = NSWindow(contentRect: NSRect(x: 520, y: 80, width: 420, height: 120), styleMask: [.titled], backing: .buffered, defer: false)
        window.title = "Typing test"; window.contentView = field; field.isAutomaticSpellingCorrectionEnabled = false; field.isAutomaticTextCompletionEnabled = false
        window.makeKeyAndOrderFront(nil); NSApp.activate(ignoringOtherApps: true); window.makeFirstResponder(field)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { print("typing"); fflush(stdout); self.next() }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.4 + seconds) { [self] in
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [self] in
                let d = try! JSONSerialization.data(withJSONObject: ["typed": typed, "arrived": field.string, "away": away], options: .sortedKeys)
                print(String(data: d, encoding: .utf8)!); exit(0)
            }
            over = true
        }
    }
    var over = false, had = Date.distantPast
    let ours = ["witness", "HandFixture"]
    func next() {
        guard !over else { return }
        let mine = NSApp.isActive && window.isKeyWindow
        if mine { had = Date() } else { away += 1 }
        if mine || Date().timeIntervalSince(had) < 1 && ours.contains(NSWorkspace.shared.frontmostApplication?.localizedName ?? "") {
            let c = words[typed.count % words.count], u = Array(String(c).utf16), source = CGEventSource(stateID: .hidSystemState)
            for down in [true, false] {
                let e = CGEvent(keyboardEventSource: source, virtualKey: c == " " ? 49 : 0, keyDown: down)!
                e.keyboardSetUnicodeString(stringLength: u.count, unicodeString: u); e.flags = []; e.post(tap: .cghidEventTap)
            }
            typed.append(c)
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + (typed.count % 16 == 15 ? pause : gap), execute: next)
    }
}
let a = NSApplication.shared, d = Witness()
a.delegate = d; a.setActivationPolicy(.regular); a.run()
