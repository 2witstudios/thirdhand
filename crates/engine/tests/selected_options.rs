//! What is selected in a list that a page draws is told as an option, and counts like a row: a question names it, a yes
//! is for it alone, and a click that selects one can be seen to have done so.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;

use common::Desk;
use engine::guard::{Ask, Question, Said};
use engine::risk::Risk;
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use engine::{Call, Limits};
use hands::fake::{Does, FakeApp, Manner, Widget, w};
use hands::{Hands, Id, Kind, Role, Tick};
use serde_json::json;

const MAILS: [&str; 2] = ["Lunch on Friday", "Tax records 2026"];
/// Its name says which mail it is about, or that it is about the one that is selected.
const ASKS: [&str; 2] = ["Delete this message?", "Delete “it”?"];

/// Two mails in a page with the first one selected, as rows or as options, and over them a dialog that asks. It is the app's own,
/// and the page's in a browser, whose own dialogs aren't told.
fn mail(role: Role, asks: &str) -> Vec<Widget> {
    let mut all = vec![w(Role::Window, "Post"), w(role, MAILS[0]).in_page(), w(role, MAILS[1]).in_page()];
    all[1] = selected(all[1].clone());
    for (depth, mut one) in [
        (1, w(Role::Dialog, "Post")),
        (2, w(Role::Text, asks)),
        (2, w(Role::Button, "Delete").does(vec![Does::Record("deleted".into())])),
    ] {
        one.control.depth = depth;
        all.push(one);
    }
    all
}

fn selected(mut one: Widget) -> Widget {
    (one.control.selected, one.knows.selected) = (true, true);
    one
}

fn desk(widgets: Vec<Widget>) -> Desk {
    of(Kind::Ordinary, widgets)
}

fn of(kind: Kind, mut widgets: Vec<Widget>) -> Desk {
    if kind == Kind::Browser {
        widgets = widgets.into_iter().map(Widget::in_page).collect();
        widgets[0] = w(Role::Window, "Post");
    }
    let mut app = FakeApp::new(1, "Post", widgets);
    app.app.kind = kind;
    let mut desk = Desk::new(vec![app]);
    desk.caller = common::known(Caller::default());
    desk
}

/// Selects the other one, as the person would.
fn other(desk: &Desk) {
    let mut world = desk.fake.world();
    for (n, is) in [(1, false), (2, true)] {
        let one = &mut world.apps[0].widgets[n];
        (one.control.selected, one.knows.selected) = (is, is);
    }
}

/// What is asked for a click on "Delete".
fn asked(desk: &Desk) -> Vec<Question> {
    desk.person.asked.lock().unwrap().clear();
    desk.does(&[("click", "Delete", "")]);
    desk.person.asked.lock().unwrap().clone()
}

/// As rows and as options, in an app of its own and in a browser, with either question.
fn cases() -> impl Iterator<Item = (Role, Kind, &'static str)> {
    let kinds = [Kind::Ordinary, Kind::Browser];
    let roles = [Role::Row, Role::Option].into_iter();
    roles.flat_map(move |role| kinds.into_iter().flat_map(move |k| ASKS.map(|asks| (role, k, asks))))
}

#[test]
fn a_question_names_what_is_selected() {
    for case @ (role, kind, asks) in cases() {
        let what = asked(&of(kind, mail(role, asks)))[0].what.clone();
        assert!(what.contains(MAILS[0]) && !what.contains(MAILS[1]), "{case:?}: {what}");
    }
}

/// What is selected says what such a question is about, so that an "always" can be offered. And it is for that alone.
#[test]
fn a_yes_that_lasts_is_for_what_was_selected() {
    for case @ (role, kind, asks) in cases() {
        let mut desk = of(kind, mail(role, asks));
        let first = asked(&desk).remove(0);
        let always = first.always.unwrap_or_else(|| panic!("{case:?}: {:?}", first.each_time));
        desk.caller.kept.push(always);
        assert_eq!(asked(&desk), [], "{case:?}: the very same again");
        other(&desk);
        let next = asked(&desk);
        assert!(next.len() == 1 && next[0].what.contains(MAILS[1]), "{case:?}: {next:?}");
    }
}

/// Says yes, and by then the other one is selected.
struct Slow<'a>(&'a Desk);

impl Ask for Slow<'_> {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        other(self.0);
        common::only_this(question)
    }
}

