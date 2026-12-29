//! What goes along with a step: what is filled in, ticked, chosen and selected, whom and what else its window
//! names, the sums of money, and how much of it couldn't be told.

use std::collections::HashSet;

use crate::deeds::acts;
use crate::found::Found;
use crate::handing;
use crate::hands::{Action, App, Kind};
use crate::letters::{readable, spaced};
use crate::list::{List, distinct};
use crate::money::amounts;
use crate::names::{self, answers};
use crate::place::Site;
use crate::price::owing;
use crate::reach::{Thing, reach};
use crate::risk::{Risk, blank, quoted, quoted_to, title};
use crate::says::{self, scope};
use crate::set::in_list;
use crate::text::plainly;
use crate::view::{Control, Id, Role, Tick, View};

/// How many controls a window has at most when it is about one thing.
pub(crate) const SMALL: usize = 40;
/// How many sums of money are told, of each sort.
const MANY: usize = 12;
/// How far from it something stands that is probably about it.
pub(crate) const NEAR: usize = 5;

/// Fields that say who gets something, or where it goes.
pub(crate) static WHOM: List = List::new(
    "\
    to, cc, bcc, recipient, recipients, payee, beneficiary, account, account number, iban, send to, transfer to, pay to, \
    share with, invite, attendees, guests, participants, people, members, an, empfänger, konto, kontonummer, teilnehmer, \
    à, destinataire, destinataires, bénéficiaire, compte, para, destinatario, destinatarios, cuenta, destinatário, \
    destinatários, conta, destinatari, conto, aan, ontvanger, ontvangers, rekening, till, mottagare, til, modtager, \
    mottaker, do, odbiorca, konto odbiorcy, kime, alıcı, кому, получатель, счёт, счет, إلى, المستلم, אל, 收件人, 收款人, 宛先, \
    받는 사람, 수신자",
);
/// What stands around in windows and is nobody's name.
static AROUND_IT: List = List::new(
    "\
    inbox, sent, drafts, archive, outbox, junk, spam, starred, snoozed, home, menu, file, tools, notifications, account, \
    profile, photos, videos, music, calendar, contacts, today, tomorrow, format, insert, emoji, attach, camera, microphone",
);

/// What a person has to know of a step beside its name.
#[derive(Default)]
pub(crate) struct Draft {
    /// The heading it stands under: what is bought by "Add to cart".
    pub(crate) under: Option<String>,
    /// Sums of money: those of the step first, then the nearest.
    pub(crate) sums: Vec<String>,
    /// Who gets it: every one, by the fields that say so.
    pub(crate) whom: Vec<String>,
    /// What else has the look of a name, an address or a file there, and may go along.
    pub(crate) names: Vec<String>,
    /// What is filled in, ticked, chosen and selected.
    pub(crate) set: Vec<Control>,
    /// How many things there are in a large window that this doesn't tell.
    pub(crate) untold: usize,
    /// Whether something beside it couldn't be read.
    pub(crate) unread: bool,
    /// The fields whose text nobody may read: passwords.
    pub(crate) secrets: Vec<String>,
}

