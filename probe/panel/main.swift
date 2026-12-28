// How long the window server goes on listing a panel at the level of a menu that its app ordered out, and one that it closed.
// Another process asks, every 20 ms, as the hands do. Each line begins with PANEL.
import AppKit

setvbuf(stdout, nil, _IOLBF, 0)
func now() -> Double { Double(clock_gettime_nsec_np(CLOCK_UPTIME_RAW)) / 1e6 }
let level = CGWindowLevelForKey(.popUpMenuWindow)

func listed(_ which: CGWindowListOption, _ pid: Int32) -> Set<Int> {
    let all = CGWindowListCopyWindowInfo(which, kCGNullWindowID) as? [[String: Any]] ?? []
    return Set(all.filter { $0["kCGWindowOwnerPID"] as? Int32 == pid && $0["kCGWindowLayer"] as? Int32 == level }.compactMap { $0["kCGWindowNumber"] as? Int })
}

if CommandLine.arguments.count > 1, let pid = Int32(CommandLine.arguments[1]) {
    var had: [Set<Int>] = [[], []]
    while kill(pid, 0) == 0 {
        for (n, which) in [CGWindowListOption.optionAll, .optionOnScreenOnly].enumerated() {
            let has = listed(which, pid), at = now()
            for w in had[n].subtracting(has) { print("PANEL watch \(w) gone from \(n == 0 ? "all" : "the screen") at \(at)") }
            for w in has.subtracting(had[n]) { print("PANEL watch \(w) came to \(n == 0 ? "all" : "the screen") at \(at)") }
            had[n] = has
        }
        usleep(20_000)
    }
    exit(0)
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let watch = Process()
watch.executableURL = URL(fileURLWithPath: CommandLine.arguments[0])
watch.arguments = ["\(getpid())"]
try! watch.run()
var kept: [NSPanel] = []

func turn(_ long: Double) { RunLoop.main.run(until: Date(timeIntervalSinceNow: long)) }

func one(_ how: String, _ round: Int) {
    autoreleasepool {
        let still = NSPanel(
            contentRect: NSRect(x: 480, y: 560, width: 80, height: 40), styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered, defer: false)
        still.isReleasedWhenClosed = false
        still.level = .popUpMenu
        still.orderFrontRegardless()
        turn(1)
        print("PANEL \(how), round \(round): \(still.windowNumber) at \(now())")
        if how == "closed" { still.close() } else { still.orderOut(nil) }
        if how != "closed" && how != "ordered out and let go" { kept.append(still) }
    }
    turn(5)
}

turn(1)
for round in 1...5 {
    for how in ["ordered out", "ordered out and let go", "closed"] { one(how, round) }
}
exit(0)
