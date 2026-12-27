// Chooses options in another app's pop-up, one way at a time, while someone else works in front. Prints a JSON line for each.
//   popup facts <pid>                      what the closed pop-up offers, and what setting it does
//   popup <way> <pid> <times>              ways: open, shut, typed, plain, page, front, ordered, once, glimpse, died; with 05 after it, in a pause of half a second, 15 one and a half
//   popup trial <pid>                     what choosing by typing needs, in front and behind
//   popup lasting appkit|swiftui          how long a shut menu's items can be pressed, and after what changes
//   popup risks appkit|swiftui|web|electron   everything that could make it choose wrong
//   popup die <pid> <phase> [helped]       ends as a phase of choosing begins
//   popup leave-menu|leave-misled|leave-asked|leave-front <pid> [guard]     ends in the middle, with a helper that notices or without
//   popup right|state <pid>                what a later process finds and can mend
//   popup believe|active <pid>                    says it is active and ends without taking that back
//   popup reports <file>                   macOS's reports of apps that come forward, with times
//   popup field plain|secure <file>        a window in front with one field, which writes down its text
//   popup keys <text> | down <key> | up <key> | flags           the person's keys, as hardware sends them
import AppKit
import ApplicationServices
import Carbon

struct PSN { var high: UInt32 = 0, low: UInt32 = 0 }
let services = dlopen("/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices", RTLD_NOW), sky = dlopen("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight", RTLD_NOW)
func symbol<T>(_ lib: UnsafeMutableRawPointer?, _ name: String, _: T.Type) -> T { unsafeBitCast(dlsym(lib, name)!, to: T.self) }
let frontPSN = symbol(services, "GetFrontProcess", (@convention(c) (UnsafeMutableRawPointer) -> Int16).self)
let pidOfPSN = symbol(services, "GetProcessPID", (@convention(c) (UnsafeMutableRawPointer, UnsafeMutablePointer<pid_t>) -> Int32).self)
let psnOfPID = symbol(services, "GetProcessForPID", (@convention(c) (pid_t, UnsafeMutableRawPointer) -> Int32).self)
let postRecord = symbol(sky, "SLPSPostEventRecordTo", (@convention(c) (UnsafeMutableRawPointer, UnsafeMutableRawPointer) -> Int32).self)
let skyToPid = symbol(sky, "SLEventPostToPid", (@convention(c) (pid_t, CGEvent) -> Void).self)
let windowOf = symbol(services, "_AXUIElementGetWindow", (@convention(c) (AXUIElement, UnsafeMutablePointer<UInt32>) -> Int32).self)
func front() -> pid_t { var p = PSN(), pid: pid_t = 0; _ = frontPSN(&p); _ = pidOfPSN(&p, &pid); return pid }

func get(_ e: AXUIElement, _ n: String) -> CFTypeRef? { var v: CFTypeRef?; return AXUIElementCopyAttributeValue(e, n as CFString, &v) == .success ? v : nil }
func kids(_ e: AXUIElement) -> [AXUIElement] { get(e, "AXChildren") as? [AXUIElement] ?? [] }
func str(_ e: AXUIElement, _ n: String) -> String { get(e, n) as? String ?? "" }
func settable(_ e: AXUIElement, _ n: String) -> Bool { var b: DarwinBoolean = false; AXUIElementIsAttributeSettable(e, n as CFString, &b); return b.boolValue }
func press(_ e: AXUIElement, _ a: String = "AXPress") -> Int32 { AXUIElementPerformAction(e, a as CFString).rawValue }
func actions(_ e: AXUIElement) -> [String] { var a: CFArray?; AXUIElementCopyActionNames(e, &a); return a as? [String] ?? [] }
func find(_ e: AXUIElement, _ role: String, _ depth: Int = 0, _ fits: (AXUIElement) -> Bool = { _ in true }) -> AXUIElement? {
    if str(e, "AXRole") == role, fits(e) { return e }
    if depth > 40 || str(e, "AXRole") == "AXMenuBar" { return nil }
    for k in kids(e) { if let f = find(k, role, depth + 1, fits) { return f } }
    return nil
}
func now() -> Double { CFAbsoluteTimeGetCurrent() }
func ms(_ since: Double) -> Int { Int((now() - since) * 1000) }
func say(_ o: [String: Any]) { print(String(data: try! JSONSerialization.data(withJSONObject: o, options: [.sortedKeys, .withoutEscapingSlashes]), encoding: .utf8)!); fflush(stdout) }
func until(_ s: Double, _ every: UInt32 = 5000, _ done: () -> Bool) -> Bool { let end = now() + s; while !done() { if now() > end { return false }; usleep(every) }; return true }

