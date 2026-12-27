//! Tables of rules nobody thought of, each judged by the guard and by [`plain`], a second version of the rules.
#![allow(clippy::unwrap_used, clippy::panic)]

#[path = "table/plain.rs"]
mod plain;

use std::collections::BTreeSet;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use engine::guard::{Case, Guard, Verdict};
use engine::rules::{Answer, Caller, Rule, What};
use engine::table::Table;
use hands::fake::Chance;
use hands::{Action, App, Chord, Control, Id, Kind, MenuItem, Moment, Place, Role, View};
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
const PLACES: [(&[&str], &[&str]); 8] = [
    (&[], &[]),
    (&["https://a.example.com/x"], &["a.example.com"]),
    (&["https://example.com/"], &["example.com"]),
    (&["https://a.example.com/x", "https://pay.example.net/"], &["a.example.com", "pay.example.net"]),
    (&["https://a.example.com:8443/"], &["a.example.com:8443"]),
    (&["http://a.example.com/"], &["a.example.com:80"]),
    (&[""], &["?"]),
    (&["https://a.example.com/", ""], &["a.example.com", "?"]),
];

#[derive(Clone, Copy, Debug)]
struct Step {
    button: usize,
    place: usize,
    browser: bool,
    way: Way,
    /// The agent calls it risky.
    marked: bool,
    /// A sum of money stands in a list beside it.
    sum: bool,
}

/// How the button is used.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    Click,
    Return,
    /// A menu's item of that name, with the cursor in the same place.
    Menu,
}

impl Step {
    fn judge(self, table: &Table) -> Verdict {
        let place = PLACES[self.place].0.iter().fold(None, |on, at| Some(Place::page(at, on.as_ref())));
        let place = place.unwrap_or(Place::App);
        let control = |id, role, label: &str, place: &Place| {
            let (depth, place) = (u8::from(id > 1), place.clone());
            Control { id: Id(id), role, label: label.into(), depth, place, ..Control::default() }
        };
        let label = BUTTONS[self.button].0;
        let button = control(2, Role::Button, label, &place);
        let mut controls = vec![control(1, Role::Window, "Window", &Place::App), button.clone()];
        controls.extend(self.sum.then(|| control(3, Role::Row, "Total · $49", &place)));
        let view = View { controls, focus: Some(Id(2)), ..View::default() };
        let kind = if self.browser { Kind::Browser } else { Kind::Ordinary };
        let app =
            App { run: 1, name: "App".into(), key: "test.app".into(), kind, running: true, installed: true };
        let action = match self.way {
            Way::Click => Action::Press(button),
            Way::Return => Action::Keys(Chord::parse("return").unwrap(), Some(button)),
            Way::Menu => Action::Menu(MenuItem { path: vec!["Tools".into(), label.into()], leads: false }),
        };
        let case = Case { app, action, view: &view, marked: self.marked, now: Moment::default() };
        Guard::default().judge(table, case, None)
    }

    /// Its button with all that is around it, as the question gives it to whoever keeps the rules.
    fn exactly(self) -> Option<&'static str> {
        static ALL: OnceLock<Vec<Option<String>>> = OnceLock::new();
        ALL.get_or_init(|| (0..Step::ALL).map(|n| Step::nth(n).told()).collect())[self.number()].as_deref()
    }

    fn told(self) -> Option<String> {
        let all = json!({"layers": [layer("ask", vec![json!({"id": "all", "site": "*", "answer": "allow"}), json!({"id": "app", "app": "*", "answer": "allow"})])]});
        match self.judge(&Table::new(read(&all), Vec::new())) {
            Verdict::Ask(question) => question.always?.exactly,
            _ => None,
        }
    }

    const ALL: usize = BUTTONS.len() * PLACES.len() * 2 * WAYS.len() * 2 * 2;

    /// Every button in every place, used in every way.
    fn nth(n: usize) -> Step {
        let (button, n) = (n % BUTTONS.len(), n / BUTTONS.len());
        let (place, n) = (n % PLACES.len(), n / PLACES.len());
        let (way, n) = (WAYS[n % WAYS.len()], n / WAYS.len());
        Step { button, place, browser: n % 2 == 0, way, marked: n / 2 % 2 == 1, sum: n / 4 == 1 }
    }

    fn number(self) -> usize {
        let way = WAYS.iter().position(|w| *w == self.way).unwrap();
        let rest = usize::from(!self.browser) + 2 * usize::from(self.marked) + 4 * usize::from(self.sum);
        self.button + BUTTONS.len() * (self.place + PLACES.len() * (way + WAYS.len() * rest))
    }
}

