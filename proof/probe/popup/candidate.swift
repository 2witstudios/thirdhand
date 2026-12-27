// The way we may choose: wait for a pause, open the list, read it, shut it, put their windows back, and press the item while it is shut.
import AppKit

func name(_ e: AXUIElement) -> String { ["AXTitle", "AXDescription", "AXValue"].lazy.map { str(e, $0) }.first { !$0.isEmpty } ?? "" }
func isPage(_ p: AXUIElement) -> Bool { settable(p, "AXValue") }  // only a browser says so, though setting it does nothing

/// Watches, about every 3 ms, which of their windows lie under the app's, and whether a menu is on the screen.
final class Covered {
    let pid: pid_t, theirs: [UInt32], first: UInt32?; private var under: [UInt32: Double] = [:], menu = 0.0, over = false; private let ended = DispatchSemaphore(value: 0); private(set) var menuSeen = false
    init(_ pid: pid_t) {
        let all = above(pid), f = front(); self.pid = pid; theirs = all.map(\.id); first = all.first { $0.pid == f }?.id
        Thread.detachNewThread { [self] in
            var last = now()
            while !over {
                let shown = onScreen(), t = now(), step = t - last, app = shown.firstIndex { $0.pid == pid && $0.layer == 0 }; last = t
                for w in theirs { if let i = shown.firstIndex(where: { $0.id == w }), let app, i > app { under[w, default: 0] += step } }
                if shown.contains(where: { $0.pid == pid && $0.layer == 101 }) { menu += step; menuSeen = true }
                usleep(2000)
            }
            ended.signal()
        }
    }
    func end() -> [String: Any] {
        over = true; ended.wait(); let ms = { (w: UInt32) in Int((self.under[w] ?? 0) * 1000) }
        return ["windows": theirs.count, "in order after": above(pid).map(\.id) == theirs, "front": first.map(ms) ?? -1, "others": theirs.filter { $0 != first }.map(ms), "menu": Int(menu * 1000)]
    }
}

struct Seen { let item: AXUIElement, name: String, enabled: Bool }
func readList(_ p: AXUIElement) -> [Seen] { menu(p).map(kids)?.map { Seen(item: $0, name: name($0), enabled: get($0, "AXEnabled") as? Bool ?? true) } ?? [] }

/// From before the name is read again until the press, or the last letter, has been handed over: when a change would go unseen.
var gapMs = 0.0

/// What it did, in words an agent would be told, and whether it says that it chose. `at` is called as each phase begins.
func candidate(_ pid: pid_t, _ p: AXUIElement, _ option: String, at: (String) -> Void = { _ in }) -> (chosen: Bool, says: String) {
    let page = isPage(p), theirs = above(pid)
    DispatchQueue.global().async { _ = press(p) }
    // An app behind sometimes misses the first press.
    if !until(0.7, 1000, { menuShown(pid) }) { DispatchQueue.global().async { _ = press(p) } }
    guard until(1.5, 1000, { menuShown(pid) }) else { return (false, "it opened no list") }
    at("open")
    var list: [Seen] = []; _ = until(0.5, 1000) { list = readList(p); return list.contains { !$0.name.isEmpty } }
    at("read")
    // Chrome's menu takes no AXCancel.
    if page { for down in [true, false] { CGEvent(keyboardEventSource: source, virtualKey: 53, keyDown: down)!.postToPid(pid) }; _ = until(1, 1000) { !menuShown(pid) } } else { shutMenu(pid, p) }
    guard !menuShown(pid) else { return (false, "its list won't shut") }
    at("shut"); raise(theirs, over: pid); at("raised")
    guard let it = list.first(where: { $0.name == option }) else { return (false, "no “\(option)”; there are \(list.map(\.name))") }
    guard it.enabled else { return (false, "“\(option)” is disabled") }
    // An item is a place in the list, so what stands there now has to be read again.
    let looked = now()
    guard name(it.item) == option else { return (false, "the list changed: “\(name(it.item))” is there now") }
    at("gap"); let answer = press(it.item); gapMs = (now() - looked) * 1000; at("pressed")
    if until(1, 2000, { str(p, "AXValue") == option }) { return (true, "chose “\(option)”") }
    return (false, "pressed “\(option)” (\(answer)), but it shows “\(str(p, "AXValue"))”")
}

var typedLast = 0.0
/// For a page's closed list: Chrome adds a letter to those before it for a second, so that second has to be over.
func byLetters(_ pid: pid_t, _ p: AXUIElement, _ option: String, at: (String) -> Void = { _ in }) -> (chosen: Bool, says: String) {
    let left = typedLast + 1.2 - now(); if left > 0 { usleep(UInt32(left * 1e6)) }
    AXUIElementSetAttributeValue(p, "AXFocused" as CFString, kCFBooleanTrue)
    guard until(0.3, 5000, { get(p, "AXFocused") as? Bool == true }) else { return (false, "it can't be focused") }
    at("gap"); let looked = now(); type(option.lowercased(), to: pid, gap: 5000); typedLast = now(); gapMs = (typedLast - looked) * 1000
    if until(1, 5000, { str(p, "AXValue") == option }) { return (true, "chose “\(option)”") }
    return (false, "typed “\(option)”, but it shows “\(str(p, "AXValue"))”")
}

/// Everything that could make it choose wrong. What the app got decides.
func risks(_ kind: String) {
    let app = Told(kind); var p = popup(app.pid)
    typealias Way = (pid_t, AXUIElement, String, (String) -> Void) -> (chosen: Bool, says: String)
    var ways: [(String, Way)] = [("open, read, shut, press", { candidate($0, $1, $2, at: $3) })]; if isPage(p) { ways.append(("typed", { byLetters($0, $1, $2, at: $3) })) }
    func one(_ way: Way, _ option: String, _ gap: @escaping () -> Void = {}) -> (String, String, [String]) {
        let n = app.seen().count, r = way(app.pid, p, option) { if $0 == "gap" { gap() } }; usleep(150_000); let got = app.chosen(after: n)
        let right = got.last == option
        return (r.chosen ? right ? "right" : got.isEmpty ? "SAID DONE, NOTHING HAPPENED" : "WRONG, NOT NOTICED" : got.isEmpty ? "nothing chosen, and said" : right ? "right, said not" : "wrong, and said", r.says, got)
    }
    for (way, choose) in ways {
        func cases(_ what: String, _ times: Int, _ each: (Int) -> (String, String, [String])) {
            var counts: [String: Int] = [:], says = "", got: [String] = []; for i in 0..<times { let r = each(i); counts[r.0, default: 0] += 1; (says, got) = (r.1, r.2) }
            say(["way": way, "case": what, "counts": counts, "says": says, "the app got": got])
        }
        func fresh() { app.tell("reset"); usleep(150_000); p = popup(app.pid) }
        fresh(); cases("ten in a row", 10) { i in one(choose, ["Team", "Enterprise", "Free"][i % 3]) }
        for change in ["add", "remove", "rename", "reorder", "rebuild"] { cases("\(change), in the gap", 5) { _ in fresh(); return one(choose, "Team") { app.tell(change) } } }
        if kind != "swiftui" { cases("made again as it opens, without Team", 5) { _ in fresh(); app.tell("stale"); return one(choose, "Team") } }
        cases("disabled", 5) { _ in fresh(); app.tell("disable"); return one(choose, "Team") }
        cases("the same name twice", 5) { _ in fresh(); app.tell("twice"); return one(choose, "Team") }
    }
    app.end()
}