// MARK: the person's keys
let codes: [Character: CGKeyCode] = ["a": 0, "s": 1, "d": 2, "f": 3, "h": 4, "g": 5, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11, "q": 12, "w": 13, "e": 14, "r": 15, "y": 16, "t": 17, "o": 31, "u": 32, "i": 34, "p": 35, "l": 37, "j": 38, "k": 40, "n": 45, "m": 46, " ": 49, "^": 56]
let source = CGEventSource(stateID: .hidSystemState)
var shift = false
var via = "cg"
func key(_ c: Character, _ down: Bool, to pid: pid_t? = nil) {
    let e = CGEvent(keyboardEventSource: source, virtualKey: codes[c]!, keyDown: down)!
    if c == "^" { shift = down; e.type = .flagsChanged }
    e.flags = shift ? .maskShift : []
    if via == "letters" { var u = Array(String(c).utf16); e.setIntegerValueField(.keyboardEventKeycode, value: 0); e.keyboardSetUnicodeString(stringLength: u.count, unicodeString: &u) }
    if let pid { if via == "sky" { skyToPid(pid, e) } else { e.postToPid(pid) } } else { e.post(tap: .cghidEventTap) }
}
func type(_ text: String, to pid: pid_t? = nil, gap: UInt32 = 60_000) { for c in text { key(c, true, to: pid); usleep(8000); key(c, false, to: pid); usleep(gap) } }

// MARK: when we are killed
/// A process that waits for this one to end, however it ends, and then puts the app right.
func guardian(_ pid: pid_t) {
    let p = Process(), pipe = Pipe(); p.executableURL = URL(fileURLWithPath: CommandLine.arguments[0]); p.arguments = ["guard", "\(pid)"]; p.standardInput = pipe
    try! p.run(); alive = pipe; usleep(400_000)  // running it closes our copy of the end it reads
}
var alive: Pipe?
/// What any later process can do for an app that was left behind.
func putRight(_ pid: pid_t) -> [String: Any] {
    let began = now(), open = menuShown(pid)
    if open { shutMenu(pid, popup(pid)) }
    let wrong = get(AXUIElementCreateApplication(pid), "AXFrontmost") as? Bool == true && front() != pid
    if wrong { believe(pid, window(pid), active: false) }
    let good = until(1, 10_000) { !menuShown(pid) && (front() == pid || get(AXUIElementCreateApplication(pid), "AXFrontmost") as? Bool != true) }
    return ["found a menu open": open, "found it misled": wrong, "right again": good, "ms": ms(began)]
}

