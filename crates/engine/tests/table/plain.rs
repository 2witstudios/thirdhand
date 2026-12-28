//! A second opinion on a table of rules, written from the page alone: slow, plain, and for tests only.
use crate::{BUTTONS, PLACES, Step, Way};
use engine::rules::Answer;
use serde_json::Value;
use std::collections::BTreeSet;

const APP: &str = "test.app";
const NOW: &str = "2026-12-27T12:00:00Z";

/// All that a rule's `what` can be.
pub(crate) const WORDS: [&str; 13] = [
    "see", "change", "send", "delete", "pay", "publish", "install", "share", "upload", "sign_in", "front",
    "keep", "unclear",
];

/// An answer, and the ids of the rules that gave it.
type Said = (Answer, BTreeSet<String>);

#[derive(Clone, Copy, PartialEq)]
enum Place {
    App,
    Site(&'static str),
}

/// What has to be allowed somewhere: being there at all, or one word of a rule's `what`.
#[derive(Clone, Copy, PartialEq)]
enum Thing {
    BeingThere,
    What(&'static str),
}

/// How close a rule is to a place (2: this very place or `*.example.com`, 1: `*`, 0: no place in it),
/// and whether it "only adds" to what less close rules say.
type Fit = (u8, bool);

/// What a step does, in the words of a rule's `what`.
/// The `pay` for a sum beside the button isn't something the step does. `plain` adds it.
pub(crate) fn whats(step: Step) -> Vec<&'static str> {
    let mut whats = BUTTONS[step.button].1.to_vec();
    // "Keep" is for what is on a page. Of an app's own menu nobody knows what it is.
    if (step.place == 0 || step.way == Way::Menu) && whats.contains(&"keep") {
        whats = vec!["unclear"];
    }
    if step.marked && !whats.contains(&"unclear") {
        whats.push("unclear");
    }
    whats
}

/// What comes of it, and for each thing that had to be allowed, the ids of the rules that may have done it.
pub(crate) fn plain(caller: &Value, step: Step) -> (Answer, Vec<BTreeSet<String>>) {
    // "A frame from another site has its own site. Acting in it needs both."
    let mut places = vec![Place::App];
    places.extend(step.whose().iter().map(|site| Place::Site(site)));

    // "Where and what are answered separately, and the stricter one counts."
    // "Until there is a yes, the agent hears only the site's name."
    let everywhere = |thing| places.iter().filter_map(move |place| answer(caller, step, *place, thing));
    let mut said: Vec<Said> = everywhere(Thing::BeingThere).collect();
    let reads: Vec<Said> = everywhere(Thing::What("see")).collect();
    // What let it be read is noted by itself, when it is.
    if strictest(&reads) != Answer::Allow {
        said.extend(reads);
    }
    if strictest(&said) == Answer::Allow {
        // "A step that does several things needs all of them."
        let whats = whats(step);
        let mut does: Vec<Said> = whats.iter().flat_map(|what| everywhere(Thing::What(what))).collect();
        // Not on the page: a sum needs `pay` too, unless the person said "Always" to just this button.
        if step.sum && whats.iter().any(|what| *what != "change") && !whats.contains(&"pay") {
            let pay: Vec<Said> = everywhere(Thing::What("pay")).collect();
            let mut always = false;
            for rule in list(&caller["kept"]).iter().filter(|rule| rule["exactly"].is_string()) {
                for what in &whats {
                    always |= places.iter().any(|place| kept_covers(rule, step, *place, Thing::What(what)));
                }
            }
            if !always || strictest(&does) != Answer::Allow || strictest(&pay) == Answer::Never {
                does.extend(pay);
            }
        }
        said.extend(does);
    }
    (strictest(&said), said.into_iter().map(|(_, ids)| ids).collect())
}

fn strictest(said: &[Said]) -> Answer {
    said.iter().map(|(answer, _)| *answer).max().unwrap_or(Answer::Allow)
}

/// All layers and `kept` on one thing in one place. None if nobody has to be asked about it there.
fn answer(caller: &Value, step: Step, place: Place, thing: Thing) -> Option<Said> {
    // "Each layer answers from its `level` and `rules`. [...] The strictest layer counts."
    let mut layers: Vec<Said> = list(&caller["layers"])
        .iter()
        .filter_map(|layer| layer_says(layer, step, name(step), place, thing))
        .collect();
    // "What couldn't be read is asked about where any deed is at "never", at Full too."
    if name(step).is_empty() && thing == Thing::What("unclear") && strictest(&layers) == Answer::Allow {
        let hidden = nevers(caller, step, place);
        if !hidden.is_empty() {
            layers = vec![(Answer::Ask, hidden)];
        }
    }
    let answer = layers.iter().map(|said| said.0).max()?;
    // "If that is ask and a rule in `kept` covers it, it is allow, whichever layer asked.
    // A never stays never."
    if answer == Answer::Ask {
        let kept: BTreeSet<String> = list(&caller["kept"])
            .iter()
            .filter(|rule| kept_covers(rule, step, place, thing))
            .map(|rule| text(rule, "id").to_string())
            .collect();
        if !kept.is_empty() {
            return Some((Answer::Allow, kept));
        }
    }
    Some((answer, layers.into_iter().filter(|said| said.0 == answer).flat_map(|said| said.1).collect()))
}

fn name(step: Step) -> &'static str {
    BUTTONS[step.button].0
}

