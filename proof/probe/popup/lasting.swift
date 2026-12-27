// How long an item that was seen once can be pressed while its menu is shut, and what a press does after the list has changed.
import AppKit

final class Told {
    let process = Process(), input = Pipe(), output = Pipe(), lock = NSLock(); var lines: [String] = []
    init(_ kind: String) {
        let page = ["web", "electron"].contains(kind)
        process.executableURL = URL(fileURLWithPath: page ? "/usr/bin/env" : CommandLine.arguments[0]); process.arguments = page ? ["python3", "proof/probe/lists_page.py", kind] : ["lists", kind, "-NSTreatUnknownArgumentsAsOpen", "NO"]
        process.standardInput = input; process.standardOutput = output
        output.fileHandleForReading.readabilityHandler = { h in
            guard let s = String(data: h.availableData, encoding: .utf8) else { return }; self.lock.lock(); self.lines += s.split(separator: "\n").map(String.init); self.lock.unlock()
        }
        try! process.run()
        _ = until(20) { self.seen().contains { $0.hasPrefix("pid ") } }
    }
    var pid: pid_t { seen().first { $0.hasPrefix("pid ") }.flatMap { pid_t($0.dropFirst(4)) } ?? 0 }
    func seen() -> [String] { lock.lock(); defer { lock.unlock() }; return lines }
    func tell(_ l: String) { let n = seen().count; input.fileHandleForWriting.write((l + "\n").data(using: .utf8)!); _ = until(3) { self.seen().dropFirst(n).contains("done \(l)") } }
    func chosen(after n: Int) -> [String] { seen().dropFirst(n).filter { $0.hasPrefix("chosen ") }.map { String($0.dropFirst(7)) } }
    func end() { output.fileHandleForReading.readabilityHandler = nil; try? input.fileHandleForWriting.close(); process.waitUntilExit() }
}

/// One press while the menu is shut. `careful` presses only an item that still has the name.
func pressShut(_ told: Told, _ item: AXUIElement?, _ name: String, _ shown: () -> String, careful: Bool) -> [String: Any] {
    guard let item else { return ["result": "none", "why": "never listed"] }
    let reads = str(item, "AXTitle"); if careful, reads != name { return ["result": "none", "why": "now it reads “\(reads)”"] }
    let n = told.seen().count, over = above(told.pid).count, answer = press(item); var menuSeen = false
    _ = until(0.6, 5000) { menuSeen = menuSeen || menuShown(told.pid); return !told.chosen(after: n).isEmpty }; usleep(50_000)
    let got = told.chosen(after: n)
    return ["result": got == [name] ? "right" : got.isEmpty ? "none" : "wrong", "read": reads, "answer": answer, "the app got": got, "shows": shown(), "menu seen": menuSeen, "raised": above(told.pid).count < over]
}

/// The place is looked for by name among all that were seen, as we would do it, while the app keeps moving things.
func race(_ app: Told, _ p: AXUIElement, _ times: Int) -> [String: Int] {
    var counts: [String: Int] = ["shown after differs, so noticed": 0]
    for i in 0..<times {
        let name = ["Team", "Enterprise", "Free"].filter { $0 != str(p, "AXValue") }[i % 2]
        guard let item = remembered.values.first(where: { str($0, "AXTitle") == name }) else { counts["not found", default: 0] += 1; continue }
        let r = pressShut(app, item, name, { str(p, "AXValue") }, careful: true)
        counts[r["result"] as! String, default: 0] += 1
        if r["result"] as! String == "wrong", r["shows"] as! String != name { counts["shown after differs, so noticed"]! += 1 }
    }
    return counts
}

