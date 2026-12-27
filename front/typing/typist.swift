// For hosted machines only. Does one thing to a list on a page for each line it reads, as thirdhand would from behind:
//   app <bundle> | find <label> | focus | type <gap ms> <text> | whole <text> | set <text> | open <option or -> | value | front <bundle>
import AppKit
import ApplicationServices

guard ProcessInfo.processInfo.environment["RUNNER_ENVIRONMENT"] == "github-hosted" else { fatalError("only on a hosted machine") }
setvbuf(stdout, nil, _IOLBF, 0)
func ms() -> Double { Double(clock_gettime_nsec_np(CLOCK_UPTIME_RAW)) / 1e6 }
func get(_ e: AXUIElement, _ n: String) -> AnyObject? { var v: AnyObject?; return AXUIElementCopyAttributeValue(e, n as CFString, &v) == .success ? v : nil }
func words(_ e: AXUIElement, _ n: String) -> String { get(e, n) as? String ?? "" }
func inside(_ e: AXUIElement) -> [AXUIElement] { (get(e, "AXChildren") as? [AXUIElement]) ?? [] }
func first(_ e: AXUIElement, _ deep: Int = 0, _ fits: (AXUIElement) -> Bool) -> AXUIElement? {
    if fits(e) { return e }
    if deep < 40 { for c in inside(e) { if let f = first(c, deep + 1, fits) { return f } } }
    return nil
}
func running(_ bundle: String) -> NSRunningApplication? { NSRunningApplication.runningApplications(withBundleIdentifier: bundle).last }
/// An option's name, wherever it says it.
func name(_ e: AXUIElement) -> String { ["AXTitle", "AXValue", "AXDescription"].map { words(e, $0) }.first { !$0.isEmpty } ?? inside(e).map(name).first { !$0.isEmpty } ?? "" }
var pid: pid_t = 0, app = AXUIElementCreateSystemWide(), list: AXUIElement?
/// The menu that has the keyboard, by the app's own word.
func focusedMenu() -> AXUIElement? {
    guard let f = get(app, "AXFocusedUIElement") else { return nil }
    var e = f as! AXUIElement
    for _ in 0..<6 {
        if words(e, "AXRole") == "AXMenu" { return e }
        guard let up = get(e, "AXParent") else { return nil }
        e = up as! AXUIElement
    }
    return nil
}
/// Whether a list or a menu of this app is open over the windows.
func isOpen() -> Bool {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    return all.contains { ($0[kCGWindowOwnerPID as String] as? pid_t) == pid && ($0[kCGWindowLayer as String] as? Int ?? 0) >= 101 }
}
func post(_ code: CGKeyCode, _ text: String?) {
    let source = CGEventSource(stateID: .privateState)
    for down in [true, false] {
        let e = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down)!
        if let text { let u = Array(text.utf16); e.keyboardSetUnicodeString(stringLength: u.count, unicodeString: u) }
        e.postToPid(pid)
    }
}
/// The keys of the American layout, as a page can also ask which key it was.
let codes: [Character: CGKeyCode] = ["a": 0, "s": 1, "d": 2, "f": 3, "h": 4, "g": 5, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11, "q": 12, "w": 13, "e": 14, "r": 15, "y": 16, "t": 17, "1": 18, "2": 19, "3": 20, "4": 21, "6": 22, "5": 23, "9": 25, "7": 26, "8": 28, "0": 29, "o": 31, "u": 32, "i": 34, "p": 35, "l": 37, "j": 38, "k": 40, "n": 45, "m": 46, " ": 49, "ö": 31, "é": 14]
func does(_ line: String) -> String {
    let w = line.split(separator: " ", maxSplits: 1).map(String.init), what = w[0], rest = w.count > 1 ? w[1] : ""
    switch what {
    case "app":
        guard let r = running(rest) else { return "not running" }
        pid = r.processIdentifier; app = AXUIElementCreateApplication(pid); list = nil
        AXUIElementSetMessagingTimeout(app, 3)
        let a = AXUIElementSetAttributeValue(app, "AXEnhancedUserInterface" as CFString, kCFBooleanTrue), b = AXUIElementSetAttributeValue(app, "AXManualAccessibility" as CFString, kCFBooleanTrue)
        return "pid \(pid), pages asked for: \(a.rawValue) \(b.rawValue)"
    case "find":
        let from = ms()
        while ms() - from < 15000 {
            for window in (get(app, "AXWindows") as? [AXUIElement]) ?? [] {
                list = first(window) { words($0, "AXRole") == "AXPopUpButton" && [words($0, "AXTitle"), words($0, "AXDescription")].contains(rest) }
                if let list { return "found, shows \(words(list, "AXValue"))" }
            }
            usleep(200_000)
        }
        return "not found"
    default: break
    }
    if what == "front" { return "\(running(rest)?.activate(options: []) ?? false)" }
    guard let list else { return "no list" }
    switch what {
    case "focus":
        let e = AXUIElementSetAttributeValue(list, "AXFocused" as CFString, kCFBooleanTrue)
        usleep(150_000)
        return "\(e.rawValue), has it: \(get(list, "AXFocused") as? Bool ?? false)"
    case "type":
        let p = rest.split(separator: " ", maxSplits: 1).map(String.init), gap = UInt32(p[0])!
        for c in p[1] { post(codes[Character(c.lowercased())] ?? 0, String(c)); if gap > 0 { usleep(gap * 1000) } }
        return "sent"
    case "whole": post(0, rest); return "sent"
    case "set":
        var can = DarwinBoolean(false); AXUIElementIsAttributeSettable(list, "AXValue" as CFString, &can)
        return "settable \(can.boolValue), answered \(AXUIElementSetAttributeValue(list, "AXValue" as CFString, rest as CFString).rawValue)"
    case "value": return "\(words(list, "AXValue")) | open \(isOpen())"
    case "escape": post(53, nil); return "sent"
    case "inside":
        // The list is opened, the name typed there, and Return pressed. The page may hear only of the last.
        let from = ms()
        Thread.detachNewThread { AXUIElementPerformAction(list, "AXPress" as CFString) }
        while !isOpen(), ms() - from < 1500 { usleep(2000) }
        let seen = ms() - from
        guard isOpen() else { return "it didn't open" }
        for c in rest { post(codes[Character(c.lowercased())] ?? 0, String(c)) }
        post(36, "\r")
        while isOpen(), ms() - from < 3000 { usleep(2000) }
        let left = isOpen()
        if left { post(53, nil) }
        return String(format: "on screen after %.0f ms, shut %.0f ms after the press", seen, ms() - from) + (left ? ", STILL OPEN" : "")
    case "open":
        let from = ms()
        Thread.detachNewThread { AXUIElementPerformAction(list, "AXPress" as CFString) }
        var seen = -1.0, told = -1.0, items: [AXUIElement] = [], in_menu: AXUIElement?
        while ms() - from < 2000, told < 0 {
            if seen < 0, isOpen() { seen = ms() - from }
            // Where the options are differs: in the list, or in a menu of the app itself.
            in_menu = first(list, 36) { words($0, "AXRole") == "AXMenu" } ?? inside(app).first { words($0, "AXRole") == "AXMenu" } ?? focusedMenu()
            if let m = in_menu { items = inside(m); if items.contains(where: { !name($0).isEmpty }) { told = ms() - from } }
            usleep(2000)
        }
        var how = "nothing chosen"
        if rest != "-", let one = items.first(where: { name($0) == rest }) { how = "pressed: \(AXUIElementPerformAction(one, "AXPress" as CFString).rawValue)" }
        else if let m = in_menu { how += ", cancelled: \(AXUIElementPerformAction(m, "AXCancel" as CFString).rawValue)" } else { post(53, nil); how += ", Escape" }
        if let i = items.first, told < 0 {
            var all: CFArray?; AXUIElementCopyAttributeNames(i, &all)
            how += ", an item says " + ((all as? [String]) ?? []).map { "\($0)=\(get(i, $0).map { String("\($0)".prefix(30)) } ?? "-")" }.joined(separator: " ")
        }
        // Chrome's lists take no word but the key.
        let shut = ms()
        if isOpen() { usleep(100_000); if isOpen() { post(53, nil); how += ", Escape too" } }
        while isOpen(), ms() - shut < 1500 { usleep(2000) }
        return String(format: "on screen after %.0f ms, %d options told after %.0f ms, shut %.0f ms after the press; ", seen, items.count, told, ms() - from) + how + (isOpen() ? ", STILL OPEN" : "")
    default: return "?"
    }
}
print("trusted: \(AXIsProcessTrusted())")
while let line = readLine() { print(does(line)) }
