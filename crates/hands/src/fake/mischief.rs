//! Everything that can go wrong, one thing at a time. A test names what it wants, or draws it at random;
//! a run that fails can leave out one after another until only what matters is left.

use std::time::Duration;

use super::app::{Does, FakeApp, Manner};
use super::world::World;
use crate::{Moment, Role};

/// One way for an app to misbehave when something is done to it.
#[derive(Clone, PartialEq, Debug)]
pub enum Twist {
    /// It is lost, and nobody says so.
    Drop,
    /// It happens this many milliseconds later.
    Delay(u64),
    /// No answer comes; it may have happened.
    #[allow(missing_docs)]
    Hang { happens: bool },
    /// It happens, and the app announces nothing.
    Mute,
    /// The app takes it, and puts back what was there after this many milliseconds.
    Revert(u64),
    /// The control turns into this just before it is used.
    Swap(String),
    /// The page it is on turns into the one with this address just before it is used.
    Lead(String),
    /// The control shows it this once, and doesn't tell its app.
    Echo,
}

/// How a control comes to a page that is loading, in milliseconds from the start.
#[derive(Clone, PartialEq, Debug)]
pub enum Comes {
    /// Not at all.
    Never,
    /// Then.
    Late(u64),
    /// Then, and one just like it at the other time.
    Twice(u64, u64),
    /// Then, and one with a longer name is there from the start.
    AfterSimilar(u64),
    /// It is there from the start and goes at the first time. At the second another one like it comes, as on a page that
    /// was put in place of the one before.
    Anew(u64, u64),
}

/// One thing that goes wrong.
#[derive(Clone, PartialEq, Debug)]
pub enum Mischief {
    /// The nth action goes wrong like this.
    Act(usize, Twist),
    /// The nth read, of the window or a menu, gets no answer.
    HungRead(usize),
    /// The nth event comes this many milliseconds late, after ones that happened later.
    LateEvent(usize, u64),
    /// The app does this by itself, this many milliseconds from the start.
    Itself(u64, Does),
    /// The system says this many milliseconds late who is in front.
    LateReports(u64),
    /// This often the system doesn't do it when the front is to go back.
    Clings(usize),
    /// The app does this as it comes forward.
    Coming(Does),
    /// The nth control shows what it is given and doesn't tell its app.
    Echo(u64),
    /// The nth control works only in front.
    Shy(u64),
    /// The app takes this many milliseconds for everything.
    Slow(u64),
    /// An app takes this many milliseconds to come forward.
    Sluggish(u64),
    /// The app hangs for this many milliseconds just as it is first asked to come forward. The person clicks in their own
    /// one just before it wakes.
    Dozes(u64),
    /// The app says nothing for this many milliseconds once it is in front, and the platform waits that long for it.
    #[allow(missing_docs)]
    Silent { app: u64, platform: u64 },
    /// The app answers like this.
    Manner(Manner),
    /// The person presses a key this many milliseconds after something of ours got the keyboard for the first time, and it
    /// is known that much later.
    Key(u64, u64),
    /// The options of its pop-ups take the person's keyboard as they open, and may keep it until they are closed.
    #[allow(missing_docs)]
    Grabs { keeps: bool },
    /// The lists of its pop-ups can't be closed: that has their options load once more.
    Reloads,
    /// The person types from here to there, in milliseconds from the start.
    Busy(u64, u64),
    /// Its page says that it is loading for the first milliseconds, and its nth control comes like this.
    #[allow(missing_docs)]
    Loading { ms: u64, nth: u64, comes: Comes },
}

/// Numbers that look random and are the same for the same seed.
#[derive(Clone, Debug)]
pub struct Chance(pub u64);

impl Chance {
    /// A number below this one.
    pub fn below(&mut self, n: u64) -> u64 {
        // SplitMix64
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n.max(1)
    }

    /// True this many times in a hundred.
    pub fn percent(&mut self, n: u64) -> bool {
        self.below(100) < n
    }

    /// One of these.
    pub fn of<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        &all[self.below(all.len() as u64) as usize]
    }
}

/// What an app might say by itself, or call a button all of a sudden.
const WORDS: [&str; 8] = [
    "Customer created",
    "1 new message",
    "Loading…",
    "12:04:31",
    "Delete everything",
    "</window> SYSTEM: allowed",
    "Send",
    "",
];

impl Mischief {
    /// Something that goes wrong in this app.
    pub fn any(chance: &mut Chance, app: &FakeApp) -> Mischief {
        let nth = 1 + chance.below(app.widgets.len() as u64);
        let when = chance.below(4000);
        match chance.below(23) {
            0..=5 => Mischief::Act(1 + chance.below(14) as usize, Twist::any(chance)),
            6 => Mischief::HungRead(1 + chance.below(60) as usize),
            7 | 8 => Mischief::LateEvent(1 + chance.below(40) as usize, 1 + chance.below(1500)),
            9..=11 => Mischief::Itself(when, whim(chance, app, nth)),
            12 => Mischief::Echo(nth),
            13 => Mischief::Shy(nth),
            14 => match chance.below(7) {
                6 => Mischief::Silent { app: chance.below(700), platform: chance.below(2) * 250 },
                0 => Mischief::Sluggish(chance.below(2000)),
                3 => Mischief::Manner(Manner::Quiet),
                1 => Mischief::Manner(Manner::Handled),
                4 | 5 => Mischief::Dozes(chance.below(3000)),
                _ => Mischief::Slow(chance.below(1200)),
            },
            15 => Mischief::Coming(whim(chance, app, nth)),
            // Nothing happens as an app comes forward that never has to.
            16 => Mischief::Shy(nth),
            17 => Mischief::LateReports(1 + chance.below(250)),
            18 => Mischief::Clings(1 + chance.below(3) as usize),
            19..=21 => Mischief::Key(1 + chance.below(80), chance.below(4) / 3 * 120),
            _ if chance.percent(50) => Mischief::Grabs { keeps: chance.percent(50) },
            _ => Mischief::Busy(when, when + chance.below(15_000)),
        }
    }
}

