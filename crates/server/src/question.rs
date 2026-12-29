//! Questions to the person, in our words: in our own window, or through the client to where the agent's chat is.
//!
//! What is sent there and what counts as a yes is in the crate `asking`, and told in `docs/questions.md`.

use std::cell::Cell;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use asking::{Answer, Button, Chat, Rule, Why, Word, flat};
use engine::guard::{Ask, FOR_FILES, Question, Said};
use engine::hands::App;
use engine::place::Site;
use engine::risk::Risk;
use engine::rules::{Caller, Level, Where};

use crate::host::Window;
use crate::phones::{Held, Place};
use crate::who::Calls;

pub use asking::IN_CHAT;

/// No answer in this time, in our own window, is a no. It doesn't run while the person's focus is in the window,
pub const PATIENCE: Duration = Duration::from_secs(60);
/// and this many times that is the most in all.
pub const LONGEST: u32 = 5;
/// Why a client that speaks for the person isn't asked in its chat.
pub(crate) const TOO_LONG: &str = "the question is too long for a chat";
/// The most of one step that our own window shows.
const SHOWN: usize = 1000;

/// What a question is headed by.
pub fn heading(question: &Question) -> String {
    format!("An agent wants to do this in {}:", flat(&question.app))
}

/// Why it is asked, if something in it was recognised. Else the step says all there is to say.
fn reason(question: &Question) -> Option<String> {
    let risk = Some(question.risk.to_string()).filter(|_| question.risk != Risk::Unclear);
    risk.or(question.hint.map(str::to_owned)).map(|words| format!("It {words}."))
}

/// What would be done, as a sentence of its own, and what goes along with it, where these yeses can be given.
fn step(question: &Question, longer: bool, always: bool) -> (String, String) {
    let (what, first) = (&question.told(longer, always), &question.first);
    let (deed, along) = what.strip_prefix(&**first).map_or((&**what, ""), |along| (first, along));
    let mut rest = flat(deed).chars().collect::<Vec<_>>().into_iter();
    let deed = rest.next().map_or(String::new(), |first| first.to_uppercase().chain(rest).collect());
    (deed, flat(along.trim_start_matches(['.', ' '])))
}

/// What it says below that, line by line: the deed, why it is asked, what goes along, and [`longer`] if the window has it.
pub fn words(question: &Question, has_longer: bool) -> String {
    lines(question, "Asked by", has_longer).join("\n")
}

/// These lines, the agent's name after `by`.
pub(crate) fn lines(question: &Question, by: &str, has_longer: bool) -> Vec<String> {
    let Question { window, caller, .. } = question;
    let (deed, along) = step(question, has_longer, false);
    let mut room = SHOWN;
    let mut fits = |text: &str| {
        let more = text.chars().count().saturating_sub(room);
        let some: String = text.chars().take(room).collect();
        room = room.saturating_sub(text.chars().count());
        if more > 0 { format!("{some}… and {more} more characters") } else { some }
    };
    let deed = fits(&deed);
    let along = Some(fits(&along)).filter(|t| !t.is_empty());
    let mut lines: Vec<String> = [Some(deed), reason(question), along].into_iter().flatten().collect();
    lines.extend((!window.is_empty()).then(|| format!("Window: {}", flat(window))));
    lines.extend((!caller.is_empty()).then(|| format!("{by}: {}", flat(caller))));
    lines.extend(longer(question).filter(|_| has_longer).map(|(_, words)| words.to_owned()));
    lines
}

/// The button for a yes that holds longer, with what the window says of it. Nothing if the window has only the two others:
/// "Don't allow", which Return and Escape press, and "Allow once". It answers [`Said::Job`].
pub fn longer(question: &Question) -> Option<(&'static str, &'static str)> {
    question.for_job.as_ref()?;
    Some(if question.until_closed {
        let words =
            "“Allow until it closes” ends when the program that asks closes, and after at most 12 hours.";
        ("Allow until it closes", words)
    } else {
        ("Allow for this job", "“Allow for this job” ends when the agent's job does.")
    })
}

/// The whole question on one line, for a chat. Nothing if it doesn't fit there.
fn line(question: &Question) -> Option<asking::Question> {
    let window = flat(&question.window).replace(['“', '”'], "\"");
    let place = if window.is_empty() { String::new() } else { format!(", in the window “{window}”") };
    let (deed, rest) = step(question, true, true);
    // What is said of a rule is nothing that is agreed to, and gives way too.
    let short = rest.trim_end_matches(FOR_FILES.trim_start_matches(". ")).trim_end_matches(". ").to_owned();
    let along = |t: String| Some(t).filter(|t| !t.is_empty()).map(|t| format!("{t}."));
    let line = |why: Option<String>, more: Option<String>| {
        let line = [Some(heading(question)), Some(format!("{deed}{place}.")), why, more];
        line.into_iter().flatten().collect::<Vec<_>>().join(" ")
    };
    let new = |line: &str| asking::Question::new(line, &question.app);
    // Why there is no "Always" gives way to all that is agreed to.
    let whole = line(reason(question), along(rest.clone()));
    let why = question.each_time.and_then(|why| new(&format!("{whole} No “Always”: {why}.")));
    let mut asked = why.or_else(|| new(&whole));
    if question.risk == Risk::Upload {
        // That it gives a website a file it says already, and a path can need the room.
        asked = asked.or_else(|| new(&line(None, along(rest)))).or_else(|| new(&line(None, along(short))));
    }
    let mut asked = asked?;
    if question.for_job.is_some() {
        asked = asked.for_the_job();
    }
    Some(match rule(question) {
        Some(rule) if question.always.is_some() => asked.for_good(rule),
        Some(rule) => asked.never(rule),
        None => asked,
    })
}

