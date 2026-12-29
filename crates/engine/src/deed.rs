//! What a step is as far as rules go, and what is said of it: which rule a yes would make, and why a no is one.

use serde_json::json;

use crate::done_on::places;
use crate::found::Found;
use crate::handing;
use crate::hands::{Action, App, Kind, Moment};
use crate::known::{LEAVES, ON_PAGE};
use crate::list::distinct;
use crate::names::file;
use crate::own::address;
use crate::phrases::RELOADS;
use crate::place::Site;
use crate::reach::{Thing, reach};
use crate::reason::signs_in;
use crate::risk::{Risk, opens};
use crate::rules::{Answer, By, LONGEST, Level, OFF, Rule, What, Where};
use crate::saving::save_button;
use crate::table::{Button, Deed, Need, Ruling, Table, sites};
use crate::text::named;
use crate::view::{Control, Role, View};

/// What is about to be done, and what the guard may go by.
#[derive(Debug)]
pub struct Case<'a> {
    /// The app.
    pub app: App,
    /// What will be done, with the control as the app shows it.
    pub action: Action,
    /// The window, as last read.
    pub view: &'a View,
    /// What was set there before, for whatever commits it, and what of that the window no longer shows.
    pub gone: &'a [crate::held::Held],
    /// Whether the agent itself calls it risky.
    pub marked: bool,
    /// Whether what it is done to was there before anything was done in the app for an agent.
    pub stood: bool,
    /// The time, for the clocks that a window shows.
    pub now: Moment,
}

/// What the person said themselves, by this name in the log.
pub(crate) const PERSON: &str = "person";

/// What a step does, where, and with which button.
pub(crate) fn deed(app: &App, action: &Action, view: &View, found: Option<&Found>) -> Deed {
    let harmless = match action {
        Action::Front => What::Front,
        // The cursor, or a list of options: nothing is any different afterwards.
        Action::Focus(_) | Action::Unfold(_) | Action::Fold(_) => What::See,
        _ => What::Change,
    };
    let on = distinct(handing::on(found, places(app, action, view)).iter().flat_map(|p| sites(app, p)));
    let mut to: Vec<Where> = found.iter().flat_map(|f| f.to.iter().cloned().map(leads)).collect();
    let given = found.and_then(|f| f.given.as_ref());
    let mut whats = found.map_or_else(|| vec![harmless], Found::whats);
    // The agent's mark adds to what it does, and so does that it is asked about all the same.
    if found.is_some_and(|f| matches!(f.risks[..], [Risk::Marked | Risk::Ruled])) {
        whats.push(harmless);
    }
    if starts(app, action, view) {
        whats.push(What::Front);
    }
    if let Action::Press(c) = action
        && found.is_some()
        && app.kind == Kind::Browser
        && !c.in_page()
        && given.is_none()
    {
        // The button beside an address goes there, whatever it is called.
        let own =
            view.around(c.id).iter().filter(|f| f.role.writes() && !f.in_page() && !ON_PAGE.names(&f.label));
        let typed = own.map(|f| f.value.trim()).filter(|v| !v.is_empty());
        to.extend(typed.map(|v| leads(Site::typed(v).unwrap_or(Site::Untold))));
    }
    if whats.contains(&What::Upload) && on.is_empty() {
        to.push(Where::Site(Site::Untold));
    }
    let habit = found.and_then(|f| f.habit.as_ref());
    let mut names = names(app, action, view);
    names.extend(given.map(|g| named(&g.button)).filter(|name| !name.is_empty() && !names.contains(name)));
    let signs_in = names.iter().any(|name| signs_in(name));
    // For a "never" its name is enough, also where nothing else can be kept.
    let itself = action.control().map(|c| &c.label).filter(|label| names[..] == [named(label)]);
    let itself = given.map(|g| &g.button).or(itself);
    let called = habit.and_then(|h| h.anyhow.iter().rev().find(|w| names.contains(&named(w)))).or(itself);
    Deed {
        app: app.key.clone(),
        sites: on,
        to,
        whats,
        unread: found.is_some_and(Found::unread),
        gives: given.is_some(),
        button: Button {
            name: called.cloned().unwrap_or_default(),
            names,
            exactly: habit
                .and_then(|h| h.exactly.as_ref())
                .map(|h| json!(h).to_string())
                .or_else(|| Some(given?.folder()?.1))
                .filter(|h| h.chars().count() <= LONGEST),
            anyhow: habit.filter(|h| !h.makes && !signs_in).map(|h| json!(h.anyhow).to_string()),
        },
    }
}

