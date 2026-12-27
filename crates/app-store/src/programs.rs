//! The programs this tool starts. `curl` gets the token and `xcodebuild` the key, so they are the system's own, by
//! their full path: whatever is called so in another folder gets neither. And they get few of our variables: a secret
//! can be in any, and some would lead a program elsewhere, such as `CURL_CA_BUNDLE`, `DEVELOPER_DIR` and `PATH`.

use std::env;
use std::path::PathBuf;
use std::process::Command;

/// What a program needs to find the person's home, their language and their way to the internet.
const KEPT: [&str; 18] = [
    "HOME",
    "USER",
    "LOGNAME",
    "TMPDIR",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    // For Xcode, when the project uses packages from private repositories.
    "SSH_AUTH_SOCK",
    "https_proxy",
    "HTTPS_PROXY",
    "all_proxy",
    "ALL_PROXY",
    "no_proxy",
    "NO_PROXY",
    // Windows starts little without these.
    "SystemRoot",
    "TEMP",
    "TMP",
    "USERPROFILE",
];

/// Where the programs are.
#[derive(Clone, Debug, Default)]
pub struct Programs {
    instead: Option<PathBuf>,
}

impl Programs {
    /// Takes those that lie in this folder instead of the system's. For tests: nothing in the program itself says so.
    pub fn or_from(folder: PathBuf) -> Programs {
        Programs { instead: Some(folder) }
    }

    /// Ready to be started, with nothing said to it yet.
    pub(crate) fn command(&self, name: &str) -> Command {
        let other = self.instead.as_ref().map(|f| f.join(name)).filter(|p| p.is_file());
        let mut command = Command::new(other.unwrap_or_else(|| system(name)));
        command.env_clear().env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
        command.envs(KEPT.iter().filter_map(|n| Some((n, env::var_os(n)?))));
        command
    }
}

fn system(name: &str) -> PathBuf {
    if cfg!(windows) {
        return PathBuf::from(format!(r"C:\Windows\System32\{name}.exe"));
    }
    let folder = if ["sh", "ps"].contains(&name) { "/bin" } else { "/usr/bin" };
    PathBuf::from(folder).join(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_else_starts_a_program() {
        let sources = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
        for file in std::fs::read_dir(sources).unwrap().flatten().map(|f| f.path()) {
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            assert!(file.ends_with("programs.rs") || !text.contains("Command::new"), "{}", file.display());
        }
    }

    #[test]
    fn the_systems_own_with_few_variables() {
        for name in ["curl", "xcodebuild", "plutil", "ps", "sh"] {
            let command = Programs::default().command(name);
            assert!(PathBuf::from(command.get_program()).is_absolute(), "{name}");
            let given = command.get_envs().filter(|(_, value)| value.is_some());
            for (name, _) in given {
                let name = name.to_str().unwrap();
                assert!(name == "PATH" || KEPT.contains(&name), "{name}");
            }
        }
    }
}
