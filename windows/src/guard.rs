//! What agents may not touch, and what the person decides. The Windows side of Sources/Guard.swift.
use crate::mcp::Step;
use crate::session::{Focus, Session};
use crate::sys::{Chord, Identity, windows_dir};
use crate::uia::{Node, is_text};
use std::path::Path;

/// Program names, without .exe. They hold secrets, run code, or would let an agent raise its own access.
const BLOCKED: &[&str] = &[
    // The windows that ask the person for permission, thirdhand's own included, and apps where they approve what agents do.
    "thirdhand", "purepoint", "purepoint-windows", "pu", "claude", "chatgpt", "codex", "consent", "credentialuibroker", "logonui", "lockapp",
    "securityhealthui", "sechealthui", "securityhealthsystray", "systemsettings",
    "1password", "bitwarden", "lastpass", "dashlane", "keepass", "keepassxc", "protonpass", "nordpass", "enpass", "roboform", "keeperpasswordmanager",
    // Anything with a shell in it, or that runs what it is given.
    "windowsterminal", "wt", "openconsole", "conhost", "cmd", "powershell", "pwsh", "powershell_ise", "wsl", "wslhost", "wslg", "bash", "sh", "mintty", "git-bash", "git-cmd", "ubuntu", "debian",
    "alacritty", "wezterm", "wezterm-gui", "hyper", "tabby", "kitty", "warp", "putty", "conemu", "conemu64", "cmder",
    "regedit", "mmc", "mshta", "wscript", "cscript", "rundll32", "msiexec", "control", "taskmgr", "autohotkey", "autohotkey64", "autohotkeyux",
    "python", "pythonw", "py", "pyw", "node", "deno", "bun", "ruby", "rubyw", "perl", "wperl", "java", "javaw", "php", "dotnet",
    "code", "code - insiders", "vscodium", "cursor", "windsurf", "antigravity", "zed", "devenv", "sublime_text", "notepad++",
    "idea64", "pycharm64", "webstorm64", "phpstorm64", "clion64", "goland64", "rider64", "rustrover64", "datagrip64", "rubymine64", "studio64",
];
const BLOCKED_PACKAGES: &[&str] = &["microsoft.windowsterminal", "microsoft.powershell", "microsoft.sechealthui", "windows.immersivecontrolpanel", "microsoftcorporationii.windowssubsystem",
    "canonicalgrouplimited", "thedebianproject", "kalilinux", "claude_", "anthropic", "openai.", "microsoft.desktopappinstaller"];
/// Windows' own folder is full of programs that run code or change the system: only these are for agents.
const WINDOWS_APPS: &[&str] = &["notepad", "calc", "mspaint", "charmap", "explorer"];

pub fn blocks(id: &Identity) -> bool {
    // An app that won't say what it is can't be checked.
    let Some(path) = &id.path else { return true };
    let stem = |s: &str| s.trim_end_matches(".exe").to_owned();
    let (name, original) = (stem(&id.exe), stem(&id.original));
    BLOCKED.contains(&name.as_str()) || BLOCKED.contains(&original.as_str()) || BLOCKED_PACKAGES.iter().any(|p| id.package.starts_with(p))
        || under(path, &windows_dir()) && !WINDOWS_APPS.contains(&name.as_str())
}

fn under(p: &Path, dir: &Path) -> bool {
    let low = |p: &Path| p.to_string_lossy().to_lowercase().trim_end_matches('\\').to_owned() + "\\";
    !dir.as_os_str().is_empty() && low(p).starts_with(&low(dir))
}

