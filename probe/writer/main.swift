// The person's app: a text with the keyboard. Writes down the number of each key that reaches it. usage: Writer <log>
import AppKit
let app = NSApplication.shared; app.setActivationPolicy(.regular)
let log = CommandLine.arguments[1]; FileManager.default.createFile(atPath: log, contents: nil); let out = FileHandle(forWritingAtPath: log)!
let w = NSWindow(contentRect: NSRect(x: 620, y: 200, width: 300, height: 200), styleMask: [.titled], backing: .buffered, defer: false)
let v = NSTextView(frame: w.contentView!.bounds); w.contentView!.addSubview(v); w.title = "Writer"
NSEvent.addLocalMonitorForEvents(matching: .keyDown) { e in out.write("\(e.cgEvent?.getIntegerValueField(.eventSourceUserData) ?? -1)\n".data(using: .utf8)!); return e }
signal(SIGUSR1, SIG_IGN); let whole = DispatchSource.makeSignalSource(signal: SIGUSR1, queue: .main)
whole.setEventHandler { w.styleMask.insert(.resizable); w.collectionBehavior = .fullScreenPrimary; w.toggleFullScreen(nil) }; whole.resume()
w.makeKeyAndOrderFront(nil); w.makeFirstResponder(v); app.activate(ignoringOtherApps: true); app.run()