#[test]
fn a_yes_is_for_what_was_selected_as_it_was_asked() {
    for case @ (role, kind, asks) in cases() {
        let desk = of(kind, mail(role, asks));
        let call = Call { person: &Slow(&desk), ..desk.call() };
        let out = desk.engine.act(&call, "Post", &json!([{"do": "click", "target": "Delete"}]));
        assert_eq!(desk.record(), [""; 0], "{case:?}: {}", out.text);
    }
}

/// Whoever presses the button that commits it does it, also if the person had selected it, or the page.
#[test]
fn a_button_that_commits_does_what_is_selected() {
    let buttons = ["OK", "Save", "Done", "Continue"].into_iter();
    for (button, name) in buttons.flat_map(|b| ["Delete original", "Team A"].map(|name| (b, name))) {
        for (role, kind) in cases().filter(|(.., asks)| *asks == ASKS[0]).map(|(role, kind, _)| (role, kind))
        {
            let mut all = vec![w(Role::Dialog, "Options"), selected(w(role, name)), w(role, "Other")];
            all.push(w(Role::Button, button));
            all.iter_mut().zip([1, 2, 2, 2]).for_each(|(one, depth)| one.control.depth = depth);
            let desk = of(kind, [vec![w(Role::Window, "Post")], all].concat());
            desk.does(&[("click", button, "")]);
            let asked = desk.person.asked.lock().unwrap().clone();
            let case = format!("{role:?} {kind:?} {button} {name}: {asked:?}");
            assert!(asked.len() == 1 && asked[0].what.contains(name), "{case}");
            assert_eq!(asked[0].risk == Risk::Delete, name != "Team A", "{case}");
        }
    }
}

/// What is selected in a list is no part of sending: it is what is sent, whatever it is called.
#[test]
fn sending_does_not_do_what_a_list_names() {
    for role in [Role::Row, Role::Option] {
        let mut all = vec![w(Role::Dialog, "Send"), selected(w(role, "Delete original"))];
        all.push(w(Role::Button, "Send").does(vec![Does::Record("sent".into())]));
        all.iter_mut().zip([1, 2, 2]).for_each(|(one, depth)| one.control.depth = depth);
        let mut desk = desk([vec![w(Role::Window, "Post")], all].concat());
        desk.caller = common::known(Caller::at(Level::Full));
        let never = common::allows("no", Some(What::Delete), Where::AnyApp);
        desk.caller.layers[0].rules.push(Rule { answer: Answer::Never, ..never });
        let out = desk.does(&[("click", "Send", "")]);
        assert_eq!(desk.record(), ["sent"], "{role:?}: {}", out.text);
    }
}

#[test]
fn a_click_that_selects_one_is_seen() {
    for role in [Role::Row, Role::Option] {
        let desk = desk(vec![w(Role::Window, "Post"), selected(w(role, MAILS[0])), w(role, MAILS[1])]);
        desk.person.yes.store(true, Ordering::SeqCst);
        let out = desk.act("Post", &json!([{"do": "click", "target": MAILS[1]}]));
        assert!(out.text.contains("It is selected."), "{role:?}: {}", out.text);
    }
}

/// It shows the same whether the click was heard or not. So the agent hears that it was chosen before, and goes on. Only an app that says
/// it handled the click has heard it.
#[test]
fn a_click_on_what_already_is_selected_proves_nothing() {
    for role in [Role::Row, Role::Option, Role::Tab, Role::Radio] {
        let mut one = w(role, MAILS[0]);
        if role == Role::Radio {
            (one.control.tick, one.knows.tick) = (Some(Tick::On), Some(Tick::On));
        } else {
            one = selected(one);
        }
        let one = one.does(vec![Does::Show(4, true)]);
        let brings = w(Role::Text, "").holds("Noon is fine.").hidden();
        let desk = desk(vec![w(Role::Window, "Post"), one, w(role, MAILS[1]), brings]);
        desk.person.yes.store(true, Ordering::SeqCst);
        let says = std::mem::replace(&mut desk.fake.world().apps[0].manner, Manner::Quiet);
        let clicks = |name: &str| desk.act("Post", &json!([{"do": "click", "target": name}]));
        let from = desk.fake.now();
        let out = clicks(MAILS[0]);
        // No proof can come any more, so none is waited for once what the click brought is there.
        assert!(desk.fake.now().since(from) < Limits::default().prove, "{role:?}: it waited");
        let said =
            !out.failed && out.text.contains("SENT, NOT CONFIRMED") && !out.text.contains("confirmed:");
        assert!(said && out.text.contains("It already was selected."), "{role:?}: {}", out.text);
        assert!(out.text.contains("Noon is fine."), "{role:?}: {}", out.text);
        // The other one changes, and so does the first once that is chosen.
        for name in [MAILS[1], MAILS[0]] {
            let out = clicks(name);
            assert!(out.text.contains("confirmed:"), "{role:?} {name}: {}", out.text);
        }
        desk.fake.world().apps[0].manner = says;
        let out = clicks(MAILS[0]);
        assert!(out.text.contains("confirmed:"), "{role:?}, the app said that it handled it: {}", out.text);
    }
}

