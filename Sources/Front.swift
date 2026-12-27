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

    /// Asked of macOS first: an app busy saving doesn't answer for itself, and would seem to have gone back.
    private static func has(_ s: Session) -> Bool {
        now?.processIdentifier == s.app.processIdentifier || AX.get(s.ax, "AXFrontmost") as? Bool == true
    }
    /// A click or a cmd+tab since then may have been the person choosing an app.
    private static func chosen(since: Date) -> Bool { Front.since(.leftMouseDown, .flagsChanged) <= Date().timeIntervalSince(since) }

    /// If the app came forward by itself, put it back. If the person may have chosen it, it is theirs.
    func keep(from s: Session) {
        let before = checked
        checked = Date()
        if !Front.has(s) || Front.chosen(since: before) { theirs = Front.now } else { giveBack(from: s) }
    }

    /// Returns once the app is behind again, or the person has chosen one. macOS may take a moment over it.
    func giveBack(from s: Session) {
        guard let theirs, theirs.processIdentifier != s.app.processIdentifier else { return }
        let began = Date()
        while Front.has(s), Date().timeIntervalSince(began) < 1, !Front.chosen(since: began) {
            AXUIElementSetAttributeValue(AXUIElementCreateApplication(theirs.processIdentifier), "AXFrontmost" as CFString, kCFBooleanTrue)
            s.handedBack = Date()
            usleep(30_000)
        }
    }
}
