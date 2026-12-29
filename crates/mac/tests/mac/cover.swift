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
app.activate(ignoringOtherApps: true)
try? "\(getpid())".write(toFile: CommandLine.arguments[1], atomically: true, encoding: .utf8)
app.run()
