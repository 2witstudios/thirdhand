// A window with a button that opens another app, as a link in a mail does, and a menu File > Save. It writes down when each was told.
import AppKit

let book = CommandLine.arguments[1]

func told(_ line: String) {
    let file = open(book, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0o644)
    let bytes = Array((line + "\n").utf8)
    precondition(file >= 0 && write(file, bytes, bytes.count) == bytes.count, "the book can't be written")
    close(file)
}

final class Linker: NSObject, NSApplicationDelegate {
    let window = NSWindow(
        contentRect: NSRect(x: 420, y: 300, width: 260, height: 160), styleMask: [.titled], backing: .buffered, defer: false)
    func applicationDidFinishLaunching(_: Notification) {
        window.title = "Linker"
        window.contentView = NSButton(title: "Link", target: self, action: #selector(link))
        let bar = NSMenu(), file = NSMenu(title: "File")
        for menu in [NSMenu(title: "Linker"), file] {
            let item = NSMenuItem(title: menu.title, action: nil, keyEquivalent: "")
            item.submenu = menu
            bar.addItem(item)
        }
        file.addItem(withTitle: "Save", action: #selector(save), keyEquivalent: "s").target = self
        NSApp.mainMenu = bar
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        try? "\(getpid())".write(toFile: book + ".pid", atomically: true, encoding: .utf8)
    }
    @objc func link() {
        told("Link")
        NSWorkspace.shared.open(URL(fileURLWithPath: "/System/Applications/Calculator.app"))
    }
    @objc func save() { told("Save") }
}

let app = NSApplication.shared
let linker = Linker()
app.delegate = linker
app.setActivationPolicy(.regular)
app.run()
