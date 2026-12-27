// For hosted machines: opens a list in an app it brings forward, shuts it, and asks what can be read and pressed then.
//   lists app <book>   a window with one list; writes down what is chosen
//   lists              the questions
import AppKit
import ApplicationServices

setvbuf(stdout, nil, _IOLBF, 0)
if CommandLine.arguments.count > 2 {
    final class One: NSObject {
        let window = NSWindow(contentRect: NSRect(x: 200, y: 200, width: 300, height: 120), styleMask: [.titled], backing: .buffered, defer: false)
        let list = NSPopUpButton(frame: NSRect(x: 20, y: 40, width: 200, height: 30))
        let book = CommandLine.arguments[2]
        func show() {
            list.addItems(withTitles: ["Free", "Team", "Firm"]); list.target = self; list.action = #selector(chosen)
            window.contentView!.addSubview(list); window.makeKeyAndOrderFront(nil)
        }
        @objc func chosen() {
            let h = FileHandle(forWritingAtPath: book)!; h.seekToEndOfFile(); h.write((list.titleOfSelectedItem! + "\n").data(using: .utf8)!); h.closeFile()
        }
    }
    let app = NSApplication.shared, one = One()
    app.setActivationPolicy(.regular); one.show(); app.activate(ignoringOtherApps: true); app.run()
}
let zero = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
func say(_ s: String) { print(String(format: "%8.0f  ", Double(clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - zero) / 1e6) + s) }
func get(_ e: AXUIElement, _ n: String) -> AnyObject? { var v: AnyObject?; return AXUIElementCopyAttributeValue(e, n as CFString, &v) == .success ? v : nil }
func inside(_ e: AXUIElement) -> [AXUIElement] { (get(e, "AXChildren") as? [AXUIElement]) ?? [] }
func first(_ e: AXUIElement, _ role: String) -> AXUIElement? {
    if get(e, "AXRole") as? String == role { return e }
    for c in inside(e) { if let f = first(c, role) { return f } }
    return nil
}
func items(_ list: AXUIElement) -> [AXUIElement] { inside(list).first.map(inside) ?? [] }
func names(_ i: [AXUIElement]) -> String { "[" + i.map { (get($0, "AXTitle") as? String) ?? "-" }.joined(separator: ",") + "]" }
func isOpen(_ pid: pid_t) -> Bool {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    return all.contains { ($0[kCGWindowOwnerPID as String] as? pid_t) == pid && ($0[kCGWindowLayer as String] as? Int ?? 0) >= 101 }
}
/// `before`: whether the shut list is asked for its items just before it opens, as thirdhand does.
func round(_ n: Int, before: Bool) {
    let book = "/tmp/lists-\(n).txt"
    FileManager.default.createFile(atPath: book, contents: nil)
    let p = Process(); p.executableURL = URL(fileURLWithPath: CommandLine.arguments[0]); p.arguments = ["app", book]; try! p.run()
    defer { p.terminate() }
    let app = AXUIElementCreateApplication(p.processIdentifier)
    var found: AXUIElement?
    for _ in 0..<100 { usleep(50_000); if let w = get(app, "AXWindows") as? [AXUIElement], let f = w.first.flatMap({ first($0, "AXPopUpButton") }) { found = f; break } }
    guard let list = found else { say("no list"); return }
    usleep(1_300_000)
    say("== round \(n), asked before: \(before)")
    if before { say("before it was ever open: inside \(inside(list).count), items \(names(items(list)))") }
    let done = DispatchSemaphore(value: 0)
    Thread.detachNewThread { let e = AXUIElementPerformAction(list, "AXPress" as CFString); say("the press answered \(e.rawValue)"); done.signal() }
    var held: [AXUIElement] = []
    for _ in 0..<200 { held = items(list); if held.count == 3, names(held).contains("Team") { break }; usleep(5000) }
    say("open: \(names(held)), on screen \(isOpen(p.processIdentifier))")
    if let m = inside(list).first { AXUIElementPerformAction(m, "AXCancel" as CFString) }
    for _ in 0..<200 where isOpen(p.processIdentifier) { usleep(5000) }
    _ = done.wait(timeout: .now() + 2)
    say("shut: on screen \(isOpen(p.processIdentifier))")
    let shut = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
    var last = ""
    while clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - shut < 2_500_000_000 {
        let menu = inside(list).first.map { (get($0, "AXRole") as? String) ?? "?" } ?? "nothing"
        let now = "inside \(menu), items \(names(items(list))), those held \(names(held))"
        if now != last { say("  \((clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - shut) / 1_000_000) ms after: \(now)"); last = now }
        usleep(20_000)
    }
    func press(_ what: String, _ i: AXUIElement?) {
        guard let i else { say("\(what): there is none"); return }
        let e = AXUIElementPerformAction(i, "AXPress" as CFString); usleep(300_000)
        let told = (try? String(contentsOfFile: book, encoding: .utf8)) ?? ""
        say("\(what): answered \(e.rawValue), shows \(get(list, "AXValue") as? String ?? "-"), told \(told.split(separator: "\n"))")
    }
    if held.count == 3 { press("the held Team pressed", held[1]) }
    let now = items(list)
    press("Firm found anew and pressed", now.count == 3 ? now[2] : nil)
}
say("trusted: \(AXIsProcessTrusted())")
for n in 0..<6 { round(n, before: n % 2 == 0) }
