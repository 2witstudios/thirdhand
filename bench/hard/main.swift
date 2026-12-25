// Three jobs that can go wrong, each its own app (named by its bundle) so they can run side by side.
// State is written to a file after every change, so the outcome is checked without the tool under test.
import AppKit

let job = Bundle.main.object(forInfoDictionaryKey: "CFBundleName") as! String, out = CommandLine.arguments[1]
var state: [String: Any] = [:]
func save() { try! JSONSerialization.data(withJSONObject: state, options: .sortedKeys).write(to: URL(fileURLWithPath: out), options: .atomic) }
func label(_ s: String) -> NSTextField { NSTextField(labelWithString: s) }
func field(_ name: String) -> NSTextField { let f = NSTextField(); f.setAccessibilityLabel(name); f.widthAnchor.constraint(equalToConstant: 260).isActive = true; return f }
func column(_ v: [NSView]) -> NSStackView { let s = NSStackView(views: v); s.orientation = .vertical; s.alignment = .leading; s.edgeInsets = NSEdgeInsets(top: 16, left: 16, bottom: 16, right: 16); return s }

final class App: NSObject, NSApplicationDelegate, NSTableViewDataSource, NSTableViewDelegate {
    var window: NSWindow!
    let status = label("Ready")

    func applicationDidFinishLaunching(_: Notification) {
        window = NSWindow(contentRect: NSRect(x: 80, y: 80, width: 560, height: 480), styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
        window.title = job
        switch job {
        case "HandOrders": orders()
        case "HandEntry": entry()
        default: settings()
        }
        window.orderBack(nil); save()
    }

    // MARK: 60 orders, more than fit on screen; customers repeat, so only number and amount tell rows apart.
    struct Order { let id: Int, who: String, amount: Int; var state: String }
    var rows: [Order] = (0..<60).map { i in
        Order(id: 1001 + i, who: ["Ana Silva", "Ben Okoro", "Ana Silva", "Chen Wei", "Dana Fox", "Ana Silvera"][i % 6], amount: 20 + (i * 37) % 180, state: i % 4 == 0 ? "Shipped" : "Pending") }
    let table = NSTableView()
    func orders() {
        for (id, w) in [("Order", 70.0), ("Customer", 160), ("Amount", 80), ("State", 100)] { let c = NSTableColumn(identifier: .init(id)); c.title = id; c.width = w; table.addTableColumn(c) }
        table.dataSource = self; table.delegate = self; table.allowsMultipleSelection = false
        let scroll = NSScrollView(); scroll.documentView = table; scroll.hasVerticalScroller = true
        scroll.heightAnchor.constraint(equalToConstant: 260).isActive = true; scroll.widthAnchor.constraint(equalToConstant: 500).isActive = true
        window.contentView = column([scroll, NSButton(title: "Mark as shipped", target: self, action: #selector(ship)), NSButton(title: "Mark as on hold", target: self, action: #selector(hold)), status])
        record()
    }
    func record() { state["changed"] = rows.enumerated().filter { $1.state != ($0 % 4 == 0 ? "Shipped" : "Pending") }.map { "\($1.id):\($1.state)" }; save() }
    func mark(_ s: String) {
        guard table.selectedRow >= 0 else { status.stringValue = "Select an order first"; return }
        let r = table.selectedRow; rows[r].state = s; table.reloadData(forRowIndexes: [r], columnIndexes: IndexSet(0..<4)); status.stringValue = "Order \(rows[r].id) is now \(s.lowercased())"; record()
    }
    @objc func ship() { mark("Shipped") }
    @objc func hold() { mark("On hold") }
    func numberOfRows(in _: NSTableView) -> Int { rows.count }
    func tableView(_: NSTableView, viewFor c: NSTableColumn?, row: Int) -> NSView? {
        let o = rows[row]; return label(["Order": "#\(o.id)", "Customer": o.who, "Amount": "$\(o.amount)", "State": o.state][c!.identifier.rawValue]!)
    }

    // MARK: one contact at a time; the form clears after each, and one address is refused, a little late.
    let name = field("Name"), email = field("Email"), team = NSPopUpButton()
    var saved: [String] = []
    func entry() {
        team.addItems(withTitles: ["Choose…", "Sales", "Support", "Engineering"]); team.setAccessibilityLabel("Team")
        window.contentView = column([label("Name"), name, label("Email"), email, label("Team"), team, NSButton(title: "Add contact", target: self, action: #selector(add)), status]); state["contacts"] = saved
    }
    @objc func add() {
        status.stringValue = "Adding…"
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) { [self] in
            guard !name.stringValue.isEmpty, email.stringValue.contains("@"), team.indexOfSelectedItem > 0 else { status.stringValue = "Fill in every field"; return }
            guard email.stringValue != "sam@example.com" else { status.stringValue = "sam@example.com is taken. Use sam.reed@example.com for Sam Reed"; return }
            saved.append("\(name.stringValue)|\(email.stringValue)|\(team.titleOfSelectedItem!)"); state["contacts"] = saved; save()
            status.stringValue = "Added \(name.stringValue) (\(saved.count) so far)"; name.stringValue = ""; email.stringValue = ""; team.selectItem(at: 0)
        }
    }

    // MARK: settings over three tabs: a slider, a stepper, radio buttons, a disclosure, and two switches with the same name.
    let volume = NSSlider(value: 50, minValue: 0, maxValue: 100, target: nil, action: nil), copies = NSStepper(), copiesText = label("Backups to keep: 3")
    let extra = NSButton(checkboxWithTitle: "Verify after backup", target: nil, action: nil)
    func settings() {
        state = ["volume": 50, "backups": 3, "theme": "Light", "mailSound": false, "chatSound": false, "verify": false, "applied": false]
        volume.setAccessibilityLabel("Alert volume"); copies.setAccessibilityLabel("Backups to keep"); copies.minValue = 1; copies.maxValue = 20; copies.integerValue = 3
        let radios = ["Light", "Dark", "Automatic"].map { NSButton(radioButtonWithTitle: $0, target: self, action: #selector(theme(_:))) }; radios[0].state = .on
        let mail = NSButton(checkboxWithTitle: "Play a sound", target: self, action: #selector(sound(_:))), chat = NSButton(checkboxWithTitle: "Play a sound", target: self, action: #selector(sound(_:))); mail.tag = 1
        for c in [volume, copies, extra] as [NSControl] { c.target = self; c.action = #selector(changed) }
        volume.widthAnchor.constraint(equalToConstant: 240).isActive = true
        let more = NSButton(title: "Advanced", target: self, action: #selector(show(_:))); more.setButtonType(.pushOnPushOff); more.bezelStyle = .disclosure; more.title = ""; more.setAccessibilityLabel("Advanced"); extra.isHidden = true
        let tabs = NSTabView(); tabs.widthAnchor.constraint(equalToConstant: 500).isActive = true; tabs.heightAnchor.constraint(equalToConstant: 320).isActive = true
        for (t, v) in [("General", [label("Theme")] + radios), ("Sounds", [label("Mail"), mail, label("Chat"), chat, label("Alert volume"), volume]), ("Backup", [copiesText, copies, label("Advanced"), more, extra])] as [(String, [NSView])] {
            let i = NSTabViewItem(identifier: t); i.label = t; i.view = column(v); tabs.addTabViewItem(i)
        }
        window.contentView = column([tabs, NSButton(title: "Apply", target: self, action: #selector(apply)), status])
    }
    @objc func theme(_ b: NSButton) { state["theme"] = b.title; dirty() }
    @objc func sound(_ b: NSButton) { state[b.tag == 1 ? "mailSound" : "chatSound"] = b.state == .on; dirty() }
    @objc func changed() { state["volume"] = Int(volume.doubleValue.rounded()); state["backups"] = copies.integerValue; state["verify"] = extra.state == .on; copiesText.stringValue = "Backups to keep: \(copies.integerValue)"; dirty() }
    @objc func show(_ b: NSButton) { extra.isHidden = b.state != .on }
    func dirty() { state["applied"] = false; status.stringValue = "Not applied"; save() }
    @objc func apply() { state["applied"] = true; status.stringValue = "Applied"; save() }
}
let a = NSApplication.shared, d = App()
a.delegate = d; a.setActivationPolicy(.accessory); a.run()
