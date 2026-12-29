// `Cover <file>`: a window over all of the screen, in front, and nothing in it.
import AppKit
let app = NSApplication.shared
app.setActivationPolicy(.regular)
let screen = NSScreen.main!.frame
let window = NSWindow(contentRect: screen, styleMask: [.borderless], backing: .buffered, defer: false)
window.backgroundColor = .gray
window.isOpaque = true
window.setFrame(screen, display: true)
window.orderFrontRegardless()
// As the app comes to the front macOS puts its window behind the one of the app that was there, also with nothing of thirdhand running:
// in 12 of 12 rounds without this, and in none of 12 with it (run 52472912284).
NotificationCenter.default.addObserver(forName: NSApplication.didBecomeActiveNotification, object: nil, queue: .main) { _ in
    window.orderFrontRegardless()
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { window.orderFrontRegardless() }
}
app.activate(ignoringOtherApps: true)
try? "\(getpid())".write(toFile: CommandLine.arguments[1], atomically: true, encoding: .utf8)
app.run()
