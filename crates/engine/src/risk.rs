//! Whether a step is one for the person to decide. It is, unless all it reaches is known to do no harm;
//! the risk only says what the question is called, and which rule has to allow it.

use std::fmt;

use crate::choosing::{choice, command, opened, pick, row};
use crate::deeds::{CLOSES, acts};
use crate::found::Found;
use crate::habit::habit;
use crate::handing;
use crate::hands::{Action, App, Kind};
use crate::instructs::answering;
use crate::known::{FORMATS, LOOKING, OPENS, SORTS};
use crate::later::waits;
use crate::letters::{disguised, readable, spaced};
use crate::list::distinct;
use crate::names;
use crate::own::{asked, hands_over};
use crate::place::Site;
use crate::reach::{Cursor, Thing, reach};
use crate::rules::What;
use crate::saving::{at_cursor, save_button, saves};
use crate::text::plainly;
use crate::using::{any_of, chooses, used, used_in};
use crate::view::{Control, Role, View};

/// Why a person should decide.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Risk {
    /// It costs money.
    Pay,
    /// Something is lost.
    Delete,
    /// Others can see it or get it.
    Publish,
    /// It goes to other people.
    Send,
    /// Somebody else gets in, or it changes who can.
    Share,
    /// A website gets a file.
    Upload,
    /// The agent sees more of the person's files.
    Look,
    /// It puts a program on the computer, or lets one run.
    Install,
    /// It opens a file, which can run it.
    Open,
    /// It goes to an address, which can carry data out.
    Go,
    /// It is an app or a website that nothing was said of yet.
    New,
    /// A rule says so, of a place or of what would run otherwise.
    Ruled,
    /// The agent says so.
    Marked,
    /// A website keeps what was filled in there.
    Keep,
    /// It isn't known to do no harm.
    Unclear,
    /// Its name, a warning or an address couldn't be read. Always with `Unclear`, and after it.
    Unread,
}

impl fmt::Display for Risk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Risk::Send => "may send something",
            Risk::Share => "may share something",
            Risk::Upload => "hands a file to a website",
            Risk::Look => "shows the agent the names of your files",
            Risk::Delete => "may delete something",
            Risk::Pay => "costs money",
            Risk::Publish => "may make something public",
            Risk::Install => "may install or run something",
            Risk::Open => "opens a file",
            Risk::Go => "opens a website",
            Risk::New => "hasn't been allowed before",
            Risk::Ruled => "is something you want to be asked about",
            Risk::Keep => "may keep something for others to see",
            Risk::Unclear => "isn't known what this does",
            Risk::Marked => "is risky, the agent says",
            Risk::Unread => "couldn't be read",
        })
    }
}

impl Risk {
    /// What a rule calls it.
    pub(crate) fn what(self) -> What {
        match self {
            Risk::Pay => What::Pay,
            Risk::Delete => What::Delete,
            Risk::Publish => What::Publish,
            Risk::Send => What::Send,
            Risk::Share => What::Share,
            Risk::Upload | Risk::Look => What::Upload,
            Risk::Install => What::Install,
            Risk::Keep => What::Keep,
            Risk::Open | Risk::Go | Risk::New | Risk::Ruled => What::Unclear,
            Risk::Marked | Risk::Unclear | Risk::Unread => What::Unclear,
        }
    }
}

