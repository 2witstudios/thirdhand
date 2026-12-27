// A trial for HAND-7.1, not product code. One program plays thirdhand and app-store; `Built` says which.
// Everything that asks macOS for something runs on GitHub's hosted machines only.
import AppKit
import ServiceManagement

let args = Array(CommandLine.arguments.dropFirst())
let exe = Bundle.main.executableURL!.resolvingSymlinksInPath()
let app = exe.deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
let plist = "\(Built.id).plist"
let service = "\(Built.id).introduce"

func say(_ d: [String: Any]) -> String {
    String(decoding: try! JSONSerialization.data(withJSONObject: d, options: [.sortedKeys, .withoutEscapingSlashes]), as: UTF8.self)
}
func symbol<T>(_ name: String, _: T.Type) -> T? {
    dlsym(UnsafeMutableRawPointer(bitPattern: -2), name).map { unsafeBitCast($0, to: T.self) }
}
func name(_ pid: pid_t) -> String {
    var b = [CChar](repeating: 0, count: 4096)
    return proc_pidpath(pid, &b, 4096) > 0 ? (String(cString: b) as NSString).lastPathComponent : "?"
}
func responsible() -> String {
    typealias F = @convention(c) (pid_t) -> pid_t
    guard let f = symbol("responsibility_get_pid_responsible_for_pid", F.self) else { return "no such function" }
    let p = f(getpid())
    return p == getpid() ? "itself" : name(p)
}
/// What macOS says, and what a read of Finder says: 0 is an answer, -25211 is "not allowed".
func facts(_ more: [String: Any] = [:]) -> [String: Any] {
    var d: [String: Any] = ["program": exe.lastPathComponent, "version": Built.version, "pid": Int(getpid()),
                            "parent": name(getppid()), "responsible": responsible(), "trusted": AXIsProcessTrusted()]
    if let f = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.finder").first {
        var v: CFTypeRef?
        d["reads"] = Int(AXUIElementCopyAttributeValue(AXUIElementCreateApplication(f.processIdentifier), kAXRoleAttribute as CFString, &v).rawValue)
    }
    return d.merging(more) { $1 }
}
func run(_ program: URL, _ args: [String]) -> String {
    let p = Process(), out = Pipe()
    p.executableURL = program; p.arguments = args; p.standardOutput = out
    do { try p.run() } catch { return "\(error)" }
    let d = out.fileHandleForReading.readDataToEndOfFile()
    p.waitUntilExit()
    return String(decoding: d, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines) + (p.terminationStatus == 0 ? "" : " [ended \(p.terminationStatus)]")
}
func ms(_ since: DispatchTime) -> Int { Int((DispatchTime.now().uptimeNanoseconds - since.uptimeNanoseconds) / 1_000_000) }

/// Runs this program again in the same process, answerable for itself. Comes back only if that failed.
func cutLoose(_ args: [String]) -> String {
    typealias F = @convention(c) (UnsafeMutablePointer<posix_spawnattr_t?>, Int32) -> Int32
    guard let disclaim = symbol("responsibility_spawnattrs_setdisclaim", F.self) else { return "no such function" }
    var attr: posix_spawnattr_t?
    posix_spawnattr_init(&attr)
    posix_spawnattr_setflags(&attr, Int16(POSIX_SPAWN_SETEXEC))
    let said = disclaim(&attr, 1)
    if said != 0 { return "it said \(said)" }
    var argv: [UnsafeMutablePointer<CChar>?] = ([exe.path] + args).map { strdup($0) } + [nil]
    var pid: pid_t = 0
    return "spawn said \(posix_spawn(&pid, exe.path, nil, &attr, &argv, environ))"
}
/// The key on descriptor 3, as C13 has it. Only its length is told.
func key() -> Int {
    var b = [UInt8](repeating: 0, count: 4096)
    return read(3, &b, 4096)
}

// MARK: the agent

