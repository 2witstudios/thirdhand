// shows <appkit|swiftui|other> <windows>: that many windows, each with a small form. `other` is the app the person is in.
import AppKit
import SwiftUI
let app = NSApplication.shared; app.setActivationPolicy(.regular)
let kind = CommandLine.arguments[1], count = Int(CommandLine.arguments[2])!
var kept: [NSWindow] = []
func window(_ title: String, _ view: NSView, _ at: NSRect) -> NSWindow {
    let w = NSWindow(contentRect: at, styleMask: [.titled, .closable], backing: .buffered, defer: false)
    w.isReleasedWhenClosed = false; w.title = title; w.contentView = view; w.orderFrontRegardless(); kept.append(w); return w
}
final class Opens: NSObject {
    @objc func open(_: Any?) { let w = window("New", NSTextField(labelWithString: "new"), NSRect(x: 600, y: 500, width: 200, height: 80)); DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { w.close(); kept.removeAll { $0 === w } } }
}
let opens = Opens()
struct Fields: View {
    @State var text = "text"; @State var plan = "One"; @State var on = false
    var body: some View {
        Form {
            Button("Opens a window") { opens.open(nil) }
            Toggle("Ticks", isOn: $on).toggleStyle(.checkbox)
            ForEach(0..<6, id: \.self) { n in
                TextField("Name \(n)", text: $text)
                Picker("Plan \(n)", selection: $plan) { ForEach(["One", "Two", "Three"], id: \.self) { Text($0) } }
            }
        }.formStyle(.grouped)
    }
}
func fields() -> NSView {
    let all = NSStackView(); all.orientation = .vertical
    all.addArrangedSubview(NSButton(title: "Opens a window", target: opens, action: #selector(Opens.open)))
    all.addArrangedSubview(NSButton(checkboxWithTitle: "Ticks", target: nil, action: nil))
    for n in 0..<6 {
        let popup = NSPopUpButton(); popup.addItems(withTitles: ["One", "Two", "Three"])
        all.addArrangedSubview(NSStackView(views: [NSTextField(labelWithString: "Name \(n)"), NSTextField(string: "text"), popup]))
    }
    return all
}
if kind == "other" { _ = window("The person's", NSTextField(string: "writing here"), NSRect(x: 700, y: 40, width: 220, height: 80)) }
else { for n in 0..<count { _ = window("Window \(n)", kind == "swiftui" ? NSHostingView(rootView: Fields()) : fields(), NSRect(x: 40 + n * 25, y: 160, width: 420, height: 480)) } }
app.run()
