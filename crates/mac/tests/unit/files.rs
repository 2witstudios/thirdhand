use std::fs;
use std::os::unix::fs::symlink;

use objc2_foundation::{NSString, NSURL};

use super::cursor::{Around, NOT_NOW, Sent, refused};
use super::whose::brought;
use super::*;
use engine::chord::Stays;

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
    // One letter or two that look the same, as the disk has it.
    let letters = at.0.join("real/caf\u{e9}.txt");
    fs::write(&letters, "x").unwrap();
    assert_eq!(said(&at.0.join("real/cafe\u{301}.txt")), said(&letters));
    assert!(said(&letters).is_some());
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

#[test]
fn what_could_go_to_a_window_that_came_meanwhile_looks_for_it() {
    use engine::chord::Chord;
    use engine::hands::MenuItem;
    use engine::place::{Page, Place};
    let at = |place: Place| Control { place, ..Control::default() };
    let (page, bar) = (
        at(Place::Page(std::sync::Arc::new(Page { site: engine::place::Site::Untold, within: None }))),
        at(Place::App),
    );
    let key = |at| Action::Keys(Chord::parse("return").unwrap(), at);
    for action in [
        key(None),
        key(Some(bar.clone())),
        Action::Menu(MenuItem { path: vec!["File".into(), "Close".into()], leads: false }),
        Action::Write(page.clone(), "words".into()),
        Action::Press(page),
    ] {
        assert!(may_reach_one(&action), "{action:?}");
    }
    assert!(!may_reach_one(&Action::Press(bar)), "a row or a button of a window that was read");
}

/// Nothing can be read of this window, and so of what is chosen in it. A list of ours still closes.
#[test]
fn a_list_of_ours_closes_whatever_the_window_says() {
    let mut files = Files::new(i32::MAX, usize::MAX - 9);
    let told = FileWindow::found(None, Id(1), Some(vec!["/made-up/a.txt".into()]));
    let panel = El::app(i32::MAX);
    files.open.push(Open { panel, since: clock::now(), told, entries: Vec::new() });
    let until = clock::now() + Duration::from_secs(1);
    let list = Control { id: Id(2), role: Role::Popup, ..Control::default() };
    assert!(files.still(&Action::Fold(list.clone()), None, until).is_ok());
    assert!(files.still(&Action::Press(list), None, until).is_err());
}

/// Window 1 has the page that was pressed. They used the app, and it is told in which window they can have been.
#[test]
fn a_window_for_files_is_theirs_by_the_window_that_it_hangs_on() {
    let by = |ways, on: Option<i32>, used: Option<i32>| {
        brought(ways, false, on.as_ref(), true, |w| Some(used.is_some_and(|used| used == *w)))
    };
    let both = |w| [Ok(Some(w)), Ok(Some(w))];
    assert!(!by(both(1), Some(1), Some(2)), "they browse in window 2, and the upload in window 1 goes on");
    assert!(by(both(1), Some(1), Some(1)), "they clicked in window 1");
    let came = brought(both(1), true, Some(&1), true, |_| Some(false));
    assert!(came, "they clicked there, and only the window for files was told to have the keyboard");
    assert!(by(both(2), Some(1), None), "it hangs on window 2 after a press in window 1");
    // The two ways don't agree, or name none.
    for ways in [[Ok(Some(1)), Ok(Some(2))], [Ok(Some(1)), Ok(None)], [Err(Lost::Nothing), Ok(Some(1))]] {
        assert!(by(ways, Some(1), None), "{ways:?}");
    }
    for ways in [[Ok(None), Ok(None)], [Err(Lost::Nothing), Err(Lost::Nothing)]] {
        assert!(brought(ways, false, Some(&1), false, |_| Some(false)), "{ways:?}");
    }
    // Where it can't be told, all is as if there were one window.
    for any in [false, true] {
        for lost in [Lost::Late, Lost::Refused, Lost::Unclear, Lost::Gone] {
            assert_eq!(
                brought([Err(lost), Ok(Some(1))], false, Some(&1), any, |_| Some(!any)),
                any,
                "{lost:?}"
            );
            assert_eq!(
                brought([Ok(Some(1)), Err(lost)], false, Some(&1), any, |_| Some(!any)),
                any,
                "{lost:?}"
            );
        }
        assert_eq!(
            brought(both(1), false, None, any, |_| Some(!any)),
            any,
            "the window of the page isn't known"
        );
        assert_eq!(brought(both(1), false, Some(&1), any, |_| None), any, "nobody listened for so long");
    }
}

