// From when to when an opening has the person's keyboard, and how late macOS says that they pressed a key.
//   popup held <pid> <times> <file of the field in front>     popup tap <times>     popup known plain|app|event
import AppKit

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

/// Presses a key at random moments, and says when each was sent. Another process says when it knew.
func tap(_ times: Int) {
    for _ in 0..<times { usleep(UInt32.random(in: 700_000...1_700_000)); key("a", true); say(["sent": Date().timeIntervalSince1970 * 1000]); key("a", false) }
}
/// How thirdhand asks: from a process that gets no events. As a plain tool, as an app with a running loop, and with an event of its own made before each question.
func known(_ way: String) {
    let ask = {
        var last = CGEventSource.counterForEventType(.hidSystemState, eventType: .keyDown), since = 99.0
        while true {
            if way == "event" { _ = CGEvent(source: nil) }
            let c = CGEventSource.counterForEventType(.hidSystemState, eventType: .keyDown), s = CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: .keyDown), t = Date().timeIntervalSince1970 * 1000
            if c != last { last = c; say(["counter": t]) }
            if s < since - 0.05 { say(["since": t, "says": s * 1000]) }
            since = s; usleep(2_000)
        }
    }
    say(["ready": way])
    if way == "plain" { ask() }
    Thread.detachNewThread(ask); NSApplication.shared.setActivationPolicy(.accessory); NSApplication.shared.run()
}