/// Why a person should decide on this. Nothing if all of it is known to do no harm.
pub(crate) fn of(app: &App, action: &Action, view: &View, marked: bool) -> Option<Found> {
    if let Some((window, _)) = handing::around(action, view).filter(|_| !marked) {
        return Some(handing::looks(window));
    }
    let things = reach(app, action, view);
    let mut found = distinct(things.iter().filter_map(|thing| {
        // A button that opens files does that also if its name is one that does no harm.
        let opens = |c: &Control| view.file_windows.iter().any(|w| w.open == c.id);
        let by_mark = || match thing {
            Thing::Used(c) if opens(c) => Some(Found::new(Risk::Upload, format!("click {}", title(c)))),
            // A system can open a file by the press that selects it elsewhere.
            Thing::Chosen(c) if c.role == Role::Row && view.file_windows.iter().any(|w| w.holds(c, view)) => {
                Some(Found::new(Risk::Upload, title(c)))
            }
            _ => None,
        };
        let mut one = judged(app, thing, view).or_else(by_mark)?;
        let hands_over = thing.controls().iter().any(|c| hands_over(app, c, view));
        one.risks.extend(hands_over.then_some(Risk::Upload));
        Some(one)
    }));
    if marked {
        let title = if found.is_empty() { called(action) } else { String::new() };
        found.push(Found::new(Risk::Marked, title));
    }
    let habit = if let [one] = &found[..] { one.habit.clone() } else { None };
    let sale = found.iter().all(|f| f.sale);
    let to = found.iter().flat_map(|f| f.to.clone()).collect();
    let risks: Vec<Risk> = found.iter().flat_map(|f| f.risks.iter().copied()).collect();
    let titles: Vec<&str> = found.iter().map(|f| f.title.as_str()).filter(|t| !t.is_empty()).collect();
    let mut all = Found::all(risks, titles.join(" and "))?;
    (all.habit, all.to, all.sale) = (habit, to, sale);
    all.says = distinct(found.into_iter().flat_map(|f| f.says));
    handing::note(app, action, view, &things, &mut all);
    Some(all)
}

fn judged(app: &App, thing: &Thing, view: &View) -> Option<Found> {
    match thing {
        Thing::Used(c) if chooses(c) => choice(app, c, None, view),
        // Some systems tell the rows of an open list as options. Anywhere else one can do something at once.
        Thing::Used(c) if c.role == Role::Option && waits(app, c, view) => row(app, c, view),
        Thing::Used(c) => used(app, c, view),
        Thing::Chosen(c) if answering(c, view) => used(app, c, view),
        // In a file manager a click only selects.
        Thing::Chosen(c) if c.role == Role::Row && app.kind == Kind::Files && !c.in_page() => None,
        Thing::Chosen(c) if c.role == Role::Row => row(app, c, view),
        Thing::Chosen(c) if matches!(c.role, Role::MenuButton | Role::Tab | Role::Disclosure) => {
            used(app, c, view)
        }
        Thing::Chosen(c) => choice(app, c, None, view),
        Thing::Set(c, to) => choice(app, c, *to, view),
        Thing::Opened(c) if names::plain_text(&c.label) && app.kind == Kind::Files => None,
        Thing::Opened(c) if app.kind == Kind::Files || names::file(&c.label) => {
            Some(file(&c.label, title(c)))
        }
        Thing::Opened(c) => opened(app, c, view),
        Thing::Command { of, option } => command(app, of, option, view),
        Thing::Picked { of, option } => pick(app, of, option, view),
        Thing::Item(path) => item(app, path, view),
        Thing::Written(Cursor::In(c)) if c.role.writes() => None,
        // It is judged in front, once that is known.
        Thing::Written(Cursor::Nowhere) => None,
        Thing::Written(_) => Some(Found::new(Risk::Unclear, "type where no text field is known to be")),
        Thing::Sent(field, buttons) => Some(sent(app, field.as_ref(), buttons, view)),
        Thing::OneOf(all, which) => {
            let mut found = Found::new(Risk::Unclear, *which);
            found.takes(any_of(app, all, view));
            Some(found)
        }
        Thing::Address(c) => {
            let to = c.value.trim();
            let site = Site::typed(to);
            let words = to.split_whitespace().count() > 1 || !to.contains(['.', ':', '/', '\\']);
            // What it is called can be a page's own title, which says anything.
            let title = match () {
                () if to.is_empty() => format!("go wherever {} leads", title(c)),
                () if site.is_none() && words => format!("search the web for {}", quoted(to)),
                () => format!("open and use {}, by {}", host(to), quoted(to)),
            };
            let mut found = Found::new(Risk::Go, title);
            found.risks.extend(to.is_empty().then_some(Risk::Unread));
            found.to.push(site.unwrap_or(Site::Untold));
            Some(found)
        }
        Thing::Removed(all) => {
            let names: Vec<String> = all.iter().map(title).collect();
            let what = if names.is_empty() { "whatever is selected".to_owned() } else { names.join(", ") };
            Some(Found::new(Risk::Delete, format!("delete {what}")))
        }
        Thing::File(path) => Some(file(path, quoted(path))),
        Thing::Formula(text) => Some(Found::new(
            Risk::Unclear,
            format!("write the formula {}, which may carry data out", quoted(text)),
        )),
        Thing::Dark(why) => Some(Found::new(Risk::Unclear, *why)),
        Thing::Hidden(why) => Some(Found::new(Risk::Unread, *why)),
    }
}

