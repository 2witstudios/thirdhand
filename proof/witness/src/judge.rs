//! Compares what the person did with what arrived, and says what an agent took from them.
use crate::story::{Did, Got, NOBODY, Seen, Story, THE_NOTES};
use serde_json::{Value, json};

/// The longest an agent may have the front, or a menu open, in milliseconds: on the Mac a menu has the keyboard. A keyboard lost
/// without one is held to what the front is. A key or click lost is never allowed.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub front: u64,
    pub keyboard: u64,
    /// How many keys may be lost to one opening of a list, and with it the window that comes over theirs. macOS gives an open
    /// list the keyboard, and an app's own list can be read no other way. 0 holds an opening to what everything else is held to.
    pub opening: usize,
}

/// How long a change of window may take to show, and a pointer to come to rest.
const SETTLE: u64 = 500_000;
const REST: u64 = 60_000;
/// How long a key may be on its way. It is written down before it is sent, and took up to 121 ms to arrive on
/// macOS 26. A list that opens meanwhile takes it. Clicks get no such leave: one lost is always a loss.
const ON_ITS_WAY: u64 = 125_000;
/// How soon after a list has shut their windows have to be back over the app's. They are raised one by one, from the lowest, so
/// until then their other apps pass over each other too. No longer than any other change of window may take.
const BACK: u64 = SETTLE;
/// A longer time without a look could hide something.
const BLIND: u64 = 500_000;

/// How a line begins that is no step of the agent's, but what thirdhand said of the last one.
const SAID: &str = "thirdhand said";

/// How a loss ends that was sent and that no window of theirs got.
const NEVER: &str = "” never arrived";

struct Loss {
    at: u64,
    what: String,
}

struct Borrowed {
    what: &'static str,
    by: String,
    from: u64,
    to: u64,
    /// Or only known by what it left behind.
    seen: bool,
}

struct Opening<'a> {
    list: &'a Borrowed,
    keys: usize,
    /// When those of them were pressed that should have copied something.
    copies: Vec<u64>,
}

