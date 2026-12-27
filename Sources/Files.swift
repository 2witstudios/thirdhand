import AppKit
import ApplicationServices

/// The system's windows for choosing a file.
enum Files {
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
}
