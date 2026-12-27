// One half of the comparison; `spike/rust` is the other. Built with the prototype's own Sources (without its main.swift),
// so `read` here is exactly what the prototype does. Takes commands on stdin, one a line.
import AppKit
import ApplicationServices

func die(_ s: String) -> Never { FileHandle.standardError.write(Data("\(s)\n".utf8)); exit(1) }
func ticks() -> UInt64 { clock_gettime_nsec_np(CLOCK_UPTIME_RAW) }
/// The time of day, which the test apps stamp their changes with.
func wall() -> UInt64 { clock_gettime_nsec_np(CLOCK_REALTIME) }
func cpu() -> UInt64 { clock_gettime_nsec_np(CLOCK_PROCESS_CPUTIME_ID) }
func fnv(_ lines: [String]) -> UInt64 {
    var h: UInt64 = 0xcbf29ce484222325
    for l in lines { for b in l.utf8 { h = (h ^ UInt64(b)) &* 0x100000001b3 }; h = (h ^ 10) &* 0x100000001b3 }
    return h
}
func say(_ s: String) { print(s); fflush(stdout) }

/// Events, in the order they came, each with the time it was handed over.
final class Observer {
    var observer: AXObserver!, heard: [(UInt64, String, AXUIElement)] = []
    init(_ pid: pid_t) {
        let made = AXObserverCreate(pid, { _, el, name, to in
            let now = wall()
            Unmanaged<Observer>.fromOpaque(to!).takeUnretainedValue().heard.append((now, name as String, el))
        }, &observer)
        guard made == .success else { die("no observer") }
        CFRunLoopAddSource(CFRunLoopGetCurrent(), AXObserverGetRunLoopSource(observer), .defaultMode)
    }
    func add(_ el: AXUIElement, _ name: String) -> Bool { AXObserverAddNotification(observer, el, name as CFString, Unmanaged.passUnretained(self).toOpaque()) == .success }
    func wait(_ seconds: Double) { CFRunLoopRunInMode(.defaultMode, seconds, true) }
    func take() -> [(UInt64, String, AXUIElement)] { defer { heard = [] }; return heard }
}

func find(_ s: Session, _ label: String) -> AXUIElement { s.nodes.first { $0.actionable && $0.label == label }!.el.ax }
/// Sets two fields and reads them back. Gives how long that took, in ns.
func fill(_ s: Session, _ name: String) -> UInt64 {
    let t = ticks()
    for (field, text) in [("Name", name), ("Email", "\(name)@example.com")] {
        let el = find(s, field)
        AXUIElementSetAttributeValue(el, "AXFocused" as CFString, kCFBooleanTrue)
        AXUIElementSetAttributeValue(el, "AXValue" as CFString, text as CFString)
        guard AX.string(el, "AXValue") == text else { die("not set") }
    }
    return ticks() - t
}

/// One contact in HandEntry. Prints how long each part took, in ns, and when the menu opened and closed.
func contact(_ s: Session, _ o: Observer, _ name: String) throws -> String {
    try s.read()
    var took = [fill(s, name)], t = ticks()
    let team = find(s, "Team"), end = Date().addingTimeInterval(2)
    func menu() -> AXUIElement? { AX.elements(team, "AXChildren").first { AX.string($0, "AXRole") == "AXMenu" } }
    AXUIElementPerformAction(team, "AXPress" as CFString)
    var item: AXUIElement?
    while true {
        item = menu().flatMap { AX.elements($0, "AXChildren").first { AX.string($0, "AXTitle") == "Support" } }
        if item != nil { break }
        guard Date() < end else { die("no menu") }
        usleep(1000)
    }
    let opened = wall()
    AXUIElementPerformAction(item!, "AXPress" as CFString)
    while menu() != nil, Date() < end { usleep(1000) }
    let closed = wall()
    took.append(ticks() - t)
    guard AX.string(team, "AXValue") == "Support" else { die("not chosen") }

    o.wait(0); _ = o.take()
    let add = find(s, "Add contact")
    t = ticks()
    AXUIElementPerformAction(add, "AXPress" as CFString)
    took.append(ticks() - t)
    let late = Date().addingTimeInterval(2)
    var heard: Int64 = -1
    while heard < 0, Date() < late {
        o.wait(0.05)
        if o.take().contains(where: { $0.1 == "AXValueChanged" && AX.string($0.2, "AXValue").hasPrefix("Added \(name) ") }) { heard = Int64(ticks() - t) }
    }
    return "\(took[0]) \(took[1]) \(took[2]) \(heard) \(opened) \(closed)"
}