const WAYS: [Way; 3] = [Way::Click, Way::Return, Way::Menu];

/// One of so many.
fn roll(dice: &mut Chance, sides: usize) -> usize {
    usize::try_from(dice.below(sides as u64)).unwrap()
}

fn layer(level: &str, rules: Vec<Value>) -> Value {
    json!({"who": "role", "name": "m", "level": level, "rules": rules})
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
    // One that allows a button comes only from what was kept.
    let kept = id == "yes" || id.starts_with("kept");
    let button = what.is_some() && place.is_some() && (answer != "allow" || kept);
    if button && roll(dice, 4) == 0 {
        let label = BUTTONS[step.button].0;
        let small = format!(" {} ", label.to_lowercase());
        rule["control"] = json!(dice.of(&[label, label, &small, "Other"]));
        if answer == "allow" {
            let own = step.exactly().unwrap_or(label);
            rule["exactly"] = json!(dice.of(&[own, own, own, "[\"test.app\",\"Other\"]"]));
        } else if roll(dice, 2) == 0 {
            rule.as_object_mut().unwrap().remove("what");
        }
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

/// The first layer is the machine's.
fn read(caller: &Value) -> Caller {
    let mut caller = caller.clone();
    caller["layers"][0]["who"] = json!("machine");
    Caller::read(&caller).unwrap()
}

fn guard(caller: &Value, step: Step) -> Verdict {
    step.judge(&Table::new(read(caller), Vec::new()))
}

/// What is wrong with how the guard judged it, if anything is.
fn wrong(caller: &Value, step: Step) -> Option<String> {
    let (expected, needs) = plain(caller, step);
    let verdict = guard(caller, step);
    if of(&verdict) != expected {
        return Some(format!("{:?} and not {expected:?}", of(&verdict)));
    }
    let read = || read(caller);
    match verdict {
        // Every permit names what let it through, all of it and nothing else.
        Verdict::Go(permit) => {
            let by: BTreeSet<String> = permit.by().iter().cloned().collect();
            let all: BTreeSet<String> = needs.iter().flatten().cloned().collect();
            (!by.is_subset(&all) || needs.iter().any(|n| n.is_disjoint(&by)))
                .then(|| format!("named {by:?}, and it was {needs:?}"))
        }
        // What the person can say yes to for longer is all that was missing, and for a job nothing that is somebody
        // else's too.
        Verdict::Ask(question) => {
            let kept = |rule: Rule| {
                let mut caller = read();
                caller.kept.push(rule);
                step.judge(&Table::new(caller, Vec::new()))
            };
            let theirs = |what: What| !matches!(what, What::See | What::Change | What::Front | What::Unclear);
            if question.for_job.as_ref().and_then(|r| r.what).is_some_and(theirs) {
                return Some("for a job, and it is no harmless kind".to_owned());
            }
            // Being there is asked first, and the step after that.
            let place = question.for_job.as_ref().is_some_and(|r| matches!(r.what, None | Some(What::See)));
            let done = |v: &Verdict| match v {
                Verdict::Go(_) => true,
                Verdict::Ask(q) => place && q.what != question.what,
                Verdict::Never(_) => place,
            };
            let always = question.always.clone().map(kept);
            let job = question.for_job.clone().map(|rule| step.judge(&Table::new(read(), vec![rule])));
            let stuck = [always, job].iter().flatten().any(|v| !done(v));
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

/// Tables of rules and a step for each, as many as `n`, by four at once.
fn each(seed: u64, n: usize, judge: &(dyn Fn(&mut Chance, Value, Step) + Sync)) {
    std::thread::scope(|scope| {
        for part in 0..4 {
            scope.spawn(move || {
                let mut dice = Chance(seed + part);
                for _ in 0..n / 4 {
                    let step = Step::nth(roll(&mut dice, Step::ALL));
                    let caller = caller(&mut dice, step);
                    judge(&mut dice, caller, step);
                }
            });
        }
    });
}

/// What each button does is known here by itself, so that the rest is about the rules alone.
#[test]
fn what_the_buttons_do() {
    for step in (0..Step::ALL).map(Step::nth).filter(|s| !s.sum) {
        assert_eq!(Step::nth(step.number()).number(), step.number());
        for what in WORDS {
            let never = json!({"id": "never", "what": what, "answer": "never"});
            let stopped = of(&guard(&json!({"layers": [layer("full", vec![never])]}), step)) == Answer::Never;
            // Who may not read does nothing.
            assert_eq!(stopped, what == "see" || plain::whats(step).contains(&what), "{what}: {step:?}");
        }
    }
}

#[test]
fn the_guard_and_the_plain_rules_say_the_same() {
    let seen = [const { AtomicUsize::new(0) }; 3];
    each(10, 20_000, &|_, caller, step| {
        if let Some(why) = wrong(&caller, step) {
            let caller = least(caller, &|c| wrong(c, step).is_some());
            panic!("{why}: {step:?}\n{caller:#}\nnow: {:?}", wrong(&caller, step));
        }
        seen[plain(&caller, step).0 as usize].fetch_add(1, Ordering::Relaxed);
    });
    // Each answer came up often enough to have been tried.
    assert!(seen.iter().all(|n| n.load(Ordering::Relaxed) > 1_000), "{seen:?}");
}

/// What comes of it once every place is allowed that isn't forbidden.
fn there(caller: &Value, step: Step) -> Answer {
    let mut caller = caller.clone();
    for key in ["app", "site"] {
        let yes = json!({"id": "there", "answer": "allow", key: "*"});
        let read = json!({"id": "read", "answer": "allow", key: "*", "what": "see"});
        caller["kept"].as_array_mut().unwrap().extend([yes, read]);
    }
    of(&guard(&caller, step))
}

#[test]
fn a_stricter_rule_or_another_layer_never_allows_more() {
    each(20, 10_000, &|dice, caller, step| {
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
        let runs = |caller: &Value| of(&guard(caller, step)) == Answer::Allow;
        let (before, after) = (there(&caller, step), there(&more, step));
        let grew = after < before || runs(&more) && !runs(&caller);
        assert!(!grew, "{before:?} became {after:?} by {what}\n{step:?} {caller:#}");
        // And whatever the person keeps, a "never" stays one.
        if before == Answer::Never {
            let mut more = caller.clone();
            let yes = rule(dice, step, "yes".into(), "allow");
            more["kept"].as_array_mut().unwrap().push(yes);
            assert_eq!(there(&more, step), Answer::Never, "{step:?} {more:#}");
        }
    });
}

/// An "always" to this very button, beside a sum of money, with every answer there can be for paying. By chance alone
/// the three hardly ever come together.
#[test]
fn an_always_beside_a_sum_never_lifts_a_never() {
    let mut never = 0;
    for step in (0..Step::ALL).map(Step::nth).filter(|s| s.sum && !s.marked) {
        let Some(exactly) = step.exactly() else { continue };
        let site = PLACES[step.place].1.first().filter(|s| **s != "?");
        let (key, place) = site.map_or(("app", "test.app"), |s| ("site", *s));
        let always = json!({"id": "always", "answer": "allow", "what": "unclear", key: place,
            "control": BUTTONS[step.button].0, "exactly": exactly});
        for (level, answer) in
            ["ask", "full"].into_iter().flat_map(|l| ["allow", "ask", "never"].map(|a| (l, a)))
        {
            let mut rules = vec![json!({"id": "pay", "what": "pay", "answer": answer})];
            rules.extend(["app", "site"].map(|key| json!({"id": key, "answer": "allow", key: "*"})));
            let caller = json!({"layers": [layer(level, rules)], "kept": [always]});
            assert_eq!(wrong(&caller, step), None, "{step:?} {caller:#}");
            let stopped = of(&guard(&caller, step)) == Answer::Never;
            assert_eq!(stopped, answer == "never", "{step:?} {caller:#}");
            never += usize::from(stopped);
        }
    }
    assert!(never > 10, "{never}");
}
