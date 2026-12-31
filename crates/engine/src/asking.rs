//! The question a step comes to: all that is agreed to, the sums of money first, and a number that changes
//! whenever any of it does.

use std::collections::HashSet;
use std::hash::{BuildHasher, Hash, Hasher, RandomState};
use std::sync::LazyLock;

use crate::clipboard::Pastes;
use crate::done_on::{places, puts};
use crate::draft::{Draft, NEAR, along, along_to, carries};
use crate::found::Found;
use crate::guard::Case;
use crate::handing;
use crate::hands::{Action, App, Kind, Moment};
use crate::held::unseen;
use crate::list::distinct;
use crate::money::amounts;
use crate::names::{Answers, answers, confirms, everywhere, file, pastes};
use crate::own::like_the_page;
use crate::place::Place;
use crate::reach::{Cursor, Thing, cursor, reach};
use crate::risk::{Risk, SHORTENED, blank, quoted, title};
use crate::rules::Where;
use crate::says::{self, asks, behind_too, names_it, questions, scope, sentence};
use crate::set::in_list;
use crate::text::{clip, plainly};
use crate::view::{Control, Id, Role, View};

/// Different each time the engine starts, so nobody can prepare two windows that get the same number.
static KEYS: LazyLock<RandomState> = LazyLock::new(RandomState::new);

/// About how much of what goes along fits in a question, in characters. The name and the sums always do.
const FITS: usize = 700;
/// How much of a long text is told, and of one where there are many.
const LONG: usize = 200;
const SHORT: usize = 50;
/// How many are named of those who are too many to name.
const FIRST: usize = 5;

/// The control that a step uses. A key without a cursor uses a button, if only one is there for it.
fn used(app: &App, action: &Action, view: &View) -> Option<Control> {
    match action {
        Action::Menu(_) | Action::Keys(..) => match cursor(view) {
            Cursor::In(c) => Some(c),
            _ => match reach(app, action, view).iter().flat_map(Thing::controls).collect::<Vec<_>>()[..] {
                [c] => Some(c.clone()),
                _ => None,
            },
        },
        a => a.control().cloned(),
    }
}

/// The controls that a step is about: those of its window.
pub(crate) fn about<'v>(app: &App, action: &Action, view: &'v View) -> &'v [Control] {
    scope(app, view, used(app, action, view).as_ref())
}

/// Whether it confirms something: by its own name, or because its dialog or small window says so. There every button does
/// it but a plain no. On a page a line can be about anything: a heading counts there, and what stands close to the button.
/// "OK" and its like say nothing of their own, so for them it is any line, also outside a dialog that the page draws.
pub(crate) fn confirming(case: &Case<'_>, button: &str) -> bool {
    let used = used(&case.app, &case.action, case.view);
    let around = scope(&case.app, case.view, used.as_ref());
    let own = used.as_ref().and_then(|c| case.view.dialog(c.id)).unwrap_or_default();
    let says = |c: &Control| !c.role.acts() && confirms(c.words());
    let any = asks(around) || everywhere(button);
    let at = around.iter().position(|c| used.as_ref().is_some_and(|u| u.id == c.id));
    let near = |i: usize| at.is_some_and(|at| i.abs_diff(at) <= NEAR);
    let there = |(i, c): (usize, &Control)| says(c) && (any || c.role == Role::Heading || near(i));
    let said = own.iter().any(says) || around.iter().enumerate().any(there);
    confirms(button) || said && !matches!(answers(button), Some(Answers::Refuses))
}

/// What can go along with it. Whatever a dialog sends off after "Send without a subject?" stands behind it.
fn draws_on<'v>(case: &Case<'v>, found: &Found) -> &'v [Control] {
    let around = about(&case.app, &case.action, case.view);
    if found.reaches() { behind_too(case.view, around) } else { around }
}

