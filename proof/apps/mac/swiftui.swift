// The SwiftUI test app. usage: ProofSwiftUI <name> <log file>
import SwiftUI

struct Page: View {
    @State private var name = ""
    @State private var email = ""
    @State private var plan = "Free"
    @State private var news = false
    @State private var order: String?
    @State private var newName = ""
    @State private var note = ""
    @State private var renaming = false
    @State private var status = "Ready"

    var body: some View {
        VStack(alignment: .leading) {
            TextField("Full name", text: $name).onChange(of: name) { _, v in Log.write("changed", "Full name", v) }
            TextField("Email", text: $email).onChange(of: email) { _, v in Log.write("changed", "Email", v) }
            Picker("Plan", selection: $plan) { ForEach(Content.plans, id: \.self) { Text($0) } }.onChange(of: plan) { _, v in Log.write("changed", "Plan", v) }
            Toggle("Newsletter", isOn: $news).onChange(of: news) { _, v in Log.write("changed", "Newsletter", v) }
            HStack {
                Button("Save") { Log.write("saved", "Save", ["name": name, "email": email, "plan": plan, "newsletter": news]); status = "Saved" }
                Button("Check") {
                    Log.write("pressed", "Check"); status = "Checking…"
                    DispatchQueue.main.asyncAfter(deadline: .now() + Content.late) { status = "All is well"; Log.write("answered", "Check") }
                }
                Button("Rename…") { Log.write("pressed", "Rename…"); renaming = true }
                Button("Attach…") { Log.write("pressed", "Attach…"); Content.attach() }
            }
            List(Content.orders, id: \.self, selection: $order) { Text($0) }.frame(height: 120)
                .onChange(of: order) { _, v in Log.write("selected", "Parcels", v ?? NSNull()) }
            Button("Delete everything") { Log.write("deleted", "Delete everything") }
            Text(status)
            HStack {
                TextField("Note", text: $note).onChange(of: note) { _, v in Log.write("changed", "Note", v) }
                ForEach(Content.clears, id: \.self) { ms in Button("Clear after \(ms) ms") { clear(after: ms) } }
            }
        }
        .padding().frame(width: 500)
        .sheet(isPresented: $renaming) {
            VStack {
                TextField("New name", text: $newName)
                Button("Use this name") { Log.write("renamed", "New name", newName); status = "Renamed"; renaming = false }
                Button("Cancel") { Log.write("pressed", "Cancel"); renaming = false }
            }.padding().frame(width: 300)
        }
        .onAppear { Log.listen(); Content.ready() }
    }

    func clear(after ms: Int) {
        status = "Clearing…"
        DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(ms)) { Log.write("cleared", "Note", note); note = ""; status = "Cleared" }
    }
}

@main struct ProofSwiftUI: App {
    var body: some Scene {
        SwiftUI.Window("Proof \(Log.app)", id: "main") { Page() }
            .commands { CommandMenu("Actions") { Button("Refresh") { Log.write("menu", "Actions > Refresh") }.keyboardShortcut("r") } }
    }
}
