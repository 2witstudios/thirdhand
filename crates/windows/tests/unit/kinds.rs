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