// MARK: choosing
func quietFor() -> Double { [CGEventType.keyDown, .leftMouseDown, .leftMouseUp, .leftMouseDragged].map { CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: $0) }.min()! }
func pause(_ s: Double) { _ = until(10) { quietFor() >= s } }
func menu(_ p: AXUIElement) -> AXUIElement? { kids(p).first { str($0, "AXRole") == "AXMenu" && !kids($0).isEmpty } }
func onScreen() -> [(id: UInt32, pid: pid_t, layer: Int)] {
    (CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]).map { ($0["kCGWindowNumber"] as! UInt32, $0["kCGWindowOwnerPID"] as! pid_t, $0["kCGWindowLayer"] as! Int) }
}
func menuShown(_ pid: pid_t) -> Bool { onScreen().contains { $0.pid == pid && $0.layer == 101 } }
/// The windows that lie over the app's own, front first.
func above(_ pid: pid_t) -> [(id: UInt32, pid: pid_t, layer: Int)] { Array(onScreen().filter { $0.layer == 0 }.prefix { $0.pid != pid }) }
/// Puts them back on top, and says for each what that answered.
@discardableResult func raise(_ windows: [(id: UInt32, pid: pid_t, layer: Int)], over app: pid_t) -> [String] {
    // An app that isn't in front gets its window no higher than under the front app's, so that one goes first.
    let first = front(), order = windows.filter { $0.pid == first }.reversed() + windows.filter { $0.pid != first }.reversed()
    return order.map { w in
        let theirs = get(AXUIElementCreateApplication(w.pid), "AXWindows") as? [AXUIElement] ?? []
        guard let it = theirs.first(where: { var id: UInt32 = 0; _ = windowOf($0, &id); return id == w.id }) else { return "\(w.pid) not among \(theirs.count)" }
        // Each app raises its own when it gets to it, so the next must wait until this one is there.
        let answer = press(it, "AXRaise"), there = until(0.15, 500) { above(app).contains { $0.id == w.id } }
        return "\(w.pid)\(first == w.pid ? " (front)" : "") \(answer), \(there ? "there" : "NOT there")"
    }
}
func shutMenu(_ pid: pid_t, _ p: AXUIElement) {
    if let m = menu(p) { _ = press(m, "AXCancel") }
    if !until(0.4, 2000, { !menuShown(pid) }) { for down in [true, false] { CGEvent(keyboardEventSource: source, virtualKey: 53, keyDown: down)!.postToPid(pid) }; _ = until(1, 2000) { !menuShown(pid) } }
}
func open(_ p: AXUIElement, _ option: String, stay: Double = 0) -> Bool {
    DispatchQueue.global().async { _ = press(p) }
    var item: AXUIElement?
    guard until(2, 5000, { item = menu(p).flatMap { kids($0).first { name($0) == option } }; return item != nil }) else { return false }
    if stay > 0 { usleep(UInt32(stay * 1e6)) }
    _ = press(item!)
    return until(1.5) { !menuShown(pidOf(p)) }
}
func pidOf(_ e: AXUIElement) -> pid_t { var pid: pid_t = 0; AXUIElementGetPid(e, &pid); return pid }
func window(_ pid: pid_t) -> UInt32 {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
    return all.first { $0["kCGWindowOwnerPID"] as? Int32 == pid && $0["kCGWindowLayer"] as? Int == 0 }?["kCGWindowNumber"] as? UInt32 ?? 0
}
/// AppKit's own event: activated (1) or deactivated (2). Sent to one app, it changes only what that app believes.
func believe(_ pid: pid_t, _ wid: UInt32, active: Bool) {
    var psn = PSN(); _ = psnOfPID(pid, &psn)
    func send(_ kind: UInt8, _ more: (inout [UInt8]) -> Void) {
        var r = [UInt8](repeating: 0, count: 0xF8); r[4] = 0xF8; r[8] = kind
        withUnsafeBytes(of: wid.littleEndian) { for i in 0..<4 { r[0x3C + i] = $0[i] } }
        more(&r); _ = postRecord(&psn, &r)
    }
    send(0x0D) { $0[0x8A] = active ? 1 : 2 }
    if active { usleep(120_000); for kind: UInt8 in [1, 2] { send(kind) { $0[0x3A] = 0x10; for i in 0x20..<0x30 { $0[i] = 0xFF } } } }
}
func byTyping(_ pid: pid_t, _ p: AXUIElement, _ option: String, activate: Bool) -> (Bool, String) {
    let app = AXUIElementCreateApplication(pid), wid = window(pid)
    if activate {
        believe(pid, wid, active: true)
        if !until(0.5, 20_000, { get(app, "AXFrontmost") as? Bool == true }) { return (false, "it doesn't believe it is active") }
    }
    defer { if activate { believe(pid, wid, active: false) } }
    AXUIElementSetAttributeValue(p, "AXFocused" as CFString, kCFBooleanTrue)
    guard until(0.3, 10_000, { get(p, "AXFocused") as? Bool == true }) else { return (false, "it can't be focused") }
    type(option.lowercased(), to: pid, gap: 5000)
    return (until(2, 10_000) { str(p, "AXValue") == option }, "")
}

