// Throwaway: large windows for a measurement on a hosted Mac.
import SwiftUI
let kind = CommandLine.arguments.last!
struct Line: View { let n: Int; @State var now = 0; @State var on = false
    var body: some View { Picker("Plan \(n)", selection: $now) { Text("Free").tag(0); Text("Team").tag(1) }; Toggle("News \(n)", isOn: $on) } }
struct Item: Identifiable { let id: Int }
struct Tick: View { @State var on = false; var body: some View { Toggle("", isOn: $on).labelsHidden() } }
struct Free: View { @State var now = 0; var body: some View { Picker("", selection: $now) { Text("Free").tag(0); Text("Team").tag(1) }.labelsHidden() } }
struct Many: View { var body: some View {
    switch kind {
    case "form20": Form { ForEach(0..<20) { Line(n: $0) } }.formStyle(.grouped)
    case "form150": Form { ForEach(0..<150) { Line(n: $0) } }.formStyle(.grouped)
    case "table": Table((0..<40).map { Item(id: $0) }) { TableColumn("On") { _ in Tick() }; TableColumn("File") { Text("file \($0.id)") }; TableColumn("Mode") { _ in Free() } }
    case "icons": ScrollView { VStack { ForEach(0..<300) { _ in HStack { Tick(); Free() } } } }
    default: ScrollView { VStack { ForEach(0..<300) { n in HStack { Text("words \(n)"); Button("Do \(n)") {} } } } }
    } } }
let app = NSApplication.shared
app.setActivationPolicy(.regular)
let w = NSWindow(contentRect: NSRect(x: 40, y: 60, width: 600, height: 620), styleMask: [.titled], backing: .buffered, defer: false)
w.title = kind; w.contentView = NSHostingView(rootView: Many()); w.orderFrontRegardless()
app.run()