/// What the person reads.
pub(crate) struct Words {
    pub(crate) text: String,
    /// How it begins: what is done, where, for how much and to whom.
    pub(crate) first: String,
    /// The part of it that says what goes along, for the receipt. Empty if nothing does.
    pub(crate) goes: String,
    /// Why no lasting yes can be given to it: something isn't told here, or it doesn't say what it is done to.
    pub(crate) lacks: Option<&'static str>,
}

/// Before what was chosen and waited for this question.
const OPEN: &str = "Chosen before, and not asked about until now:";
const NEVER_ASKED: &str = "something chosen there goes along";

/// What the person reads: what is done, where, to whom and for how much, and what goes along. Whoever gets it and the
/// sums are always in there. A long text is shortened, and said to be. The other buttons of the window aren't told.
pub(crate) fn words(case: &Case<'_>, found: &Found) -> Words {
    let Case { app, action, view, .. } = case;
    let files_from = handing::window(app, action, view, found);
    let on = match files_from.and_then(|w| w.page.clone()) {
        Some(page) => vec![page],
        None => handing::on(Some(found), places(app, action, view)),
    };
    let here: Vec<String> = on.iter().filter_map(Place::told).collect();
    let part = |(intro, some): (&str, Vec<String>)| {
        if some.is_empty() { String::new() } else { format!(". {intro} {}", some.join(", ")) }
    };
    let open = found.open.iter().map(|(_, said)| said.clone()).collect();
    // All there is to say of files that are known. What stands in the window has nothing to do with them.
    if found.gives_files() {
        let first = format!("{} {}", found.title, here.join(" and "));
        let says = found.says.iter().map(|t| quoted(t)).collect();
        let text = format!("{first}{}{}", part((OPEN, open)), part(("The page says", says)));
        return Words { first, goes: text.clone(), text, lacks: found.open.first().map(|_| NEVER_ASKED) };
    }
    let told = |id: Id| found.open.iter().any(|(open, _)| *open == id);
    let around = draws_on(case, found);
    let Draft { under, sums, whom, names, set, mut untold, unread, secrets } =
        Draft::of(app, action, view, around, found);
    let mut done = done(action, &found.title);
    // One that says where it goes says enough.
    if !here.is_empty() && found.risks != [Risk::Go] {
        done += &format!(" {}", here.join(" and "));
    }
    done += &found.with;
    for site in found.to.iter().filter(|site| !found.title.contains(&format!("open and use {site}"))) {
        done += &format!(", which opens and uses {site}");
    }
    // A menu's item is done to whatever has the cursor.
    let on = if let Action::Menu(_) = action { cursor(view) } else { Cursor::Nowhere };
    if let Cursor::In(c) = &on {
        done += &format!(", with the cursor on {}", title(c));
    } else if on == Cursor::Unseen {
        done += ", with the cursor on something that isn't shown";
    }
    // From here on it is what goes along, which the receipt repeats.
    let mut whole = secrets.is_empty() && !unread && !set.iter().any(|c| blank(c.words()));
    let mut to = under.as_ref().map_or(String::new(), |heading| format!(", under {heading}"));
    if !sums.is_empty() && found.title.trim_matches(['“', '”']) != sums[0] {
        // What it stands under needn't be told once more as what the sum is for.
        to += &format!(", for {}", sums.join(", "))
            .replace(&format!(" ({})", to.trim_start_matches(", under ")), "");
    }
    if !whom.is_empty() {
        let (some, everyone) = people(&whom);
        to += &format!(", to {some}");
        whole &= everyone;
    } else if found.risks[0] == Risk::Send {
        to += ", and it isn't shown to whom";
        whole = false;
    }
    // A question says itself what it is about, or it is who gets it or what is selected. What else stands in its window
    // says it for no other: "Don't ask again", or the word that has to be typed.
    let window = about(app, action, view);
    let deed = found.acts_on();
    let beside = |is: &dyn Fn(&Control) -> bool| {
        set.iter().any(|c| action.control().is_none_or(|itself| itself.id != c.id) && is(c))
    };
    let dialog = window.first().is_some_and(|w| w.role == Role::Dialog);
    let tells = |c: &Control| !c.role.acts() && sentence(c.words());
    let of_what = if dialog && (deed || window.iter().any(tells)) || window.iter().any(questions) {
        !whom.is_empty() || beside(&|c| c.selected && in_list(c)) || window.iter().any(names_it)
    } else {
        let told = !(whom.is_empty() && names.is_empty()) || under.is_some() || beside(&|_| true);
        !deed || told
    };
    let along = |selected: bool, most| {
        let set = set.iter().filter(|c| c.selected == selected && !told(c.id));
        set.filter_map(|c| along_to(c, most)).collect::<Vec<_>>()
    };
    let most = if long(&along(true, LONG)) + long(&along(false, LONG)) <= FITS { LONG } else { SHORT };
    let mut room = FITS;
    let mut fit = |mut things: Vec<String>| {
        things.retain(|thing| {
            let left = room.checked_sub(thing.chars().count() + 2);
            untold += usize::from(left.is_none());
            room = left.unwrap_or(room);
            left.is_some()
        });
        things
    };
    let (files, names) = names.iter().map(|t| quoted(t)).partition(|t| file(t));
    // What was filled in and chosen comes before what the window says, which can be anyone's.
    let (files, names, set, chosen) =
        (fit(files), fit(names), fit(along(false, most)), fit(along(true, most)));
    // What such a window says are the person's files.
    let says = found.says.iter().filter(|t| files_from.is_none() && amounts(t)[..] != [t.trim()]);
    let says = fit(says.map(|t| quoted(t)).collect());
    let who = if here.is_empty() { "The app says" } else { "The page says" };
    // Where nobody knows what it does, nor does anybody know whether these have to do with it.
    let mut along = if found.is_only_unknown() {
        let chosen = chosen.into_iter().map(|c| format!("{c} selected"));
        vec![("On the screen:", set.into_iter().chain(chosen).chain(files).chain(names).collect())]
    } else {
        let files_too = "Files shown there, which may go along:";
        vec![("With", set), ("Selected:", chosen), (files_too, files), ("Also in the window:", names)]
    };
    let away = distinct(unseen(case).filter(|h| !told(h.c.id)).map(|h| h.said.clone()));
    // These can be anything, so they are never only counted.
    along.extend([("Filled in before and out of sight now:", away), ("Couldn't be read:", secrets)]);
    let says = part((who, says));
    let open = part((OPEN, open));
    let mut goes: String = along.into_iter().map(part).collect();
    for (is, why) in [
        (unread, ". Beside it is something that couldn't be read"),
        (view.loading, ". Its page is still loading, so not all of it is there yet"),
        (
            view.lacks(around) && !view.partial(),
            ". A window of the app has no page that can be read, so there may be more in it",
        ),
        (view.cut, ". The window has more in it than could be read"),
    ] {
        goes += if is { why } else { "" };
    }
    let mut look = "";
    if untold > 0 {
        goes += &format!(". {untold} more in the window not told here");
        look = ": look there before you say yes";
    }
    let first = done + &to;
    let text = format!("{first}{open}{says}{goes}{look}");
    whole &= untold == 0 && !view.lacks(around) && on != Cursor::Unseen && !text.contains(SHORTENED);
    // In a receipt nothing stands before it.
    let goes = to + &open + &goes;
    let goes = goes.trim_start_matches([',', '.', ' ']);
    let goes = goes.strip_prefix("With ").or_else(|| goes.strip_prefix("On the screen: ")).unwrap_or(goes);
    let lacks = match () {
        () if !whole => Some("not all of it is told here"),
        () if !of_what => Some("it doesn't say what it is done to"),
        () => None,
    };
    Words { goes: goes.to_owned(), text, first, lacks }
}

