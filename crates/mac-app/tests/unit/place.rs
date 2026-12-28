use super::*;

#[test]
fn an_app_is_in_applications_itself_or_refused() {
    for elsewhere in ["/tmp/thirdhand.app", "/Applications/Utilities/a.app", "/Applications/none.app"] {
        assert!(placed(Path::new(elsewhere)).is_err(), "{elsewhere}");
    }
}

#[test]
fn a_note_that_is_written_again_is_a_new_file() {
    use std::os::unix::fs::MetadataExt;
    let folder = std::env::temp_dir().join(format!("thirdhand-note-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let note = folder.join("dev.purepoint.thirdhand.test.stopped");
    let file = || note.metadata().unwrap().ino();
    std::fs::write(&note, "").unwrap();
    let first = file();
    write(&note).unwrap();
    assert_ne!(file(), first);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn each_copy_has_a_note_and_knows_the_others() {
    let notes = |id| notes(Path::new("/f"), id);
    let (stable, test) = (Path::new("/f/stopped"), Path::new("/f/dev.purepoint.thirdhand.test.stopped"));
    assert_eq!(notes(STABLE), (stable.to_owned(), vec![test.to_owned()]));
    assert_eq!(notes(TEST), (test.to_owned(), vec![stable.to_owned()]));
}
