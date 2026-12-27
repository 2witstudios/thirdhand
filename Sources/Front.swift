import AppKit

/// Whose app is in front, and giving it back. An agent has the front only while a step needs it.
final class Front {
    private(set) var theirs = Front.now
    private var checked = Date()

    static var now: NSRunningApplication? { DispatchQueue.main.sync { NSWorkspace.shared.frontmostApplication } }
    private static func since(_ types: CGEventType...) -> Double { types.map { CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: $0) }.min()! }
    // macOS brings both of these up to date only about every half second.
    /// How many keys the person has pressed. Ours, sent to one app, don't count.
    static var keys: UInt32 { CGEventSource.counterForEventType(.hidSystemState, eventType: .keyDown) }
    /// Keys typed now would land in the app that comes forward.
    static var typing: Bool { since(.keyDown) < 1 }

    /// If the app came forward by itself, put it back. A click or a cmd+tab since the last look may have been the person choosing it: then it is theirs.
    func keep(from s: Session) {
        let gap = Date().timeIntervalSince(checked)
        checked = Date()
        if AX.get(s.ax, "AXFrontmost") as? Bool != true || Front.since(.leftMouseDown, .flagsChanged) <= gap { theirs = Front.now } else { giveBack(from: s) }
    }

    func giveBack(from s: Session) {
        guard let theirs, theirs.processIdentifier != s.app.processIdentifier, AX.get(s.ax, "AXFrontmost") as? Bool == true else { return }
        AXUIElementSetAttributeValue(AXUIElementCreateApplication(theirs.processIdentifier), "AXFrontmost" as CFString, kCFBooleanTrue)
        s.handedBack = Date()
    }
}
