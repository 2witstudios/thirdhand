// From when to when an opening has the person's keyboard, and how late macOS says that they pressed a key.
//   popup held <pid> <times> <file of the field in front>     popup late <times>
import AppKit
import IOKit

/// Letters in a fixed round, one every 12 ms, so what is missing can be told from what arrived.
func held(_ pid: pid_t, _ times: Int, _ file: String) {
    let round = Array("abcdefghijklmnopqrstuvwxyz").filter { codes[$0] != nil }, p = popup(pid)
    let text = { Array((try? String(contentsOfFile: file, encoding: .utf8)) ?? "") }
    for i in 0..<times {
        let before = text().count, theirs = above(pid), lock = NSLock(); var sent: [Double] = [], going = true
        let ended = DispatchSemaphore(value: 0)
        Thread.detachNewThread { var n = 0; while going { let c = round[n % round.count]; n += 1; lock.lock(); sent.append(now()); lock.unlock(); key(c, true); key(c, false); usleep(12_000) }; ended.signal() }
        usleep(400_000)
        let pressed = now(); DispatchQueue.global().async { _ = press(p) }
        let seen = until(1, 500) { menuShown(pid) }, visible = now()
        let read = until(0.5, 500) { menu(p).map { !kids($0).isEmpty } ?? false }, readAt = now(); shutMenu(pid, p); let gone = now()
        raise(theirs, over: pid); let back = now(); usleep(500_000); going = false; ended.wait(); usleep(400_000)
        var at = -1, missing: [Int] = [], strange = 0
        for c in text().dropFirst(before) {
            guard let k = round.firstIndex(of: c) else { strange += 1; continue }
            let next = at + 1 + ((k - (at + 1)) % round.count + round.count) % round.count
            missing += (at + 1)..<next; at = next
        }
        missing += (at + 1)..<max(at + 1, sent.count)
        let rel = { (t: Double) in Int(((t - pressed) * 1000).rounded()) }
        say(["opening": i, "seen": seen && read, "sent": sent.count, "lost": missing.count, "strange": strange, "first lost": missing.first.map { $0 < sent.count ? rel(sent[$0]) : 9999 } ?? -1, "last lost": missing.last.map { $0 < sent.count ? rel(sent[$0]) : 9999 } ?? -1,
             "in one run": missing.isEmpty || missing.last! - missing.first! + 1 == missing.count, "visible": rel(visible), "read": rel(readAt), "gone": rel(gone), "back": rel(back)])
    }
}

/// One key at a random moment, and how long until each way to ask knows of it. -1: not within 1.5 s.
func late(_ times: Int) {
    let service = IOServiceGetMatchingService(kIOMainPortDefault, IOServiceMatching("IOHIDSystem"))
    func idle() -> Double { (IORegistryEntryCreateCFProperty(service, "HIDIdleTime" as CFString, nil, 0)?.takeRetainedValue() as? NSNumber).map { $0.doubleValue / 1e9 } ?? 99 }
    func since(_ s: CGEventSourceStateID) -> Double { CGEventSource.secondsSinceLastEventType(s, eventType: .keyDown) }
    for i in 0..<times {
        usleep(UInt32.random(in: 700_000...1_700_000)); let was = CGEventSource.counterForEventType(.hidSystemState, eventType: .keyDown), at = now(); key("a", true)
        var knew: [String: Int] = [:]
        let ways: [(String, () -> Bool)] = [("since, combined", { since(.combinedSessionState) < now() - at + 0.05 }), ("since, hid", { since(.hidSystemState) < now() - at + 0.05 }), ("counter", { CGEventSource.counterForEventType(.hidSystemState, eventType: .keyDown) != was }),
            ("the key is down, hid", { CGEventSource.keyState(.hidSystemState, key: 0) }), ("the key is down, combined", { CGEventSource.keyState(.combinedSessionState, key: 0) }), ("idle time", { idle() < now() - at + 0.05 })]
        _ = until(1.5, 1000) { for (n, w) in ways where knew[n] == nil && w() { knew[n] = ms(at) }; return knew.count == ways.count }
        key("a", false); say(["key": i, "known after": Dictionary(uniqueKeysWithValues: ways.map { ($0.0, knew[$0.0] ?? -1) })])
    }
}