var remembered: [String: AXUIElement] = [:]
/// Opens it and shuts it again at once; what it held can be pressed afterwards.
func remember(_ pid: pid_t, _ p: AXUIElement) {
    DispatchQueue.global().async { _ = press(p) }
    _ = until(2, 2000) { menu(p) != nil && menuShown(pid) }
    if let m = menu(p) { for k in kids(m) { remembered[name(k)] = k } }
    shutMenu(pid, p)
}
/// Takes the front for it, and gives it back. `ordered` also puts back the windows that were over the app's own.
func inFront(_ pid: pid_t, _ p: AXUIElement, _ option: String, ordered: Bool) -> (Bool, String) {
    let theirs = front(), over = above(pid)
    AXUIElementSetAttributeValue(AXUIElementCreateApplication(pid), "AXFrontmost" as CFString, kCFBooleanTrue)
    guard until(1, 2000, { front() == pid }) else { return (false, "it didn't come forward") }
    let began = now(), done = open(p, option)
    // An app that isn't in front can't hand the front on with activate() since macOS 14; this it can.
    AXUIElementSetAttributeValue(AXUIElementCreateApplication(theirs), "AXFrontmost" as CFString, kCFBooleanTrue); _ = until(0.5, 2000) { front() == theirs }
    let gone = ms(began); if ordered { raise(over, over: pid) }
    return (done, "front for \(gone) ms, given back: \(front() == theirs), windows over it again: \(above(pid).count) of \(over.count)")
}

/// Does typing choose at all, and what does it need? First in front with real keys, then from behind.
func trial(_ pid: pid_t, _ p: AXUIElement) {
    let app = AXUIElementCreateApplication(pid), theirs = front()
    func one(_ name: String, _ send: (String) -> Void) {
        let option = str(p, "AXValue") == "Team" ? "Enterprise" : "Team"
        let ok = until(0.5, 10_000) { AXUIElementSetAttributeValue(p, "AXFocused" as CFString, kCFBooleanTrue); return get(p, "AXFocused") as? Bool == true }
        let holds = get(app, "AXFocusedUIElement").map { "\(str($0 as! AXUIElement, "AXRole")) “\(str($0 as! AXUIElement, "AXValue"))”" } ?? "nothing"
        let began = now(); send(option.lowercased()); let chosen = until(3, 10_000) { str(p, "AXValue") == option }
        say(["trial": name, "wanted": option, "shows": str(p, "AXValue"), "ms": ms(began), "ok": chosen, "focus read back": ok, "keys go to": holds, "believes": get(app, "AXFrontmost") as? Bool ?? false, "menu": menuShown(pid)])
        if menuShown(pid) { shutMenu(pid, p) }
    }
    AXUIElementSetAttributeValue(app, "AXFrontmost" as CFString, kCFBooleanTrue); _ = until(1) { front() == pid }
    for gap: UInt32 in [60_000, 5000] { one("in front, real keys, gap \(gap / 1000)") { type($0, gap: gap) }; one("in front, keys to the app, gap \(gap / 1000)") { type($0, to: pid, gap: gap) } }
    AXUIElementSetAttributeValue(AXUIElementCreateApplication(theirs), "AXFrontmost" as CFString, kCFBooleanTrue); _ = until(1) { front() == theirs }; usleep(300_000)
    for v in ["cg", "sky", "letters"] { via = v; one("behind, \(v)") { type($0, to: pid, gap: 5000) } }
    believe(pid, window(pid), active: true); usleep(200_000)
    for v in ["cg", "sky", "letters"] { via = v; for gap: UInt32 in [60_000, 5000] { one("misled, \(v), gap \(gap / 1000)") { type($0, to: pid, gap: gap) } } }
    via = "cg"; believe(pid, window(pid), active: false)
    // The menu's items, once seen.
    remember(pid, p); usleep(400_000)
    for option in ["Team", "Free", "Enterprise"] {
        guard let i = remembered[option] else { say(["shut": option, "note": "no item"]); continue }
        let r = press(i), ok = until(1) { str(p, "AXValue") == option }; say(["shut": option, "answer": r, "ok": ok, "shows": str(p, "AXValue"), "menu": menuShown(pid)]); usleep(300_000)
    }
}

