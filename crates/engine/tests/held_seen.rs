//! What an agent chose, seen by what the page shows before a step and after it: by keys, by the page itself, and on pages
//! that are drawn anew. `held.rs` has the ordinary ways.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use common::odd::Odd;
use common::{Desk, SITE, allows, known};
use engine::guard::Permit;
use engine::rules::{Caller, What, Where};
use engine::{Engine, Limits};
use hands::fake::{Does, Fake, FakeApp, Widget, w};
use hands::{Action, Answer, Hands, Id, Kind, Role, Site, Tick, Trouble};

type Step = (&'static str, &'static str, &'static str);

const PAGE: &str = "https://example.com/";
const SAVE: Step = ("click", "Save", "");

/// A page in a browser with these on it, the first with id 3. Whatever isn't known, or sends, goes unasked.
fn page(widgets: Vec<Widget>) -> Desk {
    let own = |w: &Widget| w.control.place.is_page() || w.control.label == "Address";
    let on_page = |w: Widget| if own(&w) { w } else { w.at(PAGE) };
    let mut all = vec![w(Role::Window, "Shop"), w(Role::Page, "Shop").at(PAGE)];
    all.extend(widgets.into_iter().map(on_page));
    let mut app = FakeApp::new(1, "Browser", all);
    app.app.kind = Kind::Browser;
    let mut desk = Desk::new(vec![app]);
    desk.caller = known(Caller::default());
    let site = || Where::Site(Site::Host(SITE.into()));
    let places =
        [site(), Where::AnyApp].into_iter().flat_map(|p| [(p.clone(), What::Unclear), (p, What::Send)]);
    desk.caller.kept.extend(places.map(|(place, what)| allows("kept", Some(what), place)));
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
}

fn save() -> Widget {
    w(Role::Button, "Save").does(vec![Does::Record("saved".into())])
}

fn on(mut c: Widget) -> Widget {
    (c.control.tick, c.knows.tick) = (Some(Tick::On), Some(Tick::On));
    c
}

fn list(name: &str) -> Widget {
    w(Role::Popup, name).offers(&["Private", "Unlisted", "Public"])
}

/// What this key does in the app.
fn keys(desk: &mut Desk, does: fn(&str) -> Vec<Does>) {
    let act = Box::new(move |fake: &Fake, permit: Permit, until| {
        let key = if let Action::Keys(chord, _) = permit.action() { Some(chord.to_string()) } else { None };
        let all = key.map_or(Vec::new(), |key| does(&key));
        if all.is_empty() {
            return fake.act(permit, until);
        }
        // The fake knows of none of these keys, but for whether it needs the front.
        if let Err(needs @ Trouble::NeedsFront(_)) = fake.act(permit, until) {
            return Err(needs);
        }
        all.into_iter().for_each(|d| fake.world().by_itself(1, Duration::ZERO, d));
        Ok(Answer::Handled)
    });
    desk.engine = Engine::new(Arc::new(Odd { act, ..Odd::new(&desk.fake) }), Limits::default());
}

fn hide(desk: &Desk, id: u64, hidden: bool) {
    desk.fake.world().apps[0].nth(id).unwrap().hidden = hidden;
}

fn does(desk: &Desk, steps: &[Step]) {
    let out = desk.does(steps);
    assert!(!out.failed, "{}", out.text);
}

/// How often the person was asked. What isn't known goes unasked here, so each time it is about what was chosen.
fn asks(desk: &Desk, steps: &[Step]) -> usize {
    desk.person.asked.lock().unwrap().clear();
    does(desk, steps);
    desk.person.asked.lock().unwrap().len()
}

/// The way back to "Private" didn't work, so it is public still.
#[test]
fn what_failed_takes_nothing_back() {
    let mut desk = page(vec![list("Visibility"), save()]);
    let act = Box::new(|fake: &Fake, permit: Permit, until| match permit.action() {
        Action::Pick { option, .. } if option.label == "Private" => Err(Trouble::Cannot("It is locked.")),
        _ => fake.act(permit, until),
    });
    desk.engine = Engine::new(Arc::new(Odd { act, ..Odd::new(&desk.fake) }), Limits::default());
    does(&desk, &[("choose", "Visibility", "Public")]);
    assert!(desk.does(&[("choose", "Visibility", "Private")]).failed);
    assert_eq!(asks(&desk, &[SAVE]), 1);
}

#[test]
fn a_list_that_was_set_back_is_private() {
    let desk = page(vec![list("Visibility"), save()]);
    does(&desk, &[("choose", "Visibility", "Public"), ("choose", "Visibility", "Private")]);
    assert_eq!(asks(&desk, &[SAVE]), 0);
}

/// An arrow goes to the next of a group, and the one it could have reached first isn't what was chosen.
#[test]
fn an_arrow_chooses_too() {
    let group = ["Private", "Unlisted", "Public"].map(|l| w(Role::Radio, l));
    let more = [w(Role::Checkbox, "Track stock"), save()];
    let mut desk = page(group.into_iter().chain(more).collect());
    desk.fake.world().apps[0].focus = Some(Id(1003));
    // The arrow goes on from where the last one went.
    keys(&mut desk, |k| if k == "down" { vec![Does::Flip(5)] } else { vec![] });
    does(&desk, &[("press", "down", ""), ("click", "Track stock", "")]);
    hide(&desk, 5, true);
    assert_eq!(asks(&desk, &[SAVE]), 1);
}

/// In a list that is closed an arrow or a letter chooses at once.
#[test]
fn a_key_in_a_closed_list_chooses() {
    for key in ["down", "p"] {
        let mut desk = page(vec![list("Visibility"), save()]);
        desk.fake.world().apps[0].focus = Some(Id(1003));
        keys(
            &mut desk,
            |k| if k == "down" || k == "p" { vec![Does::Say(3, "Public".into())] } else { vec![] },
        );
        does(&desk, &[("press", key, "")]);
        assert_eq!(asks(&desk, &[SAVE]), 1, "{key}");
    }
}

/// A button with a list is one to choose from as well. What is done at once by one isn't waited for.
#[test]
fn a_button_with_a_list_chooses() {
    for (option, asked) in [("Public", 1), ("Private", 0), ("Delete", 0)] {
        let more = w(Role::MenuButton, "Visibility").offers(&["Private", "Public", "Delete"]);
        let desk = page(vec![more, save()]);
        does(&desk, &[("choose", "Visibility", option)]);
        assert_eq!(asks(&desk, &[SAVE]), asked, "{option}");
    }
}

/// A code on the next page of the form, and a strip that is no dialog: each goes with its own button, and the choice was out
/// of sight then.
#[test]
fn a_button_that_goes_says_nothing_of_what_was_out_of_sight() {
    for name in ["Apply", "Accept", "OK", "Cancel"] {
        let own = w(Role::Button, name).does(vec![Does::Show(4, false)]);
        let desk = page(vec![w(Role::Checkbox, "Public"), own, save()]);
        does(&desk, &[("click", "Public", "")]);
        hide(&desk, 3, true);
        does(&desk, &[("click", name, "")]);
        assert_eq!(asks(&desk, &[SAVE]), 1, "{name}");
    }
}

/// Together with it, it was its form.
#[test]
fn what_goes_with_its_button_is_over() {
    for name in ["Save", "Cancel"] {
        let own =
            w(Role::Button, name).does(vec![Does::Show(3, false), Does::Show(4, false), Does::Show(5, true)]);
        let next = w(Role::Button, "Done").does(vec![Does::Record("done".into())]).hidden();
        let desk = page(vec![w(Role::Checkbox, "Public"), own, next]);
        does(&desk, &[("click", "Public", ""), ("click", name, "")]);
        assert_eq!(asks(&desk, &[("click", "Done", "")]), 0, "{name}");
    }
}

/// "Title is missing": the same form once more, in other elements. Another that is alike says nothing.
#[test]
fn a_form_drawn_anew_is_the_same() {
    for twice in [false, true] {
        let shows = [(3, false), (4, false), (5, true), (6, true), (7, twice)];
        let own = save().does(shows.map(|(id, on)| Does::Show(id, on)).into());
        let mut again = vec![w(Role::Checkbox, "Public"), save(), w(Role::Checkbox, "Public")];
        again.iter_mut().for_each(|w| w.hidden = true);
        let desk = page([vec![w(Role::Checkbox, "Public"), own], again].concat());
        does(&desk, &[("click", "Public", "")]);
        for id in [5, 7] {
            let mut world = desk.fake.world();
            let one = world.apps[0].nth(id).unwrap();
            (one.control.tick, one.knows.tick) = (Some(hands::Tick::On), Some(hands::Tick::On));
        }
        does(&desk, &[SAVE]);
        assert_eq!(asks(&desk, &[SAVE]), 1, "{twice}");
    }
}

/// A form can stand in a frame, and its button around it, or the other way round.
#[test]
fn a_frame_is_of_the_page_around_it() {
    let framed = |w: Widget| w.framed("https://shop.example.com/", PAGE);
    let public = || w(Role::Checkbox, "Public");
    for widgets in [vec![framed(public()), save()], vec![public(), framed(save())]] {
        let mut desk = page(widgets);
        desk.caller.kept.push(allows("frame", None, Where::Site(Site::Host("shop.example.com".into()))));
        let publish = allows("frame", Some(What::Publish), Where::AnyApp);
        desk.caller.layers[0]
            .rules
            .push(engine::rules::Rule { answer: engine::rules::Answer::Ask, ..publish });
        does(&desk, &[("click", "Public", "")]);
        assert_eq!(asks(&desk, &[SAVE]), 1);
    }
}

/// The next page of a form can use the same elements for something else, and set them or not.
#[test]
fn a_number_alone_is_no_control() {
    for other in ["Pickup", "Delivery"] {
        let next = w(Role::Button, "Next")
            .does(vec![Does::Rename(3, "Pickup".into()), Does::Rename(4, "Delivery".into())]);
        let desk = page(vec![w(Role::Radio, "Private"), w(Role::Radio, "Public"), next, save()]);
        does(&desk, &[("click", "Public", ""), ("click", "Next", ""), ("click", other, "")]);
        assert_eq!(asks(&desk, &[SAVE]), 1, "{other}");
    }
}

/// What stands set in a dialog counts as before, though the agent never touched it, and also once it touched something else.
#[test]
fn what_the_agent_did_not_choose_counts_as_ever() {
    let ways: [fn() -> Vec<Widget>; 5] = [
        || vec![on(w(Role::Checkbox, "Publish now"))],
        || vec![on(w(Role::Switch, "Share with everyone"))],
        || vec![w(Role::Radio, "Draft"), on(w(Role::Radio, "Publish now"))],
        || vec![w(Role::Popup, "When saved").offers(&["Keep", "Publish now"]).holds("Publish now")],
        || vec![w(Role::Combo, "When saved").offers(&["Keep", "Publish now"]).holds("Publish now")],
    ];
    for (n, way) in ways.iter().enumerate() {
        for touched in [false, true] {
            let mut all = vec![w(Role::Dialog, "Post")];
            all.extend(way());
            all.extend([w(Role::Field, "Title"), save()]);
            let desk = page(all);
            if touched {
                does(&desk, &[("type", "Title", "Mug")]);
            }
            assert_eq!(asks(&desk, &[SAVE]), 1, "{n} {touched}");
        }
    }
}

/// What the page sets because of a step is the step's, also a moment later. What the person sets between two calls isn't.
#[test]
fn what_the_page_sets_itself_counts() {
    for (late, before_the_end) in [(0, true), (300, true), (0, false)] {
        let flips = Does::Later(late, Box::new(Does::Flip(5)));
        let channel = w(Role::Checkbox, "Everywhere")
            .does(vec![flips, Does::Later(400, Box::new(Does::Show(7, true)))]);
        let ready = w(Role::Text, "").holds("Ready").hidden();
        let desk = page(vec![channel, w(Role::Radio, "Private"), w(Role::Radio, "Public"), save(), ready]);
        let first = ("click", "Everywhere", "");
        if before_the_end {
            assert_eq!(asks(&desk, &[first, ("wait", "Ready", "1"), SAVE]), 1, "{late}");
        } else {
            does(&desk, &[first]);
            assert_eq!(asks(&desk, &[SAVE]), 1, "{late}");
        }
    }
    let desk = page(vec![w(Role::Checkbox, "Track stock"), w(Role::Checkbox, "Public"), save()]);
    does(&desk, &[("click", "Track stock", "")]);
    desk.fake.world().by_itself(1, Duration::ZERO, Does::Flip(4));
    assert_eq!(asks(&desk, &[SAVE]), 0);
}

/// "On" says nothing by itself, whichever sort of control it is.
#[test]
fn a_box_is_about_what_stands_above_it() {
    let above = w(Role::Text, "").holds("Publish without review");
    let desk = page(vec![above, w(Role::Checkbox, "On"), save()]);
    does(&desk, &[("click", "On", "")]);
    (3..=4).for_each(|id| hide(&desk, id, true));
    assert_eq!(asks(&desk, &[SAVE]), 1);
}

/// What stands above it can say by now what that does.
#[test]
fn what_it_says_by_then_counts_too() {
    let more = vec![Does::Say(3, "Publish without review".into())];
    let widgets = vec![
        w(Role::Text, "").holds("Kind"),
        w(Role::Radio, "Plain"),
        w(Role::Radio, "Share"),
        w(Role::Button, "More").does(more),
        save(),
    ];
    for (step, asked) in [(None, 0), (Some(("click", "More", "")), 1)] {
        let mut desk = page(widgets.clone());
        desk.caller.kept.push(allows("share", Some(What::Share), Where::Site(Site::Host(SITE.into()))));
        does(&desk, &[("click", "Share", "")]);
        step.iter().for_each(|step| does(&desk, &[*step]));
        assert_eq!(asks(&desk, &[SAVE]), asked, "{step:?}");
    }
}

/// The next page of a form takes its button and the choice away at once, and ends nothing.
#[test]
fn next_goes_on_with_the_same_form() {
    let shows = [(3, false), (4, false), (5, true)].map(|(id, on)| Does::Show(id, on));
    let next = w(Role::Button, "Next").does(shows.into());
    let desk = page(vec![w(Role::Checkbox, "Public"), next, save().hidden()]);
    does(&desk, &[("click", "Public", ""), ("click", "Next", "")]);
    assert_eq!(asks(&desk, &[SAVE]), 1);
}

/// While it saves the page shows nothing, and then the form again.
#[test]
fn a_form_that_comes_back_counts_again() {
    let away = [Does::Show(3, false), Does::Show(4, false)];
    let back = [3, 4].map(|id| Does::Later(300, Box::new(Does::Show(id, true))));
    let own = save().does([away, back].concat());
    let desk = page(vec![w(Role::Checkbox, "Public"), own]);
    does(&desk, &[("click", "Public", ""), SAVE]);
    assert_eq!(asks(&desk, &[SAVE]), 1);
}

/// In a form drawn anew the choice can be taken back as in the first.
#[test]
fn it_is_taken_back_in_the_new_form() {
    let shows = [(3, false), (4, false), (5, true), (6, true)].map(|(id, on)| Does::Show(id, on));
    let own = save().does(shows.into());
    let desk =
        page(vec![list("Visibility"), own, list("Visibility").holds("Public").hidden(), save().hidden()]);
    does(&desk, &[("choose", "Visibility", "Public"), SAVE]);
    assert_eq!(asks(&desk, &[("choose", "Visibility", "Private"), SAVE]), 0);
}

/// A list that a page draws has rows or options of its own, and then shows what was chosen.
#[test]
fn a_drawn_list_chooses() {
    for role in [Role::Row, Role::Option] {
        for shows in [false, true] {
            let picks = |to: &str| if shows { vec![Does::Say(3, to.into())] } else { vec![] };
            let rows = ["Public", "Private"].map(|l| w(role, l).does(picks(l)));
            let shown = w(Role::Popup, "Visibility").holds("Private");
            let desk = page([vec![shown], rows.into(), vec![save()]].concat());
            let _ = desk.does(&[("click", "Public", "")]);
            assert_eq!(asks(&desk, &[SAVE]), 1, "{role:?} {shows}");
            if shows {
                let _ = desk.does(&[("click", "Private", "")]);
                assert_eq!(asks(&desk, &[SAVE]), 0, "{role:?}");
            }
        }
    }
}

/// Whoever goes to another address leaves the form behind.
#[test]
fn another_address_is_another_page() {
    for (key, asked) in [("return", 0), ("escape", 1)] {
        let mut desk = page(vec![w(Role::Checkbox, "Public"), save(), w(Role::Combo, "Address")]);
        desk.fake.world().apps[0].focus = Some(Id(1005));
        keys(&mut desk, |_| vec![Does::Show(3, false)]);
        does(
            &desk,
            &[("click", "Public", ""), ("type", "Address", "example.com/orders"), ("press", key, "")],
        );
        assert_eq!(asks(&desk, &[SAVE]), asked, "{key}");
    }
}

/// File > Save is the same as the button.
#[test]
fn the_menu_saves_too() {
    let widgets = vec![w(Role::Window, "Shop"), w(Role::Checkbox, "Public")];
    let app =
        FakeApp::new(1, "Shop", widgets).item("File > Save", "", vec![Does::Record("saved".into())], false);
    let desk = Desk::new(vec![app]);
    desk.person.yes.store(true, Ordering::SeqCst);
    let mut desk = desk;
    desk.caller = known(Caller::default());
    does(&desk, &[("click", "Public", "")]);
    desk.fake.world().apps[0].widgets[1].hidden = true;
    assert_eq!(asks(&desk, &[("menu", "File > Save", "")]), 1);
}
