// `Cover <file> [once|level]`: a window over all of the screen, in front, and nothing in it.
import AppKit
let app = NSApplication.shared
app.setActivationPolicy(.regular)
let way = CommandLine.arguments.count > 2 ? CommandLine.arguments[2] : "again"
let screen = NSScreen.main!.frame
let window = NSWindow(contentRect: screen, styleMask: [.borderless], backing: .buffered, defer: false)
window.backgroundColor = .gray
window.isOpaque = true
if way == "level" { window.level = .floating }
window.setFrame(screen, display: true)
window.orderFrontRegardless()
if way == "again" {
    // As the app comes to the front macOS can put its window behind the one of the app that was there.
    NotificationCenter.default.addObserver(forName: NSApplication.didBecomeActiveNotification, object: nil, queue: .main) { _ in
        window.orderFrontRegardless()
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { window.orderFrontRegardless() }
    }
}
app.activate(ignoringOtherApps: true)
try? "\(getpid())".write(toFile: CommandLine.arguments[1], atomically: true, encoding: .utf8)
app.run()