impl Draft {
    pub(crate) fn of(app: &App, action: &Action, view: &View, around: &[Control], found: &Found) -> Draft {
        // In the system's window for files little says what a step does, and nothing on the page behind it.
        let files = handing::window(app, action, view, found);
        let secrets = around.iter().filter(|c| c.secure && files.is_none()).map(|c| quoted(&c.label));
        let mut draft = Draft { secrets: secrets.collect(), ..Draft::default() };
        let mut sums = Sums::default();
        // What it is done to and what goes along has its sums told, also where the rest of it is shortened.
        let things = reach(app, action, view);
        let on: Vec<&Control> = things.iter().flat_map(Thing::controls).chain(action.control()).collect();
        // What something costs that is only looked at isn't what this costs.
        if !found.sale {
            sums.add(&found.title);
        }
        // Going somewhere or opening a file isn't about the window.
        if matches!(found.risks[..], [Risk::Go | Risk::Open] | [Risk::Open, Risk::Install]) {
            return Draft { sums: sums.told(), ..Draft::default() };
        }
        // What is selected behind a dialog is what the dialog is about.
        let behind = selected_behind(view, around);
        // What keys come to is named by what they press, and the control they land on goes along.
        let keys = matches!(action, Action::Keys(..));
        let subject = action.control().filter(|_| !keys).map(|c| c.id);
        let shown: Vec<&Site> = around.iter().flat_map(|c| c.place.sites()).collect();
        let here =
            |c: &Control| !c.in_page() && Site::typed(c.value.trim()).is_some_and(|s| shown.contains(&&s));
        // The browser's own tab is called like the window it is in, and one in another window has nothing to do with it.
        let window = says::title(app, action, view);
        // A menu or a dialog that stands beside the windows can be about any of them.
        let with = |c: &Control| {
            let has = |all: &[Control], id| all.iter().any(|o| o.id == id);
            let beside = |all: &[Control]| all[0].role != Role::Window || all[0].in_page();
            let window = |id| view.controls.chunk_by(|_, next| next.depth > 0).find(|all| has(all, id));
            let one = |on: &&Control| window(on.id).is_none_or(|all| beside(all) || has(all, c.id));
            on.is_empty() || on.iter().any(one)
        };
        let said = |c: &Control| {
            c.role == Role::Tab && !c.in_page() && (window.contains(&plainly(&c.label)) || !with(c))
        };
        let along_it: Vec<&Control> = around
            .iter()
            .chain(behind)
            .filter(|c| Some(c.id) != subject && along(c).is_some())
            .filter(|c| files.is_none_or(|w| w.chosen(c, view)))
            // Where it is, is told by the website already.
            .filter(|c| !(app.kind == Kind::Browser && (c.role.writes() && here(c) || said(c))))
            .collect();
        let itself = on.iter().copied().filter(|c| !keys || !c.role.writes());
        for c in itself.chain(along_it.iter().copied()).filter(|c| !c.secure && !found.sale) {
            sums.of(c);
        }
        let at = action.control().and_then(|on| around.iter().position(|c| c.id == on.id));
        let at = at.unwrap_or(around.len());
        let reaches = found.reaches();
        if !found.sale && files.is_none() {
            let sends = found.risks.iter().any(|r| matches!(r, Risk::Send | Risk::Share));
            owing(around, at, sends).into_iter().for_each(|i| sums.at(around, i));
        }
        if found.risks.contains(&Risk::Pay) {
            let mut nearest: Vec<_> = around.iter().enumerate().collect();
            nearest.sort_by_key(|(i, _)| i.abs_diff(at));
            nearest.retain(|(_, c)| !c.role.writes() && !c.secure);
            // In a list a price can be of one of many things for sale. It counts where nothing else says how much.
            let (rows, others): (Vec<_>, Vec<_>) =
                nearest.into_iter().partition(|(_, c)| c.role == Role::Row);
            others.iter().for_each(|(i, _)| sums.at(around, *i));
            if sums.0.is_empty() {
                rows.iter().for_each(|(_, c)| sums.of(c));
            }
        }
        for c in along_it {
            if reaches && c.role.writes() && whom(&c.label) {
                draft.whom.extend(people(&c.value));
            } else {
                draft.set.push(c.clone());
            }
        }
        let small = around.len() <= SMALL;
        let mut once = HashSet::new();
        let inside = subject.map_or(&[][..], |id| view.dialog(id).unwrap_or(around));
        let before = inside.iter().take_while(|c| Some(c.id) != subject);
        let heading =
            before.filter(|c| c.role == Role::Heading && !blank(c.words())).last().map(Control::words);
        // It is told once.
        draft.under = heading
            .filter(|t| amounts(t).is_empty() && !found.says.iter().any(|s| s == t) && once.insert(*t))
            .map(quoted);
        let texts = |c: &&Control| !c.role.writes() && Some(c.id) != subject && !c.secure;
        let texts = around.iter().enumerate().filter(|(_, c)| files.is_none() && texts(c) && c.of.is_none());
        for (i, c) in texts {
            // "To", and then whom, as two texts or as one.
            let before = i.checked_sub(1).and_then(|b| around.get(b)).filter(|b| !b.role.acts());
            if reaches && !c.role.acts() {
                let (field, one) = c.words().split_once(':').unwrap_or(("", ""));
                let named = before.is_some_and(|b| WHOM.names(b.words()));
                let one = if WHOM.names(field) { one } else { c.words() };
                if (named || WHOM.names(field)) && !blank(one) {
                    draft.whom.push(one.trim().to_owned());
                    continue;
                }
            }
            for text in names(c) {
                let known = text == app.name || c.role == Role::Page || found.says.iter().any(|t| t == text);
                if known || found.title.contains(&quoted(text)) || !once.insert(text) {
                    continue;
                }
                // A link that leads on takes nothing along.
                let leads = c.role == Role::Link && c.website().is_some();
                if carries(text) && !leads
                    || reaches && (a_name(text, i.abs_diff(at) <= NEAR) || small && labelled(c))
                {
                    draft.names.push(text.to_owned());
                } else if !small {
                    draft.untold += 1;
                }
            }
        }
        // Around each by itself: a key has its window around it, and a click the dialog.
        draft.unread = on.iter().any(|c| {
            let around = scope(app, view, Some(c));
            [true, false].iter().any(|picture| nameless(around, c.id, false, *picture))
        });
        Draft { sums: sums.told(), ..draft }
    }
}

