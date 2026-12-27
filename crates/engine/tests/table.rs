//! Tables of rules nobody thought of, each judged by the guard and by [`plain`], a second version of the rules.
#![allow(clippy::unwrap_used, clippy::panic)]

#[path = "table/plain.rs"]
mod plain;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use engine::guard::{Case, Guard, Verdict};
use engine::rules::{Answer, Caller, Rule};
use engine::table::Table;
use hands::fake::Chance;
use hands::{Action, App, Control, Id, Kind, Moment, Place, Role, View};
use plain::plain;
use serde_json::{Value, json};

/// A button, and what pressing it does.
const BUTTONS: [(&str, &[&str]); 8] = [
    ("Bold", &["change"]),
    ("Zorp", &["unclear"]),
    ("Send", &["send"]),
    ("Delete", &["delete"]),
    ("Pay now", &["pay"]),
    ("Publish", &["publish"]),
    ("Install", &["install"]),
    ("Delete and send", &["delete", "send"]),
];

/// Where it stands: the addresses around it, the page's own first, and the websites that these are.
const PLACES: [(&[&str], &[&str]); 7] = [
    (&[], &[]),
    (&["https://a.example.com/x"], &["a.example.com"]),
    (&["https://example.com/"], &["example.com"]),
    (&["https://a.example.com/x", "https://pay.example.net/"], &["a.example.com", "pay.example.net"]),
    (&["https://a.example.com:8443/"], &["a.example.com:8443"]),
    (&[""], &["?"]),
    (&["https://a.example.com/", ""], &["a.example.com", "?"]),
];

#[derive(Clone, Copy, Debug)]
struct Step {
    button: usize,
    place: usize,
    browser: bool,
}

impl Step {
    fn judge(self, table: &Table) -> Verdict {
        let place = PLACES[self.place].0.iter().fold(None, |on, at| Some(Place::page(at, on.as_ref())));
        let place = place.unwrap_or(Place::App);
        let window = Control { id: Id(1), role: Role::Window, label: "Window".into(), ..Control::default() };
        let label = BUTTONS[self.button].0.to_owned();
        let button = Control { id: Id(2), role: Role::Button, label, depth: 1, place, ..Control::default() };
        let kind = if self.browser { Kind::Browser } else { Kind::Ordinary };
        let app =
            App { run: 1, name: "App".into(), key: "test.app".into(), kind, running: true, installed: true };
        let view = View { controls: vec![window, button.clone()], ..View::default() };
        let action = Action::Press(button);
        let case = Case { app, action, view: &view, marked: false, now: Moment::default() };
        Guard::default().judge(table, case, None)
    }

    /// Its button with all that is around it, as the question gives it to whoever keeps the rules.
    fn exactly(self) -> Option<&'static str> {
        static ALL: OnceLock<BTreeMap<(usize, usize, bool), Option<String>>> = OnceLock::new();
        let all = ALL.get_or_init(|| steps().map(|s| ((s.button, s.place, s.browser), s.told())).collect());
        all[&(self.button, self.place, self.browser)].as_deref()
    }

    fn told(self) -> Option<String> {
        let all =
            json!({"layers": [layer("ask", vec![json!({"id": "all", "site": "*", "answer": "allow"})])]});
        match self.judge(&Table::new(Caller::read(&all).unwrap(), Vec::new())) {
            Verdict::Ask(question) => question.always?.control,
            _ => None,
        }
    }
}

/// One of so many.
fn roll(dice: &mut Chance, sides: usize) -> usize {
    usize::try_from(dice.below(sides as u64)).unwrap()
}

/// Every button in every place.
fn steps() -> impl Iterator<Item = Step> {
    let all = (0..BUTTONS.len()).flat_map(|button| (0..PLACES.len()).map(move |place| (button, place)));
    all.flat_map(|(button, place)| [true, false].map(|browser| Step { button, place, browser }))
}

fn layer(level: &str, rules: Vec<Value>) -> Value {
    json!({"who": "machine", "name": "m", "level": level, "rules": rules})
}

