// Fields that hand their text to the app only once editing ends, each in another usual way. usage: ProofKept <name> <log file>
import SwiftUI

final class Model: NSObject { @objc dynamic var bound = "" }
final class Number: ObservableObject { @Published var amount = 0.0 }
struct Amount: View {
    @ObservedObject var it: Number
    var body: some View { TextField("Amount", value: $it.amount, format: .number).accessibilityLabel("Amount").frame(width: 240) }
}

final class App: NSObject, NSApplicationDelegate, NSTextFieldDelegate {
    var window: NSWindow!
    let ended = NSTextField(), acted = NSTextField(), bound = NSTextField(), status = NSTextField(labelWithString: "Ready"), model = Model(), number = Number()
    var kept = ["Ended": "", "Acted": ""]

    func applicationDidFinishLaunching(_: Notification) {
        Log.listen()
        for (f, l) in [(ended, "Ended"), (acted, "Acted"), (bound, "Bound")] { f.setAccessibilityLabel(l); f.widthAnchor.constraint(equalToConstant: 240).isActive = true }
        ended.delegate = self
        acted.target = self; acted.action = #selector(took); acted.cell?.sendsActionOnEndEditing = true
        bound.bind(.value, to: model, withKeyPath: "bound", options: nil)
        let all = NSStackView(views: [ended, acted, bound, NSHostingView(rootView: Amount(it: number)), NSButton(title: "Save", target: self, action: #selector(save)), status])
        all.orientation = .vertical; all.edgeInsets = NSEdgeInsets(top: 16, left: 16, bottom: 16, right: 16)
        window = NSWindow(contentRect: NSRect(x: 80, y: 80, width: 400, height: 300), styleMask: [.titled, .closable], backing: .buffered, defer: false)
        window.title = "Proof \(Log.app)"; window.contentView = all; window.orderBack(nil); Content.ready()
    }
    func controlTextDidEndEditing(_: Notification) { kept["Ended"] = ended.stringValue; Log.write("left", "Ended", ended.stringValue) }
    @objc func took() { kept["Acted"] = acted.stringValue; Log.write("left", "Acted", acted.stringValue) }
    @objc func save() {
        Log.write("saved", "Save", ["Ended": kept["Ended"]!, "Acted": kept["Acted"]!, "Bound": model.bound, "Amount": "\(Int(number.amount))"]); status.stringValue = "Saved"
    }
}

@main enum Main {
    static func main() { let app = NSApplication.shared, it = App(); app.delegate = it; app.setActivationPolicy(.regular); withExtendedLifetime(it) { app.run() } }
}
