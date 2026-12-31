//! What the engine needs from a platform: fifteen operations. Everything else is decided in this crate.
//!
//! The interface stands here and not with the platforms because `act` takes a [`Permit`], which only
//! the guard can make. The `hands` crate passes it on to them, with the tests that say what each
//! operation has to do.

use std::fmt;
use std::time::Duration;

use crate::chord::Chord;
pub use crate::clipboard::{Clipboard, Holds};
use crate::guard::Permit;
pub use crate::handing::Attaches;
use crate::place::Place;
use crate::record::Front;
use crate::rules::today;
use crate::text::shown;
use crate::view::{Control, Role, View};

/// A computer's apps, as something to read, act on and listen to.
///
/// No operation takes longer than [`LONGEST_CALL`], or than it is told: an app that hangs is `Hung` or
/// `Silent`.
pub trait Hands: Sync {
    /// The platform's clock. Everything it reports is stamped with this.
    fn now(&self) -> Moment;

    /// The date in seconds since 1970, for rules that end at one.
    fn date(&self) -> u64 {
        today()
    }

    /// How long the computer has been on, by a clock that goes on while it sleeps and that nobody can set. Nothing if
    /// there is none: then nobody can say how long ago a yes was, and none is offered that ends after a time.
    fn uptime(&self) -> Option<Duration> {
        None
    }

    /// Why nothing can be asked or done on this computer now, or nothing if it can: a locked screen. Said to the agent as it
    /// is. It is asked every few milliseconds, so it only says what is known already and never waits long: the
    /// person's stop would wait too. As that can be a moment old, `act` looks for itself before it sends anything.
    fn shut(&self) -> Option<&'static str> {
        None
    }

    /// The running apps that have windows.
    fn apps(&self) -> Vec<App>;

    /// The app an agent means by a name, running or installed. Reads only; starts nothing.
    fn find(&self, name: &str) -> Option<App>;

    /// What the app's windows show, the one in use first. Returns by then at the latest, with `Hung` if the
    /// app hasn't answered: the engine reads once more while it has the front, just before it acts.
    fn read(&self, app: &App, scope: Scope, until: Moment) -> Result<View, Trouble>;

    /// Items of the menu bar. A menu that has to be opened for this is closed again. Over by then, like a read.
    fn menu(&self, app: &App, which: Menu<'_>, until: Moment) -> Result<Vec<MenuItem>, Trouble>;

    /// Does the one thing the permit allows, if its control still is what the permit says: the same id,
    /// role, label and place, not disabled, not a password field all of a sudden, and for keys the same focus,
    /// in the same place. A page that went to another site in the meantime is `Changed`. A menu
    /// item isn't chosen while the cursor is in a password field. Returns once the app has it, so that the front can
    /// be given back at once, and until then at the latest: an app that hasn't answered by then is
    /// `Silent`. That is how the person gets the front back from an app that hangs.
    ///
    /// Anything but [`Action::Front`] can make an app come forward by itself, so tell the record of it before the app
    /// ([`FrontRecord::behind`](crate::record::FrontRecord::behind)).
    ///
    /// The app in front may not have the keyboard: a panel can. Before keys are sent through the keyboard, ask
    /// the system who has it. If that is another app, or the system can't say, it is `Changed`.
    fn act(&self, permit: Permit, until: Moment) -> Result<Answer, Trouble>;

    /// What sort of thing is on the clipboard now, by the kinds it names. Never reads what is there: the system can tell
    /// the person that somebody did. Nothing where nobody looks: then the person is asked at each paste into a page, and
    /// their yes is to whatever is there.
    fn clipboard(&self) -> Option<Clipboard> {
        None
    }

    /// What happened in the app since the last call. Waits for something until then; returns at once
    /// when there is something.
    fn events(&self, app: &App, until: Moment) -> Vec<Event>;

    /// This page was pressed for its window for files. Tell [`Asked::awaits`](crate::view::Asked::awaits): until one has
    /// come, however late, none is another page's.
    fn awaits(&self, app: &App, page: &Place);

    /// Which file this is, before the person is asked: then one question is for a page's button and the file. Nothing if that
    /// can't be told: none is there, it is on another computer, it opens another. It can hang as long as the disk does, and is
    /// called on a thread of its own.
    fn attaches(&self, _path: &str) -> Option<Attaches> {
        None
    }

    /// What the person is doing. From the platform's record; no app is asked. Whenever an app has answered a
    /// call, tell the record ([`FrontRecord::answered`](crate::record::FrontRecord::answered)).
    fn person(&self) -> Person;

    /// Asks the system to bring back the app that [`FrontRecord::giving_back`] names, and does nothing if
    /// it names none. Waits for neither app nor system: the engine watches [`person`](Self::person) for the
    /// report. If that doesn't come it calls this once more, so read the system afresh here before asking.
    ///
    /// [`FrontRecord::giving_back`]: crate::record::FrontRecord::giving_back
    fn give_back(&self);
}

