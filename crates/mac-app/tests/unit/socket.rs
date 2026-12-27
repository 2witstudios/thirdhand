use super::*;

#[test]
fn a_lock_is_held_once() {
    let at = std::env::temp_dir().join(format!("thirdhand-lock-{}.sock", std::process::id()));
    let held = lock(&at).unwrap().unwrap();
    assert!(lock(&at).unwrap().is_none());
    drop(held);
    assert!(lock(&at).unwrap().is_some());
    std::fs::remove_file(at.with_extension("lock")).unwrap();
}