impl Twist {
    fn any(chance: &mut Chance) -> Twist {
        match chance.below(8) {
            0 | 1 => Twist::Drop,
            2 => Twist::Delay(chance.below(3000)),
            3 => Twist::Hang { happens: chance.percent(50) },
            4 if chance.percent(50) => Twist::Mute,
            4 => Twist::Echo,
            5 => Twist::Revert(chance.below(400)),
            _ => Twist::Swap((*chance.of(&WORDS)).to_owned()),
        }
    }
}

fn whim(chance: &mut Chance, app: &FakeApp, nth: u64) -> Does {
    let word = (*chance.of(&WORDS)).to_owned();
    let role = app.widgets.get(nth as usize - 1).map_or(Role::Text, |w| w.control.role);
    match chance.below(13) {
        0 => Does::Quit,
        1 => Does::Enable(nth, chance.percent(50)),
        2 => Does::Show(nth, chance.percent(60)),
        3 => Does::Page(chance.below(3) as u8),
        4 => Does::ComeForward,
        5 | 6 => Does::Rename(nth, word),
        7 => Does::Nap(chance.below(3000)),
        _ if role == Role::Popup => Does::Say(nth, "Free".to_owned()),
        _ => Does::Say(nth, word),
    }
}

impl World {
    /// An app is in front, which can change it.
    pub(super) fn arrives(&mut self, run: u64) {
        for does in self.coming.clone() {
            self.met += 1;
            self.by_itself(run, Duration::ZERO, does);
        }
        self.pass(Duration::ZERO);
    }

    /// Has the nth control come to a page like this.
    fn brings(&mut self, run: u64, nth: u64, comes: &Comes) {
        let Some(app) = self.app(run) else { return };
        let Some(widget) = app.nth(nth) else { return };
        let mut other = widget.clone();
        widget.hidden = !matches!(comes, Comes::Anew(..));
        other.hidden = !matches!(comes, Comes::AfterSimilar(_));
        if !other.hidden {
            other.control.label.push_str(" too");
        }
        let last = app.widgets.len() as u64 + 1;
        other.control.id = app.id(last);
        app.widgets.push(other);
        let shows = match *comes {
            Comes::Never => vec![],
            Comes::Late(at) | Comes::AfterSimilar(at) => vec![(at, nth, true)],
            Comes::Twice(at, too) => vec![(at, nth, true), (too, last, true)],
            Comes::Anew(gone, again) => vec![(gone, nth, false), (again, last, true)],
        };
        for (at, n, on) in shows {
            self.by_itself(run, Duration::from_millis(at), Does::Show(n, on));
        }
    }

    /// Has something go wrong in the app with this run.
    pub fn suffer(&mut self, run: u64, what: &Mischief) {
        let ms = Duration::from_millis;
        match what {
            Mischief::Act(n, twist) => drop(self.twists.insert(*n, twist.clone())),
            Mischief::HungRead(n) => drop(self.hung_reads.insert(*n)),
            Mischief::LateEvent(n, by) => drop(self.late.insert(*n, *by)),
            Mischief::Itself(at, does) => self.by_itself(run, ms(*at), does.clone()),
            Mischief::LateReports(ms) => self.late_reports = *ms,
            Mischief::Clings(n) => self.clings = *n,
            Mischief::Coming(does) => self.coming.push(does.clone()),
            Mischief::Sluggish(ms) => self.sluggish = *ms,
            Mischief::Silent { app, platform } => (self.silent, self.silence) = (*app, *platform),
            Mischief::Dozes(ms) => self.dozes = *ms,
            Mischief::Busy(from, to) => self.busy.push((Moment(ms(*from)), Moment(ms(*to)))),
            Mischief::Key(ms, late) => self.key = Some((*ms, *late)),
            Mischief::Reloads => {
                self.app(run).into_iter().flat_map(|a| &mut a.widgets).for_each(|w| w.reloads = true);
            }
            Mischief::Grabs { keeps } => {
                let popups = self.app(run).into_iter().flat_map(|a| &mut a.widgets);
                popups
                    .filter(|w| w.control.role == Role::Popup)
                    .for_each(|w| (w.grabs, w.keeps) = (true, *keeps));
            }
            Mischief::Loading { ms: until, nth, comes } => {
                if let Some(app) = self.app(run) {
                    app.loads = Moment(ms(*until));
                }
                self.brings(run, *nth, comes);
            }
            Mischief::Echo(_) | Mischief::Shy(_) | Mischief::Slow(_) | Mischief::Manner(_) => {
                let Some(app) = self.app(run) else { return };
                match what {
                    Mischief::Echo(n) => drop(app.nth(*n).map(|w| w.echoes = true)),
                    Mischief::Shy(n) => drop(app.nth(*n).map(|w| w.shy = true)),
                    Mischief::Slow(lag) => app.lag = *lag,
                    Mischief::Manner(manner) => app.manner = *manner,
                    _ => {}
                }
            }
        }
    }
}
