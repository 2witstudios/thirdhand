import AppKit

/// What agents may not touch, and what the person decides.
enum Guard {
    /// Bundle ID prefixes. They hold secrets, run code, or would let an agent raise its own access.
    static let blocked = [
        // The windows that ask the person for permission, thirdhand's own included.
        "com.apple.usernotificationcenter", "com.apple.loginwindow", "com.apple.coreservices.uiagent", "com.apple.localauthentication", "com.apple.securityagent",
        "com.apple.systempreferences", "dev.purepoint.thirdhand", 
        // Apps that ask the person to approve what agents do.
        "com.2witstudios.purepoint", "com.anthropic.claude", "com.openai.chat", "com.openai.codex",
        "com.apple.keychainaccess", "com.apple.passwords", "com.1password", "com.agilebits", "com.bitwarden", "com.lastpass", "com.dashlane", "org.keepassxc", "me.proton.pass", "com.nordsec.nordpass",
        // Anything with a shell in it.
        "com.apple.terminal", "com.googlecode.iterm2", "com.mitchellh.ghostty", "dev.warp", "net.kovidgoyal.kitty", "org.alacritty", "io.alacritty", "com.github.wez.wezterm", "co.zeit.hyper", "org.tabby",
        "com.apple.scripteditor2", "com.apple.automator", "com.apple.shortcuts",
        "com.microsoft.vscode", "com.vscodium", "com.todesktop.230313mzl4w4u92", "com.exafunction.windsurf", "dev.zed.zed", "com.jetbrains",
    ]
    static func blocks(id: String?, name: String?) -> Bool {
        let id = (id ?? "").lowercased()
        // An app that won't say what it is can't be checked.
        return id.isEmpty || blocked.contains { id.hasPrefix($0) } || (name ?? "").lowercased() == "purepoint"
    }

    /// Apps are opened only from where apps get installed: anything else is a program an agent could have written.
    static func installed(_ url: URL) -> Bool {
        let p = url.resolvingSymlinksInPath().path
        return ["/Applications/", "/System/", NSHomeDirectory() + "/Applications/"].contains { p.hasPrefix($0) }
    }

    /// Whole words that make a step one the person has to allow.
    private static let words: Set<String> = [
        "delete", "remove", "erase", "trash", "send", "submit", "buy", "purchase", "pay", "order", "checkout", "subscribe", "publish", "post", "transfer",
        "uninstall", "reset", "discard", "replace", "overwrite", "share", "unsubscribe", "wipe", "donate", "withdraw", "sign", "bin", "reply", "forward", "invite", "tweet", "book",
        // German, French, Spanish, Portuguese, Italian, Dutch
        "löschen", "entfernen", "senden", "kaufen", "bezahlen", "bestellen", "veröffentlichen", "supprimer", "envoyer", "acheter", "payer", "commander", "publier", "partager",
        "eliminar", "borrar", "enviar", "comprar", "pagar", "publicar", "compartir", "excluir", "apagar", "compartilhar", "elimina", "invia", "acquista", "paga", "pubblica", "condividi",
        "verwijderen", "verzenden", "verstuur", "kopen", "betalen", "delen",
    ]
    private static let unspaced = ["删除", "刪除", "发送", "傳送", "购买", "購買", "支付", "付款", "发布", "削除", "送信", "購入", "公開", "삭제", "보내기", "전송", "구매", "결제", "удалить", "отправить", "купить", "оплатить"]
    /// They say nothing by themselves; the window says what they agree to.
    private static let vague: Set<String> = ["", "ok", "okay", "yes", "confirm", "accept", "agree", "allow", "proceed", "done", "ja", "oui", "sí", "si", "sim", "bestätigen", "confirmer", "confirmar", "conferma", "确定", "確定", "はい", "확인", "да"]

    /// Only on a button: as an option to pick, they do nothing yet.
    private static let onButtons: Set<String> = ["upload", "distribute", "release", "approve", "activate", "charge", "deploy"]
    static func commits(_ label: String) -> Bool { !onButtons.isDisjoint(with: parts(label.lowercased())) }

    /// Its words, and what each does again: "resubmit" is "submit" as well.
    private static func parts(_ l: String) -> [String] { l.components(separatedBy: CharacterSet.alphanumerics.inverted).flatMap { $0.hasPrefix("re") ? [$0, String($0.dropFirst(2))] : [$0] } }

    static func risky(_ label: String) -> Bool {
        let l = label.lowercased()
        if l.contains("for review") || l.contains("to app review") { return true }
        return !words.isDisjoint(with: parts(l)) || unspaced.contains { l.contains($0) }
    }
    static func vague(_ label: String) -> Bool { vague.contains(label.lowercased().trimmingCharacters(in: .whitespaces.union(CharacterSet(charactersIn: "….!")))) }