/// Whether it starts an app, which can be asked not to come in front and comes all the same: by itself, by a file that is
/// opened where files are kept, or by an address that is for one, of a link or typed. What isn't called like a file can be
/// a folder.
fn starts(app: &App, action: &Action, view: &View) -> bool {
    let files = app.kind == Kind::Files;
    let one = |c: &Control| file(&c.label);
    // Keys, menus and buttons open whatever is selected.
    let selected = || view.controls.iter().any(|c| (c.selected || view.focus == Some(c.id)) && one(c));
    let by_key = matches!(action, Action::Keys(chord, _) if chord.commands() || chord.key == "return");
    // A path says what it is, and anything else could be the new name of a file.
    let path = |f: &Control| f.value.contains(['/', '\\']) || address(&f.label);
    let typed = |f: &Control| match app.kind {
        _ if f.in_page() || !f.role.writes() || ON_PAGE.names(&f.label) => false,
        Kind::Browser => Site::for_an_app(&f.value),
        Kind::Files => path(f) && (file(&f.value) || Site::for_an_app(&f.value)),
        _ => false,
    };
    let stays = |c: &Control| LEAVES.names(&c.label) || RELOADS.names(&c.label);
    let beside = matches!(action, Action::Press(c) if c.role == Role::Button && !c.in_page() && !stays(c)
        && view.around(c.id).iter().any(typed));
    let opened = |thing: &Thing| match thing {
        Thing::Opened(c) => one(c) || c.selected && selected(),
        // Wherever the cursor is, Return opens what is selected.
        Thing::Hidden(_) | Thing::Sent(None, _) => by_key && selected(),
        Thing::Item(path) => path.iter().any(|p| opens(p)) && selected(),
        _ => thing.controls().iter().any(|c| c.role != Role::Row && opens(&c.label)) && selected(),
    };
    let to_an_app = |thing: &Thing| match thing {
        Thing::Address(c) | Thing::Sent(Some(c), _) if typed(c) => true,
        _ => thing.controls().iter().any(|c| c.leads == Some(Site::App)),
    };
    matches!(action, Action::Start(_))
        || beside
        || reach(app, action, view).iter().any(|thing| to_an_app(thing) || files && opened(thing))
}

/// Where an address leads, as far as rules go.
fn leads(site: Site) -> Where {
    if site == Site::Untold { Where::AnySite } else { Where::Site(site) }
}

/// What everything is called that a step uses: a button, an option and its list, a menu's item.
fn names(app: &App, action: &Action, view: &View) -> Vec<String> {
    let things = reach(app, action, view);
    let controls = things.iter().flat_map(Thing::controls).chain(action.control());
    let paths = || things.iter().filter_map(|t| if let Thing::Item(path) = t { Some(path) } else { None });
    let saves = paths().filter_map(|path| save_button(app, path, view));
    let items = paths().filter_map(|path| path.last());
    let all = controls.chain(saves).map(|c| &c.label).chain(items).map(|label| named(label));
    distinct(all.filter(|name| !name.is_empty()))
}

/// The rule that a yes makes: for a kind of step or a place, or for one button by its name and all around it.
pub(crate) fn yes_to(need: &Need, button: Option<(&str, &str)>) -> Rule {
    Rule {
        id: PERSON.to_owned(),
        answer: Answer::Allow,
        what: need.what,
        place: Some(need.spot.clone()),
        control: button.map(|b| b.0.to_owned()),
        exactly: button.map(|b| b.1.to_owned()),
        until: None,
        times: None,
    }
}

/// All that a question offers which a rule would answer.
pub(crate) const ONCE: Offer =
    Offer { always: None, for_job: None, never: None, each_time: Some("a rule allows it by now") };

/// The rules that a question can make.
#[derive(Clone, Default, Debug)]
pub(crate) struct Offer {
    pub(crate) always: Option<Rule>,
    pub(crate) for_job: Option<Rule>,
    pub(crate) never: Option<Rule>,
    /// Why it is asked each time, if there is no "always".
    pub(crate) each_time: Option<&'static str>,
}

