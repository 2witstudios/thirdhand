// Fields that hand their text to the app only once editing ends, each in another usual way, and a button that saves what the app was handed.
// usage: Saved <file> writes there each line of what was saved, and its number to <file>.pid once its window is up.
import AppKit

final class Model: NSObject { @objc dynamic var bound = "" }

final class App: NSObject, NSApplicationDelegate, NSTextFieldDelegate {
    let ended = NSTextField(), acted = NSTextField(), bound = NSTextField(), status = NSTextField(labelWithString: "Ready")
    let model = Model(), book = CommandLine.arguments[1]
    var kept = ["Ended": "", "Acted": ""], window: NSWindow!

    func applicationDidFinishLaunching(_: Notification) {
        for (field, name) in [(ended, "Ended"), (acted, "Acted"), (bound, "Bound")] {
            field.setAccessibilityLabel(name)
            field.widthAnchor.constraint(equalToConstant: 240).isActive = true
        }
        ended.delegate = self
        (acted.target, acted.action) = (self, #selector(took))
        acted.cell?.sendsActionOnEndEditing = true
        bound.bind(.value, to: model, withKeyPath: "bound", options: nil)
        let all = NSStackView(views: [ended, acted, bound, NSButton(title: "Save", target: self, action: #selector(save)), status])
        all.orientation = .vertical
        all.edgeInsets = NSEdgeInsets(top: 16, left: 16, bottom: 16, right: 16)
        window = NSWindow(contentRect: NSRect(x: 80, y: 80, width: 400, height: 260), styleMask: [.titled], backing: .buffered, defer: false)
        window.title = "Saved"
        window.contentView = all
        window.orderBack(nil)
        try! "".write(toFile: book, atomically: true, encoding: .utf8)
        try! "\(getpid())".write(toFile: book + ".pid", atomically: true, encoding: .utf8)
    }
    func controlTextDidEndEditing(_: Notification) { kept["Ended"] = ended.stringValue }
    @objc func took() { kept["Acted"] = acted.stringValue }
    @objc func save() {
        let line = "Ended=\(kept["Ended"]!) Acted=\(kept["Acted"]!) Bound=\(model.bound)\n"
        let file = FileHandle(forWritingAtPath: book)!
        file.seekToEndOfFile()
        file.write(line.data(using: .utf8)!)
        status.stringValue = "Kept"
    }
}

let app = NSApplication.shared, it = App()
app.delegate = it
app.setActivationPolicy(.regular)
app.run()
