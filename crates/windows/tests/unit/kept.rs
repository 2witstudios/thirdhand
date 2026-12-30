use super::*;

#[test]
fn what_was_kept_is_read_until_it_is_forgotten() {
    let name = format!("test-{}", std::process::id());
    assert_eq!(read(&name), None);
    assert!(forget(&name), "what isn't there is forgotten");
    assert!(write(&name, "“ä” in C:\\a") && write(&name, "C:\\ü b"));
    assert_eq!(read(&name).as_deref(), Some("C:\\ü b"));
    assert!(forget(&name));
    assert_eq!(read(&name), None);
}
