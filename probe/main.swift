import AppKit
func windows() -> [String] {
  let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
  return all.map { "\($0[kCGWindowOwnerName as String] ?? "?")/\($0[kCGWindowLayer as String] ?? "?")" }
}
let app = NSApplication.shared; app.setActivationPolicy(.accessory)
let board = NSPasteboard.general
func behaviour() -> String { if #available(macOS 15.4, *) { return "\(board.accessBehavior.rawValue)" } else { return "no such thing" } }
let before = windows()
print("behaviour before", behaviour())
let whole = CommandLine.arguments.count > 1
DispatchQueue.global().async {
  let began = Date()
  if whole { let text = board.string(forType: .string); print("contents after", Date().timeIntervalSince(began), text ?? "nothing") }
  else { for _ in 0..<200 { _ = board.types; _ = board.changeCount }
    print("200 times in", Date().timeIntervalSince(began), board.types?.map(\.rawValue) ?? []) }
}
DispatchQueue.main.asyncAfter(deadline: .now() + 5) {
  print("behaviour after", behaviour())
  print("new windows", windows().filter { !before.contains($0) })
  exit(0)
}
app.run()
