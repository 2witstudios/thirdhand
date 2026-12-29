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
    // Where macOS runs another app's window for files.
    assert_eq!(of("com.apple.appkit.xpc.openAndSavePanelService"), Kind::OffLimits);
}

#[test]
fn only_installed_apps_count_as_installed() {
    assert!(installed(Path::new("/System/Applications/TextEdit.app")));
    assert!(!installed(Path::new("/System/Applications/../../tmp")));
    assert!(!installed(Path::new("/Applications/no such app.app")));
}
