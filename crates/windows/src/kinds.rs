//! Which apps are what. Kept here, because only the platform can tell who an app really is.

use std::path::Path;

use engine::hands::Kind;

use crate::apps::Identity;

/// Programs, without `.exe`, that hold secrets, run code, or are where the person decides what agents do.
const OFF_LIMITS: &[&str] = &[
    // Where the person is asked for leave.
    "thirdhand",
    "purepoint",
    "purepoint-windows",
    "pu",
    "claude",
    "chatgpt",
    "codex",
    "consent",
    "credentialuibroker",
    "logonui",
    "lockapp",
    "securityhealthui",
    "sechealthui",
    "securityhealthsystray",
    "systemsettings",
    "1password",
    "bitwarden",
    "lastpass",
    "dashlane",
    "keepass",
    "keepassxc",
    "protonpass",
    "nordpass",
    "enpass",
    "roboform",
    "keeperpasswordmanager",
    // They have a shell in them, or run what they are given.
    "windowsterminal",
    "wt",
    "openconsole",
    "conhost",
    "cmd",
    "powershell",
    "pwsh",
    "powershell_ise",
    "wsl",
    "wslhost",
    "wslg",
    "bash",
    "sh",
    "mintty",
    "git-bash",
    "git-cmd",
    "ubuntu",
    "debian",
    "alacritty",
    "wezterm",
    "wezterm-gui",
    "hyper",
    "tabby",
    "kitty",
    "warp",
    "putty",
    "conemu",
    "conemu64",
    "cmder",
    "regedit",
    "mmc",
    "mshta",
    "wscript",
    "cscript",
    "rundll32",
    "msiexec",
    "control",
    "taskmgr",
    "autohotkey",
    "autohotkey64",
    "autohotkeyux",
    "python",
    "pythonw",
    "py",
    "pyw",
    "node",
    "deno",
    "bun",
    "ruby",
    "rubyw",
    "perl",
    "wperl",
    "java",
    "javaw",
    "php",
    "dotnet",
    "code",
    "code - insiders",
    "vscodium",
    "cursor",
    "windsurf",
    "antigravity",
    "zed",
    "devenv",
    "sublime_text",
    "notepad++",
    "idea64",
    "pycharm64",
    "webstorm64",
    "phpstorm64",
    "clion64",
    "goland64",
    "rider64",
    "rustrover64",
    "datagrip64",
    "rubymine64",
    "studio64",
];
/// The same, for apps from the Store, by the beginning of their name.
const OFF_LIMITS_PACKAGES: &[&str] = &[
    "microsoft.windowsterminal",
    "microsoft.powershell",
    "microsoft.sechealthui",
    "windows.immersivecontrolpanel",
    "microsoftcorporationii.windowssubsystem",
    "canonicalgrouplimited",
    "thedebianproject",
    "kalilinux",
    "claude_",
    "anthropic",
    "openai.",
    "microsoft.desktopappinstaller",
];
/// Windows' own folder is full of programs that run code or change the system. These don't.
const OF_WINDOWS: &[&str] = &["notepad", "calc", "mspaint", "charmap", "explorer"];
const MESSENGERS: &[&str] = &[
    "slack",
    "ms-teams",
    "teams",
    "discord",
    "telegram",
    "whatsapp",
    "whatsapp.root",
    "signal",
    "messenger",
    "skype",
    "element",
    "zoom",
    "viber",
    "line",
    "wechat",
    "weixin",
    "beeper",
    "threema",
    "mattermost",
    "zulip",
];
const BROWSERS: &[&str] = &[
    "chrome",
    "msedge",
    "firefox",
    "brave",
    "opera",
    "vivaldi",
    "arc",
    "chromium",
    "librewolf",
    "waterfox",
    "zen",
];

pub(crate) fn of(id: &Identity) -> Kind {
    let Some(path) = &id.path else { return Kind::Unknown };
    let named =
        |list: &[&str]| list.contains(&id.stem()) || list.contains(&id.original.trim_end_matches(".exe"));
    let packaged = OFF_LIMITS_PACKAGES.iter().any(|p| id.package.starts_with(p));
    let of_windows = under(path, &crate::apps::windows_folder()) && !OF_WINDOWS.contains(&id.stem());
    if named(OFF_LIMITS) || packaged || of_windows {
        Kind::OffLimits
    } else if named(MESSENGERS) {
        Kind::Messenger
    } else if named(BROWSERS) {
        Kind::Browser
    } else if id.stem() == "explorer" {
        Kind::Files
    } else {
        Kind::Ordinary
    }
}

fn under(path: &Path, folder: &Path) -> bool {
    let low = |p: &Path| p.to_string_lossy().to_lowercase().trim_end_matches('\\').to_owned() + "\\";
    !folder.as_os_str().is_empty() && low(path).starts_with(&low(folder))
}

/// Whether it stands where apps get installed. Anything else may be a program an agent wrote.
pub(crate) fn installed(path: &Path) -> bool {
    let real = std::fs::canonicalize(path).map(|p| crate::apps::plain(&p)).unwrap_or_default();
    let of = |name: &str| std::env::var_os(name).map(std::path::PathBuf::from);
    let mut folders: Vec<_> =
        ["ProgramFiles", "ProgramFiles(x86)", "SystemRoot"].iter().filter_map(|v| of(v)).collect();
    folders.extend(of("LOCALAPPDATA").map(|l| l.join("Programs")));
    folders.iter().any(|f| under(&real, f))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(path: &str, original: &str) -> Identity {
        Identity { path: Some(path.into()), original: original.into(), package: String::new() }
    }

    #[test]
    fn an_app_is_known_by_its_file_and_not_by_a_new_name() {
        assert_eq!(of(&app(r"C:\Tools\PowerShell.exe", "")), Kind::OffLimits);
        assert_eq!(of(&app(r"C:\Tools\calculator.exe", "cmd.exe")), Kind::OffLimits);
        assert_eq!(of(&Identity::default()), Kind::Unknown);
        assert_eq!(of(&app(r"C:\Apps\chrome.exe", "")), Kind::Browser);
        assert_eq!(of(&app(r"C:\Apps\Slack.exe", "")), Kind::Messenger);
        let windows = crate::apps::windows_folder();
        assert_eq!(of(&app(&windows.join("System32/ftp.exe").to_string_lossy(), "")), Kind::OffLimits);
        assert_eq!(of(&app(&windows.join("explorer.exe").to_string_lossy(), "")), Kind::Files);
        assert!(!installed(&std::env::temp_dir()));
    }
}
