use super::*;

#[test]
fn versions_go_by_their_numbers() {
    let newer = |a: &str, b: &str| numbers(a).unwrap() > numbers(b).unwrap();
    assert!(newer("0.10.0", "0.9.9") && newer("1.0.0", "0.99.0") && !newer("0.2.0", "0.2.0"));
    for odd in ["", "1", "1.2", "1.2.3.4", "1.2.x", "1.2.3-beta", "v1.2.3"] {
        assert!(numbers(odd).is_err(), "{odd}");
    }
}

#[test]
fn an_app_with_a_link_is_refused() {
    let folder = std::env::temp_dir().join(format!("thirdhand-links-{}", std::process::id()));
    let app = folder.join("a.app");
    std::fs::create_dir_all(app.join("Contents")).unwrap();
    std::fs::write(app.join("Contents/one"), "").unwrap();
    whole(&app).unwrap();
    for (link, to) in [(folder.join("b.app"), &app), (app.join("Contents/two"), &folder.join("none"))] {
        std::os::unix::fs::symlink(to, &link).unwrap();
        assert!(whole(&link).unwrap_err().ends_with("is a link"));
    }
    assert!(whole(&app).is_err());
    std::fs::remove_file(app.join("Contents/two")).unwrap();
    // The same file under another name, which somebody could go on writing to.
    std::fs::hard_link(app.join("Contents/one"), folder.join("theirs")).unwrap();
    assert!(whole(&app).is_err());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn two_folders_change_places_or_nothing_happens() {
    let folder = std::env::temp_dir().join(format!("thirdhand-swap-{}", std::process::id()));
    let (a, b) = (folder.join("a.app"), folder.join("b.app"));
    for at in [&a, &b] {
        std::fs::create_dir_all(at).unwrap();
        std::fs::write(at.join("name"), at.file_name().unwrap().as_encoded_bytes()).unwrap();
    }
    let name = |at: &Path| std::fs::read_to_string(at.join("name")).unwrap();
    swap(&a, &b).unwrap();
    assert_eq!((name(&a), name(&b)), ("b.app".into(), "a.app".into()));
    assert!(swap(&a, &folder.join("none.app")).is_err());
    assert_eq!(name(&a), "b.app");
    std::fs::remove_dir_all(&folder).unwrap();
}