/// What is selected in a list in the window behind these.
pub(crate) fn selected_behind<'v>(view: &'v View, these: &[Control]) -> impl Iterator<Item = &'v Control> {
    view.controls.iter().filter(|c| c.selected && in_list(c) && !these.contains(c))
}

/// Whether a field of this name says who gets it.
fn whom(field: &str) -> bool {
    WHOM.has(&spaced(&readable(field)))
}

/// Everyone in a field, each once.
fn people(value: &str) -> Vec<String> {
    let all = value.split([',', ';', '\n', '，', '、']).map(str::trim).filter(|one| !blank(one));
    distinct(all.map(str::to_owned))
}

/// Whether it has the look of somebody's name: capitals, and nothing that buttons are called. One word alone only close
/// by. It costs some words in a question where it is wrong.
fn a_name(text: &str, near: bool) -> bool {
    let words = spaced(&readable(text));
    let capital =
        |w: &str| w.starts_with(|c: char| c.is_uppercase() || c.is_alphabetic() && !c.is_lowercase());
    let count = text.split_whitespace().count();
    (count > 1 || near)
        && count < 5
        && text.split_whitespace().all(capital)
        && !names::everywhere(text)
        && !AROUND_IT.is(&words)
        && !WHOM.names(text)
        && names::worded(text).is_empty()
        && !acts(text)
}

/// Whether it is a text such as "Attachment: salaries 2026", which says of a thing what it is. A sum is told already.
fn labelled(c: &Control) -> bool {
    let words = c.words();
    let both = words.split_once(": ").is_some_and(|(what, is)| !blank(what) && !blank(is));
    both && !c.role.acts() && amounts(words).is_empty()
}

/// Sums of money, each once.
#[derive(Default)]
struct Sums(Vec<String>);

impl Sums {
    fn of(&mut self, c: &Control) {
        [&c.label, &c.value].into_iter().for_each(|t| self.add(t));
    }

    /// The sums of one of these, and what a single one is for: the words beside it, or before it.
    fn at(&mut self, around: &[Control], i: usize) {
        let c = &around[i];
        let [sum] = &amounts(c.words())[..] else { return self.of(c) };
        let before = around[..i].last().filter(|o| !o.role.writes() && !o.secure).map_or("", Control::words);
        let says = |t: &&str| t.contains(char::is_alphabetic) && amounts(t).is_empty();
        let is_for = [c.words().replace(sum.as_str(), "").trim(), before]
            .into_iter()
            .find(says)
            .map(|t| format!(" ({})", quoted_to(t.trim_end_matches([':', ',', ' ']), 50)));
        self.one(sum, &is_for.unwrap_or_default());
    }

