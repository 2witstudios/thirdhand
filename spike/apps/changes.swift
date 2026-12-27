// Changes itself, one thing at a time, and writes down when: `changes appkit` or `changes swiftui`.
// Waits for a number of seconds on stdin, then prints "<kind> <time of day in ns>" just before each change, and "done".
import AppKit
import SwiftUI

// Kept awake, so the timing is the change's and not a sleeping app's.
let awake = ProcessInfo.processInfo.beginActivity(options: [.userInitiated, .latencyCritical], reason: "timing")
let kind = CommandLine.arguments[1], gap = 0.15
func wall() -> UInt64 { clock_gettime_nsec_np(CLOCK_REALTIME) }

final class Model: ObservableObject {
    @Published var status = "Text 0"
    @Published var field = "Field 0"
    @Published var long = "Note 0"
    @Published var button = "Button 0"
    @Published var check = false
    @Published var enabled = true
    @Published var shown = true
    @Published var extra = false
    @Published var sheet = false
    @Published var slider = 10.0
    @Published var progress = 10.0
    @Published var pick = 0
    @Published var tab = 0
    @Published var rows = (0..<60).map { "Row \($0)" }
    @Published var selected: String? = "Row 1"
}
struct Screen: View {
    @ObservedObject var m: Model
    var body: some View {
        VStack(alignment: .leading) {
            Text(m.status)
            TextField("Field", text: $m.field)
            Toggle("Check", isOn: $m.check)
            Button("Enabled") {}.disabled(!m.enabled)
            Button(m.button) {}
            Text("Hidden part").opacity(m.shown ? 1 : 0).accessibilityHidden(!m.shown)
            if m.extra { Text("Extra part") }
            Slider(value: $m.slider, in: 0...100).accessibilityLabel("Slider")
            ProgressView(value: m.progress, total: 100)
            Picker("Pick", selection: $m.pick) { Text("One").tag(0); Text("Two").tag(1) }
            TabView(selection: $m.tab) { Text("First page").tabItem { Text("First") }.tag(0); Text("Second page").tabItem { Text("Second") }.tag(1) }.frame(height: 70)
            List(selection: $m.selected) { ForEach(Array(m.rows.enumerated()), id: \.offset) { i, r in Text(r).tag("Row \(i)" as String?) } }.frame(height: 130)
            TextEditor(text: $m.long).frame(height: 40)
        }.padding().frame(width: 460)
        .sheet(isPresented: $m.sheet) { Text("Sheet text").padding(30) }
    }
}

final class App: NSObject, NSApplicationDelegate, NSTableViewDataSource, NSTableViewDelegate {
    var window: NSWindow!, other: NSWindow!
    var changes: [(String, (Int) -> Void)] = []
    func applicationDidFinishLaunching(_: Notification) {
        window = NSWindow(contentRect: NSRect(x: 60, y: 60, width: 460, height: 640), styleMask: [.titled, .closable], backing: .buffered, defer: false)
        window.title = "Changes"
        other = NSWindow(contentRect: NSRect(x: 560, y: 60, width: 200, height: 100), styleMask: [.titled], backing: .buffered, defer: false)
        other.title = "Other"; other.isReleasedWhenClosed = false
        kind == "swiftui" ? swiftUI() : appKit()
        changes += [("window title", { self.window.title = "Changes \($0)" }), ("window opens", { $0 % 2 == 0 ? self.other.orderBack(nil) : self.other.orderOut(nil) })]
        window.orderBack(nil)
        print("open"); fflush(stdout)
        Thread.detachNewThread { [self] in
            let end = Date().addingTimeInterval(Double(readLine() ?? "") ?? 10)
            // Whole rounds of every change, each in another order, so stopping early leaves all kinds alike.
            var i = 0
            while Date() < end {
                i += 1
                for (name, change) in changes.shuffled() {
                    // What opens is closed again before anything else changes.
                    let steps = name.hasSuffix("opens") ? [(name, 1), (name.replacingOccurrences(of: "opens", with: "closes"), 2)] : [(name, i)]
                    for (name, i) in steps {
                        DispatchQueue.main.async { print("\(name)\t\(wall())"); change(i) }
                        usleep(UInt32((steps.count > 1 ? 2 * gap : gap) * 1e6))
                    }
                }
            }
            // Quicker than anyone would: does each one still arrive?
            for i in 1...500 { DispatchQueue.main.async { [self] in print("500 texts, 2 ms apart\t\(wall())"); burst(i) }; usleep(2000) }
            usleep(700_000)
            DispatchQueue.main.async { print("done"); fflush(stdout) }
        }
    }
    var burst: (Int) -> Void = { _ in }