pub fn judge(story: &Story, limits: Limits) -> Value {
    let mut losses = Vec::new();
    let mut slowest = 0;
    for desk in 0..2 {
        slowest = slowest.max(compare(story, desk, &mut losses));
    }
    // All of them, before any is put down to a list: an app they went into has them in its own record.
    let mut never: Vec<(u64, String)> = losses.iter().filter_map(|l| Some((l.at, l.what.strip_prefix('“')?.strip_suffix(NEVER)?.to_owned()))).collect();
    let mut borrowed = borrowings(story, &mut losses);
    if limits.opening > 0 {
        unseen(story, &mut borrowed);
    }
    from_the_keyboard_on(&mut borrowed);
    let openings = openings(&borrowed, limits, &mut losses);
    let older = older_text(story, &openings, &mut losses);
    never.retain(|n| !older.contains(n));
    for b in &borrowed {
        if matches!(b.what, "window" | "order") && openings.iter().any(|Opening { list: o, .. }| b.from + REST >= o.from && b.to <= o.to + BACK) {
            continue;
        }
        let (ms, limit) = ((b.to - b.from) / 1000, if matches!(b.what, "front" | "window" | "order" | "keyboard") { limits.front } else { limits.keyboard });
        if ms > limit {
            losses.push(Loss { at: b.from, what: format!("{} {} for {ms} ms; {limit} is allowed", b.by, held(b.what)) });
        }
    }
    if slowest / 1000 > limits.keyboard.max(250) {
        losses.push(Loss { at: story.began, what: format!("something the person did took {} ms to arrive", slowest / 1000) });
    }
    let (blind, from) = story.blind.iter().map(|(from, to)| (to - from, *from)).max().unwrap_or_default();
    if blind > BLIND {
        losses.push(Loss { at: from, what: format!("nobody looked for {} ms, so something may have been missed", blind / 1000) });
    }
    pointer(story, &mut losses);
    clipboard(story, &mut losses);
    losses.sort_by_key(|l| l.at);
    let ms = |t: u64| t.saturating_sub(story.began) / 1000;
    let count = |kind: &str| story.did.iter().filter(|d| d.what.starts_with(kind)).count();
    let mut report = json!({
        "ok": losses.is_empty(),
        "began": story.began,
        "never_arrived": never.iter().map(|(at, what)| json!({ "at_ms": ms(*at), "what": what, "during": story.step(*at) })).collect::<Vec<_>>(),
        "typed": typed(story),
        "seconds": ms(story.ended) as f64 / 1000.0,
        "did": { "keys": count("key"), "clicks and drags": count("down"), "copies": count("copy"), "pastes": count("paste"), "switches": story.switched.len() },
        "slowest_ms": slowest / 1000,
        "blind_ms": blind / 1000,
        "gaps": story.blind.iter().map(|(from, to)| json!([ms(*from), (to - from) / 1000])).collect::<Vec<_>>(),
        "lost": losses.iter().map(|l| json!({ "at_ms": ms(l.at), "what": l.what, "during": story.step(l.at) })).collect::<Vec<_>>(),
        "said": story.steps.iter().filter(|(_, s)| s.starts_with(SAID)).map(|(at, s)| json!([ms(*at), s])).collect::<Vec<_>>(),
        "openings": openings.iter().map(|Opening { list: o, keys, copies }| json!({ "by": o.by, "at_ms": ms(o.from), "ms": (o.to - o.from) / 1000, "keys": keys, "pressed": pressed(story, &borrowed, o).max(*keys), "copies": copies.len(), "seen": o.seen, "during": story.step(o.from) })).collect::<Vec<_>>(),
        "borrowed": borrowed.iter().map(|b| json!({ "what": b.what, "by": b.by, "at_ms": ms(b.from), "ms": (b.to - b.from) / 1000, "during": story.step(b.from) })).collect::<Vec<_>>(),
    });
    if !losses.is_empty() {
        report["record"] = record(story);
    }
    report
}

/// How many keys the person pressed while a list was open, or while its app had the front for it. None pressed, and that none was lost says
/// nothing. One pressed just before isn't counted, as it may have arrived first: rather too few than too many.
fn pressed(story: &Story, borrowed: &[Borrowed], list: &Borrowed) -> usize {
    let front = borrowed.iter().filter(|b| b.what == "front" && b.by == list.by && b.from <= list.to + REST && list.from <= b.to + REST);
    let (from, to) = front.fold((list.from, list.to), |(from, to), b| (from.min(b.from), to.max(b.to)));
    story.did.iter().filter(|d| (from..=to).contains(&d.at) && ["key", "copy", "paste"].iter().any(|k| d.what.starts_with(k))).count()
}

/// How many keys the person pressed during each step.
fn typed(story: &Story) -> Value {
    let mut all = serde_json::Map::new();
    for d in story.did.iter().filter(|d| d.what.starts_with("key") && d.at >= story.began) {
        let n = all.entry(story.step(d.at)).or_insert(json!(0));
        *n = json!(n.as_u64().unwrap_or_default() + 1);
    }
    all.into()
}

/// All that was done, told and seen, in order, to find out how something was lost.
fn record(story: &Story) -> Value {
    let mut all: Vec<(u64, String)> = Vec::new();
    all.extend(story.did.iter().map(|d| (d.at, format!("did, window {}: {}", d.desk, d.what))));
    all.extend(story.got.iter().map(|g| (g.at, format!("got, window {}: {}", g.desk, g.what))));
    all.extend(story.seen.iter().filter(|(_, s)| !matches!(s, Seen::Pointer(..))).map(|(at, s)| (*at, format!("seen: {s:?}"))));
    all.extend(story.steps.iter().map(|(at, s)| (*at, format!("agent: {s}"))));
    all.sort();
    all.into_iter().map(|(at, what)| json!([at.saturating_sub(story.began) as f64 / 1000.0, what])).collect()
}

