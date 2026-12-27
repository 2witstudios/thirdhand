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
    /// For how long the person has pressed no key and no button and moved nothing, in seconds. A pointer on its way is a click to come.
    static var still: Double { CGEventSource.buttonState(.combinedSessionState, button: .left) ? 0 : since(.keyDown, .leftMouseDown, .leftMouseUp, .mouseMoved, .leftMouseDragged, .scrollWheel) }
    /// Up to date at once, which `still` isn't.
    static var pointer: CGPoint { CGEvent(source: nil)?.location ?? .zero }

    /// Asked of macOS, never of the app: a busy one doesn't answer, and would seem to have gone back.
    static func has(_ s: Session) -> Bool { now?.processIdentifier == s.app.processIdentifier }

    /// If the app came forward by itself, put it back. A click or a cmd+tab since the last look may have been the person choosing it: then it is theirs.
    func keep(from s: Session) {
        let gap = Date().timeIntervalSince(checked)
        checked = Date()
        if !Front.has(s) || Front.since(.leftMouseDown, .flagsChanged) <= gap { theirs = Front.now } else { giveBack(from: s) }
    }

    /// Setting AXFrontmost on an app without a window, as Finder often is, answers that it worked and does nothing.
    func giveBack(from s: Session) {
        guard let theirs, theirs.processIdentifier != s.app.processIdentifier, Front.has(s) else { return }
        theirs.activate(options: [])
        s.handedBack = Date()
        // It takes some 60 ms. A call that began before then would take this app for the person's own.
        let end = Date().addingTimeInterval(0.5)
        while Front.has(s), Date() < end { usleep(5_000) }
    }
}