func choose(_ whole: String, _ pid: pid_t, _ p: AXUIElement, _ option: String) -> [String: Any] {
    let began = now(); var note = "", waited = 0, done = false
    let way = whole.trimmingCharacters(in: .decimalDigits), still = Double(whole.dropFirst(way.count)).map { $0 / 10 }
    if let still { pause(still); waited = ms(began) }
    let cover = Covered(pid)
    switch way {
    case "open": done = open(p, option)
    // The items an app still lists once its menu has been open. Pressed while it is shut.
    case "shut":
        guard let item = remembered[option] else { note = "no item was remembered"; break }
        let r = press(item); note = "answer \(r), menu open: \(menu(p) != nil)"; done = until(1) { str(p, "AXValue") == option }
    // The first opening by itself, and one whose opener dies with the menu open and a helper beside it.
    case "glimpse": let theirs = above(pid); remembered = [:]; remember(pid, p); let open = ms(began), answers = raise(theirs, over: pid), all = ms(began); done = remembered.count == 3
        let backAt = [0, 50, 250].map { m -> Int in usleep(UInt32(m) * 1000); return above(pid).count }
        note = "open for \(open - waited) ms, all of it \(all - waited) ms; of \(theirs.count) windows over it, back after 0, 50, 300 ms: \(backAt), raised: \(answers)"
    case "died":
        let theirs = above(pid).count, it = Process(); it.executableURL = URL(fileURLWithPath: CommandLine.arguments[0]); it.arguments = ["leave-menu", "\(pid)", "guard"]; let said = Pipe(); it.standardOutput = said; try! it.run(); it.waitUntilExit()
        let ended = now(); done = until(3, 2000) { !menuShown(pid) && above(pid).count >= theirs }; let had = String(data: said.fileHandleForReading.availableData, encoding: .utf8) ?? ""
        done = done && had.contains("\"menu open\":true"); note = "right again \(ms(ended)) ms after it died; it had said \(had.trimmingCharacters(in: .newlines))"
    case "once": (done, note) = candidate(pid, p, option)
    case "front", "ordered": (done, note) = inFront(pid, p, option, ordered: way.hasPrefix("ordered"))
    case "page": (done, note) = byLetters(pid, p, option)
    case "typed", "plain": (done, note) = byTyping(pid, p, option, activate: way.hasPrefix("typed"))
    default: fatalError(way)
    }
    let took = ms(began); usleep(300_000)
    return ["cover": cover.end(), "gap": gapMs, "did": whole, "option": option, "ok": done && (["glimpse", "died"].contains { way.hasPrefix($0) } || str(p, "AXValue") == option), "shows": str(p, "AXValue"), "ms": took, "waited": waited, "note": note, "believes": get(AXUIElementCreateApplication(pid), "AXFrontmost") as? Bool ?? false]
}

func facts(_ pid: pid_t, _ p: AXUIElement) {
    var names: CFArray?; AXUIElementCopyAttributeNames(p, &names)
    let all = names as? [String] ?? []
    say(["pop-up": str(p, "AXRole"), "shows": str(p, "AXValue"), "actions": actions(p), "settable": all.filter { settable(p, $0) },
         "closed, it holds": kids(p).map { k in "\(str(k, "AXRole")) “\(str(k, "AXTitle"))” of \(kids(k).count)" }])
    for v in ["Team", "Enterprise"] {
        let r = AXUIElementSetAttributeValue(p, "AXValue" as CFString, v as CFString); usleep(500_000)
        say(["set AXValue": v, "answer": r.rawValue, "shows": str(p, "AXValue")])
    }
    for a in ["AXIncrement", "AXDecrement"] { let r = press(p, a); usleep(500_000); say(["action": a, "answer": r, "shows": str(p, "AXValue"), "menu open": menu(p) != nil]) }
    remember(pid, p)
    say(["opened once, it lists": remembered.keys.sorted(), "closed, it holds": kids(p).map { "\(str($0, "AXRole")) of \(kids($0).count)" }])
}

