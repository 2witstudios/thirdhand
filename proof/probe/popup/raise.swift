// Which windows an app that isn't in front can raise, and over whose.   popup lift <pid> [main]   popup order   popup click <x> <y>
//   popup back <pid with a pop-up> now|again|forward|without|front-first <lowest pid> <second pid> <first pid>     opens the list, shuts it, puts the windows back
import AppKit

func order() { say(["order": pids(), "in front": Int(front())]) }
func pids() -> [Int] { onScreen().filter { $0.layer == 0 }.map { Int($0.pid) } }
/// As the prototype does it. `main` also asks for the window to be the app's main one first.
func lift(_ pid: pid_t, main: Bool) {
    let app = AXUIElementCreateApplication(pid); guard let w = (get(app, "AXWindows") as? [AXUIElement])?.first else { return say(["answer": "no window"]) }
    let set = main ? AXUIElementSetAttributeValue(w, "AXMain" as CFString, kCFBooleanTrue).rawValue : 0, began = Date(), answer = press(w, "AXRaise")
    say(["answer": "\(answer)", "main": Int(set), "ms": Int(Date().timeIntervalSince(began) * 1000)])
}
func click(_ x: Double, _ y: Double) {
    for kind in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] { CGEvent(mouseEventSource: source, mouseType: kind, mouseCursorPosition: CGPoint(x: x, y: y), mouseButton: .left)!.post(tap: .cghidEventTap); usleep(60_000) }
}

/// Every change of the order, and of who is in front, with its time. Looks about every 2 ms.
final class Timeline {
    private let lock = NSLock(), began: Double; private var on = true, was = "", all: [[String: Any]] = []
    init(_ began: Double) {
        self.began = began
        DispatchQueue.global(qos: .userInteractive).async { [self] in
            while lock.withLock({ on }) { let o = pids(), f = Int(front()), menu = onScreen().contains { $0.layer == 101 }; note("\(o) \(f) \(menu)", ["order": o, "in front": f, "list": menu]); usleep(2_000) }
        }
    }
    private func note(_ key: String, _ row: [String: Any]) { lock.withLock { if key != was { was = key; all.append(row.merging(["ms": ms(began)]) { $1 }) } } }
    func end() -> [[String: Any]] { lock.withLock { on = false; return all } }
}

