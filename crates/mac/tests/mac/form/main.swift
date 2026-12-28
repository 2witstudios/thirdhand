// The form the contract tests work on, in AppKit: `Contract <file>` shows it behind whatever is in front and
// writes down there what it is told. `Someone <file> front` is the app that someone else is using.
import AppKit
import SwiftUI

let args = CommandLine.arguments
/// `Slow` is started by the hands, so it is told nothing. It takes long, and the test brings it forward twice before it has finished.
let slow = args.count < 2
let book = slow ? "/dev/null" : args[1]
let someone = args.count > 2 && args[2] == "front"

/// Written at once and in one piece: the tests read it while the form runs, and may end it at any time.
func told(_ line: String) {
    let file = open(book, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0o644)
    let bytes = Array((line.replacingOccurrences(of: "\n", with: "⏎") + "\n").utf8)
    precondition(file >= 0 && write(file, bytes, bytes.count) == bytes.count, "the book can't be written")
    close(file)
}

final class Form: NSObject, NSApplicationDelegate, NSTextFieldDelegate, NSMenuItemValidation, NSTableViewDataSource,
    NSTableViewDelegate
{
    let window = NSWindow(
        contentRect: NSRect(x: 120, y: 120, width: 360, height: 420), styleMask: [.titled, .closable], backing: .buffered,
        defer: false)
    let second = NSWindow(
        contentRect: NSRect(x: 200, y: 200, width: 300, height: 200), styleMask: [.titled], backing: .buffered, defer: false)
    /// Made as it is first needed, as apps do.
    lazy var dialog = NSPanel(
        contentRect: NSRect(x: 260, y: 260, width: 240, height: 90), styleMask: [.titled], backing: .buffered, defer: false)
    let asked = DispatchSource.makeSignalSource(signal: SIGUSR1, queue: .main)
    let draws = DispatchSource.makeSignalSource(signal: SIGINFO, queue: .main)
    let whole = DispatchSource.makeSignalSource(signal: SIGUSR2, queue: .main)
    let news = NSButton(checkboxWithTitle: "News", target: nil, action: nil)
    let plan = NSPopUpButton()
    /// Three whose lists come up late, as in an app that is busy, and one that doesn't. Slow takes its time to shut. After Stands
    /// something stays on the screen as an open list does, for 14 s, and after Kept for 0.5 s, and then the form keeps it out of sight.
    lazy var late = [("Quick", 0.0), ("Late", 0.3), ("Later", 0.8), ("Latest", 2.2), ("Slow", 0.0), ("Stands", 0.0), ("Kept", 0.0)].map { name, after in
        let list = NSPopUpButton()
        if name == "Slow" { list.menu = SlowMenu() }
        list.addItems(withTitles: ["Free", "Team", "Business"])
        list.setAccessibilityLabel(name)
        list.target = self
        list.action = #selector(lateChosen)
        NotificationCenter.default.addObserver(forName: NSPopUpButton.willPopUpNotification, object: list, queue: nil) { [self] _ in
            told("menu asked \(name)")
            if name == "Stands" { stand(14, keeps: false) }
            if name == "Kept" { stand(0.5, keeps: true) }
            Thread.sleep(forTimeInterval: after)
        }
        for (name, what) in [(NSMenu.didBeginTrackingNotification, "begins"), (NSMenu.didEndTrackingNotification, "ends")] {
            NotificationCenter.default.addObserver(forName: name, object: list.menu, queue: nil) { _ in
                told("menu \(what), app active: \(NSApp.isActive)")
            }
        }
        return list
    }
    var kept: [NSPanel] = []
    /// To the window server it is an open menu of this app's, whatever anybody tells it, and belongs to the form's desktop.
    func stand(_ time: TimeInterval, keeps: Bool) {
        let still = NSPanel(
            contentRect: NSRect(x: 480, y: 560, width: 80, height: 40), styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered, defer: false)
        still.isReleasedWhenClosed = false
        still.level = .popUpMenu
        still.collectionBehavior = .managed
        still.orderFrontRegardless()
        let ends = Timer(timeInterval: time, repeats: false) { [self] _ in
            // One that is only out of sight stays on the window server's whole list (docs/mac.md), as long as the form has it.
            if keeps { kept.append(still); still.orderOut(nil) } else { still.close() }
            told(keeps ? "menu kept" : "menu stands no longer")
        }
        RunLoop.main.add(ends, forMode: .common)
    }
    let volume = NSSlider(value: 50, minValue: 0, maxValue: 100, target: nil, action: nil)
    let popover = NSPopover()
    let people = NSWindow(
        contentRect: NSRect(x: 520, y: 200, width: 320, height: 300), styleMask: [.titled], backing: .buffered, defer: false)
    let table = NSTableView()
    var names = ["Anna", "Bob"] + (3...60).map { "Guest \($0)" }
    var files = false
    let ready = NSTextField(labelWithString: "Ready")
    let titled = DispatchSource.makeSignalSource(signal: SIGWINCH, queue: .main)
    let drawn = Page()

    func applicationWillFinishLaunching(_: Notification) {
        guard slow else { return }
        // Beside all the others, so that it can be clicked while they are in front.
        window.setFrame(NSRect(x: 860, y: 120, width: 160, height: 160), display: false)
        window.orderBack(nil)
        RunLoop.current.run(until: Date(timeIntervalSinceNow: 8))
    }
    func applicationDidFinishLaunching(_: Notification) {
        window.title = someone ? "Someone" : "Contract"
        if someone { window.contentView = NSHostingView(rootView: People()) } else if !slow { fill() }
        bar()
        if someone {
            window.makeKeyAndOrderFront(nil)
            NSApp.activate(ignoringOtherApps: true)
        } else {
            window.orderBack(nil)
        }
        offersSecond()
        offersWhole()
        offersKeys()
        NSEvent.addLocalMonitorForEvents(matching: .leftMouseDown) { told("click"); return $0 }
        // The letter A, and not the Escape that shuts a list.
        NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [self] in
            if $0.keyCode == 0 { told("a letter") }
            if drawn.window != nil { told("KEY \($0.keyCode)") }
            if $0.keyCode == 53 {
                // A key that macOS has from the hardware, or one that the hands made.
                let theirs = $0.cgEvent?.getIntegerValueField(.eventSourceStateID) == Int64(CGEventSourceStateID.hidSystemState.rawValue)
                told("menu gone, Escape in the form, \(theirs ? "theirs" : "ours")")
            }
            return $0
        }
        // Up, and which process it is: whoever opened it through the system isn't told.
        try? "\(getpid())".write(toFile: book + ".pid", atomically: true, encoding: .utf8)
    }

    /// Asked by a signal, it opens another window under its own, and from then on writes down which one has the keys.
    func offersSecond() {
        signal(SIGUSR1, SIG_IGN)
        asked.setEventHandler { [self] in
            second.title = "Second"
            second.contentView = NSTextField(string: "")
            second.orderFront(nil)
            if someone {
                window.makeKeyAndOrderFront(nil)
            } else {
                // The person is in the form's own second window, and we work in its first.
                second.styleMask.insert([.resizable, .miniaturizable])
                second.collectionBehavior = .fullScreenPrimary
                NSApp.activate(ignoringOtherApps: true)
                second.setFrameOrigin(NSPoint(x: 620, y: 200))
                second.makeKeyAndOrderFront(nil)
                second.makeFirstResponder(second.contentView)
                NSEvent.addLocalMonitorForEvents(matching: .keyDown) {
                    told("key \($0.keyCode) in \($0.window?.title ?? "none")")
                    return $0
                }
            }
            NotificationCenter.default.addObserver(forName: NSWindow.didBecomeKeyNotification, object: nil, queue: nil) {
                told("keys to \(($0.object as? NSWindow)?.title ?? "?")")
            }
            told("two windows")
        }
        asked.resume()
    }

    /// Asked by a signal, its window goes to a desktop of its own, as large as the screen.
    func offersWhole() {
        signal(SIGUSR2, SIG_IGN)
        whole.setEventHandler { [self] in
            window.styleMask.insert(.resizable)
            window.collectionBehavior = .fullScreenPrimary
            window.toggleFullScreen(nil)
        }
        whole.resume()
        NotificationCenter.default.addObserver(forName: NSWindow.didEnterFullScreenNotification, object: window, queue: nil) { _ in
            told("full screen")
        }
    }

    /// Asked by a signal, its window shows something else by its title, as when another document came into it.
    func offersTitle() {
        signal(SIGWINCH, SIG_IGN)
        titled.setEventHandler { [self] in
            window.title = "Contract, another"
            told("another title")
        }
        titled.resume()
    }

    /// Asked by a signal, its window becomes a view that takes keys and that nobody is told of, as in an app that draws its text itself.
    /// Asked again, the app names nothing at all that has the cursor.
    func offersKeys() {
        signal(SIGINFO, SIG_IGN)
        draws.setEventHandler { [self] in
            app.silent = drawn.window != nil
            window.contentView = drawn
            window.makeFirstResponder(drawn)
            told("takes keys")
        }
        draws.resume()
        offersTitle()
    }

    func fill() {
        let name = NSTextField(), secret = NSSecureTextField()
        name.setAccessibilityLabel("Name")
        name.delegate = self
        secret.setAccessibilityLabel("Secret")
        secret.stringValue = "hunter2"
        secret.delegate = self
        news.target = self
        news.action = #selector(newsChanged)
        plan.addItems(withTitles: ["Free", "Team"])
        plan.setAccessibilityLabel("Plan")
        plan.target = self
        plan.action = #selector(planChosen)
        volume.setAccessibilityLabel("Volume")
        volume.target = self
        volume.action = #selector(volumeSet)
        // It takes the cursor and no text.
        let fixed = NSTextField(string: "Fixed text")
        fixed.isEditable = false
        fixed.isSelectable = true
        fixed.setAccessibilityLabel("Fixed")
        let off = button("Off", #selector(offPressed))
        off.isEnabled = false
        let cancel = button("Cancel", #selector(cancelled))
        cancel.keyEquivalent = "\u{1b}"
        let all = NSStackView(views: [
            name, news, NSStackView(views: [plan] + late), volume, secret, NSStackView(views: [button("Go", #selector(go)), cancel]), off, button("Before", #selector(before)),
            button("Nap", #selector(nap)), ready, fixed, NSStackView(views: [button("Shut", #selector(shut)), asks("Ask", 0), asks("Soon", 0.3), asks("Tardy", 2.5), asks("Sheet", 2.5)]),
            button("Move", #selector(move)), button("Rise", #selector(rise)), button("People", #selector(showPeople)),
        ])
        all.orientation = .vertical
        all.alignment = .leading
        all.edgeInsets = NSEdgeInsets(top: 16, left: 16, bottom: 16, right: 16)
        for wide in [name, secret, volume] { wide.widthAnchor.constraint(equalToConstant: 220).isActive = true }
        if book.hasSuffix("/11.txt") { all.addArrangedSubview(tab()) }
        window.contentView = all
    }

    /// Asks so long after the press, in a dialog of its own or in a sheet: for a new name, or only whether. Return answers it.
    func asks(_ title: String, _ after: Double) -> NSButton {
        let asks = button(title, #selector(ask))
        asks.tag = Int(after * 1000)
        return asks
    }
    @objc func ask(_ sender: NSButton) {
        let sheet = sender.title == "Sheet"
        told("Asked")
        DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(sender.tag)) { [self] in
            let done = button("Rename", #selector(renamed))
            done.keyEquivalent = "\r"
            let named = ["Ask", "Sheet"].contains(sender.title)
            dialog.contentView = NSStackView(views: named ? [NSTextField(string: "New name"), done] : [done, tab()])
            dialog.title = "Rename it"
            if sheet { window.beginSheet(dialog) } else { dialog.makeKeyAndOrderFront(nil) }
            told("asks")
        }
    }
    /// What says that it is a tab, as a browser's do, with a button inside that closes nothing.
    func tab() -> NSView {
        let tab = NSStackView(views: [button("Mute", #selector(muted))])
        tab.setAccessibilityElement(true)
        tab.setAccessibilityRole(.radioButton)
        tab.setAccessibilitySubrole(.tabButtonSubrole)
        tab.setAccessibilityLabel("Tune")
        return tab
    }
    @objc func muted() { told("Muted") }
    /// The person asks for it by a key.
    @objc func askNow() { ask(asks("Sheet", 0)) }
    @objc func askApart() { ask(asks("Soon", 0)) }
    @objc func minimise() {
        NSApp.keyWindow?.styleMask.insert(.miniaturizable)
        NSApp.keyWindow?.miniaturize(nil)
        told("minimised")
    }
    @objc func renamed() {
        told("Renamed")
        if let above = dialog.sheetParent { above.endSheet(dialog) } else { dialog.orderOut(nil) }
    }

    @objc func showPeople() {
        let scroll = NSScrollView()
        table.addTableColumn(NSTableColumn(identifier: .init("name")))
        table.rowHeight = 30
        table.dataSource = self
        table.delegate = self
        scroll.documentView = table
        let all = NSStackView(views: [
            button("Swap", #selector(swap)), button("Page", #selector(page)), button("Files", #selector(asFiles)), scroll,
        ])
        all.orientation = .vertical
        people.title = "People"
        people.contentView = all
        people.order(.above, relativeTo: window.windowNumber)
        told("People")
    }
    func numberOfRows(in _: NSTableView) -> Int { names.count }
    func tableView(_: NSTableView, viewFor _: NSTableColumn?, row: Int) -> NSView? {
        let id = NSUserInterfaceItemIdentifier(files ? "file" : "person")
        let view = table.makeView(withIdentifier: id, owner: nil) as? Row ?? {
            let new = Row()
            new.identifier = id
            new.addArrangedSubview(files ? new.open : new.name)
            new.addArrangedSubview(button("Remove", #selector(remove)))
            return new
        }()
        view.says(names[row])
        return view
    }
    @objc func remove(_ sender: NSButton) { told("Remove \(names[table.row(for: sender)])") }
    /// The first two change places, and their buttons stay the same ones.
    @objc func swap() {
        names.swapAt(0, 1)
        for row in 0..<2 { (table.view(atColumn: 0, row: row, makeIfNecessary: true) as? Row)?.says(names[row]) }
        told("Swap")
    }
    /// The same rows from the top, each name a button now.
    @objc func asFiles() {
        files = true
        table.reloadData()
        table.scrollRowToVisible(0)
        told("Files")
    }
    @objc func page() {
        table.scrollRowToVisible(40)
        told("Page")
    }

    func button(_ title: String, _ action: Selector) -> NSButton { NSButton(title: title, target: self, action: action) }

    func bar() {
        let bar = NSMenu(), file = NSMenu(title: "File"), export = NSMenu(title: "Export")
        export.addItem(withTitle: "As text", action: #selector(exported), keyEquivalent: "").target = self
        file.addItem(withTitle: "Save", action: #selector(save), keyEquivalent: "s").target = self
        file.addItem(withTitle: "Shut it", action: #selector(shutIt), keyEquivalent: "w").target = self
        file.addItem(withTitle: "Rename", action: #selector(askNow), keyEquivalent: "r").target = self
        file.addItem(withTitle: "Rename apart", action: #selector(askApart), keyEquivalent: "d").target = self
        file.addItem(withTitle: "Minimise", action: #selector(minimise), keyEquivalent: "m").target = self
        file.addItem(withTitle: "Export", action: nil, keyEquivalent: "").submenu = export
        let own = NSMenu(title: window.title)
        if !someone {
            own.addItem(withTitle: "Quit Contract", action: #selector(quitInFront), keyEquivalent: "q").target = self
            file.addItem(withTitle: "Quit", action: #selector(quits), keyEquivalent: "").target = self
        }
        for menu in [own, file] {
            let item = NSMenuItem(title: menu.title, action: nil, keyEquivalent: "")
            item.submenu = menu
            bar.addItem(item)
        }
        NSApp.mainMenu = bar
    }

    func validateMenuItem(_ item: NSMenuItem) -> Bool {
        ![#selector(save), #selector(quitInFront)].contains(item.action) || NSApp.isActive
    }

    func controlTextDidChange(_ n: Notification) {
        if n.object is NSSecureTextField { return told("Secret changed") }
        told("Name=\((n.object as? NSTextField)?.stringValue ?? "?")")
    }
    @objc func newsChanged() { told(news.state == .on ? "News=on" : "News=off") }
    @objc func planChosen() { told("Plan=\(plan.titleOfSelectedItem ?? "?")") }
    @objc func lateChosen(_ list: NSPopUpButton) { told("\(list.accessibilityLabel() ?? "?")=\(list.titleOfSelectedItem ?? "?")") }
    @objc func volumeSet() { told("Volume=\(volume.integerValue)") }
    @objc func offPressed() { told("Off") }
    @objc func save() { told("Save") }
    @objc func shutIt() {
        NSApp.keyWindow?.close()
        told("closed")
    }
    @objc func exported() { told("Export") }
    @objc func go() {
        told("Go")
        ready.stringValue = "Went"
    }
    @objc func before(_ sender: NSButton) {
        told("Before")
        sender.title = "After"
    }
    /// Shows a popover, as a mail app does to ask where something goes.
    @objc func move(_ sender: NSButton) {
        let inside = NSViewController()
        inside.view = NSStackView(views: [NSTextField(labelWithString: "Move to"), button("Trash", #selector(go))])
        popover.contentViewController = inside
        popover.behavior = .applicationDefined
        popover.show(relativeTo: sender.bounds, of: sender, preferredEdge: .maxX)
        told("Move")
    }
    /// Comes forward though nobody asked it to, as some apps do when something is ready.
    @objc func rise() {
        told("Rise")
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { NSApp.activate(ignoringOtherApps: true) }
    }
    /// Its window is gone before anyone can be told that this was done.
    @objc func shut() {
        told("Shut")
        window.close()
    }
    @objc func nap() {
        told("Nap")
        Thread.sleep(forTimeInterval: 2)
    }
}

// An app can take long to end once it has quit.
atexit { usleep(300_000) }
let app = Names.shared as! Names
let form = Form()
app.delegate = form
app.setActivationPolicy(.regular)
app.run()
