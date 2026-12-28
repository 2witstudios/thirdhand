// Fields that give their app the text at different times: as it is typed, or only as the field is left. `Fields <file>` writes
// down there what its model holds whenever something is saved. A signal gives the next field the cursor, as a click would.
import AppKit
import SwiftUI

let book = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "/dev/null"
func told(_ line: String) {
    let file = open(book, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0o644)
    let bytes = Array((line + "\n").utf8)
    precondition(file >= 0 && write(file, bytes, bytes.count) == bytes.count, "the book can't be written")
    close(file)
}

final class Model: NSObject, ObservableObject {
    @objc dynamic var bound = "0"
    var plain = "0", ends = "0", edited = "0", count = "0"
    @Published var price = 0
    @Published var title = "0"
    var all: String {
        "Plain=\(plain) Ends=\(ends) Edited=\(edited) Bound=\(bound) Count=\(count) Price=\(price) Title=\(title)"
    }
}

struct Swift: View {
    @ObservedObject var model: Model
    var body: some View {
        VStack {
            TextField("Price", value: $model.price, format: .number).accessibilityLabel("Price")
            TextField("Title", text: $model.title).accessibilityLabel("Title")
        }
    }
}

final class Fields: NSObject, NSApplicationDelegate, NSTextFieldDelegate {
    let window = NSWindow(
        contentRect: NSRect(x: 120, y: 160, width: 320, height: 380), styleMask: [.titled], backing: .buffered, defer: false)
    let model = Model()
    let next = DispatchSource.makeSignalSource(signal: SIGUSR1, queue: .main)
    var fields: [NSTextField] = []
    var at = 0

    func field(_ name: String) -> NSTextField {
        let new = NSTextField(string: "0")
        new.setAccessibilityLabel(name)
        new.identifier = .init(name)
        new.widthAnchor.constraint(equalToConstant: 200).isActive = true
        return new
    }
    func applicationDidFinishLaunching(_: Notification) {
        let plain = field("Plain"), ends = field("Ends"), edited = field("Edited"), bound = field("Bound"), count = field("Count")
        plain.delegate = self
        edited.delegate = self
        for one in [ends, count] {
            one.target = self
            one.action = #selector(given)
            one.cell?.sendsActionOnEndEditing = true
        }
        count.formatter = NumberFormatter()
        bound.bind(.value, to: model, withKeyPath: "bound")
        let swift = NSHostingView(rootView: Swift(model: model))
        swift.widthAnchor.constraint(equalToConstant: 200).isActive = true
        let save = NSButton(title: "Save", target: self, action: #selector(saved))
        let all = NSStackView(views: [plain, ends, edited, bound, count, swift, save,
            NSButton(title: "Finish", target: self, action: #selector(finished))])
        all.orientation = .vertical
        window.title = "Fields"
        window.contentView = all
        let bar = NSMenu(), file = NSMenu(title: "File")
        for menu in [NSMenu(title: "Fields"), file] {
            let item = NSMenuItem(title: menu.title, action: nil, keyEquivalent: "")
            item.submenu = menu
            bar.addItem(item)
        }
        file.addItem(withTitle: "Keep", action: #selector(kept), keyEquivalent: "k").target = self
        NSApp.mainMenu = bar
        window.orderFrontRegardless()
        window.layoutIfNeeded()
        fields = [plain, ends, edited, bound, count] + inside(swift)
        signal(SIGUSR1, SIG_IGN)
        next.setEventHandler { [self] in
            NSApp.activate(ignoringOtherApps: true)
            window.makeKeyAndOrderFront(nil)
            window.makeFirstResponder(fields[at % fields.count])
            at += 1
            told("cursor \(at) of \(fields.count), active \(NSApp.isActive), key \(window.isKeyWindow)")
        }
        next.resume()
        let here = window.convertToScreen(save.convert(save.bounds, to: nil)), high = NSScreen.screens[0].frame.height
        told("save at \(here.midX) \(high - here.midY)")
        try? "\(getpid())".write(toFile: book + ".pid", atomically: true, encoding: .utf8)
    }
    func inside(_ view: NSView) -> [NSTextField] {
        view.subviews.flatMap { ($0 as? NSTextField).map { $0.isEditable ? [$0] : [] } ?? inside($0) }
    }
    func controlTextDidChange(_ n: Notification) {
        if let f = n.object as? NSTextField, f.identifier?.rawValue == "Plain" { model.plain = f.stringValue }
    }
    func controlTextDidEndEditing(_ n: Notification) {
        if let f = n.object as? NSTextField, f.identifier?.rawValue == "Edited" { model.edited = f.stringValue }
    }
    @objc func given(_ f: NSTextField) {
        if f.identifier?.rawValue == "Ends" { model.ends = f.stringValue } else { model.count = "\(f.integerValue)" }
    }
    @objc func saved() { told("Save: \(model.all)") }
    @objc func kept() { told("Keep: \(model.all)") }
    /// As careful apps do: whatever is being typed is taken first.
    @objc func finished() {
        window.makeFirstResponder(nil)
        told("Finish: \(model.all)")
    }
}

let app = NSApplication.shared
let fields = Fields()
app.delegate = fields
app.setActivationPolicy(.regular)
app.run()
