//! The only way to an action. [`Hands::act`](crate::hands::Hands::act) takes a [`Permit`], and nothing
//! outside this file can make one.
//!
//! A verdict comes from what will really happen (the step, as the app names it) and from the one [`Table`] of rules.
//! What no rule can change is here as well: what is off limits, and that no password is typed.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::asking::{self, Exactly, Words};
pub use crate::deed::No;
use crate::deed::{Offer, PERSON, barred, deed, never, offer, yes_to};
use crate::done_on;
use crate::first;
use crate::folders::looks_into;
use crate::found::Found;
use crate::hands::{Action, App, Moment, Ticket};
use crate::money::amounts;
use crate::names;
use crate::own::asks_with;
use crate::place::{Place, Site};
pub use crate::question::{Ask, Question, Said};
use crate::reach::{Cursor, Thing, blind, cursor, reach};
use crate::reason::hint;
use crate::risk::{self, Risk};
use crate::rules::{Answer, By, Caller, What, Where};
use crate::says::title;
use crate::table::{Button, Deed, Need, Ruling, Table};
use crate::text::{clip, plainly};
use crate::told::reading;
use crate::view::{Control, View};

/// Leave to do one thing, once. Only [`Guard`] makes them, and doing the thing uses them up.
#[derive(Debug)]
pub struct Permit(Box<Leave>);

#[derive(Debug)]
struct Leave {
    app: App,
    action: Action,
    ticket: Ticket,
    agent: u64,
    by: Vec<By>,
    /// What the person said yes to, if it was that.
    yes: Option<Box<Question>>,
    /// What goes along with it, if somebody should know.
    goes: String,
    paused: Option<Moment>,
    first: Option<Moment>,
}

impl Permit {
    /// The app it is for.
    pub fn app(&self) -> &App {
        &self.0.app
    }

    /// The one thing it allows.
    pub fn action(&self) -> &Action {
        &self.0.action
    }

    /// Its controls, for where they are.
    pub(crate) fn controls(&mut self) -> Vec<&mut Control> {
        self.0.action.controls()
    }

    /// The number the app's answer comes back with.
    pub fn ticket(&self) -> Ticket {
        self.0.ticket
    }

    /// Whose it is: the same number for the same agent, and a new one each time for one that nobody can tell.
    pub fn agent(&self) -> u64 {
        self.0.agent
    }

    /// The rules that let it through, by their names: those of a level, such as `ask/change`, those that came with
    /// the call, and `person` or `job` for what the person said themselves.
    pub fn by(&self) -> &[By] {
        &self.0.by
    }

    /// If it may go where the agent has used nothing yet: when that was last shown the app. Only to the very window it was shown, untouched by
    /// the person since, and with `ctrl` only where the system has no `cmd`. What comes after it needs a use as ever.
    pub fn first(&self) -> Option<Moment> {
        self.0.first
    }

    /// When the person's hands were seen to have been still for long enough to take their keyboard, if somebody looked. If
    /// they have done anything since, it is [`Trouble::Changed`](crate::hands::Trouble::Changed).
    pub fn paused(&self) -> Option<Moment> {
        self.0.paused
    }

    pub(crate) fn pause(&mut self, at: Moment) {
        self.0.paused = Some(at);
    }

    /// What goes along with it, as the question for it says or would say. Empty for what is harmless or only opens
    /// something.
    pub(crate) fn goes(&self) -> &str {
        &self.0.goes
    }

    /// The person's yes in a permit that wasn't used, for the same question once more.
    pub(crate) fn unspent(self) -> (Action, Option<Yes>) {
        let Leave { yes, action, .. } = *self.0;
        (action, yes.map(|question| Yes { question, said: Said::Once }))
    }
}

/// The person's leave to do what one question asks.
#[derive(Debug)]
pub struct Yes {
    question: Box<Question>,
    said: Said,
}

impl Yes {
    /// Whether it was to being somewhere, and not to a step.
    pub(crate) fn is_for_all_steps(&self) -> bool {
        self.question.now.is_some()
    }
}

