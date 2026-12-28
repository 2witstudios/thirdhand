use super::*;

#[test]
fn hears_a_file_come_and_go_and_the_wish_to_end() {
    let folder = std::env::temp_dir().join(format!("thirdhand-ear-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let ear = Ear::on(&folder).unwrap();
    std::fs::write(folder.join("stopped"), "").unwrap();
    assert_eq!(ear.next(), News::Folder);
    std::fs::remove_file(folder.join("stopped")).unwrap();
    assert_eq!(ear.next(), News::Folder);
    // SAFETY: to this process, which has a handler for it by now.
    unsafe { libc::kill(libc::getpid(), libc::SIGTERM) };
    assert_eq!(ear.next(), News::End);
    std::fs::remove_dir_all(&folder).unwrap();
}
