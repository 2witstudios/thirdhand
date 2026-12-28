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
            #if targetEnvironment(macCatalyst)
                .onChange(of: name) { _, v in note("key in the field") }
            #endif
        }.pickerStyle(.menu).padding().frame(width: 380, height: 240)
    }
}
#if targetEnvironment(macCatalyst)
@main struct Form: App { init() { note("up") }; var body: some Scene { WindowGroup { Lists() } } }
#else
import AppKit
final class Hears: NSObject { @objc func chose(_ p: NSPopUpButton) { note("chose \(p.accessibilityLabel() ?? "") \(p.titleOfSelectedItem ?? "")") } }
@main struct Start {
    static let hears = Hears()
    static func main() {
        let app = NSApplication.shared; app.setActivationPolicy(.regular)
        let w = NSWindow(contentRect: NSRect(x: 600, y: 180, width: 380, height: 240), styleMask: [.titled], backing: .buffered, defer: false); w.title = "Form"
        #if PLAIN
        for (n, (name, all)) in [("Plan", plans), ("Many", long)].enumerated() {
            let p = NSPopUpButton(frame: NSRect(x: 20, y: 180 - n * 50, width: 200, height: 26)); p.addItems(withTitles: all); p.setAccessibilityLabel(name); p.target = hears; p.action = #selector(Hears.chose); w.contentView!.addSubview(p)
        }
        let field = NSTextField(frame: NSRect(x: 20, y: 60, width: 200, height: 24)); w.contentView!.addSubview(field); w.initialFirstResponder = field; w.makeFirstResponder(field)
        #else
        w.contentView = NSHostingView(rootView: Lists())
        #endif
        NSEvent.addLocalMonitorForEvents(matching: .keyDown) { e in note("key \(e.cgEvent?.getIntegerValueField(.eventSourceUserData) ?? -1)"); return e }
        w.orderFront(nil); note("up"); app.run()
    }
}
#endif
