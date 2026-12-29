//! A file on the clipboard is pasted into a page only by a yes for that very paste: whoever runs the page gets it.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use Holds::{Files, Plain, Unknown};
use common::odd::Odd;
use common::{Desk, ONCE_MORE, allows, known};
use engine::guard::{Ask, Question, Said};
use engine::receipt::Receipt;
use engine::risk::Risk;
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use engine::{Call, Engine, Limits, Outcome};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Action, Clipboard, Holds, Id, Kind, Moment, Place, Role, Site};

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

/// Nothing if nobody looks at it.
fn holds(desk: &Desk, holds: impl Into<Option<Holds>>) {
    desk.fake.world().clipboard = holds.into().map(|holds| Clipboard { holds, count: 0 });
}

/// How often something was done but showing and closing a list.
fn done(desk: &Desk) -> usize {
    let shows = |a: &Action| matches!(a, Action::Unfold(_) | Action::Fold(_) | Action::Front);
    desk.fake.world().journal.iter().filter(|e| !shows(&e.action)).count()
}

/// What the person was asked of files.
fn asked(desk: &Desk) -> Vec<Question> {
    desk.person.asked.lock().unwrap().iter().filter(|q| q.risk == Risk::Upload).cloned().collect()
}

/// Somebody who says yes to all else.
struct NoFiles<'a>(&'a Desk);

impl Ask for NoFiles<'_> {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        let said = self.0.person.ask(question, over);
        if question.risk == Risk::Upload { Said::No } else { said }
    }
}

#[test]
fn no_way_to_paste_gives_a_page_a_file_unasked() {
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
            for what in [Some(Files), Some(Unknown), None, Some(Plain)] {
                for yes in [true, false] {
                    let mut desk = site(kind);
                    desk.caller.job = Some("a".into());
                    holds(&desk, what);
                    let steps = way.iter().map(|s| common::step(*s)).collect();
                    let no_files = NoFiles(&desk);
                    let person: &dyn Ask = if yes { &desk.person } else { &no_files };
                    let out = desk.engine.act(&Call { person, ..desk.call() }, "Notes", &steps);
                    let (asked, plain) = (asked(&desk), what == Some(Plain));
                    let case = format!("{kind:?} {way:?} {what:?} {yes}: {asked:?} {}", out.text);
                    assert_eq!(asked.len(), usize::from(!plain), "{case}");
                    let Some(question) = asked.first() else { continue };
                    assert_eq!(done(&desk), usize::from(yes), "{case}");
                    assert_eq!(matches!(out.receipts.last(), Some(Receipt::Refused(_))), !yes, "{case}");
                    let says = |text: &str| question.what.contains(text);
                    assert_eq!(says("paste a file") || says("pastes a file"), what == Some(Files), "{case}");
                    assert_eq!(says("whether that is a file"), what != Some(Files), "{case}");
                    assert!(says(" into this page") && says(common::SITE), "{case}");
                    // No yes that lasts, and why.
                    let lasting = question.always.is_some() || question.for_job.is_some();
                    assert!(!lasting && question.each_time.is_some(), "{case}");
                }
            }
        }
    }
}

#[test]
fn the_question_as_the_person_reads_it() {
    let read = |step, what| {
        let desk = site(Kind::Browser);
        holds(&desk, what);
        desk.does(&[step]);
        asked(&desk).remove(0).what
    };
    let into = "into this page, which gives it to the website on example.com, with the cursor on “Note”. \
        With “Note”: “abc”, “More”: “Copy”";
    assert_eq!(read(KEY, Files), format!("paste a file (it can't be told which) {into}"));
    let clipboard = "paste what is on the clipboard (it can't be told whether that is a file)";
    assert_eq!(read(KEY, Unknown), format!("{clipboard} {into}"));
    let click = "click “Paste”, which pastes a file (it can't be told which) into this page, which gives it to the website";
    assert!(read(("click", "Paste", ""), Files).starts_with(&format!("{click} on example.com")));
}

/// No menu says what the keys are, or the keyboard has another letter there.
#[test]
fn a_key_that_no_menu_knows_is_judged_as_one_that_pastes() {
    for key in ["cmd+v", "ctrl+v", "ctrl+shift+v", "cmd+м", "ctrl+ㅍ"] {
        for what in [Files, Unknown, Plain] {
            let desk = app(Kind::Browser, Widget::in_page, &[]);
            holds(&desk, what);
            let out = desk.does(&[("press", key, "")]);
            assert_eq!(asked(&desk).len(), usize::from(what != Plain), "{key} {what:?}: {}", out.text);
        }
    }
}

fn rule(answer: Answer, what: What) -> Rule {
    Rule { answer, ..allows("mine", Some(what), Where::Site(Site::Host(common::SITE.into()))) }
}

