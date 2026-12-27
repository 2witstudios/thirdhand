import CoreGraphics
import Foundation

/// Holds back what the person types and clicks while an app behind them has a menu open, which would swallow it,
/// and passes it on in the same order once the menu is gone. It is kept only in memory, and for well under a second.
final class Held {
    private static let kinds: [CGEventType] = [.keyDown, .keyUp, .flagsChanged, .leftMouseDown, .leftMouseUp, .leftMouseDragged]
    private var events: [CGEvent] = []
    private var tap: CFMachPort?
    private var loop: CFRunLoop?
    private let ready = DispatchSemaphore(value: 0), done = DispatchSemaphore(value: 0)

    init() {
        let mask = Held.kinds.reduce(CGEventMask(0)) { $0 | 1 << $1.rawValue }
        tap = CGEvent.tapCreate(tap: .cgSessionEventTap, place: .headInsertEventTap, options: .defaultTap, eventsOfInterest: mask, callback: { _, kind, event, me in
            guard Held.kinds.contains(kind), let copy = event.copy() else { return Unmanaged.passUnretained(event) }
            Unmanaged<Held>.fromOpaque(me!).takeUnretainedValue().events.append(copy)
            return nil
        }, userInfo: Unmanaged.passUnretained(self).toOpaque())
        guard let tap else { return }
        Thread { [self] in
            loop = CFRunLoopGetCurrent()
            CFRunLoopAddSource(loop, CFMachPortCreateRunLoopSource(nil, tap, 0), .commonModes)
            ready.signal()
            CFRunLoopRun()
            done.signal()
        }.start()
        ready.wait()
    }

    func passOn() {
        guard let tap else { return }
        CGEvent.tapEnable(tap: tap, enable: false)
        CFRunLoopStop(loop); done.wait()
        CFMachPortInvalidate(tap)
        events.forEach { $0.post(tap: .cgSessionEventTap) }
    }
}