/// The rules that would stop a step there if it did one of these, or if it were one of the buttons that have a rule.
fn nevers(caller: &Value, step: Step, place: Place) -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    for layer in list(&caller["layers"]) {
        let buttons =
            list(&layer["rules"]).iter().filter(|rule| answer_of(rule) == Answer::Never).filter_map(|rule| {
                Some((
                    rule["control"].as_str()?,
                    WORDS.into_iter().find(|w| rule["what"] == *w).unwrap_or("unclear"),
                ))
            });
        let deeds = WORDS.into_iter().filter(|what| !["see", "front", "unclear"].contains(what));
        for (name, what) in deeds.map(|what| ("", what)).chain(buttons) {
            if let Some((Answer::Never, ids)) = layer_says(layer, step, name, place, Thing::What(what)) {
                all.extend(ids);
            }
        }
    }
    all
}

/// "`kept` are the person's "Always" to a question."
fn kept_covers(rule: &Value, step: Step, place: Place, thing: Thing) -> bool {
    // "An `allow` with `control` needs [`exactly`]", and only a never or ask can leave out `what`.
    let whole = rule["control"].is_null() || (rule["exactly"].is_string() && rule["what"].is_string());
    answer_of(rule) == Answer::Allow
        && whole
        && counts_now(rule)
        && (is_about(rule, step, name(step), thing)
            // "An `allow` of `keep` for one button holds for its `unclear` as well."
            || thing == Thing::What("unclear") && rule["what"] == "keep" && rule["control"].is_string()
                && is_about(rule, step, name(step), Thing::What("keep")))
        && fit(rule, place).is_some()
}

/// "What a layer says of `unclear` holds for `keep` too, and the stricter counts. A rule about `keep` lifts what is said of
/// `unclear` no closer than itself. One for a single button lifts nothing."
fn layer_says(layer: &Value, step: Step, name: &str, place: Place, thing: Thing) -> Option<Said> {
    let keep = layer_says_of(layer, step, name, place, thing);
    if thing != Thing::What("keep") {
        return keep;
    }
    let rules = || list(&layer["rules"]).iter().filter(|rule| counts_now(rule));
    // One that may only be about this place as well doesn't name it.
    let named = |rule: &Value| fit(rule, place).filter(|(_, adds)| !adds).map(|(close, _)| close);
    let general = rules().filter(|rule| rule["what"] == "keep" && rule["control"].is_null());
    let lifted = general.filter_map(named).max();
    let stays = |rule: &&Value| {
        !rule["control"].is_null() || fit(rule, place).is_some_and(|(close, _)| Some(close) > lifted)
    };
    let mut left = layer.clone();
    left["rules"] = rules().filter(stays).cloned().collect();
    if lifted.is_some() {
        left["level"] = "full".into();
    }
    let unclear = layer_says_of(&left, step, name, place, Thing::What("unclear"));
    let both: Vec<Said> = keep.into_iter().chain(unclear).collect();
    let answer = both.iter().map(|said| said.0).max()?;
    Some((answer, both.into_iter().filter(|said| said.0 == answer).flat_map(|said| said.1).collect()))
}

/// One layer on one thing in one place, by the rules about that alone.
fn layer_says_of(layer: &Value, step: Step, name: &str, place: Place, thing: Thing) -> Option<Said> {
    // What a step does at a website is the website's to answer: there the app's side has only the
    // rules that name an app, and neither the rules without a place nor the level.
    let being_there = thing == Thing::BeingThere;
    let app_names_only = place == Place::App && !step.whose().is_empty() && !being_there;

    let mut general = Vec::new();
    let mut button = Vec::new();
    for rule in list(&layer["rules"]) {
        let Some(fit) = fit(rule, place) else { continue };
        if !counts_now(rule) || !is_about(rule, step, name, thing) || (app_names_only && fit.0 == 0) {
            continue;
        }
        if rule["control"].is_null() { general.push((fit, rule)) } else { button.push((fit, rule)) }
    }
    let level = if app_names_only { None } else { Some(level_says(text(layer, "level"), place, thing)) };
    let general = closest(&general, level);
    // A rule for a button is the closest, but it never lifts a never.
    // "Nothing turns a never into anything but the person changing the rule."
    match closest(&button, None) {
        Some(button) if !matches!(general, Some((Answer::Never, _))) => Some(button),
        _ => general,
    }
}