func popup(_ pid: pid_t) -> AXUIElement {
    let app = AXUIElementCreateApplication(pid); AXUIElementSetMessagingTimeout(app, 3)
    var found: AXUIElement?
    _ = until(8, 200_000) {
        AXUIElementSetAttributeValue(app, "AXManualAccessibility" as CFString, kCFBooleanTrue); AXUIElementSetAttributeValue(app, "AXEnhancedUserInterface" as CFString, kCFBooleanTrue)
        found = find(app, "AXPopUpButton") { !str($0, "AXValue").isEmpty }; return found != nil
    }
    guard let found else { say(["error": "no pop-up"]); exit(1) }
    return found
}

final class Field: NSObject, NSApplicationDelegate, NSTextFieldDelegate {
    let secure: Bool, file: String; var window: NSWindow!, field: NSTextField!
    init(_ s: Bool, _ f: String) { secure = s; file = f }
    func applicationDidFinishLaunching(_: Notification) {
        field = secure ? NSSecureTextField(string: "") : NSTextField(string: ""); field.delegate = self; field.frame = NSRect(x: 20, y: 20, width: 260, height: 24)
        window = NSWindow(contentRect: NSRect(x: 600, y: 400, width: 300, height: 80), styleMask: [.titled], backing: .buffered, defer: false)
        window.contentView!.addSubview(field); window.makeKeyAndOrderFront(nil); NSApp.activate(ignoringOtherApps: true); window.makeFirstResponder(field)
        try! "".write(toFile: file, atomically: true, encoding: .utf8)
    }
    func controlTextDidChange(_: Notification) { try! field.stringValue.write(toFile: file, atomically: true, encoding: .utf8) }
}

