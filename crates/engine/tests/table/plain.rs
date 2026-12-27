//! The rules of the table once more, as slowly and as simply as they can be written, from the page that says them and
//! not from the guard's code.

use std::collections::BTreeSet;

use engine::rules::Answer;
use serde_json::Value;

use crate::{BUTTONS, PLACES, Step};

/// The rules as the page says them: what comes of it, and for each thing that had to be allowed, the names of those
/// that may have allowed it.
pub(crate) fn plain(caller: &Value, step: Step) -> (Answer, Vec<BTreeSet<String>>) {
    let (answer, allowed) = all_of(caller, step, &["see"]);
    if answer != Answer::Allow {
        // Being there and reading it come first, and the step isn't looked at before.
        return (answer, allowed);
    }
    let whats = whats(step);
    let all = all_of(caller, step, &whats);
    // Money stands beside it, which is told in the question if there could be one. "The sum is part of what was agreed
    // to", if that was to this very button.
    let asked = whats != ["change"] && !whats.contains(&"pay");
    let known = || {
        all.0 == Answer::Allow
            && kept(caller).any(|r| {
                counts(r)
                    && r["exactly"].as_str().is_some_and(|c| Some(c) == step.exactly() && is_button(r, step))
            })
    };
    if !step.sum || !asked {
        return all;
    }
    let paid = all_of(caller, step, &[whats, vec!["pay"]].concat());
    // "A never stays never", whatever was agreed to.
    if paid.0 != Answer::Never && known() { all } else { paid }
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
        // Those without a port, on a page with one: they add to whatever else holds there.
        let mut added: Vec<(Answer, String)> = Vec::new();
        for rule in layer["rules"].as_array().unwrap().iter().filter(|r| is_about(r, what)) {
            let (answer, id) = (answer(rule), rule["id"].as_str().unwrap().to_owned());
            // "Without a port, a never or ask holds on every port and without encryption too."
            let bare = site.and_then(|s| s.split_once(':')).map(|(host, _)| host);
            let other_port = answer != Answer::Allow && bare.is_some() && near(rule, bare) == Some(4);
            let near = if other_port { Some(4) } else { near(rule, site) };
            let Some(near) = near else { continue };
            if ended(rule) || only_apps && near < 2 {
                continue;
            }
            if !rule["control"].is_null() {
                if is_button(rule, step) {
                    fits.push((8, answer, id));
                }
            } else if other_port {
                added.push((answer, id));
            } else {
                fits.push((near, answer, id));
            }
        }
        if !only_apps {
            let ask = layer["level"] == "ask";
            let answer = match what {
                // "A new app" and "a new website": at Ask, ask.
                None if ask => Answer::Ask,
                None | Some("see" | "change" | "front") => Answer::Allow,
                Some("sign_in") => Answer::Ask,
                Some(_) if ask => Answer::Ask,
                Some(_) => Answer::Allow,
            };
            let name = what.unwrap_or(if site.is_some() { "new_website" } else { "new_app" });
            fits.push((0, answer, format!("{}/{name}", layer["level"].as_str().unwrap())));
        }
        // What holds for no button in particular, and then what was added to it.
        let of = |fits: &[(u8, Answer, String)], close: u8| -> Vec<(Answer, String)> {
            fits.iter().filter(|f| f.0 == close).map(|f| (f.1, f.2.clone())).collect()
        };
        let mut general =
            fits.iter().map(|f| f.0).filter(|n| *n < 8).max().map_or(Vec::new(), |n| of(&fits, n));
        let strictest = |all: &[(Answer, String)]| all.iter().map(|a| a.0).max();
        general = general.iter().filter(|g| Some(g.0) == strictest(&general)).cloned().collect();
        general.extend(added);
        let button = of(&fits, 8);
        // "It never lifts a never."
        let forbidden = strictest(&general) == Some(Answer::Never);
        let counts = if button.is_empty() || forbidden { general } else { button };
        let Some(answer) = strictest(&counts) else { continue };
        let names = counts.into_iter().filter(|c| c.0 == answer).map(|c| c.1).collect();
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
                && (r["control"].is_null() || is_button(r, step))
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
        // The only one of these under it, and not example.com itself.
        (_, Some("*.example.com"), Some("a.example.com")) => Some(4),
        _ => None,
    }
}

/// "With `control` a never or ask can leave out `what`, and then holds whatever the step does."
fn is_about(rule: &Value, what: Option<&str>) -> bool {
    rule["what"].as_str() == what || what.is_some() && rule["what"].is_null() && !rule["control"].is_null()
}

/// By its name, whose capitals and the spaces around it don't matter, and to allow it also by all that is around it,
/// letter by letter.
fn is_button(rule: &Value, step: Step) -> bool {
    let name = rule["control"].as_str().unwrap().trim().to_lowercase();
    let exactly = rule["exactly"].as_str();
    name == BUTTONS[step.button].0.to_lowercase() && (exactly.is_none() || exactly == step.exactly())
}
