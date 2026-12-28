//! What a rule about keeping lifts of what was said before of what isn't known: only what is no closer than itself.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::allows;
use common::dialog::page;
use engine::rules::{Answer, Level, Rule, What, Where};
use hands::fake::w;
use hands::{Place, Role, Site};

/// What a Save on a page comes to at Full with these: whether it is refused, and how often it is asked about.
fn saved(at: &str, rules: Vec<Rule>) -> (bool, usize) {
    let mut desk = page(vec![w(Role::Button, "Save")]);
    for c in &mut desk.fake.world().apps[0].widgets[1..] {
        c.control.place = Place::page(at, None);
    }
    (desk.caller.layers[0].level, desk.caller.layers[0].rules) = (Level::Full, rules);
    let out = desk.does(&[("click", "Save", "")]);
    (out.failed, desk.person.asked.lock().unwrap().len())
}

fn rule(answer: Answer, what: What, place: Option<Where>, control: Option<&str>) -> Rule {
    Rule { answer, place, control: control.map(Into::into), ..allows("own", Some(what), Where::AnySite) }
}

const HERE: &str = "https://example.com/";

fn site(host: &str) -> Option<Where> {
    Some(Where::Site(Site::Host(host.into())))
}

#[test]
fn one_for_a_single_button_lifts_no_never() {
    let own = rule(Answer::Ask, What::Keep, site("example.com"), Some("Save"));
    let never = rule(Answer::Never, What::Unclear, site("example.com"), None);
    assert_eq!(saved(HERE, vec![own.clone()]), (false, 1));
    assert_eq!(saved(HERE, vec![never, own]), (true, 0));
}

/// `ways`: the places that a rule about keeping can name. For each page and each place of a "never" from before, which of
/// them lift it.
#[test]
fn only_one_as_close_lifts_what_was_said_before() {
    let every = Some(Where::AnySite);
    let ways = [None, every.clone(), site("example.com"), site("example.com:8443")];
    for (at, place, lifted) in [
        (HERE, None, vec![0, 1, 2]),
        (HERE, every, vec![1, 2]),
        (HERE, site("example.com"), vec![2]),
        ("https://example.com:8443/", site("example.com"), vec![3]),
        ("about:blank", site("pay.example.net"), vec![]),
    ] {
        for (n, way) in ways.iter().enumerate() {
            let old = rule(Answer::Never, What::Unclear, place.clone(), None);
            let new = rule(Answer::Allow, What::Keep, way.clone(), None);
            let refused = saved(at, vec![old, new]).0;
            assert_eq!(!refused, lifted.contains(&n), "{at} {place:?} {way:?}");
        }
    }
}

/// The stricter of both counts otherwise: a close "ask" from before softens no "never" about keeping.
#[test]
fn what_was_said_before_softens_nothing() {
    let ask = rule(Answer::Ask, What::Unclear, site("example.com"), None);
    let never = rule(Answer::Never, What::Keep, Some(Where::AnySite), None);
    assert_eq!(saved(HERE, vec![ask, never]), (true, 0));
}