func everything(_ el: AXUIElement, _ out: inout [AXUIElement]) {
    guard out.count < 600 else { return }
    out.append(el)
    for k in AX.elements(el, "AXChildren") { everything(k, &out) }
}

/// Collects events until told to stop, then prints them. `names` go to the app, or to each element.
nonisolated(unsafe) var stopping = false
func listen(_ pid: pid_t, _ s: Session, _ each: Bool, _ names: [String]) {
    let o = Observer(pid), t = ticks()
    var to = [s.ax], ok = 0, no: Set<String> = []
    if each { for w in AX.windows(s.ax) { everything(w, &to) } }
    for el in to { for n in names { if o.add(el, n) { ok += 1 } else { no.insert(n) } } }
    say("ready \(ok) registrations on \(to.count) elements in \((ticks() - t) / 1_000_000) ms; refused at least once: \(no.sorted().joined(separator: ","))")
    while !stopping { o.wait(0.1) }
    for (at, name, el) in o.take() {
        let label = [AX.string(el, "AXTitle"), AX.string(el, "AXDescription")].first { !$0.isEmpty } ?? ""
        print("\(at)\t\(name)\t\(AX.string(el, "AXRole"))\t\(label.replacingOccurrences(of: "\n", with: " ").replacingOccurrences(of: "\t", with: " "))")
    }
    say(".")
}

guard CommandLine.arguments.count > 1, let pid = pid_t(CommandLine.arguments[1]), let app = NSRunningApplication(processIdentifier: pid) else { die("needs a process ID") }
AXUIElementSetMessagingTimeout(AXUIElementCreateSystemWide(), 1.5) // as the prototype does
let s = Session(app)
var observer: Observer?
while let line = readLine() {
    let words = line.split(separator: " ").map(String.init)
    try autoreleasepool {
        switch words[0] {
        case "read":
            let c = cpu(), t = ticks()
            try s.read()
            let took = ticks() - t, used = cpu() - c, hash = String(fnv(s.lines), radix: 16)
            say("\(took) \(used) \(String(repeating: "0", count: 16 - hash.count) + hash) \(s.lines.count) \(s.nodes.filter(\.actionable).count)")
        case "loop":
            let t = ticks()
            for _ in 0..<Int(words[1])! { try autoreleasepool { try s.read() } }
            say("\(ticks() - t)")
        // Bytes the allocator has given out and not got back.
        case "heap": var u = malloc_statistics_t(); malloc_zone_statistics(nil, &u); say("\(u.size_in_use)")
        case "text": try s.read(); say(s.lines.joined(separator: "\n") + "\n.")
        case "wake": AXUIElementSetAttributeValue(s.ax, "AXEnhancedUserInterface" as CFString, kCFBooleanTrue); say("ok")
        case "contact":
            if observer == nil { observer = Observer(pid); guard observer!.add(s.ax, "AXValueChanged") else { die("can't listen") } }
            say(try contact(s, observer!, words[1]))
        case "set": try s.read(); say("\(fill(s, words[1]))")
        // listen <app|each> <busy|idle> <names>; the next line stops it.
        case "listen":
            if words[2] == "busy" { let r = Session(app); Thread.detachNewThread { while true { autoreleasepool { try? r.read() } } } }
            let done = DispatchSemaphore(value: 0)
            Thread.detachNewThread { listen(pid, s, words[1] == "each", words[3].components(separatedBy: ",")); done.signal() }
            _ = readLine(); stopping = true; done.wait()
        default: die("unknown command \(line)")
        }
    }
}