/// How long it is with a comma after each.
fn long(all: &[String]) -> usize {
    all.iter().map(|one| one.chars().count() + 2).sum()
}

/// What is done, with a verb: "click “Send”".
pub(crate) fn done(action: &Action, title: &str) -> String {
    if !title.starts_with('“') && !title.starts_with("a ") {
        // Which keys, where that is all there is to tell.
        return match action {
            Action::Keys(chord, _) if chord.key != "return" => format!("{title} ({chord})"),
            _ => title.to_owned(),
        };
    }
    match action {
        Action::Press(c) if c.role == Role::Row => format!("click {title} in a list"),
        Action::Press(_) => format!("click {title}"),
        Action::Open(_) => format!("open {title}"),
        Action::Pick { .. } | Action::Menu(_) => format!("choose {title}"),
        Action::Keys(chord, _) => format!("press {chord}, which uses {title}"),
        _ => title.to_owned(),
    }
}

/// Everyone who gets it. If they are too many to tell, how many there are and the first of them.
fn people(whom: &[String]) -> (String, bool) {
    let all: Vec<String> = whom.iter().map(|one| plainly(one)).collect();
    if long(&all) <= FITS {
        return (all.join(", "), true);
    }
    let first: Vec<String> = all.iter().take(FIRST).map(|one| clip(one, SHORT)).collect();
    let count = if all.len() == 1 { String::new() } else { format!("{} people: ", all.len()) };
    let more = all.len().saturating_sub(first.len());
    let more = if more > 0 { format!(" and {more} more") } else { String::new() };
    (format!("{count}{}{more}", first.join(", ")), false)
}