/// One opening, and one way to put the windows back. Each raise with the call, its answer and the order 0, 50, 100 and 300 ms after.
/// `now` goes on as soon as a window is over the app's, as the prototype does, so its later looks are taken beside the next raise.
func back(_ app: pid_t, _ way: String, _ lowest: pid_t, _ second: pid_t, _ first: pid_t) {
    let p = popup(app), before = pids(), began = now(), line = Timeline(began), group = DispatchGroup(), lock = NSLock()
    var raises: [[String: Any]] = []
    func note(_ row: [String: Any], since: Double) {
        let i = lock.withLock { raises.append(row); return raises.count - 1 }
        for wait in [0, 50, 100, 300] {
            group.enter()
            DispatchQueue.global(qos: .userInteractive).asyncAfter(deadline: .now() + max(0, Double(wait) / 1000 - (now() - since))) { let o = pids(); lock.withLock { raises[i]["after \(wait)"] = o }; group.leave() }
        }
    }
    func raise(_ pid: pid_t) {
        let at = ms(began), windows = get(AXUIElementCreateApplication(pid), "AXWindows") as? [AXUIElement] ?? []
        guard let w = windows.first else { return note(["raised": Int(pid), "at": at, "answer": "no window"], since: now()) }
        let answer = press(w, "AXRaise"), done = now(); note(["raised": Int(pid), "call": "AXRaise", "at": at, "answer": Int(answer), "took": Int((done - began) * 1000) - at], since: done)
        _ = until(0.15, 1000) { pids().prefix { $0 != Int(app) }.contains(Int(pid)) }
    }
    func bring(_ pid: pid_t) {
        let at = ms(began), said = NSRunningApplication(processIdentifier: pid)?.activate(options: []) ?? false, done = now(), came = until(0.5, 1000) { front() == pid }
        note(["brought forward": Int(pid), "call": "activate", "at": at, "answer": said, "came": came, "after": ms(done)], since: done)
    }
    DispatchQueue.global().async { _ = press(p) }
    let opened = until(1.5, 1000) { menuShown(app) }; usleep(20_000); shutMenu(app, p); usleep(50_000)
    switch way {
    case "again": raise(lowest); raise(second); raise(first); usleep(500_000); raise(second); raise(first)
    case "forward": raise(lowest); bring(second); bring(first); raise(first)
    case "without": raise(second); raise(first)
    case "front-first": raise(first); raise(lowest); raise(second)
    default: raise(lowest); raise(second); raise(first)
    }
    let took = ms(began); group.wait(); usleep(700_000)
    say(["opened": opened, "before": before, "raises": raises, "took": took, "end": pids(), "in front": Int(front()), "changes": line.end()])
}
/// The changes alone, while someone else does the work, until its input ends.
func watch() { let line = Timeline(now()); print("watching"); fflush(stdout); while readLine() != nil {}; say(["changes": line.end()]) }
/// Everything macOS says of an app's windows: the window server's list, and the app's own.   popup about <pid>
func about(_ pid: pid_t) {
    let all = (CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]).filter { $0["kCGWindowOwnerPID"] as? Int32 == pid }
    let own = get(AXUIElementCreateApplication(pid), "AXWindows") as? [AXUIElement] ?? []
    say(["server": all.map { w in Dictionary(uniqueKeysWithValues: w.map { ($0.key.replacingOccurrences(of: "kCGWindow", with: ""), "\($0.value)".split(whereSeparator: \.isWhitespace).joined(separator: " ")) }) },
         "app": own.map { w in var id: UInt32 = 0; _ = windowOf(w, &id); return ["id": "\(id)", "role": str(w, "AXRole"), "subrole": str(w, "AXSubrole"), "title": str(w, "AXTitle"), "main": "\(get(w, "AXMain") as? Bool ?? false)", "actions": actions(w).joined(separator: ","), "children": "\(kids(w).map { str($0, "AXRole") })"] }])
}
/// Watches the simulated person's windows. When one of their apps has more than one, says everything of them, once, and takes each one's picture.
func extras(_ folder: String) {
    print("watching"); fflush(stdout)
    DispatchQueue.global().async { while readLine() != nil {}; exit(0) }
    var known: Set<UInt32> = [], there: [UInt32: pid_t] = [:]
    let at = { String(format: "%.3f", Date().timeIntervalSince1970) }
    while true {
        let all = (CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]).filter { $0["kCGWindowOwnerName"] as? String == "witness" }
        let now = Dictionary(all.map { ($0["kCGWindowNumber"] as! UInt32, $0["kCGWindowOwnerPID"] as! pid_t) }) { a, _ in a }
        for (id, pid) in now where there[id] == nil { print("\(at()) window \(id) of \(pid) is there, layer \(all.first { $0["kCGWindowNumber"] as! UInt32 == id }!["kCGWindowLayer"]!)") }
        for (id, pid) in there where now[id] == nil { print("\(at()) window \(id) of \(pid) is gone") }
        for (pid, ids) in Dictionary(grouping: now, by: \.value) where ids.count > 1 && !ids.allSatisfy({ known.contains($0.key) }) {
            ids.forEach { known.insert($0.key) }; print("\(at()) \(pid) has \(ids.count):"); about(pid)
            for id in ids.map(\.key) { let p = Process(); p.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture"); p.arguments = ["-x", "-o", "-l\(id)", "\(folder)/window-\(id).png"]; try? p.run(); p.waitUntilExit(); print("\(at()) picture of \(id): \(p.terminationStatus)") }
        }
        there = now; fflush(stdout); usleep(20_000)
    }
}