/// The person's own stops what is done once. Then it is known, for as long as it is there.
#[test]
fn a_window_for_files_is_news_once() {
    let mut there = Vec::new();
    let mut looks = |all: &[i32]| {
        let new = news(all, &there, |w| *w == 9);
        there = all.to_vec();
        new
    };
    assert_eq!([looks(&[]), looks(&[1]), looks(&[1]), looks(&[1])], [false, true, false, false]);
    assert_eq!([looks(&[1, 2]), looks(&[1, 2]), looks(&[2])], [true, false, false]);
    assert_eq!([looks(&[]), looks(&[2])], [false, true], "one that comes again is another");
    assert!(!looks(&[9]), "it was read");
}

#[test]
fn a_row_names_one_file_or_none() {
    let (one, two) = (Some("/made-up/a.txt"), Some("/made-up/b.txt"));
    // A row with a picture and a text, and something in the picture.
    let named = |row, picture, text, deeper: Option<Option<&str>>| {
        only(0, |el| {
            let path = [Some(row), Some(picture), Some(text), deeper][*el]?;
            Some((path.map(PathBuf::from), [vec![1, 2], vec![3], vec![], vec![]][*el].clone()))
        })
    };
    let a = Some(PathBuf::from("/made-up/a.txt"));
    assert_eq!(named(None, None, one, Some(None)), a);
    assert_eq!(named(one, one, one, Some(one)), a, "the same one");
    assert_eq!(named(None, one, two, Some(None)), None, "two in one row");
    assert_eq!(named(one, None, None, Some(two)), None);
    assert_eq!(named(None, None, one, None), None, "a part that couldn't say may be another");
    assert_eq!(named(None, None, None, Some(None)), None);
}

#[test]
fn a_window_that_answers_late_may_be_one_for_files() {
    // Two windows, the second with a sheet and a button in it.
    let windows = || Ok(vec![1, 2]);
    let inside = |w: &i32| if *w == 2 { Ok(vec![20, 21]) } else { Err(Lost::Nothing) };
    let named = |w: &i32| if *w == 20 { Ok(true) } else { Err(Lost::Nothing) };
    assert_eq!(panels(windows(), inside, named), Ok(vec![20]));
    assert_eq!(panels(Err(Lost::Nothing), inside, named), Ok(vec![]), "an app without windows");
    for lost in [Lost::Late, Lost::Refused, Lost::Gone, Lost::Unclear] {
        assert!(panels(Err(lost), inside, named).is_err(), "{lost:?}");
    }
    for lost in [Lost::Late, Lost::Refused] {
        assert!(panels(windows(), |w| if *w == 2 { Err(lost) } else { Ok(vec![]) }, named).is_err());
        assert!(panels(windows(), inside, |w| if *w == 21 { Err(lost) } else { Ok(false) }).is_err());
    }
    // What closes meanwhile brings no window.
    assert_eq!(panels(windows(), |_| Err(Lost::Gone), |_| Err(Lost::Gone)), Ok(vec![]));
}