/// What "always", "for this job" and "never" would say: of being in one place, or of one button there. Never of a whole
/// kind of step: it is by its words that we call it that, and a wrong word must not become a wide rule. One rule can't
/// say two things, so a step that needs two is asked each time, and so is what the agent itself calls risky and
/// whatever costs money or `confirms` something. `lacks`: why the question itself is none that a lasting yes can be given to.
pub(crate) fn offer(
    ruling: &Ruling,
    deed: &Deed,
    marked: bool,
    confirms: bool,
    lacks: Option<&'static str>,
) -> Offer {
    let Some(need) = ruling.open.first() else { return Offer::default() };
    let name = Some(&*deed.button.name).filter(|n| !named(n).is_empty() && n.chars().count() <= LONGEST);
    let button = |b: &Option<String>| Some(yes_to(need, Some((name?, b.as_ref()?))));
    let (always, for_job) = match need.what {
        None => (Some(yes_to(need, None)), Some(yes_to(need, None))),
        // Whatever is filled in. The other kinds are somebody else's too.
        Some(What::Unclear | What::Keep) => (button(&deed.button.exactly), button(&deed.button.anyhow)),
        Some(_) => (button(&deed.button.exactly), None),
    };
    // Its name is enough, whatever stands around it.
    let control = name.map(str::to_owned);
    let never = (need.what.is_none() || control.is_some()).then(|| Rule {
        answer: Answer::Never,
        control: control.filter(|_| need.what.is_some()),
        ..yes_to(need, None)
    });
    let pays = ruling.open.iter().any(|n| n.what == Some(What::Pay));
    // That a page keeps it, and that nobody knows what else it does, is one question about one button.
    let keeps = |n: &Need| n.spot == need.spot && matches!(n.what, Some(What::Keep | What::Unclear));
    let one = |n: &Need| n == need || need.what == Some(What::Keep) && keeps(n);
    let once = match &need.spot {
        _ if pays => Some("it is about money"),
        _ if marked => Some("the agent itself calls it risky"),
        _ if confirms => Some("what it confirms can be something else each time"),
        Where::Site(Site::Untold) | Where::AnySite => Some("it can't be told which website that is"),
        _ if !ruling.open.iter().all(one) => Some("it does more than one thing"),
        _ => None,
    };
    let each_time = once.or(match &need.spot {
        // Which page that isn't a website's can't be said in a rule that is kept.
        Where::Site(Site::Local | Site::Tools) => Some("the page is no website's"),
        // A rule with a port holds without encryption too, and then anyone on the way can be that website.
        Where::Site(Site::Host(h)) if ported(h) && !loopback(h) => {
            Some("a yes to this address would also hold without encryption")
        }
        _ => lacks.or(always.is_none().then_some("a rule can't say exactly what it is for")),
    });
    let told = !matches!(need.spot, Where::Site(Site::Local | Site::Tools | Site::Untold) | Where::AnySite);
    Offer {
        always: always.filter(|_| each_time.is_none()),
        for_job: for_job.filter(|_| once.is_none()),
        never: never.filter(|_| told && (pays || !marked)),
        each_time,
    }
}

/// Whether a website's name says its port. "[::1]" is a number with none.
fn ported(host: &str) -> bool {
    !host.ends_with(']') && host.contains(':')
}

/// Whether a website is on this computer, where nobody is on the way.
fn loopback(host: &str) -> bool {
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    let number = |name: &str| name.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| ip.is_loopback());
    // "127.example.com" is somebody's domain.
    name == "localhost" || name.ends_with(".localhost") || name == "[::1]" || number(name)
}

/// What the agent hears of a "never".
pub(crate) fn never(app: &App, ruling: &Ruling) -> No {
    let words = match ruling.open.first() {
        Some(Need { what: None, spot: Where::Site(site) }) => {
            format!("{site} isn't one of the websites this agent may use.")
        }
        Some(Need { what: None, spot: Where::AnySite }) => {
            "It can't be told which website that leads to, and this agent may use only some.".to_owned()
        }
        Some(Need { what: None, .. }) => format!("{app} isn't one of the apps this agent may use."),
        Some(Need { what: Some(What::Front), .. }) => {
            "This can bring an app in front, and the answer to “front” is never.".to_owned()
        }
        Some(Need { what: Some(what), .. }) => {
            format!("This agent may not do that here: the answer to “{}” is never.", what.word())
        }
        None => OFF.to_owned(),
    };
    No { why: format!("{words} Don't look for another way."), by: ruling.by.clone() }
}

/// What holds whatever the rules say of an app.
pub(crate) fn barred(table: &Table, app: &App) -> Option<No> {
    if table.caller().level() == Level::Off {
        Some(No::new(OFF, "off"))
    } else if matches!(app.kind, Kind::Unknown | Kind::OffLimits) {
        Some(No::new(format!("{app} is off limits to agents."), "always/off_limits"))
    } else {
        None
    }
}

/// Why something isn't done, whoever says yes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct No {
    /// For the agent.
    pub why: String,
    /// The rules that say so.
    pub by: Vec<By>,
}

impl No {
    pub(crate) fn new(why: impl Into<String>, by: &str) -> No {
        No { why: why.into(), by: vec![By::here(by)] }
    }
}
