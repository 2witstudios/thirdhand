// What the app was told, one JSON object a line: at (microseconds since 1970), app, what, control, value.
import AppKit

enum Log {
    static let app = CommandLine.arguments[1]
    private static let file: FileHandle = {
        FileManager.default.createFile(atPath: CommandLine.arguments[2], contents: nil)
        return FileHandle(forWritingAtPath: CommandLine.arguments[2])!
    }()

    static func write(_ what: String, _ control: String = "", _ value: Any = NSNull()) {
        let row: [String: Any] = ["at": Int(Date().timeIntervalSince1970 * 1_000_000), "app": app, "what": what, "control": control, "value": value]
        var line = try! JSONSerialization.data(withJSONObject: row, options: [.sortedKeys, .withoutEscapingSlashes])
        line.append(10)
        file.write(line)
    }

    /// Everything macOS sends, before the controls get it, and every change of the front.
    static func listen() {
        NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .leftMouseDown, .leftMouseUp, .rightMouseDown, .leftMouseDragged, .scrollWheel]) { e in
            switch e.type {
            case .keyDown: write("key", "", (e.modifierFlags.contains(.command) ? "⌘" : "") + (e.characters ?? ""))
            case .scrollWheel: write("scroll")
            default: write("mouse", "", ["kind": "\(e.type.rawValue)", "x": e.locationInWindow.x, "y": e.locationInWindow.y])
            }
            return e
        }
        for (name, what) in [(NSApplication.didBecomeActiveNotification, "front"), (NSApplication.didResignActiveNotification, "front lost")] {
            NotificationCenter.default.addObserver(forName: name, object: nil, queue: nil) { _ in write(what) }
        }
    }
}

/// The same in every app.
enum Content {
    static let plans = ["Free", "Team", "Enterprise"]
    static let orders = (1001...1200).map { "Parcel \($0)" }
    /// How long an answer takes.
    static let late = 0.8
    /// How many milliseconds after its button is pressed a note is cleared. A next step that doesn't wait for it is wiped out.
    static let clears = [50, 200, 700]

    static func attach() {
        let panel = NSOpenPanel()
        panel.begin { r in Log.write("attached", "Attach…", r == .OK ? panel.url!.path : NSNull()) }
    }
    /// The window is there, and drawn.
    static func ready() { DispatchQueue.main.async { Log.write("ready") } }
}
