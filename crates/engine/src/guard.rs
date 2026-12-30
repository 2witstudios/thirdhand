//! The only way to an action. [`Hands::act`](crate::hands::Hands::act) takes a [`Permit`], and nothing
//! outside this file can make one.
//!
//! A verdict comes from what will really happen (the step, as the app names it) and from the one [`Table`] of rules.
//! What no rule can change is in `forbidden` and `deed`: that no password is typed, and what is off limits.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::asking::{self, Exactly, Words};
use crate::clipboard::{self, Pastes};
pub use crate::deed::{Case, No};
use crate::deed::{Offer, PERSON, TWO, barred, deed, never, offer, yes_to};
use crate::first;
use crate::folders::looks_into;
use crate::forbidden::forbidden;
use crate::found::Found;
pub use crate::handing::FOR_FILES;
use crate::handing::{self, Given, withheld};
use crate::hands::{Action, App, Moment, Ticket};
use crate::held;
use crate::later::{LATER, later};
use crate::money::amounts;
use crate::place::{Place, Site};
use crate::question::question;
pub use crate::question::{Ask, Question, Said};
use crate::reason::{NOT_ALL, hint};
use crate::risk::{self, Risk};
use crate::rules::{Answer, By, What, Where};
use crate::says::{in_front, title};
use crate::table::{Button, Deed, FILES, Need, Ruling, Table};
use crate::told::reading;
use crate::view::{Control, Id};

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
    beside: bool,
    pastes: Option<Pastes>,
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

    /// When the agent was last shown the app, if this may go first there. docs/contract.md says to which window.
    pub fn first(&self) -> Option<Moment> {
        self.0.first
    }

    /// Whether nothing says that it acts on the cursor or on what is selected, whatever the agent has used there. If not, it
    /// goes only with the agent's own cursor. Cmd+S is one, though an app can end the editing with it.
    pub fn beside_cursor(&self) -> bool {
        self.0.beside
    }

    /// When the person's hands were seen to have been still for long enough to take their keyboard, if somebody looked. If
    /// they have done anything since, it is [`Trouble::Changed`](crate::hands::Trouble::Changed).
    pub fn paused(&self) -> Option<Moment> {
        self.0.paused
    }

    /// What it was judged to paste into a page, if it may.
    pub(crate) fn pastes(&self) -> Option<Pastes> {
        self.0.pastes
    }

    pub(crate) fn pause(&mut self, at: Moment) {
        self.0.paused = Some(at);
    }

    /// The choices that the person was asked about with it, for the first time.
    pub(crate) fn asked(&self) -> &[Id] {
        self.0.yes.as_ref().map_or(&[], |question| &question.open)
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
            None => arrives(table, app, &reading(app, place), place.sites().get(1).copied()),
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
        let Case { app, action, view, marked, stood, .. } = &case;
        let go = |by, yes, goes| {
            let (ticket, paused) = (Ticket(self.given.fetch_add(1, Ordering::Relaxed)), None);
            let first = table.shown.filter(|_| first::may(table, app.kind, action));
            let beside = first::beside(table, app.kind, action);
            let pastes = table.pastes.get();
            let (app, action, agent) = (app.clone(), action.clone(), table.agent(ticket));
            let leave = Leave { app, action, ticket, agent, by, yes, goes, paused, first, beside, pastes };
            Verdict::Go(Permit(Box::new(leave)))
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
        let found = clipboard::note(table, &case, found);
        let found = held::along(&case, found);
        let found = first::theirs(table, &case, found);
        let deed = deed(app, action, view, found.as_ref());
        // Being there comes first, and is asked by itself: until then nothing of the place is told, not even why
        // something can't be done there. Where it goes is a part of the step, and told with the whole address.
        // Who may not read a place does nothing there: what it copied or found would tell.
        // A rule for one button says nothing of the place around it.
        let there =
            Deed { whats: vec![What::See], to: Vec::new(), button: Button::default(), ..deed.clone() };
        if let Err(verdict) = arrives(table, app, &there, None) {
            return verdict;
        }
        let no = forbidden(app, action, view, table.puts());
        if let Some(no) = no.or_else(|| withheld(app, action, view, table)) {
            return Verdict::Never(no);
        }
        // A no to the file is one before the button is pressed for it.
        let with = table.with.as_ref().and_then(|with| Some((with, with.ruling(table, action)?)));
        if let Some((_, file)) = with.as_ref().filter(|(_, file)| file.answer == Answer::Never) {
            return Verdict::Never(never(app, file));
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
        // What it shows already it may select, and with one yes it may look through this window.
        if handing::may_look(table, action, view, &ruling) && !marked {
            return go(vec![By::here(PERSON)], None, String::new());
        }
        // A rule that asks about this very button isn't for the one that commits it.
        let waits = |found: &Option<Found>| {
            let one = found.as_ref().filter(|_| !(table.kept.get() || table.asks_for(&deed)));
            one.is_some_and(|f| later(app, action, view, f))
        };
        match ruling.answer {
            Answer::Allow => {
                // What only might do something is told if the person was asked.
                let found = found.as_ref().filter(|f| f.risks[0] < Risk::Open);
                let goes = found.map(|found| what.unwrap_or_else(|| words(found)).goes);
                go(ruling.by, None, goes.unwrap_or_default())
            }
            Answer::Never => Verdict::Never(never(app, &ruling)),
            // They were asked about this file before the page's button was pressed.
            Answer::Ask if covered(table, action, found.as_ref(), &ruling) => {
                let goes = found.map(|found| words(&found).goes);
                go([ruling.lets, vec![By::here(PERSON)]].concat(), None, goes.unwrap_or_default())
            }
            // What it says beside it are the person's files. A "never" holds.
            Answer::Ask if table.tidies.is_some() && table.tidies == action.control().map(|c| c.id) => {
                go([ruling.lets, vec![By::here(TIDIES)]].concat(), None, String::new())
            }
            Answer::Ask if waits(&found) => {
                go([ruling.lets, vec![By::here(LATER)]].concat(), None, String::new())
            }
            Answer::Ask => {
                // Harmless by itself, and a rule wants it asked.
                let mut found = found.unwrap_or_else(|| Found::new(Risk::Ruled, risk::called(action)));
                let both = with.filter(|(with, file)| with.joins(&case, &found, &ruling, file));
                if let Some((with, _)) = &both {
                    with.names(&mut found);
                    what = None;
                }
                // Being in front or on a website is so for the steps after it as well.
                let stays = |need: &Need| match need.what {
                    None => !matches!(need.spot, Where::Site(Site::Untold) | Where::AnySite),
                    what => what == Some(What::Front),
                };
                let Words { text: what, first, goes: along, lacks } = what.unwrap_or_else(|| words(&found));
                let confirms = asking::confirming(&case, &deed.button.name);
                let offer = match both {
                    // No rule can say both, and one for the file alone would spare no question.
                    Some(_) => Offer { each_time: Some(TWO), ..Offer::default() },
                    None => offer(&ruling, &deed, *marked, confirms, lacks),
                };
                let exactly = Exactly::of(&case, &found, table.pastes.get());
                let mut question = Question {
                    // A file is for the website, whatever that calls its window.
                    window: if found.given.as_ref().is_some_and(Given::is_known) {
                        String::new()
                    } else {
                        title(app, action, view)
                    },
                    hint: hint(&deed.button.names),
                    first,
                    open: found.open.iter().map(|(id, _)| *id).collect(),
                    now: ruling.open.iter().find(|n| stays(n)).map(|need| yes_to(need, None)),
                    ..question(table, app, found.risks[0], what, offer, exactly)
                };
                let whole = question.what.len();
                let files = |ruling: &Ruling| ruling.by.contains(&By::here(FILES));
                let files = files(&ruling) || both.as_ref().is_some_and(|(_, file)| files(file));
                question.what += if files { FOR_FILES } else { "" };
                let open = |what| ruling.open.iter().any(|n| n.what == Some(what));
                question.what += if open(What::Keep) && open(What::Unclear) { NOT_ALL } else { "" };
                question.what += if open(What::Front) { in_front(action) } else { "" };
                let folder = found.given.as_ref().and_then(Given::folder).is_some();
                question.lasts = (question.what.len() - whole, folder);
                if !yes.is_some_and(|y| y.question.still(&question)) {
                    return Verdict::Ask(Box::new(question));
                }
                handing::looked(table, action, view);
                both.iter().for_each(|(with, _)| with.agreed());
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
            said => Err(handing::no(&question, said)),
        }
    }
}

/// Whether the person's yes to a page's button was to this file as well.
fn covered(table: &Table, action: &Action, found: Option<&Found>, ruling: &Ruling) -> bool {
    table.with.as_ref().zip(found).is_some_and(|(with, found)| with.covers(action, found, ruling))
}

/// Whether an agent may be in all these places, one after another: one question is about one of them. The rules that
/// say so. `around`: the page around it, for a question about one that can't be told.
fn arrives(table: &Table, app: &App, deed: &Deed, around: Option<&Site>) -> Result<Vec<By>, Verdict> {
    let ruling = table.rule(deed);
    let need = match (ruling.answer, ruling.open.first()) {
        (Answer::Ask, Some(need)) => need.clone(),
        (Answer::Never, _) => return Err(Verdict::Never(never(app, &ruling))),
        _ => return Ok(ruling.by),
    };
    let reads = need.what.is_some();
    let what = match &need.spot {
        Where::Site(site) => {
            // Any number of parts can't be told, and nothing tells them apart: a yes is for all of them.
            let of = around.filter(|_| !matches!(site, Site::Host(_)));
            let part = of.map(|of| format!("every part of {of} on ")).unwrap_or_default();
            format!("{} {part}{site}", if reads { "read" } else { "open and use" })
        }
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

/// No list of options and no window for files that we opened stays open.
const TIDIES: &str = "always/tidies";