/// All that was judged: whatever differs, something else would be agreed to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Exactly {
    all: u64,
    /// What the clocks showed, in seconds, and when that was.
    clocks: Vec<Clock>,
    at: Moment,
}

impl Exactly {
    pub(crate) fn of(case: &Case<'_>, found: &Found, clipboard: Option<Pastes>) -> Exactly {
        let Case { app, action, view, now: at, .. } = case;
        let mut all = KEYS.build_hasher();
        let mut clocks = Vec::new();
        // To look around is for the window, whatever it shows by now.
        if let ([Risk::Look], Some((w, _))) = (&found.risks[..], handing::around(action, view)) {
            (app.run, &app.key, action.control().map(|c| c.id), w.open, &w.page).hash(&mut all);
            return Exactly { all: all.finish(), clocks, at: *at };
        }
        let around = draws_on(case, found);
        let lacks = view.lacks(around);
        (app.run, &app.key, &found.risks, &found.title, lacks, &found.open, &found.with).hash(&mut all);
        unseen(case).for_each(|h| h.said.hash(&mut all));
        found.says.iter().for_each(|text| text.hash(&mut all));
        action.control().map(|c| c.id).hash(&mut all);
        match action {
            Action::Pick { option, .. } => option.label.hash(&mut all),
            // It is done to whatever has the cursor.
            Action::Menu(item) => (&item.path, view.focus).hash(&mut all),
            Action::Press(c) if pastes(&c.label) => view.focus.hash(&mut all),
            Action::Keys(chord, _) => (chord.to_string(), view.focus, view.default).hash(&mut all),
            _ => {}
        }
        // For what is on the clipboard now, and for where the cursor is.
        clipboard.map(|what| (what, view.focus)).hash(&mut all);
        places(app, action, view).hash(&mut all);
        // While the person reads, a page can call itself "(2) Inbox". For a step in it that is no other question. All else still
        // counts, also a name with a sum, a file or an address, or that says whom it is for. What is missing could say more.
        let to_page = match action {
            // Another shortcut or menu item is mostly the browser's own: "Close Tab".
            Action::Keys(chord, _) if chord.key == "return" || !chord.commands() => true,
            Action::Keys(..) | Action::Menu(_) => puts(action),
            _ => true,
        };
        let in_page = app.kind == Kind::Browser && !lacks && to_page;
        let in_page = in_page && used(app, action, view).is_some_and(|c| c.in_page());
        let renames =
            |c: &Control| in_page && like_the_page(c) && amounts(&c.label).is_empty() && !carries(&c.label);
        // The question for files that are known tells nothing else, so nothing else that changes makes it another one.
        let known = found.given.as_ref().is_some_and(|g| g.files.is_some());
        if in_page && !known {
            let draft = Draft::of(app, action, view, around, found);
            (draft.whom, draft.sums).hash(&mut all);
        } else if !found.given.as_ref().is_some_and(handing::Given::is_known) {
            // Where the page that asked can't be told, the question names the window.
            says::title(app, action, view).hash(&mut all);
        }
        let says: HashSet<&str> = found.says.iter().map(String::as_str).collect();
        let around = if known { &[] } else { around };
        for c in view.controls.iter().filter(|c| !known && c.selected && in_list(c)) {
            (c.id, &c.label).hash(&mut all);
        }
        for c in around {
            // A time that is part of what is asked has to stay as it is.
            let told = says.contains(c.value.as_str()) || along(c).is_some();
            let time = if c.role == Role::Text && !told { clock(&c.value) } else { None };
            clocks.extend(time);
            let value = if time.is_some() { "a clock" } else { &c.value };
            // An option can be another each time its list is shown, and says the same.
            let id = c.of.is_none().then_some(c.id);
            let label = if renames(c) { "" } else { &c.label };
            (id, label, value, c.tick.map(|t| t as u8), c.selected, c.secure, &c.place).hash(&mut all);
        }
        Exactly { all: all.finish(), clocks, at: *at }
    }

