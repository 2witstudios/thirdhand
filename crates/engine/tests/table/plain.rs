//! The rules of the table once more, as slowly and as simply as they can be written, from the page that says them and
//! not from the guard's code.

use std::collections::BTreeSet;

use engine::rules::Answer;
use serde_json::Value;

use crate::{BUTTONS, PLACES, Step};

/// The rules as the page says them: what comes of it, and for each thing that had to be allowed, the names of those
/// that may have allowed it.
pub(crate) fn plain(caller: &Value, step: Step) -> (Answer, Vec<BTreeSet<String>>) {
    let (answer, allowed) = all_of(caller, step, &[]);
    if answer != Answer::Allow {
        // Being there comes first, and the step isn't looked at before.
        return (answer, allowed);
    }
    let whats = whats(step);
    let all = all_of(caller, step, &whats);
    // Money stands beside it, which is told in the question if there could be one. "The sum is part of what was agreed
    // to", if that was to this very button.
    let asked = whats != ["change"] && !whats.contains(&"pay");
    let known = || {
        all.0 == Answer::Allow
            && kept(caller)
                .any(|r| counts(r) && r["control"].as_str().is_some_and(|c| Some(c) == step.exactly()))
    };
    if step.sum && asked && !known() { all_of(caller, step, &[whats, vec!["pay"]].concat()) } else { all }
}

/// What a step does. What the agent calls risky is no clearer for that, and does what it did.
pub(crate) fn whats(step: Step) -> Vec<&'static str> {
    let mut whats = BUTTONS[step.button].1.to_vec();
    if step.marked && !whats.contains(&"unclear") {
        whats.push("unclear");
    }
    whats
}

fn all_of(caller: &Value, step: Step, whats: &[&str]) -> (Answer, Vec<BTreeSet<String>>) {
    let sites = PLACES[step.place].1;
    let mut worst = Answer::Allow;
    let mut allowed = Vec::new();
    // "Where and what are answered separately, and the stricter one counts." "A step that does several things needs
    // all of them." "Acting in a frame needs both."
    for what in [None].into_iter().chain(whats.iter().copied().map(Some)) {
        for site in [None].into_iter().chain(sites.iter().copied().map(Some)) {
            let (answer, names) = one(caller, step, what, site);
            worst = worst.max(answer);
            allowed.extend(names);
        }
    }
    (worst, allowed)
}

fn one(
    caller: &Value,
    step: Step,
    what: Option<&str>,
    site: Option<&str>,
) -> (Answer, Option<BTreeSet<String>>) {
    let on_a_site = !PLACES[step.place].1.is_empty();
    // What is done on a website is the website's to answer. A rule about apps, one or all, counts too.
    let only_apps = what.is_some() && site.is_none() && on_a_site;
    let mut worst: Option<(Answer, BTreeSet<String>)> = None;
    for layer in caller["layers"].as_array().unwrap() {
        // How close each rule is, how strict, and its name.
        let mut fits: Vec<(u8, Answer, String)> = Vec::new();
        let mut wide_never = false;
        for rule in layer["rules"].as_array().unwrap().iter().filter(|r| r["what"].as_str() == what) {
            let Some(near) = near(rule, site) else { continue };
            if ended(rule) || only_apps && near < 2 {
                continue;
            }
            let answer = answer(rule);
            let near = match rule["control"].as_str() {
                None => near,
                Some(control) if is_button(control, step, answer) => 8,
                Some(_) => continue,
            };
            fits.push((near, answer, rule["id"].as_str().unwrap().to_owned()));
        }
        if !only_apps {
            let ask = layer["level"] == "ask";
            let answer = match what {
                // "A new website: at Ask, ask."
                None if site.is_some() && ask => Answer::Ask,
                None | Some("see" | "change" | "front") => Answer::Allow,
                Some("sign_in") => Answer::Ask,
                Some(_) if ask => Answer::Ask,
                Some(_) => Answer::Allow,
            };
            let name = what.unwrap_or(if site.is_some() { "new_website" } else { "apps" });
            fits.push((0, answer, format!("{}/{name}", layer["level"].as_str().unwrap())));
        }
        // "It never lifts a never": the closest of those for no button in particular.
        if let Some(closest) = fits.iter().filter(|f| f.0 < 8).map(|f| f.0).max() {
            wide_never = fits.iter().any(|f| f.0 == closest && f.1 == Answer::Never);
        }
        let Some(closest) = fits.iter().map(|f| f.0).max() else { continue };
        let strictest = fits.iter().filter(|f| f.0 == closest).map(|f| f.1).max().unwrap();
        let answer = if wide_never { Answer::Never } else { strictest };
        let names = fits.into_iter().filter(|f| f.0 == closest && f.1 == strictest).map(|f| f.2).collect();
        match &mut worst {
            Some((worst, all)) if *worst == answer => all.extend::<BTreeSet<String>>(names),
            Some((worst, _)) if *worst > answer => {}
            _ => worst = Some((answer, names)),
        }
    }
    let Some((answer, names)) = worst else { return (Answer::Allow, None) };
    if answer == Answer::Ask {
        let kept = kept(caller).filter(|r| {
            r["what"].as_str() == what
                && near(r, site).is_some()
                && counts(r)
                && r["control"].as_str().is_none_or(|c| is_button(c, step, Answer::Allow))
        });
        let kept: BTreeSet<String> = kept.map(|r| r["id"].as_str().unwrap().to_owned()).collect();
        if !kept.is_empty() {
            return (Answer::Allow, Some(kept));
        }
    }
    (answer, Some(names))
}

fn kept(caller: &Value) -> impl Iterator<Item = &Value> {
    caller["kept"].as_array().into_iter().flatten()
}

fn counts(kept: &Value) -> bool {
    !ended(kept) && kept["times"] != 0
}

fn answer(rule: &Value) -> Answer {
    match rule["answer"].as_str().unwrap() {
        "allow" => Answer::Allow,
        "ask" => Answer::Ask,
        _ => Answer::Never,
    }
}

fn ended(rule: &Value) -> bool {
    rule["until"].as_str().is_some_and(|date| date < "2026")
}

/// 4: for this place. 2: for every place of its sort. 1: for everything.
fn near(rule: &Value, site: Option<&str>) -> Option<u8> {
    match (rule["app"].as_str(), rule["site"].as_str(), site) {
        (None, None, _) => Some(1),
        (Some("*"), _, None) | (_, Some("*"), Some(_)) => Some(2),
        (Some("test.app"), _, None) => Some(4),
        (_, Some(name), Some(site)) if name == site => Some(4),
        // The only two of these under it, and not example.com itself.
        (_, Some("*.example.com"), Some("a.example.com" | "a.example.com:8443")) => Some(4),
        _ => None,
    }
}

/// By its name to forbid it, and by all that is around it to allow it. Nothing is kept for what the agent marks.
fn is_button(control: &str, step: Step, answer: Answer) -> bool {
    let bare = control.to_lowercase() == BUTTONS[step.button].0.to_lowercase();
    bare && answer != Answer::Allow || step.exactly().is_some_and(|own| own == control)
}