/// As with the button of the system's own window for files: where nothing is asked it goes by itself, and a "never" holds.
#[test]
fn a_never_for_upload_refuses_it_at_any_level() {
    for (level, asks) in [(Level::Ask, 1), (Level::Full, 0)] {
        for what in [Files, Unknown] {
            for never in [false, true] {
                let mut desk = site(Kind::Browser);
                desk.caller = known(Caller::at(level));
                desk.caller.layers[0].rules.extend(never.then(|| rule(Answer::Never, What::Upload)));
                holds(&desk, what);
                let out = desk.does(&[KEY]);
                let expected = if never { (0, 0) } else { (asks, 1) };
                assert_eq!((asked(&desk).len(), done(&desk)), expected, "{level:?} {what:?}: {}", out.text);
                assert_eq!(matches!(out.receipts[0], Receipt::Refused(_)), never, "{}", out.text);
            }
        }
    }
}

/// Neither the person's "always" nor a rule of the level: which file it is they can't have known.
#[test]
fn no_rule_that_allows_takes_the_question_away() {
    let all = [What::Upload, What::Unclear, What::Change, What::Keep, What::Send];
    for step in [KEY, ITEM, ("click", "Paste", "")] {
        for kept in [true, false] {
            let mut desk = site(Kind::Browser);
            let to = if kept { &mut desk.caller.kept } else { &mut desk.caller.layers[0].rules };
            to.extend(all.map(|what| rule(Answer::Allow, what)));
            holds(&desk, Files);
            let out = desk.does(&[step]);
            assert_eq!((asked(&desk).len(), done(&desk)), (1, 1), "{step:?} {kept}: {}", out.text);
        }
    }
}

#[test]
fn the_same_file_once_more_is_another_question() {
    let desk = site(Kind::Browser);
    holds(&desk, Files);
    let out = desk.does(&[KEY, KEY, ITEM]);
    assert_eq!((asked(&desk).len(), done(&desk)), (3, 3), "{}", out.text);
    assert!(asked(&desk).iter().all(|q| !q.what.starts_with(ONCE_MORE)), "{:?}", asked(&desk));
}

/// Somebody who says yes, and as they think this happens.
struct Slow<'a>(&'a Desk, Mutex<Vec<Change>>);

type Change = Box<dyn Fn(&Desk) + Send>;

fn copies(what: Holds) -> Change {
    Box::new(move |desk| {
        desk.fake.world().by_itself(1, Duration::ZERO, Does::Copy(what));
        desk.fake.pass(Duration::from_millis(10));
    })
}

impl Ask for Slow<'_> {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        if let Some(change) = self.1.lock().unwrap().pop() {
            change(self.0);
        }
        self.0.person.ask(question, over)
    }
}

fn meanwhile(desk: &Desk, changes: Vec<Change>) -> Outcome {
    let person = Slow(desk, Mutex::new(changes));
    desk.engine.act(
        &Call { person: &person, ..desk.call() },
        "Notes",
        &[common::step(KEY)].into_iter().collect(),
    )
}

/// What the yes was for is gone: it is asked once more, and the second time it is given up. Text in its place is no file, and
/// needs no yes.
#[test]
fn a_yes_is_for_what_was_on_the_clipboard_then() {
    for what in [Files, Unknown] {
        for (copied, asks, goes) in [(vec![what], 2, 1), (vec![what, what], 2, 0), (vec![Plain], 1, 1)] {
            let desk = site(Kind::Browser);
            holds(&desk, what);
            let out = meanwhile(&desk, copied.into_iter().map(copies).collect());
            let all = asked(&desk);
            assert_eq!((all.len(), done(&desk)), (asks, goes), "{}", out.text);
            let again: Vec<_> = all.iter().map(|q| q.what.starts_with(ONCE_MORE)).collect();
            assert_eq!(again, [false, true][..asks], "{all:?}");
        }
    }
}

/// The cursor goes elsewhere, the page to another website, or the field turns out to be in a frame of one.
#[test]
fn a_yes_is_for_where_the_cursor_was_then() {
    let (page, other) =
        (|around| Place::page("https://example.net/", around), Place::page("https://example.com/", None));
    let places = [None, Some(page(None)), Some(page(Some(&other)))];
    for to in places {
        let desk = site(Kind::Browser);
        holds(&desk, Files);
        let change: Change = Box::new(move |desk| match to.clone() {
            None => desk.fake.world().apps[0].focus = Some(Id(NOTE + 2)),
            Some(to) => desk.fake.world().apps[0].nth(1).unwrap().control.place = to,
        });
        let out = meanwhile(&desk, vec![change]);
        let all = asked(&desk);
        assert!(all.len() == 2 && all[1].what.starts_with(ONCE_MORE), "{all:?} {}", out.text);
    }
}

/// Where it can't be told whether it is still the same, nothing goes, whatever is there and whoever says yes.
#[test]
fn without_a_count_nothing_is_pasted_into_a_page() {
    for step in [KEY, ITEM, ("click", "Paste", "")] {
        for what in [Files, Unknown, Plain] {
            for level in [Level::Ask, Level::Full] {
                let mut desk = site(Kind::Browser);
                let odd = Odd { uncounted: Some(AtomicU64::new(0)), ..Odd::new(&desk.fake) };
                desk.engine = Engine::new(Arc::new(odd), Limits::default());
                desk.caller = known(Caller::at(level));
                holds(&desk, what);
                let out = desk.does(&[step]);
                assert!(out.failed && done(&desk) == 0, "{step:?} {what:?} {level:?}: {}", out.text);
            }
        }
    }
}