    /// For being somewhere, which is about nothing else.
    pub(crate) fn place(app: &App, place: &Where) -> Exactly {
        let all = KEYS.hash_one((app.run, &app.key, place));
        Exactly { all, clocks: Vec::new(), at: Moment::default() }
    }

    /// Whether this is what it came to by now. A clock goes on, and no further than time does.
    pub(crate) fn still(&self, now: &Exactly) -> bool {
        let passed = now.at.since(self.at).as_secs() + 60;
        let near = |(a, b): (&Clock, &Clock)| {
            // Without "am" or "pm" it may show the same again after half a day.
            let round = if a.half || b.half { A_DAY } else { A_DAY / 2 };
            a.half == b.half && (b.at + A_DAY - a.at) % round <= passed
        };
        self.all == now.all && self.clocks.iter().zip(&now.clocks).all(near)
    }
}

const A_DAY: u64 = 24 * 60 * 60;

/// A time of day.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Clock {
    /// In seconds.
    at: u64,
    /// Whether it says which half of the day.
    half: bool,
}

/// The time of day, if that is all it says.
pub(crate) fn clock(text: &str) -> Option<Clock> {
    let digits = text.trim().trim_end_matches([' ', '.', 'A', 'P', 'M', 'a', 'p', 'm']);
    // "5:1" is odds, or a score.
    if digits.split(':').skip(1).any(|p| p.len() != 2) {
        return None;
    }
    let half = text.trim()[digits.len()..].to_lowercase();
    let parts: Vec<u64> = digits.split(':').map(str::parse).collect::<Result<_, _>>().ok()?;
    let (h, m, s) = match parts[..] {
        [h @ 0..24, m @ 0..60] => (h, m, 0),
        [h @ 0..24, m @ 0..60, s @ 0..60] => (h, m, s),
        _ => return None,
    };
    let h = match () {
        () if half.contains('p') && h < 12 => h + 12,
        () if half.contains('a') && h == 12 => 0,
        () => h,
    };
    Some(Clock { at: (h * 60 + m) * 60 + s, half: !half.trim().is_empty() })
}