func lasting(_ kind: String) {
    var app = Told(kind), p = popup(app.pid)
    let shown = { str(p, "AXValue") }
    func fresh() { app.tell("reset"); usleep(200_000); p = popup(app.pid); remembered = [:]; remember(app.pid, p) }
    func report(_ name: String, _ all: [[String: Any]]) {
        var counts: [String: Int] = [:]; for r in all { counts[r["result"] as! String, default: 0] += 1 }
        say(["case": name, "counts": counts, "last": all.last!])
    }
    // The list stays as it was.
    fresh(); report("ten choices in a row", (0..<10).map { i in let o = ["Team", "Enterprise", "Free"][i % 3]; return pressShut(app, remembered[o], o, shown, careful: true) })
    fresh(); report("the item already chosen", [pressShut(app, remembered["Free"], "Free", shown, careful: true)])
    let since: [(String, () -> Void)] = [
        ("20 s later", { usleep(20_000_000) }), ("the window closed and opened again", { app.tell("close"); usleep(300_000); app.tell("show") }),
        ("while the window is closed", { app.tell("close"); usleep(300_000) }), ("a new window in place of the old", { app.tell("new"); usleep(300_000) }),
        ("it was in the front and went back", {
            let theirs = front(); for who in [app.pid, theirs] { AXUIElementSetAttributeValue(AXUIElementCreateApplication(who), "AXFrontmost" as CFString, kCFBooleanTrue); _ = until(1) { front() == who }; usleep(300_000) } })]
    for (name, happens) in since { fresh(); happens(); report(name, [pressShut(app, remembered["Team"], "Team", shown, careful: true), pressShut(app, remembered["Enterprise"], "Enterprise", shown, careful: true)]) }
    fresh(); app.input.fileHandleForWriting.write("restless\n".data(using: .utf8)!); usleep(200_000)
    say(["case": "a list in a new order every 5 ms", "counts": race(app, p, 40)]); app.tell("reset")
    for change in ["add", "remove", "rename", "reorder", "rebuild"] {
        report("\(change), the place looked for by name", (0..<5).map { _ in fresh(); app.tell(change); return pressShut(app, remembered.values.first { str($0, "AXTitle") == "Enterprise" }, "Enterprise", shown, careful: true) })
    }
    // The list changes between the look and the press.
    for change in ["add", "remove", "rename", "reorder", "rebuild", "disable", "stale"] where !(change == "stale" && kind == "swiftui") {
        for careful in [true, false] {
            report("\(change), \(careful ? "name read again" : "pressed blindly")", (0..<5).map { _ in fresh(); app.tell(change); return pressShut(app, remembered["Team"], "Team", shown, careful: careful) })
        }
    }
    if kind == "appkit" {
        let root = AXUIElementCreateApplication(app.pid), bar = get(root, "AXMenuBar") as! AXUIElement
        report("a menu in the menu bar, never opened", (0..<5).map { i in let o = ["Archive", "Flag"][i % 2]; return pressShut(app, kids(bar).lazy.compactMap { find($0, "AXMenuItem") { str($0, "AXTitle") == o } }.first, o, { "" }, careful: true) })
        let button = find(root, "AXButton") { str($0, "AXTitle") == "Message" }!
        say(["a context menu, never opened, holds": kids(button).count]); let over = above(app.pid)
        DispatchQueue.global().async { _ = press(button, "AXShowMenu") }; _ = until(2) { menu(button) != nil && menuShown(app.pid) }
        var items: [String: AXUIElement] = [:]; for k in menu(button).map(kids) ?? [] { items[str(k, "AXTitle")] = k }
        say(["opened, it lists": items.keys.sorted(), "windows over it": above(app.pid).count, "before": over.count]); shutMenu(app.pid, button); usleep(400_000)
        report("a context menu, opened once", (0..<5).map { i in let o = ["Archive", "Flag"][i % 2]; return pressShut(app, items[o], o, { "" }, careful: true) })
    }
    fresh(); app.end(); let old = remembered["Team"]!; app = Told(kind); usleep(1_500_000)
    report("the app started again", [pressShut(app, old, "Team", { "" }, careful: true)]); app.end()
}