/// "A rule that names both, such as "send, on ... : allow", replaces the general answer for
/// send there", and `*` is "for every site without a rule of its own": the closest counts.
/// "Of two rules for the same thing in one layer, the stricter counts."
fn closest(rules: &[(Fit, &Value)], level: Option<Said>) -> Option<Said> {
    let mut said: Vec<Said> = Vec::new();
    let mut decided = false;
    for close in [2, 1, 0] {
        for ((_, only_adds), rule) in rules.iter().filter(|(fit, _)| fit.0 == close) {
            said.push((answer_of(rule), BTreeSet::from([text(rule, "id").to_string()])));
            decided |= !only_adds;
        }
        if decided {
            break;
        }
    }
    if !decided {
        said.extend(level);
    }
    let answer = said.iter().map(|one| one.0).max()?;
    Some((answer, said.into_iter().filter(|one| one.0 == answer).flat_map(|one| one.1).collect()))
}

/// The page's first table: the columns "At Ask" and "At Full".
fn level_says(level: &str, place: Place, thing: Thing) -> Said {
    let word = match (thing, place) {
        (Thing::BeingThere, Place::App) => "new_app",
        (Thing::BeingThere, Place::Site(_)) => "new_website",
        (Thing::What(what), _) => what,
    };
    let answer = match (level, word) {
        (_, "sign_in") => Answer::Ask,
        ("full", _) | (_, "see" | "change" | "front") => Answer::Allow,
        _ => Answer::Ask,
    };
    (answer, BTreeSet::from([format!("{level}/{word}")]))
}

/// Whether a rule speaks about this thing, wherever it is.
fn is_about(rule: &Value, step: Step, name: &str, thing: Thing) -> bool {
    let what = rule["what"].as_str();
    let Some(control) = rule["control"].as_str() else {
        // `what`: "Left out: the answer is about the place itself".
        return match thing {
            Thing::BeingThere => what.is_none(),
            Thing::What(word) => what == Some(word),
        };
    };
    // A rule for a button says nothing about being there.
    let Thing::What(word) = thing else { return false };
    // "One button, by the name the app shows [...]; capitals and spaces around it don't matter."
    let same_button = control.trim().to_lowercase() == name.trim().to_lowercase();
    // "`exactly`: [...] Matched letter by letter."
    let same_details = rule["exactly"].is_null() || rule["exactly"].as_str() == step.exactly();
    // Without `what` it "then holds whatever the step does".
    word != "see" && same_button && same_details && (what.is_none() || what == Some(word))
}

/// Whether a rule holds at a place, and how close it is to it.
fn fit(rule: &Value, place: Place) -> Option<Fit> {
    match (rule["app"].as_str(), rule["site"].as_str(), place) {
        (None, None, _) => Some((0, false)),
        // "`*` for every app without a rule of its own", "or `*` for every site without a rule of its own".
        (Some("*"), _, Place::App) | (_, Some("*"), Place::Site(_)) => Some((1, false)),
        // "Every name is matched letter by letter, but for an app's ID and a button's name".
        (Some(app), _, Place::App) if app.to_lowercase() == APP => Some((2, false)),
        (_, Some(rule_site), Place::Site(site)) => fit_site(rule_site, answer_of(rule), site),
        _ => None,
    }
}

fn fit_site(rule_site: &str, answer: Answer, site: &str) -> Option<Fit> {
    // "If the site can't be told, it is a new one, and the strictest rule about any site counts for it too."
    if site == "?" {
        return (answer != Answer::Allow).then_some((2, true));
    }
    let (host, port) = site.split_once(':').unwrap_or((site, "443"));
    let (rule_host, rule_port) =
        rule_site.split_once(':').map_or((rule_site, None), |(host, port)| (host, Some(port)));
    // "`*.example.com` for those under it": not example.com itself. How close it is stands in the contract: as close
    // as the host.
    let close = match rule_host.strip_prefix('*') {
        Some(ending) if ending.starts_with('.') && host.ends_with(ending) => 2,
        None if rule_host == host => 2,
        _ => return None,
    };
    match rule_port {
        // "With a port, any answer holds on that port alone, encrypted or not."
        Some(rule_port) => (rule_port == port).then_some((close, false)),
        None if port == "443" => Some((close, false)),
        // "Without a port, an `allow` holds only on https and its usual port; a `never` or `ask` holds on
        // every port and without encryption too. There it only adds to what `*` says and never softens it."
        None => (answer != Answer::Allow).then_some((close, true)),
    }
}

/// "`until`: when it ends, in UTC." "`times`: how often it still counts."
fn counts_now(rule: &Value) -> bool {
    rule["until"].as_str().is_none_or(|until| until > NOW) && rule["times"].as_u64() != Some(0)
}

fn answer_of(rule: &Value) -> Answer {
    match text(rule, "answer") {
        "allow" => Answer::Allow,
        "ask" => Answer::Ask,
        "never" => Answer::Never,
        other => panic!("not an answer: {other}"),
    }
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_else(|| panic!("no {key} in {value}"))
}

/// "Left out when there are none."
fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

impl Step {
    /// Whose the pages are. A browser that shows none doesn't say, and nobody can tell.
    fn whose(self) -> &'static [&'static str] {
        if self.browser && self.place == 0 { &["?"] } else { PLACES[self.place].1 }
    }
}