/// An option of a list that opens is marked there and nothing by itself: no question names it, and a yes holds though
/// another one is marked by then.
#[test]
fn an_option_of_a_list_that_opens_is_none_of_these() {
    let desk = || {
        let options = ["Newest first", "Oldest first"].map(|name| {
            let mut option = w(Role::Option, name).in_page();
            option.control.of = Some(Id(1009));
            option
        });
        let [window, _, _, rest @ ..] = &mail(Role::Row, ASKS[0])[..] else { panic!() };
        let [one, two] = options;
        self::desk([vec![window.clone(), selected(one), two], rest.to_vec()].concat())
    };
    assert!(!asked(&desk())[0].what.contains("first"));
    let desk = desk();
    let call = Call { person: &Slow(&desk), ..desk.call() };
    let out = desk.engine.act(&call, "Post", &json!([{"do": "click", "target": "Delete"}]));
    assert_eq!(desk.record(), ["deleted"], "{}", out.text);
}

/// The name of a mail says nothing of what stands beside it, however it is told. The same words in a text of the page do.
#[test]
fn what_one_is_called_is_said_of_no_other() {
    const SAYS: &str = "Delete the order and all in it";
    for kind in [Kind::Ordinary, Kind::Browser] {
        for (role, deletes) in [(Role::Row, false), (Role::Option, false), (Role::Text, true)] {
            for used in [Role::Option, Role::Button] {
                let desk = of(kind, vec![w(Role::Window, "Post"), w(used, "Cedar"), w(role, SAYS)]);
                desk.does(&[("click", "Cedar", "")]);
                let asked = desk.person.asked.lock().unwrap().clone();
                let case = format!("{kind:?}, {used:?} beside {role:?}: {asked:?}");
                assert!(asked.len() == 1 && (asked[0].risk == Risk::Delete) == deletes, "{case}");
            }
        }
    }
}

/// That takes no warning away: "OK" still does what is selected beside it, and a click on one still goes by its own name.
#[test]
fn what_one_is_called_counts_for_itself_and_for_ok() {
    for role in [Role::Row, Role::Option] {
        for kind in [Kind::Ordinary, Kind::Browser] {
            let mut all =
                vec![w(Role::Dialog, "Options"), selected(w(role, "Delete original")), w(role, "Other")];
            all.push(w(Role::Button, "OK"));
            all.iter_mut().zip([1, 2, 2, 2]).for_each(|(one, depth)| one.control.depth = depth);
            let ok = ("OK", [vec![w(Role::Window, "Post")], all].concat());
            let itself =
                ("Delete order", vec![w(Role::Window, "Post"), w(role, "Delete order"), w(role, "Other")]);
            for (target, widgets) in [ok, itself] {
                let desk = of(kind, widgets);
                desk.does(&[("click", target, "")]);
                let asked = desk.person.asked.lock().unwrap().clone();
                assert!(
                    asked.len() == 1 && asked[0].risk == Risk::Delete,
                    "{role:?} {kind:?} {target}: {asked:?}"
                );
            }
        }
    }
}

/// One that is ticked is no mail: whatever stands beside it may do what it says.
#[test]
fn a_ticked_option_still_counts() {
    for (tick, risk) in [(Tick::On, Risk::Delete), (Tick::Mixed, Risk::Delete), (Tick::Off, Risk::Unclear)] {
        for kind in [Kind::Ordinary, Kind::Browser] {
            let mut one = w(Role::Option, "Empty the trash when done");
            (one.control.tick, one.knows.tick) = (Some(tick), Some(tick));
            let desk = of(kind, vec![w(Role::Window, "Post"), one, w(Role::Button, "Cedar")]);
            desk.does(&[("click", "Cedar", "")]);
            let asked = desk.person.asked.lock().unwrap().clone();
            assert!(asked.len() == 1 && asked[0].risk == risk, "{kind:?} {tick:?}: {asked:?}");
        }
    }
}