const WORDS: [&str; 12] = [
    "see", "change", "send", "delete", "pay", "publish", "install", "share", "upload", "sign_in", "front",
    "unclear",
];

/// A rule that often has to do with this step.
fn rule(dice: &mut Chance, step: Step, id: String, answer: &str) -> Value {
    let mut rule = json!({"id": id, "answer": answer});
    let what = match roll(dice, 4) {
        0 => Some(dice.of(&WORDS)),
        1 => None,
        _ => Some(dice.of(BUTTONS[step.button].1)),
    };
    let place = match roll(dice, 8) {
        0 | 1 => Some(("app", dice.of(&["test.app", "test.app", "other.app", "*"]))),
        2..=5 => Some((
            "site",
            dice.of(&[
                "*",
                "*.example.com",
                "a.example.com",
                "example.com",
                "pay.example.net",
                "a.example.com:8443",
            ]),
        )),
        _ => None,
    };
    if let Some(what) = what {
        rule["what"] = json!(what);
    }
    if let Some((key, name)) = place {
        rule[key] = json!(name);
    }
    if what.is_none() && place.is_none() {
        rule["what"] = json!("send");
    }
    if what.is_some() && place.is_some() && roll(dice, 4) == 0 {
        let label = BUTTONS[step.button].0;
        let small = label.to_lowercase();
        let own = step.exactly().unwrap_or(label);
        rule["control"] = json!(dice.of(&[label, &small, own, own, "Other", "[\"test.app\",\"Other\"]"]));
    }
    if roll(dice, 8) == 0 {
        rule["until"] = json!(dice.of(&["2001-01-01T00:00:00Z", "2999-01-01T00:00:00Z"]));
    }
    rule
}

fn caller(dice: &mut Chance, step: Step) -> Value {
    let layers: Vec<Value> = (0..=roll(dice, 3))
        .map(|l| {
            let rules = (0..roll(dice, 6)).map(|r| {
                let answer = dice.of(&["allow", "allow", "ask", "never"]);
                rule(dice, step, format!("{l}.{r}"), answer)
            });
            let rules = rules.collect();
            layer(["ask", "full"][roll(dice, 2)], rules)
        })
        .collect();
    let mut kept: Vec<Value> =
        (0..roll(dice, 5)).map(|k| rule(dice, step, format!("kept.{k}"), "allow")).collect();
    for one in &mut kept {
        if roll(dice, 4) == 0 {
            one["times"] = json!(roll(dice, 2));
        }
    }
    json!({"layers": layers, "kept": kept})
}

fn of(verdict: &Verdict) -> Answer {
    match verdict {
        Verdict::Go(_) => Answer::Allow,
        Verdict::Ask(_) => Answer::Ask,
        Verdict::Never(_) => Answer::Never,
    }
}

fn guard(caller: &Value, step: Step) -> Verdict {
    step.judge(&Table::new(Caller::read(caller).unwrap(), Vec::new()))
}

/// What is wrong with how the guard judged it, if anything is.
fn wrong(caller: &Value, step: Step) -> Option<String> {
    let (expected, needs) = plain(caller, step);
    let verdict = guard(caller, step);
    if of(&verdict) != expected {
        return Some(format!("{:?} and not {expected:?}", of(&verdict)));
    }
    let read = || Caller::read(caller).unwrap();
    match verdict {
        // Every permit names what let it through, all of it and nothing else.
        Verdict::Go(permit) => {
            let by: BTreeSet<String> = permit.by().iter().cloned().collect();
            let all: BTreeSet<String> = needs.iter().flatten().cloned().collect();
            (!by.is_subset(&all) || needs.iter().any(|n| n.is_disjoint(&by)))
                .then(|| format!("named {by:?}, and it was {needs:?}"))
        }
        // What the person can say yes to for longer is all that was missing.
        Verdict::Ask(question) => {
            let kept = |rule: Rule| {
                let mut caller = read();
                caller.kept.push(rule);
                step.judge(&Table::new(caller, Vec::new()))
            };
            let always = question.always.map(kept);
            let job = question.for_job.map(|rule| step.judge(&Table::new(read(), vec![rule])));
            let stuck = [always, job].iter().flatten().any(|v| of(v) != Answer::Allow);
            stuck.then(|| "asked again after an always, or in the same job".to_owned())
        }
        Verdict::Never(no) => no.by.is_empty().then(|| "a never without a name".to_owned()),
    }
}

