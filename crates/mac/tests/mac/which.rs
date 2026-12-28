//! Which macOS this is, where the two differ.

pub(crate) fn on_macos_15() -> bool {
    let said = std::process::Command::new("sw_vers").arg("-productVersion").output().unwrap();
    String::from_utf8_lossy(&said.stdout).starts_with("15.")
}