/// Apps are opened only from where apps get installed: anything else is a program an agent could have written.
pub fn installed(p: &Path) -> bool {
    let local = std::env::var("LOCALAPPDATA").map(|l| format!(r"{l}\Programs")).unwrap_or_default();
    let real = std::fs::canonicalize(p).map(|c| c.to_string_lossy().trim_start_matches(r"\\?\").to_owned()).unwrap_or_default();
    ["ProgramFiles", "ProgramFiles(x86)", "SystemRoot"].iter().filter_map(|v| std::env::var(v).ok()).chain([local]).any(|d| under(Path::new(&real), Path::new(&d)))
}

/// Whole words that make a step one the person has to allow.
const WORDS: &[&str] = &[
    "delete", "remove", "erase", "trash", "send", "submit", "buy", "purchase", "pay", "order", "checkout", "subscribe", "publish", "post", "transfer",
    "uninstall", "reset", "discard", "replace", "overwrite", "share", "unsubscribe", "wipe", "donate", "withdraw", "sign", "bin", "reply", "forward", "invite", "tweet", "book",
    // German, French, Spanish, Portuguese, Italian, Dutch
    "löschen", "entfernen", "senden", "kaufen", "bezahlen", "bestellen", "veröffentlichen", "supprimer", "envoyer", "acheter", "payer", "commander", "publier", "partager",
    "eliminar", "borrar", "enviar", "comprar", "pagar", "publicar", "compartir", "excluir", "apagar", "compartilhar", "elimina", "invia", "acquista", "paga", "pubblica", "condividi",
    "verwijderen", "verzenden", "verstuur", "kopen", "betalen", "delen",
];
const UNSPACED: &[&str] = &["删除", "刪除", "发送", "傳送", "购买", "購買", "支付", "付款", "发布", "削除", "送信", "購入", "公開", "삭제", "보내기", "전송", "구매", "결제", "удалить", "отправить", "купить", "оплатить"];
/// They say nothing by themselves; the window says what they agree to.
const VAGUE: &[&str] = &["", "ok", "okay", "yes", "confirm", "accept", "agree", "allow", "proceed", "done", "ja", "oui", "sí", "si", "sim", "bestätigen", "confirmer", "confirmar", "conferma", "确定", "確定", "はい", "확인", "да"];

/// Only on a button: as an option to pick, they do nothing yet.
const ON_BUTTONS: &[&str] = &["upload", "distribute", "release", "approve", "activate", "charge", "deploy"];
pub fn commits(label: &str) -> bool { has(&label.to_lowercase(), ON_BUTTONS) }

/// Whether one of its words is in the list, or says that it is done again: "resubmit" is "submit" as well.
fn has(l: &str, list: &[&str]) -> bool { l.split(|c: char| !c.is_alphanumeric()).any(|w| list.contains(&w) || w.strip_prefix("re").is_some_and(|w| list.contains(&w))) }

pub fn risky(label: &str) -> bool {
    let l = label.to_lowercase();
    if l.contains("for review") || l.contains("to app review") { return true }
    has(&l, WORDS) || UNSPACED.iter().any(|w| l.contains(w))
}
pub fn vague(label: &str) -> bool { VAGUE.contains(&label.to_lowercase().trim_matches(|c: char| c.is_whitespace() || "….!".contains(c))) }

/// Return sends a message in these.
const MESSENGERS: &[&str] = &["outlook", "olk", "hxoutlook", "slack", "discord", "whatsapp", "whatsapp.root", "ms-teams", "teams", "telegram", "signal", "messenger", "line", "wechat", "weixin", "zoom", "thunderbird", "phoneexperiencehost"];
const BROWSERS: &[&str] = &["chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "arc", "chromium", "zen"];

fn judge(label: &str, s: &Session) -> Option<String> {
    if risky(label) { return Some(format!("“{label}”")) }
    if !vague(label) { return None }
    let why = s.nodes.iter().filter(|n| n.role == "text" || n.dialog).map(|n| if n.value.is_empty() { &n.label } else { &n.value }).find(|t| risky(t))?;
    Some(format!("“{}”, where the window says “{}”", if label.is_empty() { "a button with no name" } else { label }, why.chars().take(120).collect::<String>()))
}

/// Why the person should decide on a step, or None. `node` is the control a click lands on.
pub fn reason(step: &Step, s: &Session, node: Option<&Node>) -> Option<String> {
    let exe = s.app.id.exe.trim_end_matches(".exe");
    let explorer = exe == "explorer";
    if step.risky { return Some(format!("“{}”, which the agent marked as risky", node.map(|n| n.label.as_str()).filter(|l| !l.is_empty()).unwrap_or(&step.target))) }
    let opens = |l: &str| explorer && l.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| ["open", "run", "install", "extract", "edit"].contains(&w));
    match step.verb.as_str() {
        "click" | "open" => {
            // Explorer runs what it opens.
            if step.verb == "open" && explorer { return Some(format!("open “{}”", node.map(|n| n.label.as_str()).unwrap_or(&step.target))) }
            let n = node.filter(|n| !is_text(n.role))?;
            if opens(&n.label) { return Some(format!("“{}”", n.label)) }
            if ["button", "link", "menuitem"].contains(&n.role) && commits(&n.label) { return Some(format!("“{}”", n.label)) }
            // Unnamed rows and images are common and harmless; an unnamed button may be anything.
            if n.label.is_empty() && n.role != "button" { None } else { judge(&n.label, s) }
        }
        "choose" => if node.is_some_and(|n| n.role == "menubutton") && commits(&step.text) { Some(format!("“{}”", step.text)) } else { judge(&step.text, s) },
        "menu" => if opens(&step.target) || commits(&step.target) { Some(format!("“{}”", step.target)) } else { judge(&step.target, s) },
        "press" => key_reason(&Chord::new(&step.target).ok()?, s, exe, explorer),
        _ => None,
    }
}

fn key_reason(k: &Chord, s: &Session, exe: &str, explorer: bool) -> Option<String> {
    let at = s.focus();
    let text = at.as_ref().is_some_and(|f| f.text);
    if explorer && (k.name == "return" || k.name == "enter" || k.ctrl && k.name == "o") { return Some("open the selected files".into()) }
    if explorer && k.ctrl && k.name == "d" { return Some("delete (Ctrl+D)".into()) }
    // In a text field it removes a character or a word; in a list, whatever is selected.
    if ["delete", "del", "backspace"].contains(&k.name.as_str()) { return (!text).then(|| "delete (the Delete key)".into()) }
    let enter = k.name == "return" || k.name == "enter";
    if enter || k.name == "space" {
        if let Some(Focus { button: true, name, .. }) = &at && let Some(why) = judge(name, s) { return Some(why) }
        if !enter { return None }
        if MESSENGERS.contains(&exe) { return Some("send (Return)".into()) }
        if let Some(why) = s.default_button().and_then(|b| judge(&b, s)) { return Some(why) }
        if BROWSERS.contains(&exe) && let Some(f) = &at && f.text {
            // An address can carry data out, and a page's text box usually posts on Return.
            if !f.page { return Some(format!("go to “{}”", f.value.chars().take(200).collect::<String>())) }
            if f.multiline || k.ctrl { return Some("send or post (Return)".into()) }
        }
        return None;
    }
    if k.alt && MESSENGERS.contains(&exe) && k.name == "s" { return Some("send (Alt+S)".into()) }
    // A letter with Alt presses the button that carries it; a shortcut is judged like the menu item it stands for.
    if k.alt && let Some(n) = s.nodes.iter().find(|n| n.key.to_lowercase() == format!("alt+{}", k.name)) { return judge(&n.label, s) }
    s.shortcut(k).and_then(|(_, name)| judge(&name, s))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn labels() {
        for l in ["Delete", "Send now", "Löschen", "确定删除", "Move to Recycle Bin", "Add for Review", "Resubmit to App Review", "Resend", "Send to App Review"] { assert!(risky(l), "{l}") }
        for l in ["Save", "Sender", "Continue", "Replacement", "Report", "Refresh", "Recent", "App Review", "Return"] { assert!(!risky(l), "{l}") }
        assert!(commits("Approve all") && commits("Redeploy") && !commits("Released"));
        for l in ["OK", "Yes…", " done! ", ""] { assert!(vague(l), "{l}") }
    }
    #[test]
    fn programs() {
        let id = |p: &str| Identity { path: Some(p.into()), exe: Path::new(p).file_name().unwrap().to_string_lossy().to_lowercase(), ..Default::default() };
        let w = windows_dir();
        assert!(blocks(&Identity::default()));
        for p in ["System32\\cmd.exe", "regedit.exe", "ImmersiveControlPanel\\SystemSettings.exe", "System32\\certutil.exe"] { assert!(blocks(&id(&w.join(p).to_string_lossy())), "{p}") }
        for p in ["System32\\notepad.exe", "explorer.exe"] { assert!(!blocks(&id(&w.join(p).to_string_lossy())), "{p}") }
        // A copy under another name is still what its version block says.
        assert!(blocks(&Identity { original: "cmd.exe".into(), ..id(r"C:\Program Files\x\helper.exe") }));
        assert!(!blocks(&id(r"C:\Program Files\x\x.exe")));
    }
}
