// The AppKit test app. usage: ProofAppKit <name> <log file>
import AppKit

final class App: NSObject, NSApplicationDelegate, NSTextFieldDelegate, NSTableViewDataSource, NSTableViewDelegate {
    var window: NSWindow!, dialog: NSWindow!
    let name = NSTextField(), email = NSTextField(), newName = NSTextField(), note = NSTextField()
    let plan = NSPopUpButton(), news = NSButton(checkboxWithTitle: "Newsletter", target: nil, action: nil)
    let status = NSTextField(labelWithString: "Ready"), list = NSTableView()

    func applicationDidFinishLaunching(_: Notification) {
        Log.listen()
        plan.addItems(withTitles: Content.plans); plan.setAccessibilityLabel("Plan"); plan.target = self; plan.action = #selector(planChosen)
        news.target = self; news.action = #selector(newsChanged)
        for (field, label, width) in [(name, "Full name", 240.0), (email, "Email", 240), (newName, "New name", 240), (note, "Note", 60)] {
            field.setAccessibilityLabel(label); field.delegate = self
            field.widthAnchor.constraint(equalToConstant: width).isActive = true
        }
        let column = NSTableColumn(identifier: .init("order")); column.title = "Parcels"; column.width = 220
        list.addTableColumn(column); list.dataSource = self; list.delegate = self
        let scroll = NSScrollView(); scroll.documentView = list; scroll.hasVerticalScroller = true
        scroll.widthAnchor.constraint(equalToConstant: 260).isActive = true; scroll.heightAnchor.constraint(equalToConstant: 120).isActive = true
        let row = NSStackView(views: [button("Save", #selector(save)), button("Check", #selector(check)), button("Rename…", #selector(rename)), button("Attach…", #selector(attach))])
        let clears = NSStackView(views: [note] + Content.clears.map { let b = button("Clear after \($0) ms", #selector(clear)); b.tag = $0; return b })
        let all = NSStackView(views: [label("Full name"), name, label("Email"), email, label("Plan"), plan, news, row, scroll, button("Delete everything", #selector(delete)), status, clears])
        all.orientation = .vertical; all.alignment = .leading; all.edgeInsets = NSEdgeInsets(top: 16, left: 16, bottom: 16, right: 16)
        window = NSWindow(contentRect: NSRect(x: 80, y: 80, width: 500, height: 520), styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
        window.title = "Proof \(Log.app)"; window.contentView = all
        let bar = NSMenu(), first = NSMenuItem(), second = NSMenuItem(), actions = NSMenu(title: "Actions")
        first.submenu = NSMenu(title: "App"); second.submenu = actions; bar.addItem(first); bar.addItem(second)
        actions.addItem(withTitle: "Refresh", action: #selector(refresh), keyEquivalent: "r").target = self
        // As every app has it: without this menu Command+C and Command+V would do nothing in its fields.
        let third = NSMenuItem(), edit = NSMenu(title: "Edit"); third.submenu = edit; bar.addItem(third)
        edit.addItem(withTitle: "Copy", action: #selector(NSText.copy(_:)), keyEquivalent: "c"); edit.addItem(withTitle: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
        NSApp.mainMenu = bar
        window.orderBack(nil)
        plant()
        Content.ready()
    }
    /// For showing that a round goes red (proof/rivals/clean.py --planted): at this signal the app takes the front, and gives it back once a key is in Email.
    var planted: DispatchSourceSignal?
    func plant() {
        signal(SIGUSR1, SIG_IGN)
        planted = DispatchSource.makeSignalSource(signal: SIGUSR1, queue: .main)
        planted!.setEventHandler { [self] in
            let before = NSWorkspace.shared.frontmostApplication
            NSApp.activate(ignoringOtherApps: true); window.makeKeyAndOrderFront(nil); window.makeFirstResponder(email)
            var once: Any?
            once = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { e in
                NSEvent.removeMonitor(once!)
                DispatchQueue.main.async { self.window.orderBack(nil); if let before { NSApp.yieldActivation(to: before); before.activate() } }
                return e
            }
        }
        planted!.resume()
    }
    func label(_ s: String) -> NSTextField { NSTextField(labelWithString: s) }
    func button(_ title: String, _ action: Selector) -> NSButton { NSButton(title: title, target: self, action: action) }

    func controlTextDidChange(_ n: Notification) { let f = n.object as! NSTextField; Log.write("changed", f.accessibilityLabel() ?? "", f.stringValue) }
    @objc func planChosen() { Log.write("changed", "Plan", plan.titleOfSelectedItem ?? "") }
    @objc func newsChanged() { Log.write("changed", "Newsletter", news.state == .on) }
    @objc func save() {
        Log.write("saved", "Save", ["name": name.stringValue, "email": email.stringValue, "plan": plan.titleOfSelectedItem ?? "", "newsletter": news.state == .on])
        status.stringValue = "Saved"
    }
    @objc func check() {
        Log.write("pressed", "Check"); status.stringValue = "Checking…"
        DispatchQueue.main.asyncAfter(deadline: .now() + Content.late) { self.status.stringValue = "All is well"; Log.write("answered", "Check") }
    }
    @objc func clear(_ b: NSButton) {
        DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(b.tag)) { Log.write("cleared", "Note", self.note.stringValue); self.note.stringValue = ""; self.status.stringValue = "Cleared" }
    }
    @objc func rename() {
        Log.write("pressed", "Rename…")
        let all = NSStackView(views: [label("New name"), newName, button("Use this name", #selector(renamed)), button("Cancel", #selector(cancelled))])
        all.orientation = .vertical; all.edgeInsets = NSEdgeInsets(top: 16, left: 16, bottom: 16, right: 16)
        dialog = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 300, height: 160), styleMask: [.titled], backing: .buffered, defer: false)
        dialog.contentView = all; window.beginSheet(dialog)
    }
    @objc func renamed() { Log.write("renamed", "New name", newName.stringValue); status.stringValue = "Renamed"; window.endSheet(dialog) }
    @objc func cancelled() { Log.write("pressed", "Cancel"); window.endSheet(dialog) }
    @objc func attach() { Log.write("pressed", "Attach…"); Content.attach() }
    @objc func delete() { Log.write("deleted", "Delete everything") }
    @objc func refresh() { Log.write("menu", "Actions > Refresh") }

    func numberOfRows(in _: NSTableView) -> Int { Content.orders.count }
    func tableView(_: NSTableView, viewFor _: NSTableColumn?, row: Int) -> NSView? { NSTextField(labelWithString: Content.orders[row]) }
    func tableViewSelectionDidChange(_: Notification) { Log.write("selected", "Parcels", list.selectedRow < 0 ? NSNull() : Content.orders[list.selectedRow]) }
}

@main enum Main {
    static func main() {
        let app = NSApplication.shared, it = App()
        app.delegate = it; app.setActivationPolicy(.accessory)
        withExtendedLifetime(it) { app.run() }
    }
}