    func swiftUI() {
        let m = Model()
        window.contentView = NSHostingView(rootView: Screen(m: m))
        burst = { m.status = "Burst \($0)" }
        changes = [
            ("text", { m.status = "Text \($0)" }), ("field value", { m.field = "Field \($0)" }), ("checkbox", { m.check = $0 % 2 == 1 }),
            ("button enabled", { m.enabled = $0 % 2 == 0 }), ("button title", { m.button = "Button \($0)" }), ("shown or hidden", { m.shown = $0 % 2 == 0 }),
            ("added or removed", { m.extra = $0 % 2 == 1 }), ("slider", { m.slider = Double($0) }), ("progress", { m.progress = Double($0) }),
            ("pop-up choice", { m.pick = $0 % 2 }), ("tab", { m.tab = $0 % 2 }), ("cell text", { m.rows[2] = "Cell \($0)" }), ("cell text out of view", { m.rows[50] = "Cell \($0)" }),
            ("row selected", { m.selected = "Row \($0 % 3)" }), ("row added or removed", { if $0 % 2 == 1 { m.rows.append("New row") } else { m.rows.removeLast() } }),
            ("long text", { m.long = "Note \($0)" }), ("sheet opens", { m.sheet = $0 % 2 == 1 }),
        ]
    }

    // MARK: AppKit
    var rows = (0..<60).map { "Row \($0)" }
    func numberOfRows(in _: NSTableView) -> Int { rows.count }
    func tableView(_: NSTableView, viewFor _: NSTableColumn?, row: Int) -> NSView? { NSTextField(labelWithString: rows[row]) }
    func appKit() {
        let text = NSTextField(labelWithString: "Text 0"), field = NSTextField(string: "Field 0"), second = NSTextField(string: "Second"), check = NSButton(checkboxWithTitle: "Check", target: nil, action: nil)
        let enabled = NSButton(title: "Enabled", target: nil, action: nil), button = NSButton(title: "Button 0", target: nil, action: nil), hidden = NSTextField(labelWithString: "Hidden part"), extra = NSTextField(labelWithString: "Extra part")
        let slider = NSSlider(value: 10, minValue: 0, maxValue: 100, target: nil, action: nil), progress = NSProgressIndicator(), pick = NSPopUpButton(), tabs = NSTabView()
        progress.isIndeterminate = false; progress.doubleValue = 10; pick.addItems(withTitles: ["One", "Two"])
        for (t, page) in [("First", "First page"), ("Second", "Second page")] { let i = NSTabViewItem(identifier: t); i.label = t; i.view = NSTextField(labelWithString: page); tabs.addTabViewItem(i) }
        let table = NSTableView(), scroll = NSScrollView(); table.addTableColumn(NSTableColumn(identifier: .init("Row"))); table.dataSource = self; table.delegate = self
        scroll.documentView = table; scroll.hasVerticalScroller = true
        let long = NSTextView(frame: NSRect(x: 0, y: 0, width: 400, height: 40)); long.string = "Note 0"
        let column = NSStackView(views: [text, field, second, check, enabled, button, hidden, slider, progress, pick, tabs, scroll, long]); column.orientation = .vertical; column.alignment = .leading
        for (v, h) in [(tabs, 70.0), (scroll, 130), (long, 40)] as [(NSView, Double)] { v.heightAnchor.constraint(equalToConstant: h).isActive = true; v.widthAnchor.constraint(equalToConstant: 420).isActive = true }
        window.contentView = column
        let sheet = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 200, height: 80), styleMask: [.titled], backing: .buffered, defer: false); sheet.contentView = NSTextField(labelWithString: "Sheet text")
        burst = { text.stringValue = "Burst \($0)" }
        changes = [
            ("text", { text.stringValue = "Text \($0)" }), ("field value", { field.stringValue = "Field \($0)" }), ("checkbox", { check.state = $0 % 2 == 1 ? .on : .off }),
            ("button enabled", { enabled.isEnabled = $0 % 2 == 0 }), ("button title", { button.title = "Button \($0)" }), ("shown or hidden", { hidden.isHidden = $0 % 2 == 1 }),
            ("added or removed", { $0 % 2 == 1 ? column.addArrangedSubview(extra) : extra.removeFromSuperview() }), ("slider", { slider.doubleValue = Double($0) }), ("progress", { progress.doubleValue = Double($0) }),
            ("pop-up choice", { pick.selectItem(at: $0 % 2) }), ("tab", { tabs.selectTabViewItem(at: $0 % 2) }),
            ("cell text", { self.rows[2] = "Cell \($0)"; table.reloadData(forRowIndexes: [2], columnIndexes: [0]) }), ("cell text out of view", { self.rows[50] = "Cell \($0)"; table.reloadData(forRowIndexes: [50], columnIndexes: [0]) }),
            ("row selected", { table.selectRowIndexes([$0 % 3], byExtendingSelection: false) }),
            ("row added or removed", { if $0 % 2 == 1 { self.rows.append("New row"); table.insertRows(at: [60]) } else { self.rows.removeLast(); table.removeRows(at: IndexSet(integer: 60)) } }),
            ("long text", { long.string = "Note \($0)" }), ("sheet opens", { $0 % 2 == 1 ? self.window.beginSheet(sheet) : self.window.endSheet(sheet) }),
            ("focus", { self.window.makeFirstResponder($0 % 2 == 1 ? field : second) }),
        ]
    }
}
let a = NSApplication.shared, d = App()
a.delegate = d; a.setActivationPolicy(.accessory); a.run()
