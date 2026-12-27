// For check.py. `watch` prints each list that opens or closes on the screen: "<microseconds since 1970> open|shut <pid>".
// `app <file>` is an app with one list, which writes down each choice it was given. Two of its options don't do as they say.
import AppKit

setvbuf(stdout, nil, _IOLBF, 0)
if CommandLine.arguments[1] == "watch" {
    var open: Set<Int> = []
    print("watching")
    while true {
        let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
        let now = Set(all.filter { $0["kCGWindowLayer"] as? Int == 101 }.map { $0["kCGWindowOwnerPID"] as! Int }), at = Int(Date().timeIntervalSince1970 * 1e6)
        for p in now.subtracting(open) { print("\(at) open \(p)") }
        for p in open.subtracting(now) { print("\(at) shut \(p)") }
        open = now; usleep(1_000)
    }
}

final class App: NSObject, NSApplicationDelegate {
    let list = NSPopUpButton(), file = CommandLine.arguments[2]; var window: NSWindow!
    func applicationDidFinishLaunching(_: Notification) {
        list.addItems(withTitles: ["Free", "Team", "Enterprise", "Team yearly", "Takes Team", "Takes last", "Delete account"])
        list.setAccessibilityLabel("Plan"); list.target = self; list.action = #selector(chosen); list.autoenablesItems = false
        list.item(withTitle: "Team yearly")!.isEnabled = false
        window = NSWindow(contentRect: NSRect(x: 80, y: 80, width: 320, height: 120), styleMask: [.titled], backing: .buffered, defer: false)
        window.title = "Lists"; window.contentView = NSStackView(views: [list]); window.orderBack(nil)
        try! "".write(toFile: file, atomically: true, encoding: .utf8)
    }
    @objc func chosen() {
        let to = ["Takes Team": "Team", "Takes last": "Delete account"], was = try! String(contentsOfFile: file, encoding: .utf8)
        try! (was + list.titleOfSelectedItem! + "\n").write(toFile: file, atomically: true, encoding: .utf8)
        if let t = to[list.titleOfSelectedItem!] { list.selectItem(withTitle: t) }
    }
}
let app = NSApplication.shared, it = App()
app.delegate = it; app.setActivationPolicy(.accessory); app.run()
