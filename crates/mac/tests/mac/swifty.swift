// The form's controls in SwiftUI: `Swifty <file>` writes down there what it is told.
import SwiftUI

let book = CommandLine.arguments[1]
func told(_ line: String) {
    let file = open(book, O_WRONLY | O_CREAT | O_APPEND, 0o644)
    let bytes = Array((line + "\n").utf8)
    _ = write(file, bytes, bytes.count)
    close(file)
}
struct Fields: View {
    @State var name = ""
    @State var news = false
    @State var plan = "Free"
    var body: some View {
        VStack(alignment: .leading) {
            TextField("Name", text: $name).onChange(of: name) { told("Name=\(name)") }
            Toggle("News", isOn: $news).onChange(of: news) { told("News=\(news)") }
            Picker("Plan", selection: $plan) { ForEach(["Free", "Team"], id: \.self) { Text($0) } }.onChange(of: plan) { told("Plan=\(plan)") }
            Button("Go") { told("Go") }
        }.padding().frame(width: 300)
    }
}
@main struct Swifty: App {
    init() { try? "\(getpid())".write(toFile: (book as NSString).deletingPathExtension + ".txt.pid", atomically: true, encoding: .utf8) }
    var body: some Scene {
        WindowGroup("Swifty") { Fields() }
            .commands { CommandMenu("Things") { Button("Save") { told("Save") }.keyboardShortcut("s") } }
    }
}
