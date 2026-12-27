import AppKit

let help = """
thirdhand: lets agents use this Mac's apps in the background, over MCP.

  thirdhand mcp       the MCP server, for an agent's MCP settings
  thirdhand setup     ask macOS for the Accessibility permission
  thirdhand status    permission and stop state
  thirdhand stop      refuse everything until resumed (also ctrl+option+escape)
  thirdhand resume    asks you on screen first
  thirdhand quit

  claude mcp add thirdhand -- \(CommandLine.arguments[0]) mcp
"""

func die(_ s: String) -> Never { FileHandle.standardError.write(Data("thirdhand: \(s)\n".utf8)); exit(1) }

let args = Array(CommandLine.arguments.dropFirst())
if args == ["tidy"] { Helper.serve() }
if args.first == "serve" {
    let app = NSApplication.shared
    let host = Host(refuseAll: args.contains("--refuse-all"))
    app.delegate = host
    app.setActivationPolicy(.accessory)
    app.run()
    exit(0)
}
guard args.count == 1, ["mcp", "setup", "status", "stop", "resume", "quit"].contains(args[0]) else { print(help); exit(args.isEmpty || args[0].hasSuffix("help") ? 0 : 1) }

var link = connectSocket()
if link == nil {
    if args[0] == "quit" { exit(0) }
    // Started by launchd through its bundle, so macOS asks about thirdhand and not about whoever called it.
    let exe = URL(fileURLWithPath: Bundle.main.executablePath ?? CommandLine.arguments[0]).resolvingSymlinksInPath()
    let bundle = exe.deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    let p = Process()
    p.executableURL = URL(fileURLWithPath: "/usr/bin/open")
    p.arguments = ["-g", "-n", bundle.path, "--args", "serve"]
    try? p.run(); p.waitUntilExit()
    for _ in 0..<200 where link == nil { usleep(25_000); link = connectSocket() }
}
guard let sock = link else { die("its background app didn't start") }
signal(SIGPIPE, SIG_IGN)

if args[0] == "mcp" {
    // The app speaks MCP itself; this only joins it to the agent's stdin and stdout.
    Thread.detachNewThread { pump(0, sock); shutdown(sock, SHUT_WR) }
    pump(sock, 1)
    exit(0)
}
writeAll(sock, try JSONSerialization.data(withJSONObject: ["jsonrpc": "2.0", "id": 1, "method": "thirdhand/\(args[0])"]) + [10])
lines(sock) { line in
    guard let m = try? JSONSerialization.jsonObject(with: line) as? [String: Any] else { return }
    if let t = (m["result"] as? [String: Any])?["text"] as? String { print(t); exit(0) }
    die((m["error"] as? [String: Any])?["message"] as? String ?? "no answer")
}
die("no answer")