/// Where there is none the clipboard is nobody's business. A browser's may only be on its way.
#[test]
fn a_window_without_a_page_is_asked_about_only_in_a_browser() {
    for (kind, asks) in [(Kind::Ordinary, 0), (Kind::Browser, 1)] {
        for (what, step) in [(Some(Files), KEY), (Some(Unknown), ITEM), (None, KEY), (Some(Plain), ITEM)] {
            let desk = app(kind, |own| own, &[("Edit > Paste", "cmd+v", pasted())]);
            holds(&desk, what);
            let out = desk.does(&[step]);
            let asks = if what == Some(Plain) { 0 } else { asks };
            assert_eq!((asked(&desk).len(), done(&desk)), (asks, 1), "{kind:?} {what:?}: {}", out.text);
        }
    }
}

/// What has the cursor isn't told, and the window has more in it than was read.
#[test]
fn a_window_that_was_not_read_whole_may_have_a_page() {
    for (cut, what, asks) in [(true, Files, 1), (true, Plain, 0), (false, Files, 0)] {
        let desk = app(Kind::Ordinary, |own| own, &[("Muokkaa > Liitä", "cmd+v", pasted())]);
        (desk.fake.world().apps[0].cut, desk.fake.world().apps[0].focus) = (cut, None);
        holds(&desk, what);
        let out = desk.does(&[("menu", "Muokkaa > Liitä", "")]);
        assert_eq!(asked(&desk).len(), asks, "{cut} {what:?}: {}", out.text);
    }
}

/// In a language that we don't know, whatever stands in the menu with the item for those keys may paste. Another menu's
/// items don't, nor do keys that are for something else.
#[test]
fn an_item_in_an_unknown_language_may_paste() {
    let menu = [
        ("Muokkaa > Liitä", "cmd+v", pasted()),
        ("Muokkaa > Liitä ja sovita tyyliin", "", pasted()),
        ("Muokkaa > Kopioi", "cmd+c", vec![Does::Copy(Plain)]),
        ("Näytä > Suurenna", "", pasted()),
    ];
    let steps = [
        (("menu", "Muokkaa > Liitä", ""), 1),
        (("menu", "Muokkaa > Liitä ja sovita tyyliin", ""), 1),
        (("menu", "Muokkaa > Kopioi", ""), 1),
        (("menu", "Näytä > Suurenna", ""), 0),
        (("press", "cmd+c", ""), 0),
        (KEY, 1),
    ];
    for (step, asks) in steps {
        for what in [Files, Plain] {
            let mut desk = app(Kind::Browser, Widget::in_page, &menu);
            desk.caller.layers[0].rules.push(rule(Answer::Allow, What::Unclear));
            holds(&desk, what);
            let out = desk.does(&[step]);
            let asks = if what == Files { asks } else { 0 };
            assert_eq!((asked(&desk).len(), done(&desk)), (asks, 1), "{step:?} {what:?}: {}", out.text);
            assert!(!out.text.contains("isn't known what was pasted"), "{step:?}: {}", out.text);
        }
    }
    // With a name we know for those keys the others are taken by theirs.
    let desk = site(Kind::Browser);
    holds(&desk, Files);
    let out = desk.does(&[("menu", "Edit > Undo", "")]);
    assert!(done(&desk) == 1 && asked(&desk).is_empty(), "{}", out.text);
}

/// The person copies a file at any moment there is, and says no: none is given away. What goes in as it comes nobody is told
/// is known.
#[test]
fn a_file_copied_in_between_is_not_given_away() {
    let (mut before, mut after) = (0, 0);
    for step in [KEY, ITEM] {
        for ms in 0..1_500 {
            let desk = site(Kind::Browser);
            desk.person.yes.store(false, Ordering::SeqCst);
            desk.fake.world().by_itself(1, Duration::from_millis(ms), Does::Copy(Files));
            let out = desk.does(&[step]);
            let asked = asked(&desk);
            let world = desk.fake.world();
            let Some(done) = world.journal.iter().find(|e| !matches!(e.action, Action::Front)) else {
                assert_eq!(asked.len(), 1, "{ms}: {}", out.text);
                before += 1;
                continue;
            };
            // Told before it came, and maybe done after.
            let came = Moment(Duration::from_millis(ms));
            assert!(done.asked <= came && asked.is_empty(), "pasted with a file there, {ms}: {}", out.text);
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

/// The rule for `upload` that doesn't cover it is in the log, and the person's yes.
#[test]
fn the_log_says_whose_yes_it_was() {
    let mut desk = site(Kind::Browser);
    desk.caller.layers[0].rules.push(rule(Answer::Allow, What::Upload));
    holds(&desk, Files);
    let out = desk.does(&[KEY]);
    let by: Vec<_> = out.ruled.iter().filter(|r| r.step == 1 && r.allowed).flat_map(|r| &r.by).collect();
    assert!(by.iter().any(|by| by.id == "person"), "{by:?}");
}