/// The longest an operation may take that isn't told until when, and the longest any is given.
pub const LONGEST_CALL: Duration = Duration::from_millis(1500);

/// A point on the platform's clock.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Moment(pub Duration);

impl std::ops::Add<Duration> for Moment {
    type Output = Moment;
    fn add(self, later: Duration) -> Moment {
        Moment(self.0 + later)
    }
}

impl Moment {
    /// How long ago that was, or nothing if it is still to come.
    pub fn since(self, earlier: Moment) -> Duration {
        self.0.saturating_sub(earlier.0)
    }
}

/// An app, running or not.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct App {
    /// This run of the app: two copies differ.
    pub run: u64,
    /// The name a person knows it by.
    pub name: String,
    /// The name the system knows it by.
    pub key: String,
    /// What the guard has to know about it.
    pub kind: Kind,
    /// Whether it is running.
    pub running: bool,
    /// Whether it stands where apps get installed. Anything else may be a program an agent wrote.
    pub installed: bool,
}

/// What sort of app it is, as far as the guard cares. The platform keeps the lists, since only it can
/// tell who an app really is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    /// It won't say what it is. Off limits.
    #[default]
    Unknown,
    /// It holds secrets, runs code, or is where the person decides what agents may do.
    OffLimits,
    /// Return sends what is in the field.
    Messenger,
    /// It has an address field, and shows pages other people wrote.
    Browser,
    /// It runs what it opens.
    Files,
    /// None of these.
    Ordinary,
}

/// How much of the window to read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scope {
    /// Everything, rows out of view included.
    Whole,
    /// Rows out of view may be as they were when last read. For the reads between steps.
    Visible,
}

/// Which items of the menu bar.
#[derive(Clone, Copy, Debug)]
pub enum Menu<'a> {
    /// What stands under this path; the menus themselves when it is empty.
    Under(&'a [String]),
    /// The item these keys stand for.
    Keys(&'a Chord),
}

/// An item of the menu bar.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MenuItem {
    /// From the menu's name to the item's.
    pub path: Vec<String>,
    /// Whether it leads to more items.
    pub leads: bool,
}

/// One thing done to an app. It holds what was judged, so the platform can see that it still is so.
#[derive(Clone, PartialEq, Debug)]
pub enum Action {
    /// Press it: a button, a link, a checkbox. A row is only selected, even where a click would open it.
    Press(Control),
    /// Open it, as a double click does.
    Open(Control),
    /// Put the cursor in it. Like showing and closing options this never presses anything: where there is
    /// no other way, it is `Cannot`.
    Focus(Control),
    /// Replace everything in it. A line break in the text is a character and never the Return key.
    Write(Control, String),
    /// Set its number.
    Set(Control, f64),
    /// Show its options, if they aren't showing.
    Unfold(Control),
    /// Close its options without picking one, if they are showing.
    Fold(Control),
    /// Pick one of its options.
    Pick {
        /// The control whose options are showing.
        of: Control,
        /// The option.
        option: Control,
    },
    /// Choose from the menu bar.
    Menu(MenuItem),
    /// Press keys. They go to this app and never to the system, and land on this control, if any has the
    /// focus.
    Keys(Chord, Option<Control>),
    /// Start the app, or open the file with this path in it, behind whatever is in front. Never an address.
    Start(Option<String>),
    /// Bring the app forward, remembering what was there. Only `Hung` says that it was asked to and didn't come.
    Front,
}

impl Action {
    /// The control that will show what became of it.
    pub fn control(&self) -> Option<&Control> {
        match self {
            Action::Press(c)
            | Action::Open(c)
            | Action::Focus(c)
            | Action::Write(c, _)
            | Action::Set(c, _) => Some(c),
            Action::Unfold(c) | Action::Fold(c) | Action::Pick { of: c, .. } => Some(c),
            Action::Keys(_, at) => at.as_ref(),
            Action::Menu(_) | Action::Start(_) | Action::Front => None,
        }
    }

    /// Every control in it.
    pub(crate) fn controls(&mut self) -> Vec<&mut Control> {
        match self {
            Action::Pick { of, option } => vec![of, option],
            Action::Press(c)
            | Action::Open(c)
            | Action::Focus(c)
            | Action::Write(c, _)
            | Action::Set(c, _)
            | Action::Unfold(c)
            | Action::Fold(c)
            | Action::Keys(_, Some(c)) => vec![c],
            Action::Keys(_, None) | Action::Menu(_) | Action::Start(_) | Action::Front => Vec::new(),
        }
    }

    /// Whether it may send off what was filled in before it.
    pub fn commits(&self) -> bool {
        match self {
            Action::Press(c) => {
                use Role::{Button, Image, Link, MenuItem, Switch, Tab};
                matches!(c.role, Button | Link | MenuItem | Image | Switch | Tab)
            }
            Action::Pick { of, .. } => of.role == Role::MenuButton,
            Action::Keys(chord, _) => chord.commands() || chord.is("return") || chord.is("space"),
            Action::Open(_) | Action::Menu(_) => true,
            _ => false,
        }
    }
}