impl Table {
    /// Takes in what the person said yes to.
    fn hear(&mut self, yes: &Yes) {
        let Question { now, always, for_job, .. } = &*yes.question;
        now.iter().for_each(|rule| self.agreed(rule.clone(), false));
        let (more, job) = match yes.said {
            Said::Job => (for_job, true),
            Said::Always => (always, false),
            _ => (&None, false),
        };
        more.iter().for_each(|rule| self.agreed(rule.clone(), job));
    }
}

/// What the guard says.
#[derive(Debug)]
pub enum Verdict {
    /// Go on, with this.
    Go(Permit),
    /// The person has to decide.
    Ask(Box<Question>),
    /// Not for this agent, or not for any.
    Never(No),
}

/// Judges every action there is.
#[derive(Debug, Default)]
pub struct Guard {
    given: AtomicU64,
}

impl Guard {
    /// Whether an agent may be in an app, or on a page in it, and read it. Which rules say so.
    pub(crate) fn enters(&self, table: &Table, app: &App, place: &Place) -> Result<Vec<By>, Verdict> {
        match barred(table, app) {
            Some(no) => Err(Verdict::Never(no)),
            None => arrives(table, app, &reading(app, place)),
        }
    }

    /// For tests of a platform, once the person's hands are still. A platform itself has no guard to do this with.
    pub fn paused(&self, mut permit: Permit, at: Moment) -> Permit {
        permit.pause(at);
        permit
    }