final class Agent: NSObject {
    var came: [(String, DispatchTime)] = []
    let lock = NSLock()
    func watch() {
        NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: nil) { n in
            let a = n.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
            self.lock.withLock { self.came.append((a?.bundleIdentifier ?? "?", .now())) }
        }
    }
    func bring(_ id: String) -> Any {
        guard let a = NSRunningApplication.runningApplications(withBundleIdentifier: id).first else { return "not running" }
        let from = DispatchTime.now()
        a.activate(options: [])
        while ms(from) < 1500 {
            if let c = lock.withLock({ came.last(where: { $0.1 >= from && $0.0 == id }) }) {
                return Int((c.1.uptimeNanoseconds - from.uptimeNanoseconds) / 1_000_000)
            }
            usleep(2000)
        }
        return "not within 1.5 s"
    }
    func answer(_ what: String) -> String {
        switch what {
        case "facts": return say(facts())
        case "child": return run(exe, ["facts"])
        case "store": return run(exe.deletingLastPathComponent().appendingPathComponent("app-store"), ["facts"])
        case "store-loose": return run(exe.deletingLastPathComponent().appendingPathComponent("app-store"), ["loose"])
        case "helper-loose": return run(app.appendingPathComponent("Contents/Helpers/app-store.app/Contents/MacOS/app-store"), ["loose"])
        case "front":
            let tries = (0..<5).map { _ in ["there": bring("com.apple.TextEdit"), "back": bring("com.apple.finder")] }
            return say(["ms": tries, "in front": NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? "nobody"])
        default: return "what?"
        }
    }
    var listener: xpc_connection_t?
    var term: DispatchSourceSignal?
    func serve() -> Never {
        let a = NSApplication.shared
        a.setActivationPolicy(.prohibited)
        watch()
        // It ends in its own time, 2 s, as after a running call.
        signal(SIGTERM, SIG_IGN)
        term = DispatchSource.makeSignalSource(signal: SIGTERM, queue: .global())
        term?.setEventHandler { sleep(2); try? "\(Built.version)\n".write(toFile: "/tmp/trial/ended", atomically: true, encoding: .utf8); exit(0) }
        term?.resume()
        listener = xpc_connection_create_mach_service(service, nil, UInt64(XPC_CONNECTION_MACH_SERVICE_LISTENER))
        xpc_connection_set_event_handler(listener!) { peer in
            guard xpc_get_type(peer) == XPC_TYPE_CONNECTION else { return }
            xpc_connection_set_event_handler(peer) { m in
                guard xpc_get_type(m) == XPC_TYPE_DICTIONARY, let w = xpc_dictionary_get_string(m, "what"), let r = xpc_dictionary_create_reply(m) else { return }
                let what = String(cString: w)
                DispatchQueue.global().async {
                    xpc_dictionary_set_string(r, "said", self.answer(what))
                    xpc_connection_send_message(peer, r)
                }
            }
            xpc_connection_resume(peer)
        }
        xpc_connection_resume(listener!)
        a.run()
        exit(0)
    }
}
func ask(_ what: String) -> String {
    let c = xpc_connection_create_mach_service(service, nil, 0)
    xpc_connection_set_event_handler(c) { _ in }
    xpc_connection_resume(c)
    let m = xpc_dictionary_create(nil, nil, 0)
    xpc_dictionary_set_string(m, "what", what)
    let from = DispatchTime.now(), done = DispatchSemaphore(value: 0)
    var said = ""
    xpc_connection_send_message_with_reply(c, m, .global()) { r in
        said = xpc_get_type(r) == XPC_TYPE_DICTIONARY ? xpc_dictionary_get_string(r, "said").map { String(cString: $0) } ?? "empty" : "no connection"
        done.signal()
    }
    return done.wait(timeout: .now() + 25) == .success ? "\(said) (after \(ms(from)) ms)" : "no answer in 25 s"
}

// MARK: the command line

func status() -> String { ["not registered", "enabled", "needs approval", "not found"][SMAppService.agent(plistName: plist).status.rawValue] }
func register() -> String {
    let from = DispatchTime.now()
    do { try SMAppService.agent(plistName: plist).register() } catch { let e = error as NSError; return "refused: \(e.domain) \(e.code) \(e.localizedDescription); \(status())" }
    return "registered in \(ms(from)) ms; \(status())"
}
func unregister() -> String {
    let from = DispatchTime.now(), done = DispatchSemaphore(value: 0)
    var said = "done"
    SMAppService.agent(plistName: plist).unregister { e in if let e = e as NSError? { said = "\(e.domain) \(e.code)" }; done.signal() }
    return done.wait(timeout: .now() + 20) == .success ? "\(said) in \(ms(from)) ms; \(status())" : "no answer in 20 s"
}

switch args.first {
case "serve": Agent().serve()
case "facts": print(say(facts()))
case "loose":
    // Loose first, and the key only then.
    if args.count == 1 { let why = cutLoose(["loose", "again"]); print("not loose: \(why)"); exit(3) }
    if AXIsProcessTrusted() { print(say(facts(["ends before the key": true]))); exit(4) }
    print(say(facts(["key": key()])))
case "ask": print(ask(args[1]))
case "register": print(register())
case "unregister": print(unregister())
case "post": DistributedNotificationCenter.default().postNotificationName(.init("com.apple.accessibility.api"), object: nil, userInfo: nil, deliverImmediately: true)
case "status": print(status())
case "swap":
    // By the program in the app that is replaced, as `thirdhand update` would. With `quiet` it doesn't register again.
    let quiet = args.count > 2
    if !quiet { print("old: \(unregister())") }
    let from = DispatchTime.now()
    let r = renamex_np(app.path, args[1], UInt32(RENAME_SWAP))
    print("swapped: \(r == 0 ? "yes" : String(cString: strerror(errno))) in \(ms(from)) ms")
    if !quiet { print("new: \(run(app.appendingPathComponent("Contents/MacOS/\(exe.lastPathComponent)"), ["register"]))") }
default: print("?"); exit(2)
}
