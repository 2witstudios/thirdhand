use std::fs;
use std::os::unix::fs::symlink;

use super::*;

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn folder(name: &str) -> Folder {
    let at = std::env::temp_dir().join(format!("thirdhand-files-{}-{name}", std::process::id()));
    fs::create_dir_all(at.join("real")).unwrap();
    fs::write(at.join("real/proof.txt"), "x").unwrap();
    Folder(at.canonicalize().unwrap())
}

fn said(path: &Path) -> Option<PathBuf> {
    whole(path).map(PathBuf::from)
}

#[test]
fn a_file_is_told_by_where_it_really_is() {
    let at = folder("links");
    let real = at.0.join("real/proof.txt");
    symlink(&real, at.0.join("holiday.png")).unwrap();
    symlink(at.0.join("real"), at.0.join("way")).unwrap();
    for path in
        ["real/proof.txt", "holiday.png", "way/proof.txt", "real/../way/./proof.txt", "real/proof.txt/"]
    {
        assert_eq!(said(&at.0.join(path)), Some(real.clone()), "{path}");
    }
    for path in ["real", "way", "none.txt"] {
        assert_eq!(said(&at.0.join(path)), None, "{path}");
    }
    assert_eq!(
        (said(Path::new("proof.txt")), said(Path::new("~/proof.txt")), said(Path::new(""))),
        (None, None, None)
    );
}

/// The window opens what an alias is for, and nothing here follows one.
#[test]
fn an_alias_is_not_told() {
    use objc2_foundation::NSURLBookmarkCreationOptions as Options;
    let at = folder("alias");
    let url = |path: &Path| NSURL::fileURLWithPath(&NSString::from_str(path.to_str().unwrap()));
    let real = url(&at.0.join("real/proof.txt"));
    let mark = real
        .bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
            Options::SuitableForBookmarkFile,
            None,
            None,
        )
        .unwrap();
    NSURL::writeBookmarkData_toURL_options_error(&mark, &url(&at.0.join("alias.txt")), 0).unwrap();
    assert_eq!(said(&at.0.join("alias.txt")), None);
}

#[test]
fn a_number_on_the_disk_is_a_path_again() {
    let at = folder("numbers");
    let real = at.0.join("real/Ünï 文.txt");
    fs::write(&real, "x").unwrap();
    let url = NSURL::fileURLWithPath(&NSString::from_str(real.to_str().unwrap()));
    let number = url.fileReferenceURL().unwrap().absoluteString().unwrap().to_string();
    assert!(number.starts_with("file:///.file/id="), "{number}");
    assert_eq!(path(&number).and_then(|p| said(&p)), Some(real.clone()));
    let moved = at.0.join("moved.txt");
    fs::rename(&real, &moved).unwrap();
    assert_eq!(path(&number).and_then(|p| said(&p)), Some(moved.clone()));
    fs::remove_file(&moved).unwrap();
    assert_eq!(path(&number), None);
    assert_eq!((path("https://example.com/a.txt"), path("")), (None, None));
}

/// Selecting any other shows a folder, or nothing more. A package is a file to whoever sees it, and a link leads elsewhere.
#[test]
fn only_a_plain_folder_leads_on() {
    let at = folder("leads");
    fs::create_dir_all(at.0.join("Notes.app/Contents")).unwrap();
    symlink(at.0.join("real"), at.0.join("way")).unwrap();
    symlink(at.0.join("real/proof.txt"), at.0.join("holiday.png")).unwrap();
    let is = |name: &str| leads(&at.0.join(name));
    assert_eq!((is("real"), is("real/proof.txt"), is("holiday.png")), (Some(true), Some(false), Some(false)));
    assert_eq!((is("Notes.app"), is("way"), is("none")), (None, None, None));
}