let a = CommandLine.arguments
switch a[1] {
case "field":
    let app = NSApplication.shared, it = Field(a[2] == "secure", a[3]); app.delegate = it; app.setActivationPolicy(.regular); app.run()
case "believe": let pid = pid_t(a[2])!; believe(pid, window(pid), active: true); usleep(300_000); say(["believes it is active": get(AXUIElementCreateApplication(pid), "AXFrontmost") as? Bool ?? false])
case "disbelieve": believe(pid_t(a[2])!, window(pid_t(a[2])!), active: false)
// Finder's windows would lie over what is measured.
case "tidy":
    let finder = AXUIElementCreateApplication(NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.finder").first!.processIdentifier)
    for w in get(finder, "AXWindows") as? [AXUIElement] ?? [] { if let b = get(w, "AXCloseButton") { _ = press(b as! AXUIElement) } }
    usleep(500_000); say(["Finder's windows": (get(finder, "AXWindows") as? [AXUIElement] ?? []).filter { get($0, "AXCloseButton") != nil }.count])
case "active": say(["believes it is active": get(AXUIElementCreateApplication(pid_t(a[2])!), "AXFrontmost") as? Bool ?? false, "in front": front() == pid_t(a[2])!])
case "reports":
    FileManager.default.createFile(atPath: a[2], contents: nil); let out = FileHandle(forWritingAtPath: a[2])!
    for n in [NSWorkspace.didActivateApplicationNotification, NSWorkspace.didDeactivateApplicationNotification] {
        NSWorkspace.shared.notificationCenter.addObserver(forName: n, object: nil, queue: nil) { note in
            let app = note.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
            out.write("\(Int(Date().timeIntervalSince1970 * 1e6)) \(n == NSWorkspace.didActivateApplicationNotification ? "front" : "left") \(app?.localizedName ?? "?") \(app?.processIdentifier ?? 0)\n".data(using: .utf8)!)
        }
    }
    NSApplication.shared.setActivationPolicy(.prohibited); NSApplication.shared.run()
case "keys": type(a[2])
case "down": key(Character(a[2]), true)
case "up": key(Character(a[2]), false)
case "flags": say(["shift down": CGEventSource.flagsState(.combinedSessionState).contains(.maskShift), "secure input": IsSecureEventInputEnabled()])
case "facts": facts(pid_t(a[2])!, popup(pid_t(a[2])!))
case "trial": trial(pid_t(a[2])!, popup(pid_t(a[2])!))
case "guard": let pid = pid_t(a[2])!, theirs = above(pid); _ = readLine(); _ = putRight(pid); raise(theirs, over: pid)
case "lists": lists(a[2])
case "lasting": lasting(a[2])
case "right": say(putRight(pid_t(a[2])!))
// Ends in the middle: killed, or asked to (SIGTERM) with a handler that closes the menu.
case "leave-menu", "leave-misled", "leave-asked", "leave-front":
    let pid = pid_t(a[2])!, p = popup(pid); if a.count > 3 { guardian(pid) }
    signal(SIGTERM, SIG_IGN); let asked = DispatchSource.makeSignalSource(signal: SIGTERM, queue: .global())
    asked.setEventHandler { if let m = menu(p) { _ = press(m, "AXCancel") }; exit(0) }; if a[1] == "leave-asked" { asked.resume() }
    if a[1] == "leave-front" { AXUIElementSetAttributeValue(AXUIElementCreateApplication(pid), "AXFrontmost" as CFString, kCFBooleanTrue); _ = until(1) { front() == pid } }
    if a[1] == "leave-misled" { believe(pid, window(pid), active: true) } else { DispatchQueue.global().async { _ = press(p) }; _ = until(2) { menu(p) != nil } }
    say(["menu open": menu(p) != nil, "misled": get(AXUIElementCreateApplication(pid), "AXFrontmost") as? Bool ?? false])
    kill(getpid(), a[1] == "leave-asked" ? SIGTERM : SIGKILL); sleep(3)
case "risks": risks(a[2])
case "held": held(pid_t(a[2])!, Int(a[3])!, a[4])
case "start": start(a[2] == "true", a[3], a.count > 4 ? a[4] : nil)
case "shown": shown(a[2])
case "order": order()
case "watch": watch()
case "extras": extras(a[2])
case "about": about(pid_t(a[2])!)
case "back": back(pid_t(a[2])!, a[3], pid_t(a[4])!, pid_t(a[5])!, pid_t(a[6])!)
case "lift": lift(pid_t(a[2])!, main: a.count > 3)
case "click": click(Double(a[2])!, Double(a[3])!)
case "quit": NSRunningApplication.runningApplications(withBundleIdentifier: a[2]).forEach { $0.terminate() }; say([:])
case "tap": tap(Int(a[2])!)
case "known": known(a[2])
// Ends as a phase begins, once the menu has been seen open.
case "die":
    let pid = pid_t(a[2])!, p = popup(pid); if a.count > 4 { guardian(pid) }; let cover = Covered(pid)
    let r = candidate(pid, p, "Team") { if $0 == a[3] { usleep(4000); say(["ended": a[3], "menu seen": cover.menuSeen]); kill(getpid(), SIGKILL); sleep(3) } }
    say(["error": "it never came to \(a[3]): \(r.says)"])
case "state": let pid = pid_t(a[2])!; say(["shows": str(popup(pid), "AXValue"), "over it": above(pid).map { Int($0.id) }, "menu open": menuShown(pid), "believes it is active": get(AXUIElementCreateApplication(pid), "AXFrontmost") as? Bool ?? false, "in front": front() == pid])
default:
    let pid = pid_t(a[2])!, p = popup(pid); if a[1] == "shut" { remember(pid, p) }; say(["ready": a[1]]); _ = readLine()
    for i in 0..<Int(a[3])! {
        let options = ["Team", "Enterprise", "Free"].filter { $0 != str(p, "AXValue") }
        say(["next": i]); say(choose(a[1], pid, p, options[i % options.count])); usleep(UInt32.random(in: 300_000...1_100_000))
    }
}
