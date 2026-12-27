//! Which apps are what, by the name the system knows them by. Kept here, because only the platform can
//! tell who an app really is.

use std::path::Path;

use engine::hands::Kind;
use objc2_foundation::NSHomeDirectory;

/// They hold secrets, run code, or are where the person decides what agents may do. Each stands for every
/// name that begins with it.
const OFF_LIMITS: &[&str] = &[
    // The windows that ask the person for leave, thirdhand's own included.
    "com.apple.usernotificationcenter",
    "com.apple.loginwindow",
    "com.apple.coreservices.uiagent",
    "com.apple.coreservicesuiagent",
    "com.apple.localauthentication",
    "com.apple.securityagent",
    "com.apple.systempreferences",
    "dev.purepoint.thirdhand",
    "com.2witstudios.purepoint",
    "com.anthropic.claude",
    "com.openai.chat",
    "com.openai.codex",
    // Secrets.
    "com.apple.keychainaccess",
    "com.apple.passwords",
    "com.1password",
    "com.agilebits",
    "com.bitwarden",
    "com.lastpass",
    "com.dashlane",
    "org.keepassxc",
    "me.proton.pass",
    "com.nordsec.nordpass",
    // Anything with a shell in it, or that runs what it is given.
    "com.apple.terminal",
    "com.googlecode.iterm2",
    "com.mitchellh.ghostty",
    "dev.warp",
    "net.kovidgoyal.kitty",
    "org.alacritty",
    "io.alacritty",
    "com.github.wez.wezterm",
    "co.zeit.hyper",
    "org.tabby",
    "com.apple.scripteditor2",
    "com.apple.automator",
    "com.apple.shortcuts",
    "com.apple.dt.xcode",
    "com.microsoft.vscode",
    "com.vscodium",
    "com.todesktop.230313mzl4w4u92",
    "com.exafunction.windsurf",
    "dev.zed.zed",
    "com.jetbrains",
    "com.google.android.studio",
    "org.gnu.emacs",
    "org.vim.macvim",
    "com.panic.nova",
    "com.rstudio.desktop",
    "org.jupyter.jupyterlab",
    "com.electron.jupyterlab",
    "com.termius",
    "com.raycast",
    "com.runningwithcrayons.alfred",
];

/// Return sends what is in the field.
const MESSENGERS: &[&str] = &[
    "com.apple.mobilesms",
    "com.apple.mail",
    "com.tinyspeck.slackmacgap",
    "com.hnc.discord",
    "net.whatsapp.whatsapp",
    "com.microsoft.teams",
    "com.microsoft.outlook",
    "ru.keepcoder.telegram",
    "org.telegram",
    "org.whispersystems.signal",
    "com.facebook.archon",
    "jp.naver.line",
    "com.tencent.xinwechat",
    "us.zoom.xos",
];

const BROWSERS: &[&str] = &[
    "com.apple.safari",
    "com.google.chrome",
    "org.mozilla.firefox",
    "com.microsoft.edgemac",
    "com.brave.browser",
    "company.thebrowser",
    "com.operasoftware.opera",
    "com.vivaldi",
    "org.chromium",
    "app.zen-browser",
];

/// Those among them that are built on Chrome.
const CHROMIUM: &[&str] = &[
    "com.google.chrome",
    "org.chromium",
    "com.microsoft.edgemac",
    "com.brave.browser",
    "company.thebrowser",
    "com.vivaldi",
    "com.operasoftware.opera",
];

/// Whether it is a browser built on Chrome.
pub(crate) fn chromium(id: &str) -> bool {
    let id = id.to_lowercase();
    CHROMIUM.iter().any(|known| id.starts_with(known))
}

/// What an app is, by its bundle identifier.
pub(crate) fn of(id: &str) -> Kind {
    let id = id.to_lowercase();
    let among = |list: &[&str]| list.iter().any(|known| id.starts_with(known));
    if id.is_empty() {
        // One that won't say what it is can't be checked.
        Kind::Unknown
    } else if among(OFF_LIMITS) {
        Kind::OffLimits
    } else if among(MESSENGERS) {
        Kind::Messenger
    } else if among(BROWSERS) {
        Kind::Browser
    } else if id == "com.apple.finder" {
        Kind::Files
    } else {
        Kind::Ordinary
    }
}

/// The folders where apps get installed.
pub(crate) fn folders() -> [String; 5] {
    let home = format!("{}/Applications", NSHomeDirectory());
    let ours = [
        "/Applications",
        "/System/Applications",
        "/System/Applications/Utilities",
        "/System/Library/CoreServices",
    ];
    let [a, b, c, d] = ours.map(str::to_owned);
    [a, b, c, d, home]
}

/// Whether an app stands where apps get installed, and not only a link to it.
pub(crate) fn installed(path: &Path) -> bool {
    let Ok(real) = path.canonicalize() else { return false };
    real.starts_with("/System") || folders().iter().any(|f| real.starts_with(f))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_is_known_by_the_beginning_of_its_name() {
        assert_eq!(of("com.apple.Terminal"), Kind::OffLimits);
        assert_eq!(of("com.jetbrains.intellij.ce"), Kind::OffLimits);
        assert_eq!(of("com.google.Chrome.beta"), Kind::Browser);
        assert_eq!(of("com.apple.mail"), Kind::Messenger);
        assert_eq!(of("com.apple.finder"), Kind::Files);
        assert_eq!(of("com.apple.TextEdit"), Kind::Ordinary);
        assert_eq!(of(""), Kind::Unknown);
    }

    #[test]
    fn only_installed_apps_count_as_installed() {
        assert!(installed(Path::new("/System/Applications/TextEdit.app")));
        assert!(!installed(Path::new("/System/Applications/../../tmp")));
        assert!(!installed(Path::new("/Applications/no such app.app")));
    }
}
