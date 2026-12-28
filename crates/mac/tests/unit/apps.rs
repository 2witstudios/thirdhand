use super::*;
use engine::hands::Kind;

#[test]
fn an_installed_app_is_found_by_its_files_name() {
    let path = installed_as("textedit").unwrap();
    let app = not_running(&path).unwrap();
    assert_eq!((app.name.as_str(), app.key.as_str()), ("TextEdit", "com.apple.TextEdit"));
    assert!(app.installed && !app.running && app.kind == Kind::Ordinary);
    assert_eq!(installed_as("no app has this name"), None);
    assert_eq!(installed_as("../TextEdit"), None);
}

#[test]
fn a_process_is_known_by_when_it_began() {
    let own = i32::try_from(std::process::id()).unwrap();
    let (began, _) = started(own).unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    assert!((now - 3600..=now).contains(&began), "{began} and it is {now}");
    assert_eq!(started(own), started(own));
    assert_eq!(started(i32::MAX), None);
    assert_ne!(is(own, "com.apple.finder"), Some(true));
}

#[test]
fn a_process_of_another_user_has_not_ended() {
    // The first one is root's and always there. The longer answer isn't given of it.
    assert_eq!(started(1), None);
    assert!(!ended(1) && there(1));
    assert!(ended(i32::MAX));
}

#[test]
fn a_process_that_ended_is_not_there() {
    assert!(there(std::process::id().try_into().unwrap()));
    let mut child = std::process::Command::new("sleep").arg("60").spawn().unwrap();
    let pid = child.id().try_into().unwrap();
    assert!(there(pid));
    child.kill().unwrap();
    // Nobody has asked yet what became of it, so its number is still taken.
    let end = clock::now() + std::time::Duration::from_secs(5);
    while there(pid) && clock::now() < end {
        std::thread::park_timeout(std::time::Duration::from_millis(1));
    }
    assert!(!there(pid));
    child.wait().unwrap();
}
