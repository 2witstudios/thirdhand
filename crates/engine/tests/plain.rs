//! What an agent may send before it used anything in a window: "save this" does, and nothing that touches a text.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::time::Duration;

use engine::chord::Chord;
use engine::claims::{Claim, Cursor, ELSEWHERE, InUse, Plainly, THEIRS, UNTOLD, plain_item, plain_key};
use engine::hands::Moment;

const A: InUse = InUse::Window(1);

fn at(s: u64) -> Moment {
    Moment(Duration::from_secs(s))
}

/// The agent came at 100 s with windows 1 and 2 open, and this call of its began at 200 s.
fn came() -> Claim {
    Claim::new(at(100), BTreeSet::from([1, 2]))
}

const NOW: Plainly = Plainly { call: Moment(Duration::from_secs(200)), told: true, theirs: false };

/// What becomes of it if the person was in window 1 at that time.
fn may(claim: &Claim, now: Plainly, was: Option<u64>) -> Result<(), &'static str> {
    let person = |w: Option<u64>, since| w != Some(2) && was.is_some_and(|s| at(s) > since);
    claim.may_plainly(A, Cursor::InText, now, person)
}

#[test]
fn it_goes_first_where_the_person_is_not() {
    assert_eq!(may(&came(), NOW, None), Ok(()));
    assert_eq!(may(&came(), NOW, Some(150)), Ok(()), "long before the call");
    for (now, was, says) in [
        (NOW, Some(199), THEIRS),
        (NOW, Some(210), THEIRS),
        (Plainly { theirs: true, ..NOW }, None, ELSEWHERE),
        (Plainly { told: false, ..NOW }, None, ELSEWHERE),
    ] {
        assert_eq!(may(&came(), now, was), Err(says), "{now:?} {was:?}");
    }
    let nobody = |_: Option<u64>, _| false;
    assert_eq!(came().may_plainly(InUse::Unknown, Cursor::Free, NOW, nobody), Err(UNTOLD));
}

#[test]
fn after_a_click_all_goes_as_for_any_key() {
    let mut claim = came();
    claim.used(Some(1), None, at(201));
    assert_eq!(may(&claim, Plainly { told: false, theirs: true, ..NOW }, None), Ok(()));
}

#[test]
fn what_comes_up_under_a_closed_window_gets_none() {
    let mut claim = came();
    claim.used(Some(2), None, at(201));
    claim.closed();
    assert_eq!(may(&claim, NOW, None), Err(ELSEWHERE));
    claim.used(Some(2), None, at(202));
    assert_eq!(may(&claim, NOW, None), Ok(()));
}

#[test]
fn which_keys() {
    let plain = |key: &str, cursor| plain_key(&Chord::parse(key).unwrap(), cursor);
    for key in ["ctrl+s", "cmd+s", "cmd+shift+s", "ctrl+p", "down", "right", "home", "escape", "f5", "f12"] {
        assert!(plain(key, Cursor::InText), "{key}");
    }
    assert!(plain("tab", Cursor::Free) && !plain("tab", Cursor::InText) && !plain("tab", Cursor::Unknown));
    for key in [
        "f",
        "x",
        "5",
        "space",
        "return",
        "ctrl+return",
        "backspace",
        "delete",
        "ctrl+v",
        "ctrl+x",
        "ctrl+z",
        "ctrl+y",
        "ctrl+a",
        "ctrl+w",
        "ctrl+f4",
        "ctrl+b",
        "ctrl+d",
        "ctrl+k",
        "shift+down",
        "shift+f10",
        "ctrl+down",
        "alt+s",
        "ctrl+alt+s",
    ] {
        assert!(!plain(key, Cursor::Free), "{key}");
    }
}

#[test]
fn which_items() {
    let plain = |path: &str| plain_item(&path.split(" > ").map(str::to_owned).collect::<Vec<_>>());
    for path in
        ["File > Save", "File > Export > PDF", "View > Zoom In", "Datei > Speichern", "Fichier > Imprimer"]
    {
        assert!(plain(path), "{path}");
    }
    for path in [
        "Edit > Paste",
        "Edit > Undo",
        "Insert > Table",
        "Format > Bold",
        "Bearbeiten > Ausschneiden",
        "Actions > Refresh",
        "File",
    ] {
        assert!(!plain(path), "{path}");
    }
}
