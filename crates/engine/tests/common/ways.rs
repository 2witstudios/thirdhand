//! The ways to use a control, and whether the guard says the same of each.
#![allow(dead_code, unreachable_pub, clippy::unwrap_used)]

use engine::guard::{Case, Guard, Verdict};
use engine::rules::Caller;
use hands::{Action, App, Chord, Control, Id, Kind, Moment, Role, View};

pub fn judge(app: &App, action: Action, view: &View) -> Verdict {
    let case = Case {
        app: app.clone(),
        action,
        view,
        gone: &[],
        marked: false,
        stood: false,
        now: Moment::default(),
    };
    Guard::default().judge(&super::common::table(&Caller::default()), case, None)
}

pub fn keys(chord: &str, at: Option<&Control>) -> Action {
    Action::Keys(Chord::parse(chord).unwrap(), at.cloned())
}

/// What a verdict comes to, without what only tells one way from another.
fn comes_to(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Go(_) => "runs".to_owned(),
        Verdict::Ask(q) => format!("asks, {:?}, {:?}", q.risk, q.always),
        Verdict::Never(_) => "never".to_owned(),
    }
}

/// The verdict that every way to it gets, or which way gets another.
pub fn same(app: &App, view: &View, c: &Control) -> Result<String, String> {
    let at = View { focus: Some(c.id), ..view.clone() };
    let mut ways = vec![("open", Action::Open(c.clone()))];
    // In a page Return also sends the form that these are in.
    let in_form = c.role.counts() || matches!(c.role, Role::Checkbox | Role::Radio | Role::Switch);
    if !(c.in_page() && in_form) {
        ways.push(("return", keys("return", Some(c))));
    }
    // Among files, and on a row, those open what is there, and a click only chooses it.
    if app.kind != Kind::Files && !matches!(c.role, Role::Row | Role::Image) {
        ways.extend([("click", Action::Press(c.clone())), ("space", keys("space", Some(c)))]);
    }
    let all: Vec<_> = ways.into_iter().map(|(way, a)| (way, comes_to(&judge(app, a, &at)))).collect();
    let (first, said) = &all[0];
    for (way, other) in &all {
        if other != said {
            return Err(format!("{}: {way} {other}, and {first} {said}", c.line()));
        }
    }
    // The window's own button, with the cursor where Return does nothing else.
    if c.role == Role::Button {
        let mut view = view.clone();
        let search = Control { id: Id(8_888), role: Role::Field, label: "Find in page".into(), ..c.clone() };
        view.controls.push(search.clone());
        let click = comes_to(&judge(app, Action::Press(c.clone()), &view));
        let default = View { default: Some(c.id), focus: Some(search.id), ..view };
        let enter = comes_to(&judge(app, keys("return", Some(&search)), &default));
        if enter != click {
            return Err(format!("{}: a click {click}, and Return for the default button {enter}", c.line()));
        }
    }
    Ok(said.clone())
}
