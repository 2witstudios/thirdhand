// SwiftUI forms whose pop-ups hold as their value what a person would call them, "none" if nothing there names them.
import SwiftUI
struct P: View { // a pop-up; what it holds is what a person would call it
    let truth: String; let label: String
    @State private var now = 0
    var body: some View { Picker(label, selection: $now) { Text("is " + truth).tag(0); Text("other").tag(1) } }
}
struct M: View { let truth: String; let label: String
    var body: some View { Menu(label) { Button("is " + truth) {} } } }
struct Fields: View {
    @State private var text = ""; @State private var on = false; @State private var n = 3.0; @State private var day = Date(timeIntervalSince1970: 0)
    var body: some View {
        TextField("Name", text: $text)
        P(truth: "Plan", label: "Plan")
        Toggle("News", isOn: $on)
        P(truth: "Billing period", label: "Billing period")
        Slider(value: $n, in: 0...9) { Text("Size") }
        DatePicker("Day", selection: $day)
        LabeledContent("Status", value: "Ready")
        P(truth: "Country", label: "Country")
        LabeledContent("Region") { P(truth: "Region", label: "").labelsHidden() }
        LabeledContent("Two") { HStack { P(truth: "Two", label: "").labelsHidden(); P(truth: "Two", label: "").labelsHidden() } }
        P(truth: "Hidden name", label: "Hidden name").labelsHidden()
    }
}
struct Rows: View {
    @State private var text = ""
    var body: some View {
        VStack(alignment: .leading) {
            HStack { Text("Beside"); P(truth: "Beside", label: "").labelsHidden() }
            HStack { P(truth: "none", label: "").labelsHidden(); Text("after it") }
            HStack { Text("Field"); TextField("", text: $text); P(truth: "none", label: "").labelsHidden() }
            HStack { Text("From"); P(truth: "From", label: "").labelsHidden(); Text("to"); P(truth: "to", label: "").labelsHidden() }
            HStack { Text("3 parcels left"); Button("Send") {}; P(truth: "none", label: "").labelsHidden() }
            HStack { Text("12 results"); Spacer(); P(truth: "none", label: "").labelsHidden() }
            HStack { Text("Ready"); P(truth: "Kind", label: "Kind") }
            Text("Over it"); P(truth: "Over it", label: "").labelsHidden()
            Text("A heading"); P(truth: "Real", label: "Real")
            P(truth: "none", label: "").labelsHidden()
            Text("Small print under it")
            HStack { M(truth: "Menu", label: "Menu"); P(truth: "Next to a menu", label: "Next to a menu") }
            P(truth: "Said", label: "").labelsHidden().accessibilityLabel("Said")
            P(truth: "Own", label: "").labelsHidden().accessibilityLabel("Own")
        }.padding()
    }
}
struct Listed: View {
    var body: some View {
        List(["Anna", "Ben"], id: \.self) { who in HStack { Text(who); Text("since May"); Spacer(); P(truth: "none", label: "").labelsHidden() } }
    }
}
struct Columns: View {
    struct Row: Identifiable { let id: String }
    var body: some View { Table([Row(id: "a.txt"), Row(id: "b.txt")]) { TableColumn("File") { Text($0.id) }; TableColumn("Mode") { _ in P(truth: "none", label: "").labelsHidden() } } }
}
let app = NSApplication.shared
app.setActivationPolicy(.regular)
var kept: [NSWindow] = []
func show(_ name: String, _ view: some View) {
    let w = NSWindow(contentRect: NSRect(x: 40 + kept.count * 30, y: 60, width: 480, height: 620), styleMask: [.titled], backing: .buffered, defer: false)
    w.title = name; w.contentView = NSHostingView(rootView: view); w.orderFrontRegardless(); kept.append(w)
}
func others() {
    show("stack", VStack(alignment: .leading) { Fields() }.padding())
    show("form", Form { Fields() }.padding())
    show("grouped", Form { Section("A section") { Fields() } }.formStyle(.grouped))
    show("list", Listed()); show("table", Columns())
}
if CommandLine.arguments.contains("twelve") { others(); show("form", Form { Fields() }.padding()) }
others(); show("rows", Rows())
app.run()
