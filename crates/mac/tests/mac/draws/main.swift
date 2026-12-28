// An app that draws its text itself, as some editors and messengers do. It brings a draft back when it starts, and Return sends that.
// The one called Named says that its window has the cursor, and the one called Drawn says nothing at all. It writes down beside itself
// what arrives.
import AppKit

let own = Bundle.main.bundleURL.deletingPathExtension()
let names = own.lastPathComponent == "Named"

func told(_ line: String) {
    let file = open(own.appendingPathExtension("txt").path, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0o644)
    let bytes = Array((line + "\n").utf8)
    precondition(file >= 0 && write(file, bytes, bytes.count) == bytes.count, "the book can't be written")
    close(file)
}

final class Page: NSView {
    var text = "Dear Ada, half of a"
    override var acceptsFirstResponder: Bool { true }
    override func isAccessibilityElement() -> Bool { false }
    override func draw(_: NSRect) { (text as NSString).draw(at: NSPoint(x: 20, y: 100)) }
    override func keyDown(with e: NSEvent) {
        if e.keyCode == 36 {
            told("sent \(text)")
            text = ""
        } else {
            text += e.characters ?? ""
            told("key")
        }
        needsDisplay = true
    }
}

final class Draws: NSApplication {
    override var accessibilityFocusedUIElement: Any? { names ? keyWindow ?? mainWindow : nil }
}

final class Starts: NSObject, NSApplicationDelegate {
    let window = NSWindow(
        contentRect: NSRect(x: 420, y: 300, width: 300, height: 200), styleMask: [.titled], backing: .buffered, defer: false)

    func applicationDidFinishLaunching(_: Notification) {
        let page = Page()
        window.title = "A letter"
        window.contentView = page
        window.makeKeyAndOrderFront(nil)
        window.makeFirstResponder(page)
        told("up \(getpid())")
    }
}

let app = Draws.shared
let starts = Starts()
app.delegate = starts
app.setActivationPolicy(.regular)
app.run()
