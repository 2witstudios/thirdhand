#![allow(clippy::unwrap_used, clippy::panic)]

use super::*;

/// A folder of this test's own, by its whole path.
fn folder(name: &str) -> String {
    let at = std::env::temp_dir().join(format!("hands-files-{}-{name}", std::process::id()));
    fs::create_dir_all(&at).unwrap();
    fs::canonicalize(at).unwrap().to_str().unwrap().trim_start_matches(r"\\?\").to_owned()
}

#[test]
fn a_file_is_told_by_its_whole_path() {
    let at = folder("plain");
    let (a, b) = (format!("{at}\\a b.txt"), format!("{at}\\b.txt"));
    [&a, &b].iter().for_each(|p| fs::write(p, "x").unwrap());
    assert_eq!(named(&a), Some(vec![a.clone()]));
    assert_eq!(named(&format!("{at}\\.\\none\\..\\B.TXT")), None, "a folder on the way isn't there");
    assert_eq!(named(&format!("{at}\\.\\B.TXT")), Some(vec![b.clone()]));
    assert_eq!(named(&format!("\"{a}\" \"{b}\"")), Some(vec![a.clone(), b.clone()]));
    for odd in [format!("\"{a}\" {b}"), format!("\"{a}"), format!("\"{a}\" \"gone.txt\""), "\"\"".to_owned()]
    {
        assert_eq!(named(&odd), None, "{odd}");
    }
}

/// A page asks in its own window. One that comes in another was asked for by another page, whoever touched what.
#[test]
fn a_file_window_of_another_window_isnt_the_pressed_pages() {
    let (pressed, other) = (1, 2);
    let nobody = |_| false;
    assert!(!by_another(Some(pressed), Some(pressed), nobody), "the page that was pressed brought it");
    assert!(
        by_another(Some(other), Some(pressed), nobody),
        "it belongs to another window than the pressed button"
    );
    assert!(by_another(None, Some(pressed), nobody), "it belongs to none");
    assert!(by_another(Some(pressed), None, nobody), "nobody knows where the button was");
    assert!(by_another(Some(pressed), Some(pressed), |w| w == pressed), "they touched that window too");
    assert!(!by_another(Some(pressed), Some(pressed), |w| w == other), "they were in another one");
}

#[test]
fn what_is_not_known_to_be_one_is_not_told() {
    let at = folder("odd");
    for name in ["short.lnk", "web.URL", "bare", "100%.txt", "a.txt"] {
        fs::write(format!("{at}\\{name}"), "x").unwrap();
        assert_eq!(named(&format!("{at}\\{name}")).is_some(), name == "a.txt", "{name}");
    }
    fs::create_dir_all(format!("{at}\\sub.dir")).unwrap();
    let rest = &at[2..];
    let odd = [
        String::new(),
        "a.txt".to_owned(),
        format!("{at}\\sub.dir"),
        format!("{at}\\gone.txt"),
        format!("{at}\\a.txt:b.txt"),
        format!("{}a.txt", &at[..2]),
        format!("{rest}\\a.txt"),
        format!("\\\\localhost\\{}${rest}\\a.txt", &at[..1]),
        format!("\\\\?\\UNC\\localhost\\{}${rest}\\a.txt", &at[..1]),
        format!("\\\\.\\{at}\\a.txt"),
        "https://example.com/a.txt".to_owned(),
    ];
    for name in odd {
        assert_eq!(named(&name), None, "{name}");
    }
}

#[test]
fn a_link_is_told_by_where_it_leads_and_none_to_another_computer() {
    let at = folder("links");
    fs::create_dir_all(format!("{at}\\real")).unwrap();
    fs::write(format!("{at}\\real\\a.txt"), "x").unwrap();
    // Which anybody may make, unlike other links.
    let made = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J", &format!("{at}\\way"), &format!("{at}\\real")])
        .output()
        .unwrap();
    assert!(made.status.success() || Path::new(&format!("{at}\\way")).exists());
    assert_eq!(named(&format!("{at}\\way\\a.txt")), Some(vec![format!("{at}\\real\\a.txt")]));
    let far = format!("{at}\\far.txt");
    if std::os::windows::fs::symlink_file(r"\\localhost\none\a.txt", &far).is_ok() {
        assert!(!near(Path::new(&far), LINKS));
    }
}

/// A drive made with `subst` for as long as this lives.
struct Drive(char);

impl Drop for Drive {
    fn drop(&mut self) {
        let _ = std::process::Command::new("subst").args([&format!("{}:", self.0), "/D"]).status();
    }
}

#[test]
fn a_folder_is_the_real_one_however_it_is_written() {
    let at = folder("a long folder name");
    let real = format!("{at}\\a.txt");
    fs::write(&real, "x").unwrap();
    let mut ways = vec![
        format!("\\\\?\\{real}"),
        real.to_uppercase(),
        real.replace('\\', "/"),
        format!("{at}\\..\\{}\\a.txt", at.rsplit('\\').next().unwrap()),
    ];
    let mut short = [0u16; 600];
    // SAFETY: an ordinary call, with the size of what it writes into.
    let n = unsafe {
        windows::Win32::Storage::FileSystem::GetShortPathNameW(&HSTRING::from(&real), Some(&mut short))
    };
    ways.push(String::from_utf16_lossy(&short[..n as usize]));
    let letter = ('H'..='Z').find(|l| !Path::new(&format!("{l}:\\")).exists()).unwrap();
    let made = std::process::Command::new("subst").args([&format!("{letter}:"), &at]).status().unwrap();
    let _drive = Drive(letter);
    assert!(made.success());
    ways.push(format!("{letter}:\\a.txt"));
    for way in ways {
        assert_eq!(named(&way), Some(vec![real.clone()]), "{way}");
    }
}