    /// Return sends a message in these.
    static let messengers = ["com.apple.mobilesms", "com.apple.mail", "com.tinyspeck.slackmacgap", "com.hnc.discord", "net.whatsapp.whatsapp", "com.microsoft.teams", "com.microsoft.outlook",
                             "ru.keepcoder.telegram", "org.telegram", "org.whispersystems.signal", "com.facebook.archon", "jp.naver.line", "com.tencent.xinwechat", "us.zoom.xos"]
    static let chromium = ["com.google.chrome", "org.chromium", "com.microsoft.edgemac", "com.brave.browser", "company.thebrowser", "com.vivaldi", "com.operasoftware.opera"]
    static let browsers = ["com.apple.safari", "com.google.chrome", "org.mozilla.firefox", "com.microsoft.edgemac", "com.brave.browser", "company.thebrowser", "com.operasoftware.opera", "com.vivaldi", "org.chromium", "app.zen-browser"]

    /// Why the person should decide on a step, or nil. `node` is the control a click lands on.
    static func reason(_ step: Step, _ s: Session, node: Node?) -> String? {
        let id = (s.app.bundleIdentifier ?? "").lowercased()
        func isOne(_ of: [String]) -> Bool { of.contains { id.hasPrefix($0) } }
        func judge(_ label: String) -> String? {
            if risky(label) { return "“\(label)”" }
            guard vague(label) else { return nil }
            let why = s.nodes.first { ["AXStaticText", "AXHeading"].contains($0.role) && risky($0.value.isEmpty ? $0.label : $0.value) }
            return why.map { "“\(label.isEmpty ? "a button with no name" : label)”, where the window says “\(($0.value.isEmpty ? $0.label : $0.value).prefix(120))”" }
        }
        if step.risky { return "“\(node?.label ?? step.target)”, which the agent marked as risky" }
        switch step.verb {
        case "click", "open":
            // Finder runs what it opens.
            if step.verb == "open", id == "com.apple.finder" { return "open “\(node?.label ?? step.target)”" }
            guard let node, !textRoles.contains(node.role) else { return nil }
            // Unnamed rows and images are common and harmless; an unnamed button may be anything.
            if ["AXButton", "AXLink", "AXMenuItem"].contains(node.role), commits(node.label) { return "“\(node.label)”" }
            return node.label.isEmpty && node.role != "AXButton" ? nil : judge(node.label)
        // What is picked there is a file, and the button says what becomes of it.
        case "choose" where node.map { Files.takes($0, s.ax) } == true: return commits(node!.label) ? "“\(node!.label)” \(step.text)" : judge(node!.label)
        case "choose": return node?.role == "AXMenuButton" && commits(step.text) ? "“\(step.text)”" : judge(step.text)
        case "menu":
            if id == "com.apple.finder", step.target.lowercased().contains("open") { return "“\(step.target)”" }
            return commits(step.target) ? "“\(step.target)”" : judge(step.target)
        case "press":
            let keys = step.target.lowercased().components(separatedBy: "+")
            let command = keys.contains("cmd") || keys.contains("command")
            if id == "com.apple.finder", command, keys.contains("o") || keys.contains("down") { return "open the selected files" }
            if keys.contains("delete") || keys.contains("backspace") {
                // In a text field it removes a character; in a list, whatever is selected.
                let role = AX.get(s.ax, "AXFocusedUIElement").map { AX.string($0 as! AXUIElement, "AXRole") } ?? ""
                return !command && textRoles.contains(role) ? nil : "delete (\(command ? "⌘⌫" : "⌫"))"
            }
            let enter = keys.contains("return") || keys.contains("enter")
            if enter || keys.contains("space") {
                let at = AX.get(s.ax, "AXFocusedUIElement").map { $0 as! AXUIElement }
                let role = at.map { AX.string($0, "AXRole") } ?? ""
                if role == "AXButton", let at, let why = judge(AX.name(at)) { return why }
                guard enter else { return nil }
                if isOne(messengers) { return "send (Return)" }
                if let w = AX.windows(s.ax).first, let b = AX.get(w, "AXDefaultButton"), let why = judge(AX.name(b as! AXUIElement)) { return why }
                if isOne(browsers), let at, textRoles.contains(role) {
                    // An address can carry data out, and a page's text box usually posts on Return.
                    if !AX.inside(at, "AXWebArea") { return "go to “\(AX.string(at, "AXValue").prefix(200))”" }
                    if role == "AXTextArea" || command { return "send or post (Return)" }
                }
            }
            return command ? s.shortcut(step.target).flatMap { judge(AX.string($0, "AXTitle")) } : nil
        default: return nil
        }
    }
}