    /// Judges one action by what the window shows now. `marked`: the agent itself calls it risky.
    /// `yes`: the person's answer, which counts for the very same question only.
    pub fn judge(&self, table: &Table, case: Case<'_>, yes: Option<&Yes>) -> Verdict {
        let Case { app, action, view, gone, marked, stood, .. } = &case;
        let go = |by, yes, goes| {
            let (ticket, paused) = (Ticket(self.given.fetch_add(1, Ordering::Relaxed)), None);
            let first = table.shown.filter(|_| first::may(app.kind, table.chord.as_ref(), action));
            let (app, action, agent) = (app.clone(), action.clone(), table.agent(ticket));
            Verdict::Go(Permit(Box::new(Leave { app, action, ticket, agent, by, yes, goes, paused, first })))
        };
        // Closing a list that we opened is tidying up. A question for it would first close the list, and so on.
        if let Action::Fold(_) = action {
            return go(vec![By::here(TIDIES)], None, String::new());
        }
        if let Some(no) = barred(table, app) {
            return Verdict::Never(no);
        }
        let looks = !marked && looks_into(app, action, view, *stood);
        let found = risk::of(app, action, view, *marked).filter(|_| !looks);
        let mut found = if table.strange.get() { first::theirs(app, action, view, found) } else { found };
        let around = found.as_mut().and_then(|f| f.habit.as_mut()?.exactly.as_mut());
        around.into_iter().for_each(|all| all.extend(gone.iter().map(|one| format!("out of sight {one}"))));
        let deed = deed(app, action, view, found.as_ref());
        // Being there comes first, and is asked by itself: until then nothing of the place is told, not even why
        // something can't be done there. Where it goes is a part of the step, and told with the whole address.
        // Who may not read a place does nothing there: what it copied or found would tell.
        // A rule for one button says nothing of the place around it.
        let there =
            Deed { whats: vec![What::See], to: Vec::new(), button: Button::default(), ..deed.clone() };
        if let Err(verdict) = arrives(table, app, &there) {
            return verdict;
        }
        if let Some(no) = forbidden(app, action, view, table.puts()) {
            return Verdict::Never(no);
        }
        let mut ruling = table.rule(&deed);
        let words = |found: &Found| asking::words(&case, found);
        let mut what = None;
        // A sum of money in the question is a risk, whatever the step is called.
        if let Some(found) = found.as_ref().filter(|f| !f.sale && !deed.whats.contains(&What::Pay)) {
            let words = words(found);
            if !amounts(&words.text).is_empty() {
                ruling =
                    table.rule(&Deed { whats: [&deed.whats[..], &[What::Pay]].concat(), ..deed.clone() });
            }
            what = Some(words);
        }
        match ruling.answer {
            Answer::Allow => {
                // What only might do something is told if the person was asked.
                let found = found.as_ref().filter(|f| f.risks[0] < Risk::Open);
                let goes = found.map(|found| what.unwrap_or_else(|| words(found)).goes);
                go(ruling.by, None, goes.unwrap_or_default())
            }
            Answer::Never => Verdict::Never(never(app, &ruling)),
            Answer::Ask => {
                // Harmless by itself, and a rule wants it asked.
                let found = found.unwrap_or_else(|| Found::new(Risk::Ruled, risk::called(action)));
                // Being in front or on a website is so for the steps after it as well.
                let stays = |need: &Need| match need.what {
                    None => !matches!(need.spot, Where::Site(Site::Untold) | Where::AnySite),
                    what => what == Some(What::Front),
                };
                let Words { text: what, first, goes: along, lacks } = what.unwrap_or_else(|| words(&found));
                let confirms = asking::confirming(&case, &deed.button.name);
                let offer = offer(&ruling, &deed, *marked, confirms, lacks);
                let exactly = Exactly::of(&case, &found);
                let mut question = Question {
                    window: title(app, action, view),
                    hint: hint(&deed.button.names),
                    first,
                    now: ruling.open.iter().find(|n| stays(n)).map(|need| yes_to(need, None)),
                    ..question(table, app, found.risks[0], what, offer, exactly)
                };
                if question.for_job.as_ref().is_some_and(|r| r.control.is_some()) {
                    let lasts = if question.until_closed { "until it closes" } else { "for this job" };
                    question.what +=
                        &format!(". A yes {lasts} is one to this button also with other things filled in");
                }
                let comes = ruling.open.iter().any(|n| n.what == Some(What::Front));
                question.what += match action {
                    Action::Start(_) if comes => ". It can come in front of you",
                    Action::Front => "",
                    _ if comes => ". An app can come in front of you by it",
                    _ => "",
                };
                if !yes.is_some_and(|y| y.question.still(&question)) {
                    return Verdict::Ask(Box::new(question));
                }
                ruling.by = [ruling.lets, vec![By::here(PERSON)]].concat();
                go(ruling.by, Some(Box::new(question)), along)
            }
        }
    }

    /// Asks the person, and goes on by the rules that came with their answer and what they said yes to. An error is what to
    /// tell the agent.
    pub fn ask(
        &self,
        person: &dyn Ask,
        table: &mut Table,
        question: Box<Question>,
        over: &dyn Fn() -> bool,
    ) -> Result<Yes, String> {
        let said = person.ask(&question, over);
        // Also after a no: a rule can have changed while they thought.
        if let Some(caller) = person.newest() {
            table.renew(caller);
        }
        match said {
            Said::Once | Said::Job | Said::Always if over() => Err(Said::Nothing.no()),
            said @ (Said::Once | Said::Job | Said::Always) => {
                let yes = Yes { question, said };
                table.hear(&yes);
                Ok(yes)
            }
            said => Err(said.no()),
        }
    }
}

/// Whether an agent may be in all these places, one after another: one question is about one of them. The rules that
/// say so.
fn arrives(table: &Table, app: &App, deed: &Deed) -> Result<Vec<By>, Verdict> {
    let ruling = table.rule(deed);
    let need = match (ruling.answer, ruling.open.first()) {
        (Answer::Ask, Some(need)) => need.clone(),
        (Answer::Never, _) => return Err(Verdict::Never(never(app, &ruling))),
        _ => return Ok(ruling.by),
    };
    let reads = need.what.is_some();
    let what = match &need.spot {
        Where::Site(site) => format!("{} {site}", if reads { "read" } else { "open and use" }),
        // It gives itself that name.
        _ => format!("{} {}", if reads { "read" } else { "use" }, risk::quoted(&app.name)),
    };
    let one = Ruling { open: vec![need.clone()], ..ruling };
    let ask = question(
        table,
        app,
        Risk::New,
        what,
        offer(&one, deed, false, false, None),
        Exactly::place(app, &need.spot),
    );
    Err(Verdict::Ask(Box::new(Question { now: Some(yes_to(&need, None)), ..ask })))
}

