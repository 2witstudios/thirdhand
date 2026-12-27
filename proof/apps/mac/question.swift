// Makes macOS ask the person something, and leaves the question open: may this app read the contacts? It reads none.
import AppKit
import Contacts

@main struct Question {
    static func main() {
        CNContactStore().requestAccess(for: .contacts) { _, _ in exit(0) }
        NSApplication.shared.run()
    }
}
