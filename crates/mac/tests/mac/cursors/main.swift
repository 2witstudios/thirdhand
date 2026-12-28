// A window whose first responder is known. With each signal it is the next of: the window itself, a view that draws itself and tells
// Accessibility nothing, the same as a place to write in, a text field, a button, and a SwiftUI view with nothing chosen.
// The one called Secret asks for a password in a sheet each time it comes forward, and has none once another app is in front.
import AppKit
import SwiftUI

let book = CommandLine.arguments[1]

func told(_ line: String) {
    let file = open(book, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0o644)
    let bytes = Array((line + "\n").utf8)
    precondition(file >= 0 && write(file, bytes, bytes.count) == bytes.count, "the book can't be written")
    close(file)
}

class Drawn: NSView {
    override var acceptsFirstResponder: Bool { true }
    override func isAccessibilityElement() -> Bool { false }
    override func draw(_ r: NSRect) { NSColor.systemTeal.setFill(); r.fill() }
    override func keyDown(with e: NSEvent) { told("key in \(type(of: self))") }
}

/// Text goes into it, as into an editor that draws its own letters.
final class Written: Drawn, NSTextInputClient {
    override func keyDown(with e: NSEvent) { interpretKeyEvents([e]) }
    func insertText(_ s: Any, replacementRange _: NSRange) { told("text in Written") }
    override func doCommand(by _: Selector) { told("command in Written") }
    func setMarkedText(_: Any, selectedRange _: NSRange, replacementRange _: NSRange) {}
    func unmarkText() {}
    func selectedRange() -> NSRange { NSRange(location: 0, length: 0) }
    func markedRange() -> NSRange { NSRange(location: NSNotFound, length: 0) }
    func hasMarkedText() -> Bool { false }
    func attributedSubstring(forProposedRange _: NSRange, actualRange _: NSRangePointer?) -> NSAttributedString? { nil }
    func validAttributesForMarkedText() -> [NSAttributedString.Key] { [] }
    func firstRect(forCharacterRange _: NSRange, actualRange _: NSRangePointer?) -> NSRect { .zero }
    func characterIndex(for _: NSPoint) -> Int { 0 }
}

final class Cursors: NSObject, NSApplicationDelegate {
    let window = NSWindow(
        contentRect: NSRect(x: 420, y: 300, width: 300, height: 260), styleMask: [.titled], backing: .buffered, defer: false)
    let next = DispatchSource.makeSignalSource(signal: SIGUSR1, queue: .main)
    let drawn = Drawn(), written = Written(), field = NSTextField(string: "Words"), button = NSButton(title: "Go", target: nil, action: nil)
    let swift = NSHostingView(rootView: VStack { Text("Hello"); Button("Swift") {} })
    let asks = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 240, height: 80), styleMask: [.titled], backing: .buffered, defer: false)
    let secret = NSSecureTextField(string: "")
    var at = 0

    func applicationDidBecomeActive(_: Notification) {
        if book.hasSuffix("Secret.txt") && window.attachedSheet == nil { window.beginSheet(asks) }
    }

    func applicationDidResignActive(_: Notification) {
        if window.attachedSheet != nil { window.endSheet(asks) }
    }

    func applicationDidFinishLaunching(_: Notification) {
        window.title = "Cursors"
        secret.frame = NSRect(x: 20, y: 28, width: 200, height: 24)
        asks.contentView!.addSubview(secret)
        asks.initialFirstResponder = secret
        window.autorecalculatesKeyViewLoop = false
        let all = NSStackView(views: [drawn, written, field, button, swift])
        all.orientation = .vertical
        for one in [drawn, written] {
            one.widthAnchor.constraint(equalToConstant: 100).isActive = true
            one.heightAnchor.constraint(equalToConstant: 40).isActive = true
        }
        window.contentView = all
        window.makeKeyAndOrderFront(nil)
        window.makeFirstResponder(nil)
        signal(SIGUSR1, SIG_IGN)
        next.setEventHandler { [self] in
            at += 1
            let to: NSResponder? = [nil, drawn, written, field, button, swift][at % 6]
            told("state \(at): took it \(window.makeFirstResponder(to)), now \(type(of: window.firstResponder!))")
        }
        next.resume()
        try? "\(getpid())".write(toFile: book + ".pid", atomically: true, encoding: .utf8)
    }
}

let app = NSApplication.shared
let cursors = Cursors()
app.delegate = cursors
app.setActivationPolicy(.regular)
app.run()
