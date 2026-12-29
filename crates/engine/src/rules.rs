//! What a rule is. `table` says how they combine, and `wire` how they arrive.

use std::sync::LazyLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::place::Site;
use crate::table::Button;
use crate::text::named;

/// What a rule answers, the stricter one greater.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Answer {
    /// It is done.
    Allow,
    /// The person is asked.
    Ask,
    /// It isn't done, whoever says yes.
    Never,
}

/// What a step does.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[allow(missing_docs)]
pub enum What {
    See,
    Change,
    Send,
    Delete,
    Pay,
    Publish,
    Install,
    Share,
    Upload,
    SignIn,
    Front,
    /// Keep on a website what was filled in, for whoever sees it there.
    Keep,
    /// It can't be told.
    Unclear,
}

/// Every one, and its word.
pub const WHATS: [(What, &str); 13] = [
    (What::See, "see"),
    (What::Change, "change"),
    (What::Send, "send"),
    (What::Delete, "delete"),
    (What::Pay, "pay"),
    (What::Publish, "publish"),
    (What::Install, "install"),
    (What::Share, "share"),
    (What::Upload, "upload"),
    (What::SignIn, "sign_in"),
    (What::Front, "front"),
    (What::Keep, "keep"),
    (What::Unclear, "unclear"),
];

impl What {
    /// The word a rule has for it.
    pub fn word(self) -> &'static str {
        WHATS.iter().find(|(w, _)| *w == self).map_or("", |(_, word)| word)
    }
}

/// The longest text about a button in a rule, in characters. It is never cut: a part of it could be another's too.
pub(crate) const LONGEST: usize = 1000;

/// Where a rule holds.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Where {
    /// This app, by the system's name for it.
    App(String),
    /// Every app without a rule of its own.
    AnyApp,
    /// This website. A "never" or "ask" without a port holds on every port, and without encryption too.
    Site(Site),
    /// Those under this host, and not the host itself. Ports are as for one website.
    Under(String),
    /// Every website without a rule of its own, and one that can't be told.
    AnySite,
}

impl Where {
    /// Whether it means this place in particular.
    pub(crate) fn names(&self, spot: &Where) -> bool {
        match (self, spot) {
            (Where::Under(base), Where::Site(Site::Host(host))) => {
                host.strip_suffix(base.as_str()).is_some_and(|rest| rest.ends_with('.'))
            }
            // Some systems don't care about capitals in it, and none has two that differ in nothing else.
            (Where::App(one), Where::App(other)) => one.to_lowercase() == other.to_lowercase(),
            _ => self == spot,
        }
    }

    /// Whether it means this website on its usual port, and this is another port.
    pub(crate) fn on_port(&self, spot: &Where) -> bool {
        let Where::Site(Site::Host(host)) = spot else { return false };
        let bare = host.rsplit_once(':').filter(|(_, port)| !port.ends_with(']'));
        bare.is_some_and(|(name, _)| self.names(&Where::Site(Site::Host(name.to_owned()))))
    }

    /// Whether it means a website, and which one this is can't be told.
    pub(crate) fn may_be(&self, spot: &Where) -> bool {
        let untold = matches!(spot, Where::Site(site) if !matches!(site, Site::Host(_)));
        untold && matches!(self, Where::Site(_) | Where::Under(_))
    }

    /// Whether it means every place of this sort.
    pub(crate) fn is_any(&self, spot: &Where) -> bool {
        matches!(
            (self, spot),
            (Where::AnyApp, Where::App(_)) | (Where::AnySite, Where::Site(_) | Where::AnySite)
        )
    }
}

/// One line of the table.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rule {
    /// Names it, for the log.
    pub id: String,
    /// What it says.
    pub answer: Answer,
    /// About what. Without it, about the place itself.
    pub what: Option<What>,
    /// Where. Without it, everywhere.
    pub place: Option<Where>,
    /// One button, by its name.
    pub control: Option<String>,
    /// All that was filled in, chosen and selected around it. To allow a button takes it.
    pub exactly: Option<String>,
    /// When it ends, in seconds since 1970.
    pub until: Option<u64>,
    /// How often it still counts.
    pub times: Option<u64>,
}

/// Where a rule is from.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum From {
    /// The layer in this place of those that the caller has.
    Layer(usize),
    /// What the person said always to, as it was sent.
    Kept,
    /// This computer: a layer of its own, a level, what always holds, and what the person said here.
    Here,
}

/// A rule that let something through or stopped it. By its id alone, one of this computer's own could be taken for one
/// that was sent.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[allow(missing_docs)]
pub struct By {
    pub from: From,
    pub id: String,
}

impl By {
    pub(crate) fn here(id: &str) -> By {
        By { from: From::Here, id: id.to_owned() }
    }
}

/// How much an agent may do where no rule says otherwise. Each is a table of its own.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub enum Level {
    /// Nothing.
    Off,
    /// What is known to be harmless, in apps and on websites that were allowed. The person is asked about the rest.
    #[default]
    Ask,
    /// Everything but signing in.
    Full,
}

