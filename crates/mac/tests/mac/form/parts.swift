// Parts of the form that stand by themselves.

import AppKit
import SwiftUI

/// A list longer than its window. One row out of view has a secret in it.
struct People: View {
    struct Person: Identifiable { let id: Int }
    var body: some View {
        Table((1...60).map(Person.init)) {
            TableColumn("Name") { Text("Person \($0.id)") }
            TableColumn("City") { Text("City \($0.id)") }
            TableColumn("Note") { p in
                if p.id == 50 { SecureField("Pin", text: .constant("hunter2")) } else { Text("Note \(p.id)") }
            }
        }
    }
}

/// A row of the table whose rows are used again for others, as AppKit does with them while it is scrolled.
final class Row: NSStackView {
    let name = NSTextField(labelWithString: "")
    /// In the list of files a name is a button, which opens it.
    let open = NSButton(title: "", target: nil, action: nil)
    func says(_ words: String) { (name.stringValue, open.title) = (words, words) }
}

/// It takes keys, does nothing with them, and no screen reader is told of it.
final class Page: NSView {
    override var acceptsFirstResponder: Bool { true }
    override func isAccessibilityElement() -> Bool { false }
    override func keyDown(with _: NSEvent) {}
}

final class Names: NSApplication {
    var silent = false
    override var accessibilityFocusedUIElement: Any? { silent ? nil : super.accessibilityFocusedUIElement }
}

/// It hears that it is to shut and is busy for a while before it does. A key that comes meanwhile goes to the form. Each way in which an app
/// or Accessibility tells it is written down by its name, and it is slow once for each time.
final class SlowMenu: NSMenu {
    var busy = false
    func slow(_ how: String, _ shut: () -> Void) {
        if !busy {
            told("menu told to shut")
            told("by \(how)")
            busy = true
            Thread.sleep(forTimeInterval: 0.6)
            shut()
            busy = false
        } else {
            shut()
        }
    }
    override func cancelTracking() { slow("cancelTracking") { super.cancelTracking() } }
    override func cancelTrackingWithoutAnimation() { slow("cancelTrackingWithoutAnimation") { super.cancelTrackingWithoutAnimation() } }
    override func accessibilityPerformCancel() -> Bool {
        var done = false
        slow("accessibilityPerformCancel") { done = super.accessibilityPerformCancel() }
        return done
    }
}

/// What Escape presses, and what ends the form.
extension Form {
    @objc func cancelled() { told("Cancel") }
    @objc func quitInFront() {
        told("Quit in front")
        NSApp.terminate(nil)
    }
    @objc func quits() {
        told("Quit")
        NSApp.terminate(nil)
    }
}

/// What only some of the tests need, told by the number of the form.
extension Form {
    var number: String { ((book as NSString).lastPathComponent as NSString).deletingPathExtension }
    func extras(_ all: NSStackView) {
        if number == "11" { all.addArrangedSubview(tab()) }
        guard number == "12" else { return }
        // Two fields, and a button that touches neither.
        let fields = ["Mine", "Its"].map { label in
            let field = NSTextField()
            field.setAccessibilityLabel(label)
            field.widthAnchor.constraint(equalToConstant: 220).isActive = true
            return field
        }
        all.setViews(fields + [button("Plain", #selector(plain))], in: .leading)
    }
    func others() -> [NSMenu] {
        guard number == "12" else { return [] }
        let edit = NSMenu(title: "Edit"), insert = NSMenu(title: "Insert"), stamp = NSMenu(title: "Stamp")
        edit.addItem(withTitle: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
        edit.addItem(withTitle: "Find…", action: #selector(finds), keyEquivalent: "f").target = self
        insert.addItem(withTitle: "Date", action: #selector(date), keyEquivalent: "").target = self
        // A name that says nothing of what it does.
        stamp.addItem(withTitle: "Today", action: #selector(date), keyEquivalent: "").target = self
        return [edit, insert, stamp]
    }
    @objc func plain() { told("Plain") }
    @objc func finds() { told("Find") }
    @objc func date() {
        (window.firstResponder as? NSTextView)?.insertText("DATE", replacementRange: NSRange(location: NSNotFound, length: 0))
        told("Date")
    }
}