/// From the inside out: what has the cursor, what that is in, and the window for files or none.
#[test]
fn a_key_goes_only_where_it_reaches_no_name_of_a_file() {
    let around = |all: &str| -> Vec<Around> {
        let one = |told: &str| {
            let (role, more) = told.split_once(':').unwrap_or((told, ""));
            let subrole = match more {
                "search" => "AXSearchField",
                "own" => "AXStandardWindow",
                _ => "",
            };
            let id = match more {
                "renames" => "ShrinkToFit Text Field",
                more if more.ends_with("panel") => more,
                _ => "",
            };
            Around {
                role: format!("AX{role}"),
                subrole: subrole.into(),
                id: id.into(),
                file: more == "file",
                under: more == "under",
            }
        };
        all.split_whitespace().map(one).collect()
    };
    let says = |all: &str, open| {
        let all = around(all);
        [Sent::Text, Sent::Key(Stays::Moves), Sent::Key(Stays::Types), Sent::Key(Stays::Takes), Sent::Other]
            .map(|sent| refused(&all, open, sent).map_or("goes", |why| &why[..8]))
    };
    let (name, unknown, opens, goes) = ("it is th", "a window", "it could", "goes");
    let later = &NOT_NOW[..8];
    for (all, told) in [
        // The name itself, and an editor in its place that says nothing of a file.
        ("TextField:file Cell Row Outline Sheet:open-panel Window:under", [name; 5]),
        ("TextArea TextField:file Cell Row Outline Sheet:open-panel Window:under", [name; 5]),
        ("TextArea Cell Outline Sheet:open-panel Window:under", [name; 5]),
        ("TextField Group:file List Sheet:open-panel Window:under", [name; 5]),
        // One that isn't in a row, and could be a name all the same.
        ("TextArea ScrollArea Sheet:open-panel Window:under", [unknown, unknown, opens, opens, opens]),
        ("ComboBox Sheet:open-panel Window:under", [unknown, unknown, opens, opens, opens]),
        ("TextField:search Group Sheet:open-panel Window:under", [goes, goes, goes, goes, opens]),
        ("Outline ScrollArea Sheet:open-panel Window:under", [goes, goes, goes, opens, opens]),
        // A space presses it.
        ("Button Sheet:open-panel Window:under", [goes, goes, opens, opens, opens]),
        // Nothing but a window, or the page behind it. Whoever has the cursor there may not know of the window for files.
        ("Sheet:open-panel Window:under", [unknown; 5]),
        ("Window:under Application", [later; 5]),
        ("TextField Group Window:under Application", [later; 5]),
        ("TextField WebArea Group Window:under Application", [later; 5]),
        ("", [later; 5]),
        // The field that "Rename" brings up, and one that nobody knows, each in a small window of its own.
        ("TextField:renames Window Application", [name; 5]),
        ("TextField Window Application", [later; 5]),
        // Another window of the browser.
        ("TextField Group Window:own Application", [goes; 5]),
    ] {
        assert_eq!(says(all, true), told, "{all}");
    }
    let tells = ["window", "file", "dialog", "page"].into_iter().find(|word| NOT_NOW.contains(word));
    assert_eq!(tells, None);
    // Where a file is saved its name is the agent's to write, and those that are there aren't.
    for (all, told) in [
        ("TextField Sheet:save-panel Window", goes),
        ("TextArea Row Outline Sheet:save-panel Window", name),
        ("TextField Sheet Window", goes),
        ("TextField:renames Window Application", name),
        ("", goes),
    ] {
        assert_eq!(says(all, false), [told; 5], "{all}");
    }
}

/// One that came since the last read, of which nothing can be told: a key and a menu item count it, and any window may have it.
#[test]
fn a_window_that_nobody_has_read_counts_as_open() {
    let mut files = Files::new(i32::MAX, usize::MAX - 8);
    let until = clock::now() + Duration::from_secs(1);
    assert!(!files.are_open(until));
    files.there.push(El::app(i32::try_from(std::process::id()).unwrap()));
    assert!(files.are_open(until) && files.hangs_on(&El::app(i32::MAX), until));
}