/// How an action reached the app. Only `Handled`, `Promised` and `Told` say that it did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    /// The app itself has said it handled this.
    Handled,
    /// More may be said, with this action's ticket: [`What::Handled`], or of a key [`What::Landed`] or [`What::InPassword`].
    /// If nothing is, that proves nothing either way.
    Promised,
    /// It went a way the app hears. Nothing more will be said.
    Told,
    /// The control was given it, and its app may not know. The answer when in doubt.
    Shown,
    /// No answer in time. It may or may not have happened.
    Silent,
    /// Only of [`Action::Front`]: all windows of the app were minimised, and one was put back.
    PutBack,
}

/// Why an operation didn't happen. Nothing was done, in every case.
#[derive(Debug)]
pub enum Trouble {
    /// The control or the app is no longer there.
    Gone,
    /// The control isn't what the permit says it is, or the keys would land elsewhere.
    Changed,
    /// The app has switched it off.
    Disabled,
    /// It works only in front. The permit wasn't used. Never for closing a list.
    NeedsFront(Permit),
    /// It works from behind, but takes the person's keyboard for a moment, as a list of options can. The permit wasn't used.
    /// Not for one that has [`Permit::paused`], and never for closing a list: that has the keyboard while we would wait.
    NeedsPause(Permit),
    /// The app doesn't answer, and nothing was sent to it but the wish to come forward. Else it is [`Answer::Silent`].
    Hung,
    /// The app offers no way to do it. In our own words, never the app's.
    Cannot(&'static str),
}

/// Something the platform heard.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Event {
    /// When it happened.
    pub at: Moment,
    /// What it was.
    pub what: What,
}

/// What an event says.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum What {
    /// Something in the app looks different.
    Changed,
    /// The app said it handled the action with this ticket. Never a guess from what changed.
    Handled(Ticket),
    /// The field that the key with this ticket was judged for shows just the text that was foretold: see
    /// [`crate::landing`]. Nobody waits for it, and the front is given back meanwhile.
    Landed(Ticket),
    /// Since the key with this ticket, a password field in its window got longer or shorter. Only the length is read.
    InPassword(Ticket),
    /// The app is gone.
    Quit,
    /// A click of the person's went nowhere, because it came as something in this app opened over their window. Say so
    /// also when it is known only later: the next answer tells it.
    ClickLost,
    /// A key of the person's came while this app had the keyboard by our doing, and may have gone to it. Never which. The
    /// event's time is the key's own. Say so within 20 ms after the front is back, or after a list opened from behind is
    /// gone, and before [`What::Quit`]; what is known later isn't lost.
    KeyWent,
    /// A key of ours went just as another window came in front, and may have gone there. Say so before the action
    /// answers, so that the answer of the same call tells it.
    KeyAstray,
    /// Something in this app is about to open, and the system doesn't let the platform look after the person's clicks.
    ClicksUnwatched,
    /// A value was set in a field without the keyboard, and its app or page may take it only once the field is left.
    LeaveUnheard,
}

impl What {
    /// What the answer says of it once, below the receipts, if anything.
    pub(crate) fn to_tell(self) -> Option<&'static str> {
        match self {
            What::ClickLost => Some(
                "A click of the person's went nowhere, because it came just as something opened here. Tell them, so that they can click again.",
            ),
            What::ClicksUnwatched => Some(
                "The system didn't let thirdhand look after the person's clicks. If they clicked just as something opened here, that may have landed in it.",
            ),
            What::KeyWent => Some(
                "A key of the person's came while the app had the keyboard, and may have typed or pressed something there. Check the window, and tell them.",
            ),
            What::KeyAstray => Some(
                "Another window came in front just as a key was sent, and may have got it. Look at what it did there, and tell the person.",
            ),
            What::LeaveUnheard => Some(
                "The app or page may not have noticed that a field was left, and may still go by what stood there before, whatever the field shows. That can be any field you set: once it checks or saves, look at what it saved, not at the field.",
            ),
            What::Changed | What::Handled(_) | What::Landed(_) | What::InPassword(_) | What::Quit => None,
        }
    }
}

/// The number of a permit, by which the app's answer is known to belong to it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Ticket(pub u64);

/// What the person at the computer is doing.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Person {
    /// Who is in front, out of the platform's [`FrontRecord`](crate::record::FrontRecord).
    pub front: Front,
    /// How long their hands have been still: no key, no mouse button, no scrolling, and the pointer where it was. A hand on
    /// its way to a click would land in the app that comes forward. Nobody who holds a button or a key down is still.
    /// Whether they called an app is another question: that is [`FrontRecord::came`](crate::record::FrontRecord::came).
    pub idle: Duration,
}

impl fmt::Display for App {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // An app names itself, and can put anything in there.
        f.write_str(&shown(&self.name))
    }
}
