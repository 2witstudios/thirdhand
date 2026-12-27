import AppKit
import ApplicationServices

/// Chooses one file in the system's window for that, by its full path and from behind. A file is told by its number on the
/// disk, which the window gives for each: two can have one name, and a wrong file on a page is worse than none.
enum Files {
    /// The button that takes what is selected. Its words differ from app to app.
    static func takes(_ n: Node, _ app: AXUIElement) -> Bool {
        n.role == "AXButton" && AX.string(n.el.ax, "AXIdentifier") == "OKButton" && window(app) != nil
    }
    private static func window(_ app: AXUIElement) -> AXUIElement? { AX.sheet(app).flatMap { AX.string($0, "AXIdentifier") == "open-panel" ? $0 : nil } }

    static func choose(_ path: String, with button: Node, _ app: AXUIElement, _ popUps: PopUps, _ halt: @escaping () throws -> Void) throws {
        guard path.hasPrefix("/"), let real = realpath(path, nil) else { throw Fail("no file at \(path); give its full path") }
        defer { free(real) }
        let whole = String(cString: real), parts = whole.split(separator: "/").map(String.init)
        // Every folder on the way, and the file: "/", "/Users", …
        let steps = (0...parts.count).map { "/" + parts.prefix($0).joined(separator: "/") }, last = steps.count - 1
        guard last > 0 else { throw Fail("\(path) isn't a file") }
        guard let window = window(app) else { throw Fail("the window for choosing a file is gone") }
        let kept = ". Nothing was chosen, and the window is still open"

        let numbers = steps.map(number)
        /// Waits for one of these steps to be in the list, and gives the one that is nearest to the file.
        func seen(_ of: ClosedRange<Int>, _ seconds: Double) throws -> (step: Int, el: AXUIElement)? {
            let end = Date().addingTimeInterval(seconds)
            while true {
                var best: (step: Int, el: AXUIElement)?
                nearest(window, steps, numbers, of, &best)
                if best != nil || Date() > end { return best }
                try halt(); usleep(30_000)
            }
        }
        var missing = steps[1]
        func down(_ start: (step: Int, el: AXUIElement)?) throws -> AXUIElement? {
            guard var at = start else { return nil }
            while at.step < last {
                let next = at.step + 1
                try select(at.el, halt)
                var it = try seen(next...next, 0.7)
                if it == nil { unfold(at.el); it = try seen(next...next, 3) }
                guard let it else { missing = steps[next]; return nil }
                at = it
            }
            return at.el
        }
        // What the window shows already, then the nearest place in the sidebar. That gives only names, so the next step has
        // to be in what it shows. The disk can be missing there; the list of the folders above always ends with it.
        var found = try down(try seen(1...last, 0))
        for from in stride(from: last - 1, through: 0, by: -1) where found == nil {
            guard let place = place(window, called: FileManager.default.displayName(atPath: steps[from])) else { continue }
            AXUIElementSetAttributeValue(place, "AXSelected" as CFString, kCFBooleanTrue)
            found = try down(try seen((from + 1)...(from + 1), 2))
        }
        if found == nil, let above = child(window, "where popup") {
            let list = Node(el: El(ax: above), role: "AXPopUpButton", label: AX.name(above), value: AX.string(above, "AXValue"), enabled: true, selected: false, secure: false, depth: 0)
            try? popUps.choose(list, FileManager.default.displayName(atPath: "/"), halt); try halt()
            found = try down(try seen(1...1, 2))
        }
        guard let file = found else { throw Fail("the window shows no \(missing), which may be hidden\(kept)") }
        let selected = try select(file, halt)
        let end = Date().addingTimeInterval(2)
        while AX.get(button.el.ax, "AXEnabled") as? Bool != true {
            guard Date() < end else { throw Fail("the window doesn't take \(path): “\(button.label)” stays off\(kept)") }
            try halt(); usleep(20_000)
        }
        // Both once more, just before: the list may have been drawn anew.
        guard selected(), said(file) == numbers[last] else { throw Fail("the window doesn't show \(path) as the only one selected\(kept)") }
        AXUIElementPerformAction(button.el.ax, "AXPress" as CFString)
        guard Screen.wait(3, { self.window(app) == nil }) else { throw Fail("“\(button.label)” was pressed with \(path) selected, and the window is still open") }
    }