/// Lines up what was done in one window with what it got. Answers with the longest delay.
fn compare(story: &Story, desk: usize, losses: &mut Vec<Loss>) -> u64 {
    let did: Vec<&Did> = story.did.iter().filter(|d| d.desk == desk).collect();
    let got: Vec<&Got> = story.got.iter().filter(|g| g.desk == desk && !g.what.starts_with("focus")).collect();
    // The longest run of things that arrived in order: whatever isn't in it was lost, or isn't the person's.
    let mut best = vec![vec![0u32; got.len() + 1]; did.len() + 1];
    for i in (0..did.len()).rev() {
        for j in (0..got.len()).rev() {
            best[i][j] = if did[i].what == got[j].what { best[i + 1][j + 1] + 1 } else { best[i + 1][j].max(best[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut slowest) = (0, 0, 0);
    while i < did.len() || j < got.len() {
        if i < did.len() && j < got.len() && did[i].what == got[j].what {
            slowest = slowest.max(got[j].at.saturating_sub(did[i].at));
            (i, j) = (i + 1, j + 1);
        } else if j == got.len() || i < did.len() && best[i + 1][j] >= best[i][j + 1] {
            losses.push(Loss { at: did[i].at, what: format!("“{}{NEVER}", did[i].what) });
            i += 1;
        } else {
            losses.push(Loss { at: got[j].at, what: format!("the person's window got “{}”, which they didn't do", got[j].what) });
            j += 1;
        }
    }
    slowest
}

/// A list can open and shut between two looks. The app's window is then over theirs at the next one, and no list was seen. That is an
/// opening too, and counts as long as nobody looked. What an earlier opening left behind isn't one, unless the keyboard went again.
/// Nor is the window of an app that has the front: coming forward brings it over theirs, with a list or without (run 52196499075).
fn unseen(story: &Story, all: &mut Vec<Borrowed>) {
    let keyboard: Vec<u64> = all.iter().filter(|b| b.what == "keyboard").map(|b| b.from).collect();
    let mut lists: Vec<(u64, u64)> = all.iter().filter(|b| b.what == "menu").map(|b| (b.from, b.to)).collect();
    let mut more = Vec::new();
    let in_front = |b: &Borrowed| all.iter().any(|f| f.what == "front" && f.by == b.by && f.from <= b.from + REST && b.from <= f.to + REST);
    for b in all.iter().filter(|b| b.what == "window" && story.since(b.from) < b.from && !in_front(b)) {
        let left_behind = |(from, to): &(u64, u64)| *from <= b.from + REST && b.from <= to + BACK && !keyboard.iter().any(|k| to < k && *k <= b.from);
        if !lists.iter().any(left_behind) {
            lists.push((story.since(b.from), b.from));
            more.push(Borrowed { what: "menu", by: b.by.clone(), from: story.since(b.from), to: b.from, seen: false });
        }
    }
    all.extend(more);
    all.sort_by_key(|b| b.from);
}

/// A list takes their keyboard before it can be seen, so it is open from then on. A lost keyboard that no list follows, or that isn't
/// back in time after one, stands for itself.
fn from_the_keyboard_on(all: &mut Vec<Borrowed>) {
    let (mut away, mut rest): (Vec<_>, Vec<_>) = std::mem::take(all).into_iter().partition(|b| b.what == "keyboard");
    away.retain_mut(|k| {
        let Some(list) = rest.iter_mut().find(|m| m.what == "menu" && m.from <= k.from + SETTLE && k.from <= m.to + REST) else { return true };
        list.from = list.from.min(k.from);
        k.from = list.to;
        k.to > list.to + BACK
    });
    rest.extend(away);
    rest.sort_by_key(|b| b.from);
    *all = rest;
}

/// Each opening of a list, with the keys it took. As many as one may take are no loss; a click always is.
fn openings<'a>(borrowed: &'a [Borrowed], limits: Limits, losses: &mut Vec<Loss>) -> Vec<Opening<'a>> {
    let mut all: Vec<_> = borrowed.iter().filter(|b| b.what == "menu" && limits.opening > 0).map(|list| Opening { list, keys: 0, copies: Vec::new() }).collect();
    losses.retain(|l| {
        let key = ["“key", "“copy", "“paste"].iter().any(|k| l.what.starts_with(k)) && l.what.ends_with("never arrived");
        let by = all.iter_mut().find(|o| key && o.keys < limits.opening && l.at + ON_ITS_WAY >= o.list.from && l.at <= o.list.to + REST);
        let Some(o) = by else { return true };
        o.keys += 1;
        if l.what.starts_with("“copy") {
            o.copies.push(l.at);
        }
        false
    });
    all
}

/// After a copy that an opening took, a paste gives the text copied before. That follows from the one key already counted, and is no
/// second loss. Any other text is. If they had copied nothing yet, it is whatever they had: writing over that is noticed by itself.
/// Answers with those pastes: they did arrive.
fn older_text(story: &Story, openings: &[Opening], losses: &mut Vec<Loss>) -> Vec<(u64, String)> {
    let mut arrived = Vec::new();
    let taken = |at: &u64| openings.iter().any(|o| o.copies.contains(at));
    let copied = |before: u64| story.did.iter().filter(move |d| d.at < before).filter_map(|d| d.what.strip_prefix("copy ").map(|text| (d.at, text)));
    for d in story.did.iter().filter(|d| d.what.starts_with("paste ")) {
        if !copied(d.at).next_back().is_some_and(|(at, _)| taken(&at)) {
            continue;
        }
        let older = copied(d.at).filter(|(at, _)| !taken(at)).next_back().map(|(_, text)| text);
        let got = story.got.iter().find(|g| g.desk == d.desk && g.at >= d.at && g.what.starts_with("paste "));
        if let Some(g) = got.filter(|g| older.is_none_or(|text| g.what[6..] == *text)) {
            let (never, instead) = (format!("“{}” never arrived", d.what), format!("the person's window got “{}”", g.what));
            losses.retain(|l| !(l.at == d.at && l.what == never || l.at == g.at && l.what.starts_with(&instead)));
            arrived.push((d.at, d.what.clone()));
        }
    }
    arrived
}

fn held(what: &str) -> String {
    match what {
        "menu" => "had a menu open".into(),
        "window" => "had a window over theirs".into(),
        "order" => "had their windows in another order".into(),
        _ => format!("had the {what}"),
    }
}

/// Every time another app had the front, a window over theirs, or a menu that took the keyboard, or their window lost the keyboard.
fn borrowings(story: &Story, losses: &mut Vec<Loss>) -> Vec<Borrowed> {
    let mut all = Vec::new();
    let mut front: Option<(u64, String)> = None;
    let mut menu: Option<(u64, String)> = None;
    let mut cover: Option<(u64, String)> = None;
    let mut end = |open: &mut Option<(u64, String)>, what, to| {
        if let Some((from, by)) = open.take() {
            all.push(Borrowed { what, by, from, to, seen: true });
        }
    };
    for (at, seen) in story.seen.iter().filter(|(at, _)| (story.began..=story.ended).contains(at)) {
        match seen {
            Seen::Front(who) => {
                end(&mut front, "front", *at);
                let changing = story.switched.iter().any(|(t, _)| (*t..=t + SETTLE).contains(at));
                match who {
                    // Windows has nobody in front for some milliseconds while a person changes windows.
                    Err(name) if name == NOBODY && changing => {}
                    Err(name) => front = Some((*at, name.clone())),
                    Ok(desk) => {
                        let theirs = story.switched.iter().rev().find(|(t, _)| t <= at);
                        if theirs.is_some_and(|(t, to)| to != desk && at - t > SETTLE) {
                            losses.push(Loss { at: *at, what: "the front went to the person's other window".into() });
                        }
                    }
                }
            }
            Seen::Menu(open) => {
                end(&mut menu, "menu", *at);
                menu = open.clone().map(|by| (*at, by));
            }
            Seen::Cover(by) => {
                end(&mut cover, "window", *at);
                cover = by.clone().map(|by| (*at, by));
            }
            _ => {}
        }
    }
    end(&mut front, "front", story.ended);
    end(&mut menu, "menu", story.ended);
    end(&mut cover, "window", story.ended);
    disorder(story, &mut all);
    // A window that says it lost the keyboard, though the person didn't leave it. With the front gone too, that is the same event.
    let mut away: [Option<u64>; 2] = [None, None];
    for g in story.got.iter().filter(|g| g.at >= story.began) {
        match g.what.as_str() {
            "focus lost" if !story.switched.iter().any(|(t, to)| *to != g.desk && g.at.abs_diff(*t) < SETTLE) => away[g.desk] = Some(g.at),
            "focus" => {
                if let Some(from) = away[g.desk].take() {
                    note_away(&mut all, from, g.at);
                }
            }
            _ => {}
        }
    }
    away.into_iter().flatten().for_each(|from| note_away(&mut all, from, story.ended));
    all.sort_by_key(|b| b.from);
    all
}

/// Whenever their windows didn't lie as they left them: the one they work in on top, then the other app's, then the notes.
fn disorder(story: &Story, all: &mut Vec<Borrowed>) {
    let orders: Vec<_> = story.seen.iter().filter_map(|(at, s)| if let Seen::Order(o) = s { Some((*at, o)) } else { None }).collect();
    let end = |next: Option<u64>| next.unwrap_or(story.ended).min(story.ended);
    let mut wrong: Vec<(u64, u64)> = Vec::new();
    for (i, (at, order)) in orders.iter().enumerate() {
        for (k, (turned, desk)) in story.switched.iter().enumerate() {
            // While they change windows, either order is right.
            let from = if k == 0 { *at } else { (*at).max(turned + SETTLE) };
            let to = end(orders.get(i + 1).map(|o| o.0)).min(end(story.switched.get(k + 1).map(|s| s.0)));
            if from < to && **order != [*desk, 1 - desk, THE_NOTES] {
                match wrong.last_mut() {
                    Some(last) if last.1 == from => last.1 = to,
                    _ => wrong.push((from, to)),
                }
            }
        }
    }
    all.extend(wrong.into_iter().map(|(from, to)| Borrowed { what: "order", by: "something".into(), from, to, seen: true }));
}

fn note_away(all: &mut Vec<Borrowed>, from: u64, to: u64) {
    if !all.iter().any(|b| b.what == "front" && b.from < to + REST && from < b.to + REST) {
        all.push(Borrowed { what: "keyboard", by: "something".into(), from, to: to.max(from), seen: true });
    }
}

fn pointer(story: &Story, losses: &mut Vec<Loss>) {
    for (at, seen) in &story.seen {
        if let Seen::Pointer(x, y) = seen
            && (story.began..=story.ended).contains(at)
            && !story.moving.iter().any(|(from, to)| from <= at && story.since(*at) <= to + REST)
        {
            losses.push(Loss { at: *at, what: format!("the pointer went to {x},{y}, and the person didn't move it") });
        }
    }
}

fn clipboard(story: &Story, losses: &mut Vec<Loss>) {
    for (at, _) in story.seen.iter().filter(|(at, s)| *s == Seen::Clipboard && (story.began..=story.ended).contains(at)) {
        // Theirs from the moment they copy until their window says it is done.
        let theirs = story.did.iter().filter(|d| d.what.starts_with("copy")).any(|d| {
            let done = story.got.iter().find(|g| g.desk == d.desk && g.what == d.what).map_or(d.at + SETTLE, |g| g.at + REST);
            d.at <= *at && story.since(*at) <= done
        });
        if !theirs {
            losses.push(Loss { at: *at, what: "the clipboard was written, and the person didn't copy".into() });
        }
    }
}

#[cfg(test)]
#[path = "judge_tests.rs"]
mod tests;