/// Opening a file runs it, unless it is known to be only for reading.
fn file(name: &str, title: String) -> Found {
    let mut found = Found::new(Risk::Open, format!("open {title}"));
    if !names::document(name) {
        found.risks.push(Risk::Install);
    }
    found.risks.extend((!told(name)).then_some(Risk::Unread));
    found
}

/// The names of keys, menus and buttons with which an app that keeps files opens them.
pub(crate) fn opens(label: &str) -> bool {
    OPENS.has(&spaced(&readable(label)))
}

/// Whether a person who reads the name knows what it says.
pub(crate) fn told(label: &str) -> bool {
    !blank(label) && !disguised(&spaced(&readable(label)))
}

/// The same of what stands on it: its name, or what it says if it has none.
pub(crate) fn legible(c: &Control) -> bool {
    told(if blank(&c.label) { &c.value } else { &c.label })
}

pub(crate) fn blank(label: &str) -> bool {
    readable(label).trim().is_empty()
}

fn item(app: &App, path: &[String], view: &View) -> Option<Found> {
    let last = path.last().map_or("", String::as_str);
    // "Edit > Undo Delete" brings it back; "Format > Font" erases no disk.
    let (undoes, about) = match path {
        [menu, _, ..] => (names::undoes(menu, last), usize::from(FORMATS.names(menu))),
        _ => (false, 0),
    };
    let named = if undoes { &[] } else { &path[about..] };
    let mut risks: Vec<Risk> = named.iter().flat_map(|p| names::risks(p)).collect();
    if names::file(last) || app.kind == Kind::Files && path.iter().any(|p| opens(p)) {
        risks.push(Risk::Open);
    }
    let inner = &path[..path.len().saturating_sub(1)];
    // A menu that shows things can have another in it that doesn't: View > Developer.
    let shows = |p: &String| LOOKING.names(p) || names::harmless(p);
    let looks = inner.first().is_some_and(|p| LOOKING.names(p)) && inner.iter().all(shows)
        || inner.iter().any(|p| SORTS.names(p));
    let saves = saves(path);
    // It is the Save button of this window, whether that is there or not.
    let around = at_cursor(app, view);
    let there = save_button(app, path, view);
    // On a page the key can be for a button that isn't shown, or for no button at all.
    let page = view.controls.iter().find(|c| app.kind == Kind::Browser && c.in_page());
    let none = || Control {
        role: page.map_or(Role::Button, |_| Role::MenuItem),
        label: "Save".to_owned(),
        place: page.map(|c| c.place.clone()).unwrap_or_default(),
        ..Control::default()
    };
    let button = there.cloned().unwrap_or_else(none);
    let kept = saves.then(|| used_in(app, &button, view, around)).flatten();
    // The same yes is for both.
    let same = kept.as_ref().filter(|_| there.is_some() && risks.is_empty()).map(|f| f.habit.clone());
    let known = !blank(last)
        && (undoes
            || !CLOSES.has(&spaced(&readable(last)))
                && (names::harmless(last) || saves && kept.is_none() || looks && !acts(last)));
    let says = kept.map_or(Vec::new(), |f| {
        risks.extend(f.risks);
        f.says
    });
    if risks.is_empty() && !known {
        risks.push(Risk::Unclear);
    }
    if !risks.is_empty() && !path.iter().all(|p| told(p)) {
        risks.push(Risk::Unread);
    }
    let mut found = Found { says, ..Found::all(risks, quoted(&path.join(" > ")))? };
    if let Some(habit) = same {
        found.habit = habit;
    } else if path.iter().all(|p| told(p)) {
        let what = ["menu".to_owned()].into_iter().chain(path.iter().cloned()).collect();
        // It is done to what is selected, wherever that is.
        found.habit = habit(app, view, &view.controls, None, what);
    }
    Some(found)
}

