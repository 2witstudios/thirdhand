//! A file on the clipboard isn't pasted into a page: whoever runs the page would get it, and nobody was asked.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;
use std::time::Duration;

use Holds::{Files, Plain, Unknown};
use common::{Desk, allows, known};
use engine::receipt::Receipt;
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Action, Holds, Id, Kind, Moment, Role, Site};

type Step = (&'static str, &'static str, &'static str);
const KEY: Step = ("press", "cmd+v", "");
const ITEM: Step = ("menu", "Edit > Paste", "");
const NOTE: u64 = 1002;

fn pasted() -> Vec<Does> {
    vec![Does::Record("pasted".into())]
}

/// A window with a field, whose controls are on a page if this makes them so, and this menu.
fn app(kind: Kind, page: fn(Widget) -> Widget, items: &[(&str, &str, Vec<Does>)]) -> Desk {
    let more = w(Role::MenuButton, "More").offers(&["Copy", "Paste"]).does(pasted());
    let controls = vec![
        w(Role::Window, "Notes"),
        page(w(Role::Field, "Note").holds("abc")),
        page(w(Role::Button, "Paste").does(pasted())),
        page(more),
    ];
    let mut app = FakeApp::new(1, "Notes", controls);
    for (path, keys, does) in items {
        app = app.item(path, keys, does.clone(), false);
    }
    (app.app.kind, app.focus) = (kind, Some(Id(NOTE)));
    let desk = Desk::new(vec![app]);
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
}

fn site(kind: Kind) -> Desk {
    let menu = [
        ("Edit > Paste", "cmd+v", pasted()),
        ("Edit > Paste and Match Style", "cmd+shift+v", pasted()),
        ("Edit > Undo", "cmd+z", pasted()),
    ];
    app(kind, Widget::in_page, &menu)
}

fn holds(desk: &Desk, holds: Holds) {
    desk.fake.world().clipboard.holds = holds;
}

/// How often something was done but showing and closing a list.
fn done(desk: &Desk) -> usize {
    let shows = |a: &Action| matches!(a, Action::Unfold(_) | Action::Fold(_) | Action::Front);
    desk.fake.world().journal.iter().filter(|e| !shows(&e.action)).count()
}

#[test]
fn no_way_to_paste_gives_a_page_a_file() {
    let ways: [&[Step]; 7] = [
        &[KEY],
        &[ITEM],
        &[("press", "cmd+shift+v", "")],
        &[("menu", "Edit > Paste and Match Style", "")],
        &[("click", "Paste", "")],
        &[("choose", "More", "Paste")],
        &[("front", "", ""), KEY],
    ];
    for kind in [Kind::Browser, Kind::Ordinary] {
        for way in ways {
            for (what, goes) in [(Files, false), (Unknown, false), (Plain, true)] {
                let desk = site(kind);
                holds(&desk, what);
                let out = desk.does(way);
                assert_eq!(done(&desk) == 1, goes, "{kind:?} {way:?} {what:?}: {}", out.text);
                let last = out.receipts.last().unwrap();
                assert_eq!(matches!(last, Receipt::Refused(_)), !goes, "{way:?} {what:?}: {}", out.text);
                let told = ["The clipboard holds a file", "can't be told whether the clipboard holds a file"];
                let told = told.map(|t| out.text.contains(t));
                assert_eq!(told, [what == Files, what == Unknown], "{way:?}: {}", out.text);
                assert_eq!(
                    out.text.contains("the page's own button for choosing one"),
                    !goes,
                    "{}",
                    out.text
                );
            }
        }
    }
}

/// No menu says what the keys are, or the keyboard has another letter there.
#[test]
fn a_key_that_no_menu_knows_is_judged_as_one_that_pastes() {
    for key in ["cmd+v", "ctrl+v", "ctrl+shift+v", "cmd+м", "ctrl+ㅍ"] {
        for what in [Files, Unknown, Plain] {
            let desk = app(Kind::Browser, Widget::in_page, &[]);
            holds(&desk, what);
            let out = desk.does(&[("press", key, "")]);
            assert_eq!(done(&desk) == 1, what == Plain, "{key} {what:?}: {}", out.text);
        }
    }
}

fn never() -> Rule {
    let rule = allows("no", Some(What::Upload), Where::Site(Site::Host(common::SITE.into())));
    Rule { answer: Answer::Never, ..rule }
}

/// As with the button of the system's own window for files: at Full nobody is asked, but a "never" holds.
#[test]
fn at_full_it_goes_unless_a_rule_says_never() {
    for what in [Files, Unknown] {
        for shut in [false, true] {
            let mut desk = site(Kind::Browser);
            desk.caller = known(Caller::at(Level::Full));
            desk.caller.layers[0].rules.extend(shut.then(never));
            holds(&desk, what);
            let out = desk.does(&[KEY]);
            assert_eq!(done(&desk) == 0, shut, "{what:?}: {}", out.text);
        }
    }
}

/// A yes to giving a website files is to those in one folder, chosen in a window that shows them. It is none to this.
#[test]
fn no_yes_that_was_kept_covers_it() {
    let mut desk = site(Kind::Browser);
    desk.caller = common::may("test.notes", &[What::Upload, What::Change]);
    holds(&desk, Files);
    let out = desk.does(&[KEY]);
    assert!(done(&desk) == 0 && matches!(out.receipts[0], Receipt::Refused(_)), "{}", out.text);
}

#[test]
fn where_there_is_no_page_the_clipboard_is_nobodys_business() {
    let menu = [("Edit > Paste", "cmd+v", pasted())];
    for (what, step) in [(Files, KEY), (Unknown, ITEM)] {
        let desk = app(Kind::Ordinary, |own| own, &menu);
        holds(&desk, what);
        let out = desk.does(&[step]);
        assert!(!out.failed && done(&desk) == 1, "{what:?}: {}", out.text);
    }
}

/// Nor does a browser get one whose window shows no page: it may only be on its way.
#[test]
fn a_browser_without_a_page_gets_no_file() {
    for what in [Files, Plain] {
        let desk = app(Kind::Browser, |own| own, &[("Edit > Paste", "cmd+v", pasted())]);
        holds(&desk, what);
        let out = desk.does(&[ITEM]);
        assert_eq!(done(&desk) == 0, what == Files, "{what:?}: {}", out.text);
    }
}

/// What has the cursor isn't told, and the window has more in it than was read.
#[test]
fn a_window_that_was_not_read_whole_may_have_a_page() {
    for (cut, what, goes) in [(true, Files, false), (true, Plain, true), (false, Files, true)] {
        let desk = app(Kind::Ordinary, |own| own, &[("Muokkaa > Liitä", "cmd+v", pasted())]);
        (desk.fake.world().apps[0].cut, desk.fake.world().apps[0].focus) = (cut, None);
        holds(&desk, what);
        let out = desk.does(&[("menu", "Muokkaa > Liitä", "")]);
        assert_eq!(done(&desk) == 1, goes, "{cut} {what:?}: {}", out.text);
    }
}

/// Neither its name nor where it is, which the agent may not be allowed to see.
#[test]
fn the_refusal_tells_nothing_of_the_file() {
    let desk = site(Kind::Browser);
    holds(&desk, Files);
    let out = desk.does(&[KEY]);
    let Receipt::Refused(why) = &out.receipts[0] else { panic!("{}", out.text) };
    assert!(why.seen.is_empty() && why.words == REFUSED, "{}", why.words);
}

const REFUSED: &str = "The clipboard holds a file, and pasted here the page would get it without the person having \
    been asked. To give it a file, use the page's own button for choosing one. To put in text, type it into the field.";

/// In a language that we don't know, whatever stands in the menu with the item for those keys may paste. Another menu's
/// items don't, nor do keys that are for something else.
#[test]
fn a_menu_in_an_unknown_language_gives_no_file_either() {
    let menu = [
        ("Muokkaa > Liitä", "cmd+v", pasted()),
        ("Muokkaa > Liitä ja sovita tyyliin", "", pasted()),
        ("Muokkaa > Kopioi", "cmd+c", pasted()),
        ("Näytä > Suurenna", "", pasted()),
    ];
    let steps = [
        (("menu", "Muokkaa > Liitä", ""), true),
        (("menu", "Muokkaa > Liitä ja sovita tyyliin", ""), true),
        (("menu", "Näytä > Suurenna", ""), false),
        (("press", "cmd+c", ""), false),
        (KEY, true),
    ];
    for (step, pastes) in steps {
        for what in [Files, Plain] {
            let desk = app(Kind::Browser, Widget::in_page, &menu);
            holds(&desk, what);
            let out = desk.does(&[step]);
            assert_eq!(done(&desk) == 0, pastes && what == Files, "{step:?} {what:?}: {}", out.text);
        }
    }
    // With a name we know for those keys the others are taken by theirs.
    let desk = site(Kind::Browser);
    holds(&desk, Files);
    let out = desk.does(&[("menu", "Edit > Undo", "")]);
    assert!(done(&desk) == 1, "{}", out.text);
}

/// The person copies a file at any moment there is: what goes in after that is no file, and nobody is told that it is known
/// what went in if it isn't.
#[test]
fn a_file_copied_in_between_is_not_given_away() {
    let (mut before, mut after) = (0, 0);
    for step in [KEY, ITEM] {
        for ms in 0..1_500 {
            let desk = site(Kind::Browser);
            desk.fake.world().by_itself(1, Duration::from_millis(ms), Does::Copy(Files));
            let out = desk.does(&[step]);
            let world = desk.fake.world();
            let Some(done) = world.journal.iter().find(|e| !matches!(e.action, Action::Front)) else {
                assert!(out.text.contains("The clipboard holds a file"), "{ms}: {}", out.text);
                before += 1;
                continue;
            };
            // Told before it came, and maybe done after.
            let came = Moment(Duration::from_millis(ms));
            assert!(done.asked <= came, "pasted with a file there, {ms}: {}", out.text);
            let sent = matches!(out.receipts[0], Receipt::Sent(_));
            assert!(done.at <= came || sent, "it may have been the file, {ms}: {}", out.text);
            after += 1;
        }
    }
    assert!(before > 0 && after > 0, "{before} {after}");
}

#[test]
fn what_was_pasted_is_not_known_if_the_clipboard_changed_as_it_was() {
    for (step, what) in [(KEY, Files), (ITEM, Plain), (("click", "Paste", ""), Files)] {
        let does = vec![Does::Copy(what), Does::Record("pasted".into())];
        let desk = app(Kind::Browser, Widget::in_page, &[("Edit > Paste", "cmd+v", does.clone())]);
        desk.fake.world().apps[0].nth(3).unwrap().does = does;
        let out = desk.does(&[step, ("press", "cmd+z", "")]);
        let [Receipt::Sent(why)] = &out.receipts[..] else { panic!("{}", out.text) };
        assert!(why.stops && why.done && why.words.contains("may have been a file"), "{}", out.text);
        assert_eq!(done(&desk), 1, "{}", out.text);
    }
}

/// The rule that says no is in the log, and none that let it through.
#[test]
fn the_refusal_is_logged_with_its_rule() {
    let desk = site(Kind::Browser);
    holds(&desk, Files);
    let out = desk.does(&[KEY]);
    let of_the_step: Vec<_> = out.ruled.iter().filter(|r| r.step == 1).collect();
    let [ruled] = &of_the_step[..] else { panic!("{of_the_step:?}") };
    assert!(!ruled.allowed && ruled.by[0].id == "always/files", "{ruled:?}");
}
