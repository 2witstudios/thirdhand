use super::*;

/// Whoever starts a program can give it any of these. The test starts itself again, with others.
#[test]
fn the_account_s_folder_does_not_come_from_the_environment() {
    const SAID: &str = "THIRDHAND_TEST_FOLDER";
    let mine = (profile().unwrap(), local().unwrap());
    if let Ok(said) = std::env::var(SAID) {
        assert_eq!(format!("{mine:?}"), said);
        return;
    }
    let elsewhere = std::env::temp_dir().join(format!("thirdhand-folder-{}", std::process::id()));
    std::fs::create_dir_all(elsewhere.join("AppData").join("Local")).unwrap();
    let mut again = std::process::Command::new(std::env::current_exe().unwrap());
    again.args(["--exact", "programs::tests::the_account_s_folder_does_not_come_from_the_environment"]);
    for name in ["USERPROFILE", "HOME", "LOCALAPPDATA", "APPDATA"] {
        again.env(name, &elsewhere);
    }
    let out = again.env(SAID, format!("{mine:?}")).output().unwrap();
    let _ = std::fs::remove_dir_all(&elsewhere);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && text.contains("1 passed"), "{text}");
}

#[test]
fn a_path_is_the_same_only_as_a_whole() {
    let one = Path::new(r"C:\a\PurePoint\pu-engine.exe");
    assert!(same(one, Path::new(r"c:\A\purepoint\PU-ENGINE.EXE")));
    for other in [r"C:\a\PurePoint\pu-engine.exe.old-1", r"C:\b\PurePoint\pu-engine.exe", "pu-engine.exe", ""]
    {
        assert!(!same(one, Path::new(other)), "{other}");
    }
}

#[test]
fn a_link_leads_to_what_it_stands_for() {
    let windows = std::env::var("SystemRoot").unwrap();
    let found = resolved(&Path::new(&windows).join(r"System32\..\System32")).unwrap();
    assert!(same(&found, &Path::new(&windows).join("System32")), "{found:?}");
    assert_eq!(resolved(Path::new(r"C:\there is\nothing here")), None);
}

#[test]
fn a_file_says_its_version_or_none() {
    let shell = Path::new(&std::env::var("SystemRoot").unwrap()).join("explorer.exe");
    // Windows says of its own files what an older program expects.
    let said = version(&shell);
    assert!(said.is_some_and(|v| v[0] >= 6), "{said:?} {}", shell.display());
    // This one was given none.
    assert_eq!(version(&std::env::current_exe().unwrap()), None);
    assert_eq!(version(Path::new("nothing.exe")), None);
}

#[test]
fn a_file_marked_as_no_release_says_no_version() {
    let with = |flags| VS_FIXEDFILEINFO {
        dwSignature: 0xFEEF_04BD,
        dwFileVersionMS: 99 << 16,
        dwFileVersionLS: 7 << 16 | 8,
        dwFileFlags: flags,
        ..Default::default()
    };
    assert_eq!(released(&with(Default::default())), Some([99, 0, 7]));
    assert_eq!(released(&with(VS_FF_PRERELEASE)), None);
}

#[test]
fn a_short_name_is_told_in_full() {
    use windows::Win32::Storage::FileSystem::GetShortPathNameW;
    let folder = std::env::temp_dir().join(format!("thirdhand long name {}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    let whole = resolved(&folder).unwrap();
    let mut text = [0; 1024];
    // SAFETY: the buffer is passed with its length.
    let long = unsafe { GetShortPathNameW(&HSTRING::from(whole.as_path()), Some(&mut text)) };
    // On a disk without short names it is the same one.
    let short = PathBuf::from(String::from_utf16(&text[..long as usize]).unwrap());
    let told = in_full(&short);
    std::fs::remove_dir(&folder).unwrap();
    assert!(told.is_some_and(|told| same(&told, &whole)));
    assert_eq!(in_full(&whole), None, "it isn't there any more");
}