fn sent(app: &App, field: Option<&Control>, buttons: &[Control], view: &View) -> Found {
    match field {
        Some(c) => {
            // What a page asks in the browser's own field is answered by it.
            let answers = asked(app, c, view);
            let sends = app.kind == Kind::Messenger || c.in_page() || c.role == Role::Area || answers;
            let risk = if sends { Risk::Send } else { Risk::Unclear };
            let mut found = Found::new(risk, format!("press Return in {}, which can send it off", title(c)));
            // It does what one of the page's buttons does, and nothing says which.
            found.takes(any_of(app, buttons, view));
            if !told(&c.label) || c.in_page() && view.lacks(&view.controls) {
                found.risks.push(Risk::Unread);
            }
            found
        }
        None if app.kind == Kind::Messenger => {
            let risks = vec![Risk::Send, Risk::Unread];
            Found { risks, ..Found::new(Risk::Send, "press Return, which may send what is written") }
        }
        None => Found::new(Risk::Unread, "press Return, and nothing shows what that does"),
    }
}

/// Longer than this, a text is shortened in a question, so that it doesn't take the room of what else is there.
const LONG: usize = 200;
/// Said of one that was.
pub(crate) const SHORTENED: &str = "…” (shortened)";

/// The app's words, which can't end their own quotes.
pub fn quoted(s: &str) -> String {
    quoted_to(s, LONG)
}

/// The same with no more than this many of its characters.
pub(crate) fn quoted_to(s: &str, most: usize) -> String {
    let s = plainly(s);
    match s.char_indices().nth(most) {
        Some((at, _)) => format!("“{}{SHORTENED}", &s[..at]),
        None => format!("“{s}”"),
    }
}

/// What to call a control when asking about it.
pub(crate) fn title(c: &Control) -> String {
    let value = c.value.trim();
    match (blank(&c.label), value.is_empty() || value == c.label || c.role.writes()) {
        (true, true) => format!("a {} with no name", c.role.word()),
        (true, false) => format!("a {} that says {}", c.role.word(), quoted(value)),
        (false, true) => quoted(&c.label),
        (false, false) => format!("{}, {}", quoted(&c.label), quoted(value)),
    }
}

pub(crate) fn called(action: &Action) -> String {
    match action {
        Action::Menu(item) => quoted(&item.path.join(" > ")),
        Action::Keys(chord, _) => chord.to_string(),
        Action::Pick { option, .. } => quoted(&option.label),
        a => a.control().map_or(String::new(), title),
    }
}

/// Where an address leads, whatever else it says: `https://bank.example.com:x@evil.example.com/` leads to
/// evil.example.com, and so does `evil.example.com/?https://bank.example.com`.
fn host(address: &str) -> String {
    let clear = readable(address);
    let clear = clear.trim();
    let scheme = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    let rest = match clear.split_once(':') {
        // Browsers don't care how many slashes there are, or which.
        Some((s, rest)) if ["http", "https"].iter().any(|web| s.eq_ignore_ascii_case(web)) => {
            rest.trim_start_matches(['/', '\\'])
        }
        Some((s, rest)) if scheme(s) => rest.strip_prefix("//").unwrap_or(clear),
        _ => clear,
    };
    let host = rest.split(['/', '?', '#', '\\']).next().unwrap_or(rest);
    plainly(host.rsplit('@').next().unwrap_or(host).trim())
}