/// The same without every rule that it doesn't take to go wrong.
fn least(mut caller: Value, fails: &dyn Fn(&Value) -> bool) -> Value {
    let mut paths: Vec<String> =
        (0..caller["layers"].as_array().unwrap().len()).map(|l| format!("/layers/{l}/rules")).collect();
    paths.push("/kept".into());
    for path in paths {
        let mut at = 0;
        while at < caller.pointer(&path).unwrap().as_array().unwrap().len() {
            let mut less = caller.clone();
            less.pointer_mut(&path).unwrap().as_array_mut().unwrap().remove(at);
            if fails(&less) {
                caller = less;
            } else {
                at += 1;
            }
        }
    }
    caller
}

/// Tables of rules and a step for each, as many as `n`.
fn each(seed: u64, n: usize, judge: &dyn Fn(&mut Chance, Value, Step)) {
    let mut dice = Chance(seed);
    for _ in 0..n {
        let place = roll(&mut dice, PLACES.len());
        let step = Step { button: roll(&mut dice, BUTTONS.len()), place, browser: roll(&mut dice, 2) == 0 };
        let caller = caller(&mut dice, step);
        judge(&mut dice, caller, step);
    }
}

/// What each button does is known here by itself, so that the rest is about the rules alone.
#[test]
fn what_the_buttons_do() {
    for step in steps() {
        for what in WORDS {
            let never = json!({"id": "never", "what": what, "answer": "never"});
            let stopped = of(&guard(&json!({"layers": [layer("full", vec![never])]}), step)) == Answer::Never;
            assert_eq!(stopped, BUTTONS[step.button].1.contains(&what), "{what}: {step:?}");
        }
    }
}

#[test]
fn the_guard_and_the_plain_rules_say_the_same() {
    let seen = std::cell::RefCell::new([0; 3]);
    each(1, 20_000, &|_, caller, step| {
        if let Some(why) = wrong(&caller, step) {
            let caller = least(caller, &|c| wrong(c, step).is_some());
            let (button, place) = (BUTTONS[step.button].0, PLACES[step.place].0);
            panic!("{why}: {button} on {place:?}\n{caller:#}\nnow: {:?}", wrong(&caller, step));
        }
        seen.borrow_mut()[plain(&caller, step).0 as usize] += 1;
    });
    // Each answer came up often enough to have been tried.
    assert!(seen.borrow().iter().all(|n| *n > 2_000), "{seen:?}");
}

#[test]
fn a_stricter_rule_or_another_layer_never_allows_more() {
    each(2, 10_000, &|dice, caller, step| {
        let before = of(&guard(&caller, step));
        let mut more = caller.clone();
        let layers = more["layers"].as_array_mut().unwrap();
        let what = if roll(dice, 2) == 0 {
            let never = rule(dice, step, "more".into(), "never");
            let at = roll(dice, layers.len());
            layers[at]["rules"].as_array_mut().unwrap().push(never.clone());
            never
        } else {
            let answer = dice.of(&["allow", "ask", "never"]);
            let rules = vec![rule(dice, step, "more".into(), answer)];
            let another = layer(["ask", "full"][roll(dice, 2)], rules);
            layers.insert(roll(dice, layers.len() + 1), another.clone());
            another
        };
        let after = of(&guard(&more, step));
        assert!(after >= before, "{before:?} became {after:?} by {what}\n{step:?} {caller:#}");
        // And whatever the person keeps, a "never" stays one.
        if before == Answer::Never {
            let mut more = caller.clone();
            let yes = rule(dice, step, "yes".into(), "allow");
            more["kept"].as_array_mut().unwrap().push(yes);
            assert_eq!(of(&guard(&more, step)), Answer::Never, "{step:?} {more:#}");
        }
    });
}