    /// Its list says that this failed when it worked, so only what is selected afterwards counts. Answers with that question.
    @discardableResult static func select(_ el: AXUIElement, _ halt: () throws -> Void) throws -> () -> Bool {
        func holds(_ seconds: Double, _ so: () -> Bool) throws -> Bool {
            let end = Date().addingTimeInterval(seconds)
            while !so() { if Date() > end { return false }; try halt(); usleep(20_000) }
            return true
        }
        let not = Fail("the window doesn't show “\(name(el))” as selected")
        var one = el, inside: [AXUIElement] = []
        for _ in 0..<6 {
            if AX.settable(one, "AXSelected") {
                AXUIElementSetAttributeValue(one, "AXSelected" as CFString, kCFBooleanTrue)
                let row = one, table = AX.get(row, "AXParent").map { $0 as! AXUIElement }
                let so = { let all = table.map { AX.elements($0, "AXSelectedRows") } ?? []; return AX.get(row, "AXSelected") as? Bool == true && all.count <= 1 }
                guard try holds(1, so) else { throw not }
                return so
            }
            // The list takes the row or the picture in it, by the view; never a list that lies between, which is all of them.
            if AX.string(one, "AXRole") != "AXList" { inside.insert(one, at: 0) }
            guard let up = AX.get(one, "AXParent") else { break }
            one = up as! AXUIElement
            guard AX.settable(one, "AXSelectedChildren") else { continue }
            let list = one
            for it in inside {
                AXUIElementSetAttributeValue(list, "AXSelectedChildren" as CFString, [it] as CFArray)
                let so = { let now = AX.elements(list, "AXSelectedChildren"); return now.count == 1 && inside.contains { CFEqual($0, now[0]) } }
                if try holds(0.5, so) { return so }
            }
            throw not
        }
        throw Fail("“\(name(el))” can't be selected in this view of the window")
    }

    private static func name(_ el: AXUIElement) -> String { let n = AX.string(el, "AXFilename"); return n.isEmpty ? AX.string(el, "AXValue") : n }
    /// `file:///.file/id=…`: which file it is, whatever it is called.
    /// Not by `fileReferenceURL()`: Swift makes a path of its answer again.
    private static func number(_ path: String) -> String? {
        (CFURLCreateFileReferenceURL(nil, URL(fileURLWithPath: path) as CFURL, nil)?.takeRetainedValue() as NSURL?)?.absoluteString.map(plain)
    }
    private static func said(_ el: AXUIElement) -> String? { (AX.get(el, "AXURL") as? NSURL).flatMap(number) }
    private static func number(_ url: NSURL) -> String? { url.isFileReferenceURL() ? url.absoluteString.map(plain) : url.path.flatMap(number) }
    /// Only some views end a folder's with a stroke.
    private static func plain(_ s: String) -> String { s.hasSuffix("/") ? String(s.dropLast()) : s }

    /// In a list, a folder's row can show what is in it; elsewhere it opens.
    private static func unfold(_ el: AXUIElement) {
        var at = el
        for _ in 0..<4 {
            if AX.settable(at, "AXDisclosing") { AXUIElementSetAttributeValue(at, "AXDisclosing" as CFString, kCFBooleanTrue); return }
            guard let up = AX.get(at, "AXParent") else { break }
            at = up as! AXUIElement
        }
        AXUIElementPerformAction(el, "AXOpen" as CFString)
    }

    private static let attrs = ["AXRole", "AXURL", "AXFilename", "AXValue", "AXChildren"] as CFArray
    private static func read(_ el: AXUIElement) -> (role: String, url: NSURL?, name: String?, value: String, kids: [AXUIElement])? {
        var raw: CFArray?
        guard AXUIElementCopyMultipleAttributeValues(el, attrs, AXCopyMultipleAttributeOptions(), &raw) == .success, let v = raw as? [Any], v.count == 5 else { return nil }
        return (v[0] as? String ?? "", v[1] as? NSURL, v[2] as? String, v[3] as? String ?? "", v[4] as? [AXUIElement] ?? [])
    }

    /// The entry of the window that is the furthest of these steps. The last column holds the newest folder, so from the end.
    private static func nearest(_ el: AXUIElement, _ steps: [String], _ numbers: [String?], _ of: ClosedRange<Int>, _ best: inout (step: Int, el: AXUIElement)?, _ depth: Int = 0) {
        guard depth < 20, best?.step != of.upperBound, let e = read(el) else { return }
        guard let url = e.url, let name = e.name else {
            for k in e.kids.reversed() { nearest(k, steps, numbers, of, &best, depth + 1) }
            return
        }
        // The folders at the top of the disk are joined from two volumes, and have two numbers. Going by the name leads at
        // worst nowhere: the file itself is told by its number.
        let it = number(url), step = of.last { numbers[$0] != nil && numbers[$0] == it || $0 == 1 && steps.count > 2 && steps[1] == "/" + name }
        if let step, step > best?.step ?? 0 { best = (step, el) }
    }

    private static func child(_ el: AXUIElement, _ id: String, _ depth: Int = 0) -> AXUIElement? {
        if AX.string(el, "AXIdentifier") == id { return el }
        guard depth < 4 else { return nil }
        for k in AX.elements(el, "AXChildren") { if let it = child(k, id, depth + 1) { return it } }
        return nil
    }

    /// A row of the sidebar. Files in a list have a name of their own beside the text that shows.
    private static func place(_ el: AXUIElement, called title: String, row: AXUIElement? = nil, _ depth: Int = 0) -> AXUIElement? {
        guard depth < 20, let e = read(el), e.name == nil else { return nil }
        if let row, e.role == "AXStaticText", e.value == title { return row }
        for k in e.kids { if let it = place(k, called: title, row: e.role == "AXRow" ? el : row, depth + 1) { return it } }
        return nil
    }
}