static READY: LazyLock<[Vec<Rule>; 3]> = LazyLock::new(|| {
    use Answer::{Allow, Ask, Never};
    let rule = |level: &str, name: &str, answer, what, place| Rule {
        id: format!("{level}/{name}"),
        answer,
        what,
        place,
        control: None,
        exactly: None,
        until: None,
        times: None,
    };
    let table = |level: &str, apps, sites, other| {
        let mut rules = vec![
            rule(level, "new_app", apps, None, Some(Where::AnyApp)),
            rule(level, "new_website", sites, None, Some(Where::AnySite)),
        ];
        rules.extend(WHATS.iter().map(|&(what, word)| {
            let answer = match what {
                What::See | What::Change | What::Front => Allow,
                What::SignIn => Ask,
                _ => other,
            };
            rule(level, word, answer, Some(what), None)
        }));
        rules
    };
    [table("off", Never, Never, Never), table("ask", Ask, Ask, Ask), table("full", Allow, Allow, Allow)]
});

impl Level {
    /// Its rules.
    pub fn rules(self) -> &'static [Rule] {
        &READY[self as usize]
    }
}

/// One of those who have a say: the computer, the agent's role, a role above it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Layer {
    /// What it is called, for the log.
    pub name: String,
    /// What holds where its rules say nothing.
    pub level: Level,
    /// What it says otherwise.
    pub rules: Vec<Rule>,
}

/// By what one that asks is told from the others. Of different kinds, so that none can be taken for another.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Whose {
    /// An agent, by its machine and its own name there, which the client that starts it vouches for.
    Agent(String, String),
    /// A program, by its connection.
    Connection(u64),
}

/// Who is asking, and by which rules, as the server found out. Nothing an agent or a window says ends up here.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Caller {
    /// For the person to read. The agent chose it, so it proves nothing.
    pub name: String,
    /// Which one it is, if that can be told: the same from one job to the next.
    pub agent: Option<Whose>,
    /// What it is doing, if that can be told: "for this job" counts for as long as this is the same.
    pub job: Option<String>,
    /// Whether the job is a program's connection, since nobody says when its job ends. A yes for it ends with the
    /// connection, and [`AT_MOST`] after it was given.
    pub until_closed: bool,
    /// All who have a say. The strictest counts.
    pub layers: Vec<Layer>,
    /// This computer's own, beside those that were sent with the call.
    pub own: Vec<Layer>,
    /// What the person said always to. Each turns an "ask" into an "allow".
    pub kept: Vec<Rule>,
}

impl Default for Caller {
    fn default() -> Caller {
        Caller::at(Level::Ask)
    }
}

impl Caller {
    /// Somebody of whom only this is known.
    pub fn at(level: Level) -> Caller {
        let layer = Layer { name: "this computer".into(), level, rules: Vec::new() };
        let name = String::new();
        Caller {
            name,
            agent: None,
            job: None,
            until_closed: false,
            layers: vec![layer],
            own: Vec::new(),
            kept: Vec::new(),
        }
    }
}

impl Caller {
    /// The strictest of its levels. Where nobody has a say, it may do nothing.
    pub fn level(&self) -> Level {
        self.layers.iter().chain(&self.own).map(|l| l.level).min().unwrap_or(Level::Off)
    }
}

/// What an agent hears that may do nothing.
pub(crate) const OFF: &str = "Agents may not use apps on this computer.";

/// How long a yes holds at most that was given to a program until it closes, in seconds: 12 hours.
pub const AT_MOST: u64 = 12 * 60 * 60;

/// The date, if the computer's clock can't be right.
pub(crate) const NO_DATE: u64 = u64::MAX;
/// The start of 2026, before which nobody ran this.
const EARLIEST: u64 = 1_767_225_600;

impl Rule {
    /// Whether it is for this button, or for no button in particular. A name alone is enough to ask or to say never,
    /// and not to allow it: whatever is filled in would be allowed as well.
    pub(crate) fn presses(&self, button: &Button) -> bool {
        let Some(control) = &self.control else { return true };
        let around = match &self.exactly {
            Some(all) => [&button.exactly, &button.anyhow].into_iter().flatten().any(|b| b == all),
            None => self.answer != Answer::Allow,
        };
        around && button.names.contains(&named(control))
    }

    /// Whether it hasn't ended. Without a date nothing is allowed until some time, and nothing else ends.
    pub(crate) fn counts_at(&self, date: u64) -> bool {
        self.until.is_none_or(|end| date < end || date == NO_DATE && self.answer != Answer::Allow)
    }
}

/// The date by the computer's clock, in seconds since 1970, or [`NO_DATE`].
#[allow(clippy::disallowed_methods)] // The hands have no other clock that knows the date; a test gives its own.
pub fn today() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d: Duration| d.as_secs());
    if since < EARLIEST { NO_DATE } else { since }
}