/// The rule that "always" and "never" to this make.
fn rule(question: &Question) -> Option<Rule> {
    let made = question.always.as_ref().or(question.never.as_ref())?;
    let place = match made.place.as_ref()? {
        Where::App(id) => asking::Place::App(id.clone(), question.app.clone()),
        Where::Site(Site::Host(host)) => asking::Place::Site(host.clone()),
        _ => return None,
    };
    let button = made.control.clone().map(|control| Button { control, exactly: made.exactly.clone() });
    Some(match made.what {
        Some(what) => Rule::Both(what.word().to_owned(), place, button),
        None => Rule::Place(place),
    })
}

/// The platform's window, which no longer counts once the time is up, and what tells the client that it asks for so long.
pub(crate) struct OwnWindow<'a> {
    window: &'a dyn Window,
    most: Duration,
    tells: &'a (dyn Fn(Duration) + Sync),
    place: &'a Place,
    /// From its question until the step is done or not, so that nobody else's comes in between.
    held: Mutex<Option<Held<'a>>>,
}

impl<'a> OwnWindow<'a> {
    pub(crate) fn new(
        window: &'a dyn Window,
        most: Duration,
        tells: &'a (dyn Fn(Duration) + Sync),
        place: &'a Place,
    ) -> Self {
        OwnWindow { window, most, tells, place, held: Mutex::default() }
    }

    /// Whether the question that comes now, for a phone or for the window alone, may be asked. A place that this has already
    /// is kept: once somebody else has it, the yes to the question before would be for nothing.
    pub(crate) fn holds(&self, phone: bool) -> bool {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if held.as_ref().is_none_or(|held| phone && !held.phone) {
            // The old one goes first, or it would be in the way.
            *held = None;
            *held = if phone { self.place.phone() } else { self.place.window() };
        }
        held.is_some()
    }
}

impl Ask for OwnWindow<'_> {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        if !self.holds(false) {
            return Said::Busy;
        }
        (self.tells)(self.most);
        // That nobody saw it is true also once the time is up.
        let late =
            |said| if matches!(said, Said::Nobody | Said::Unanswered(_)) { said } else { Said::Nothing };
        in_time(self.window, self.most, over, |over| self.window.ask(question, over)).unwrap_or_else(late)
    }

    fn allows(&self, app: &App, level: Level, over: &dyn Fn() -> bool) -> Result<bool, String> {
        self.window.allows(app, level, over)
    }

    fn settled(&self) {
        *self.held.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

/// Asks in this window. An error is what came once the time was up: this long after the person's focus was last in
/// it, or after the start, and [`LONGEST`] times that in all.
pub(crate) fn in_time<T>(
    window: &dyn Window,
    most: Duration,
    over: &dyn Fn() -> bool,
    ask: impl FnOnce(&dyn Fn() -> bool) -> T,
) -> Result<T, T> {
    let began = Instant::now();
    let since = Cell::new(began);
    let late = || {
        let late = since.get().elapsed() >= most || began.elapsed() >= most * LONGEST;
        if !late && window.reached() {
            since.set(Instant::now());
        }
        late
    };
    let said = ask(&|| over() || late());
    if late() { Err(said) } else { Ok(said) }
}

/// Asks where the agent's chat is, or in our own window what can't be asked there.
pub(crate) struct Through<'a> {
    pub(crate) chat: &'a Chat<'a, Calls>,
    pub(crate) in_chat: Duration,
    pub(crate) window: OwnWindow<'a>,
    /// What came with their last answer.
    pub(crate) newest: Mutex<Option<Caller>>,
}

impl Ask for Through<'_> {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        let Some(line) = line(question) else { return self.window.ask(question, over) };
        let answer = self.chat.ask(&line, self.in_chat, over);
        if let Some(calls) = self.chat.newest() {
            // Who doesn't speak for the person any more brings neither their answer nor their rules.
            if !calls.known.speaks_for_person {
                return Said::Unanswered(Why::Nobody.words());
            }
            *self.newest.lock().unwrap_or_else(PoisonError::into_inner) = Some(calls.known.caller);
        }
        match answer {
            Answer::Yes(Word::Once) => Said::Once,
            Answer::Yes(Word::Job) => Said::Job,
            Answer::Yes(Word::Always) => Said::Always,
            Answer::No => Said::No,
            Answer::Unanswered(why) => Said::Unanswered(why.words()),
        }
    }

    fn newest(&self) -> Option<Caller> {
        self.newest.lock().unwrap_or_else(PoisonError::into_inner).take()
    }

    fn settled(&self) {
        self.window.settled();
    }

    fn allows(&self, app: &App, level: Level, over: &dyn Fn() -> bool) -> Result<bool, String> {
        self.window.allows(app, level, over)
    }
}