    fn add(&mut self, text: &str) {
        amounts(text).iter().for_each(|sum| self.one(sum, ""));
    }

    /// One more than are told says that there are more.
    fn one(&mut self, sum: &str, is_for: &str) {
        if self.0.len() <= MANY && !self.0.iter().any(|s| s.split(" (").next() == Some(sum)) {
            self.0.push(format!("{sum}{is_for}"));
        }
    }

    fn told(mut self) -> Vec<String> {
        if self.0.len() > MANY {
            self.0.truncate(MANY);
            self.0.push("and more sums".to_owned());
        }
        self.0
    }
}

/// What stands on a control that says who or what is there. Nothing if [`along`] tells it, or if every window
/// has it.
pub(crate) fn names(c: &Control) -> Vec<&str> {
    let all = match c.role {
        // The question has the window's title already.
        Role::Window | Role::Dialog | Role::Tab | Role::Disclosure => return Vec::new(),
        Role::Button | Role::Link if !other(c) => return Vec::new(),
        role if role.acts() && !matches!(role, Role::Button | Role::Link | Role::Image | Role::Row) => {
            return Vec::new();
        }
        _ if along(c).is_some() => return Vec::new(),
        _ => [c.label.as_str(), c.value.as_str()],
    };
    all.into_iter().filter(|t| !blank(t)).collect()
}

/// Whether it is a button or the like whose name isn't one that buttons have everywhere.
pub(crate) fn other(c: &Control) -> bool {
    matches!(c.role, Role::Button | Role::Link)
        && !blank(&c.label)
        && !names::known(&c.label)
        && answers(&c.label).is_none()
        && !names::agrees(&c.label)
}

/// Whether a name is one of somebody or something that goes along: an address or a file.
pub(crate) fn carries(label: &str) -> bool {
    label.contains('@') || names::file(label)
}

/// Whether something without a name stands near it, or anywhere there, that a person could read: a picture, or a text or
/// a box that isn't off. A platform tells no empty text, so what it says couldn't be read.
pub(crate) fn nameless(around: &[Control], it: Id, anywhere: bool, picture: bool) -> bool {
    let Some(at) = around.iter().position(|c| c.id == it) else { return false };
    let near =
        if anywhere { around } else { &around[at.saturating_sub(NEAR)..around.len().min(at + NEAR + 1)] };
    near.iter().any(|c| c.id != it && unreadable(c, picture))
}

/// Whether this is one of those.
pub(crate) fn unreadable(c: &Control, picture: bool) -> bool {
    let says = match c.role {
        Role::Image => picture,
        Role::Text | Role::Heading => !picture,
        _ => !picture && matches!(c.tick, Some(Tick::On | Tick::Mixed)),
    };
    says && blank(&c.label) && blank(&c.value)
}

/// What a control says that goes along with a step: what is chosen, filled in or ticked.
pub(crate) fn along(c: &Control) -> Option<String> {
    along_to(c, usize::MAX)
}

/// The same, with at most this much of a text.
pub(crate) fn along_to(c: &Control, most: usize) -> Option<String> {
    let quoted = |s: &str| quoted_to(s, most);
    let name = if blank(&c.label) && blank(&c.value) {
        title(c)
    } else {
        quoted(if c.label.trim().is_empty() { &c.value } else { &c.label })
    };
    let more = !c.value.trim().is_empty() && !c.label.trim().is_empty() && c.value != c.label;
    let whole = || if more { format!("{name}: {}", quoted(&c.value)) } else { name.clone() };
    if c.secure {
        None
    } else if c.selected && c.of.is_none() {
        Some(whole())
    } else if c.tick == Some(Tick::Mixed) {
        Some(format!("{name} partly on"))
    } else if c.tick.is_some_and(|t| t == Tick::On || c.role != Role::Radio) {
        Some(name + c.state())
    } else {
        let lists = c.role == Role::Popup || c.role.unfolds() && c.value != c.label;
        let set = c.role.writes() || c.role.counts() || lists;
        (set && !c.value.trim().is_empty()).then(whole)
    }
}
