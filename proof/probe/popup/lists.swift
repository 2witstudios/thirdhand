// A small app whose lists change when it is told to on stdin, and which prints what it was given, a line for each.
//   show | close | new | add | remove | rename | reorder | rebuild | disable | stale (the list is made again as it opens) | reset
import AppKit
import SwiftUI

final class Plans: ObservableObject {
    @Published var names = ["Free", "Team", "Enterprise"]
    @Published var chosen = "Free" { didSet { print("chosen \(chosen)") } }
    @Published var disabled = false
}
struct PlanPicker: View {
    @ObservedObject var plans: Plans
    var body: some View { Picker("Plan", selection: $plans.chosen) { ForEach(plans.names, id: \.self) { n in Text(n).tag(n).disabled(plans.disabled && n == "Team") } }.pickerStyle(.menu).padding() }
}

final class Lists: NSObject, NSApplicationDelegate, NSMenuDelegate {
    let swiftUI: Bool; var plans = Plans(), window: NSWindow!, popup: NSPopUpButton!, stale = false, restless: Timer?
    init(_ s: Bool) { swiftUI = s }

    func applicationDidFinishLaunching(_: Notification) {
        setvbuf(stdout, nil, _IOLBF, 0)
        let bar = NSMenu(), app = NSMenuItem(), mail = NSMenuItem(); bar.addItem(app); app.submenu = NSMenu(title: "Lists"); app.submenu!.addItem(withTitle: "About", action: nil, keyEquivalent: "")
        bar.addItem(mail); mail.submenu = things("Mail"); NSApp.mainMenu = bar
        make(); print("pid \(getpid())")
        Thread.detachNewThread { while let l = readLine() { DispatchQueue.main.async { self.told(l) } }; exit(0) }
    }
    func things(_ title: String) -> NSMenu {
        let m = NSMenu(title: title); for t in ["Archive", "Flag"] { m.addItem(withTitle: t, action: #selector(did), keyEquivalent: "").target = self }; return m
    }
    @objc func did(_ i: NSMenuItem) { print("chosen \(i.title)") }

    func make() {
        window?.orderOut(nil)
        window = NSWindow(contentRect: NSRect(x: 120, y: 330, width: 340, height: 160), styleMask: [.titled, .closable], backing: .buffered, defer: false)
        window.title = "Lists"; window.isReleasedWhenClosed = false
        if swiftUI { plans = Plans(); window.contentView = NSHostingView(rootView: PlanPicker(plans: plans)) } else {
            popup = NSPopUpButton(frame: NSRect(x: 20, y: 100, width: 200, height: 26)); popup.target = self; popup.action = #selector(picked); popup.setAccessibilityLabel("Plan")
            popup.autoenablesItems = false; popup.menu!.delegate = self; popup.addItems(withTitles: ["Free", "Team", "Enterprise"]); window.contentView!.addSubview(popup)
            let box = NSButton(title: "Message", target: nil, action: nil); box.frame = NSRect(x: 20, y: 40, width: 200, height: 30); box.menu = things("Message"); window.contentView!.addSubview(box)
        }
        window.orderBack(nil)
    }
    @objc func picked() { print("chosen \(popup.titleOfSelectedItem ?? "nothing")") }
    func menuNeedsUpdate(_ m: NSMenu) { if stale { set(["Free", "Crew", "Enterprise"]) } }
    func set(_ names: [String]) { popup.removeAllItems(); popup.addItems(withTitles: names) }

    func told(_ line: String) {
        switch line {
        case "show": window.orderBack(nil)
        case "close": window.close()
        case "new", "reset": stale = false; restless?.invalidate(); make()
        case "add": if swiftUI { plans.names.insert("Starter", at: 1) } else { popup.insertItem(withTitle: "Starter", at: 1) }
        case "remove": if swiftUI { plans.names.removeAll { $0 == "Team" } } else { popup.removeItem(withTitle: "Team") }
        case "rename": if swiftUI { plans.names[1] = "Crew" } else { popup.item(at: 1)!.title = "Crew" }
        case "reorder": if swiftUI { plans.names = ["Enterprise", "Team", "Free"].reversed().shuffled(by: [1, 2, 0]) } else { let i = popup.item(at: 1)!; popup.menu!.removeItem(i); popup.menu!.insertItem(i, at: 0) }
        case "rebuild": if swiftUI { plans.names = []; DispatchQueue.main.async { self.plans.names = ["Free", "Enterprise", "Team"] } } else { set(["Free", "Enterprise", "Team"]) }
        case "disable": if swiftUI { plans.disabled = true } else { popup.item(at: 1)!.isEnabled = false }
        case "stale": stale = true
        case "twice": if swiftUI { plans.names.append("Team") } else { popup.menu!.addItem(withTitle: "Team", action: nil, keyEquivalent: "") }
        case "restless": restless = Timer.scheduledTimer(withTimeInterval: 0.005, repeats: true) { _ in
            if self.swiftUI { self.plans.names = self.plans.names.shuffled(by: [1, 2, 0]) } else { let i = self.popup.menu!.item(at: 0)!; self.popup.menu!.removeItem(i); self.popup.menu!.addItem(i) } }
        default: break
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { print("done \(line)") }
    }
}
extension Array { func shuffled(by order: [Int]) -> [Element] { order.map { self[$0] } } }
func lists(_ kind: String) { let app = NSApplication.shared, it = Lists(kind == "swiftui"); app.delegate = it; app.setActivationPolicy(.regular); app.run() }
