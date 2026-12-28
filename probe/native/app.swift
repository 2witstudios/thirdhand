// An app with two native lists. Writes down what is chosen and each key it gets. Built three times: AppKit, SwiftUI, Catalyst.
// usage: <app> <log>
import SwiftUI
let path = ProcessInfo.processInfo.environment["PROBE_LOG"] ?? CommandLine.arguments[1]
func note(_ s: String) { let h = FileHandle(forWritingAtPath: path)!; h.seekToEndOfFile(); h.write((s + "\n").data(using: .utf8)!); try? h.close() }
let plans = ["Free", "Team", "Business", "Enterprise"], long = (1...60).map { "Item \($0)" }
struct Lists: View {
    @State private var plan = "Free"; @State private var many = "Item 1"; @State private var name = ""; @FocusState private var writes: Bool
    var body: some View {
        VStack(alignment: .leading) {
            Picker("Plan", selection: $plan) { ForEach(plans, id: \.self) { Text($0) } }.onChange(of: plan) { _, v in note("chose Plan \(v)") }
            Picker("Many", selection: $many) { ForEach(long, id: \.self) { Text($0) } }.onChange(of: many) { _, v in note("chose Many \(v)") }
            TextField("Name", text: $name).focused($writes).onAppear { writes = true }
                .onChange(of: name) { _, v in note("field \(v)") }
            HStack { Button("Cancel") { note("pressed Cancel") }.keyboardShortcut(.cancelAction); Button("Save") { note("pressed Save") }.keyboardShortcut(.defaultAction) }
        }.pickerStyle(.menu).padding().frame(width: 380, height: 240)
    }
}
#if targetEnvironment(macCatalyst)
@main struct Form: App { init() { note("up") }; var body: some Scene { WindowGroup { Lists() } } }
#else
import AppKit
final class Hears: NSObject, NSTextFieldDelegate { func controlTextDidChange(_ n: Notification) { note("field \((n.object as? NSTextField)?.stringValue ?? "")") }; func controlTextDidEndEditing(_ n: Notification) { note("left the field") }; @objc func save() { note("pressed Save") }; @objc func cancel() { note("pressed Cancel") }; @objc func chose(_ p: NSPopUpButton) { note("chose \(p.accessibilityLabel() ?? "") \(p.titleOfSelectedItem ?? "")") } }
@main struct Start {
    static let hears = Hears()
    static func main() {
        let app = NSApplication.shared; app.setActivationPolicy(.regular)
        let w = NSWindow(contentRect: NSRect(x: 600, y: 180, width: 380, height: 240), styleMask: [.titled, .resizable], backing: .buffered, defer: false); w.title = "Form"; w.collectionBehavior = .fullScreenPrimary
        #if PLAIN
        for (n, (name, all)) in [("Plan", plans), ("Many", long)].enumerated() {
            let p = NSPopUpButton(frame: NSRect(x: 20, y: 180 - n * 50, width: 200, height: 26)); p.addItems(withTitles: all); p.setAccessibilityLabel(name); p.target = hears; p.action = #selector(Hears.chose); w.contentView!.addSubview(p)
        }
        let field = NSTextField(frame: NSRect(x: 20, y: 60, width: 200, height: 24)); w.contentView!.addSubview(field); field.delegate = hears; w.initialFirstResponder = field; w.makeFirstResponder(field)
        for (n, (title, key, does)) in [("Cancel", "\u{1b}", #selector(Hears.cancel)), ("Save", "\r", #selector(Hears.save))].enumerated() {
            let b = NSButton(title: title, target: hears, action: does); b.keyEquivalent = key; b.frame = NSRect(x: 20 + n * 100, y: 15, width: 90, height: 30); w.contentView!.addSubview(b)
        }
        #else
        w.contentView = NSHostingView(rootView: Lists())
        #endif
        let bar = NSMenu(), edit = NSMenu(title: "Edit"), own = NSMenuItem(), its = NSMenuItem(); own.submenu = NSMenu(title: "Form"); its.submenu = edit; bar.addItem(own); bar.addItem(its); app.mainMenu = bar
        for (t, k, a) in [("Copy", "c", #selector(NSText.copy(_:))), ("Paste", "v", #selector(NSText.paste(_:))), ("Select All", "a", #selector(NSText.selectAll(_:)))] { edit.addItem(withTitle: t, action: a, keyEquivalent: k) }
        NSEvent.addLocalMonitorForEvents(matching: .keyDown) { e in note("key \(e.cgEvent?.getIntegerValueField(.eventSourceUserData) ?? -1)"); return e }
        w.orderFront(nil); note("up"); app.run()
    }
}
#endif