/// What to ask the person, with what can be said of any step.
fn question(table: &Table, app: &App, risk: Risk, what: String, offer: Offer, exactly: Exactly) -> Question {
    let Caller { name, job, until_closed, .. } = table.caller();
    Question {
        app: plainly(&app.name),
        window: String::new(),
        risk,
        hint: None,
        first: what.clone(),
        what,
        caller: clip(&plainly(name), 40),
        always: offer.always,
        for_job: offer.for_job.filter(|_| job.is_some()),
        until_closed: *until_closed,
        never: offer.never,
        each_time: offer.each_time,
        now: None,
        exactly,
    }
}

/// What is about to be done, and what the guard may go by.
#[derive(Debug)]
pub struct Case<'a> {
    /// The app.
    pub app: App,
    /// What will be done, with the control as the app shows it.
    pub action: Action,
    /// The window, as last read.
    pub view: &'a View,
    /// What this call filled in and the window no longer shows, as a question says it.
    pub gone: &'a [String],
    /// Whether the agent itself calls it risky.
    pub marked: bool,
    /// Whether what it is done to was there before anything was done in the app for an agent.
    pub stood: bool,
    /// The time, for the clocks that a window shows.
    pub now: Moment,
}

/// What no rule allows.
fn forbidden(app: &App, action: &Action, view: &View, puts: bool) -> Option<No> {
    // What a page asks for in the browser's own field stands beside it, and the field can be without a name.
    let asks = |c: &Control| {
        let around = asks_with(app, c, view).unwrap_or_default();
        around.iter().any(|o| [&o.label, &o.value].iter().any(|t| names::password(t)))
    };
    let secret = |c: &Control| c.secure || c.role.writes() && (names::password(&c.label) || asks(c));
    if matches!(action, Action::Start(_)) && !(app.running || app.installed) {
        let why = "It isn't where apps are installed, so it won't be opened.";
        return Some(No::new(why, "always/installed"));
    }
    // A menu can type as well as any keys do, whatever its item is called.
    if let (Action::Menu(_), Cursor::In(c)) = (action, cursor(view))
        && secret(&c)
    {
        let why =
            "The cursor is in a password field, where thirdhand does nothing. Click somewhere else first.";
        return Some(No::new(why, PASSWORDS));
    }
    // A key that a menu item stands for goes as that item, whose name says nothing of it.
    if puts && blind(&cursor(view)) {
        return Some(No::new(done_on::UNTOLD, PASSWORDS));
    }
    let returns = matches!(action, Action::Keys(chord, _) if !chord.puts());
    let why = reach(app, action, view).iter().find_map(|thing| match thing {
        Thing::Written(Cursor::In(c)) | Thing::Set(c, _) | Thing::Picked { of: c, .. } if secret(c) => {
            Some("thirdhand doesn't type passwords. Ask the person to.")
        }
        Thing::Removed(all) if all.iter().any(secret) => {
            Some("thirdhand takes nothing out of a password field. Ask the person to.")
        }
        // By Return or a double click, on a button that pastes.
        Thing::Written(at) if blind(at) || returns && *at == Cursor::Nowhere => Some(done_on::UNTOLD),
        _ => None,
    });
    why.map(|why| No::new(why, PASSWORDS))
}

/// No list of options that we opened stays open.
const TIDIES: &str = "always/tidies";
/// Nothing is typed into a password field, nor where it can't be told whether it is one.
const PASSWORDS: &str = "always/passwords";
