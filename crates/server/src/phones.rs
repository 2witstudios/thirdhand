//! A question that stands at the person's phones and in the window at once, where nobody can be vouched for; and whose
//! question is open. `docs/questions.md`, part 7.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use asking::{Answer, Chat, Crypto, Key, Phones, Signed, Stops, Told, Why, Word};
use engine::guard::{Ask, Question, Said};
use engine::hands::App;
use engine::rules::{Caller, Level};

use crate::question::{OwnWindow, heading, lines};
use crate::who::Calls;

/// The most phones that can answer.
const MOST: usize = 16;
/// The longest name of this computer that a question says, in characters.
const NAME: usize = 60;
/// How often it is looked whether the computer is locked, while a question is open.
const LOOK: Duration = Duration::from_secs(1);

/// Nobody here knows who asks.
const BY: &str = "The program that asks says it is for";

/// What a platform has besides [`Window`](crate::Window), where the person's phone signs its answer.
pub trait Signs: Crypto + Sync {
    /// This computer's name.
    fn computer(&self) -> String;

    /// Whether the person's session is locked or isn't the one in use, or that can't be told.
    fn locked(&self) -> bool;

    /// The same as [`Window::ask`](crate::Window::ask), with these words below the heading.
    fn ask(&self, question: &Question, words: &str, over: &dyn Fn() -> bool) -> Said;
}

/// The phones that can answer, until this process ends, and what is open or was answered.
#[derive(Default)]
pub(crate) struct Connected {
    keys: Mutex<Vec<Key>>,
    pub(crate) place: Place,
    answered: Mutex<Vec<Answered>>,
}

/// An answer that holds for a while, so that nobody is asked the same again and again.
struct Answered {
    connection: u64,
    question: (String, Vec<String>),
    said: Said,
    until: Instant,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Connected {
    pub(crate) fn connect(&self, key: Key) -> bool {
        let mut keys = lock(&self.keys);
        let known = keys.contains(&key);
        if !known && keys.len() < MOST {
            keys.push(key);
            return true;
        }
        known
    }

    fn keys(&self) -> Vec<Key> {
        lock(&self.keys).clone()
    }

    fn answered(&self, connection: u64, question: &(String, Vec<String>)) -> Option<(Said, Instant)> {
        let mut all = lock(&self.answered);
        all.retain(|a| Instant::now() < a.until);
        let same = all.iter().find(|a| a.connection == connection && a.question == *question);
        same.map(|a| (a.said, a.until))
    }
}

/// Whose question is open. One that a phone has is open alone. Those for the window alone take turns there, and one that
/// waits for its turn counts.
#[derive(Default)]
pub(crate) struct Place(Mutex<Open>);

#[derive(Default)]
struct Open {
    phone: bool,
    windows: usize,
}

/// One of them, until it is dropped.
pub(crate) struct Held<'a> {
    place: &'a Place,
    pub(crate) phone: bool,
}

impl Place {
    pub(crate) fn phone(&self) -> Option<Held<'_>> {
        let mut open = lock(&self.0);
        let free = !open.phone && open.windows == 0;
        open.phone |= free;
        free.then(|| Held { place: self, phone: true })
    }

    pub(crate) fn window(&self) -> Option<Held<'_>> {
        let mut open = lock(&self.0);
        let free = !open.phone;
        open.windows += usize::from(free);
        free.then(|| Held { place: self, phone: false })
    }

    /// For a question about thirdhand itself, which waits for its turn also behind one that a phone has.
    pub(crate) fn own(&self) -> Held<'_> {
        lock(&self.0).windows += 1;
        Held { place: self, phone: false }
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let mut open = lock(&self.place.0);
        if self.phone {
            open.phone = false;
        } else {
            open.windows -= 1;
        }
    }
}

/// Asks at the phones and in the window, or in the window alone while no phone is connected.
pub(crate) struct AtPhones<'a> {
    pub(crate) chat: &'a Chat<'a, Calls>,
    pub(crate) signs: &'a dyn Signs,
    pub(crate) connected: &'a Connected,
    /// Whose question it is.
    pub(crate) connection: u64,
    /// How long one is open, and how long an answer holds for the same question.
    pub(crate) most: Duration,
    pub(crate) window: OwnWindow<'a>,
    /// What came with the client's last answer.
    pub(crate) newest: Mutex<Option<Caller>>,
    /// Until when the person isn't asked the last question again.
    pub(crate) until: Mutex<Option<Instant>>,
}

impl AtPhones<'_> {
    /// For how many more minutes the person isn't asked the last question again, if it had no yes.
    pub(crate) fn minutes(&self) -> Option<u64> {
        let left = lock(&self.until).as_ref()?.saturating_duration_since(Instant::now());
        Some(left.as_secs().div_ceil(60).max(1))
    }

    /// Puts it to both. Nothing if it can't be told whole.
    fn both(&self, question: &Question, over: &dyn Fn() -> bool) -> Option<Answer> {
        let keys = self.connected.keys().len();
        let who = if keys == 1 { "1 phone".to_owned() } else { format!("{keys} phones") };
        let more = [format!("{who} can answer on this PC.")];
        let words = [lines(question, BY, false), more.to_vec()].concat();
        let shown = [lines(question, BY, true), more.to_vec()].concat().join("\n");
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
        let told = Told {
            computer: &self.signs.computer().chars().take(NAME).collect::<String>(),
            heading: &heading(question),
            words: &words,
            job: false,
            ends: (now + self.most).as_secs(),
        };
        let signed = Signed::new(&told, self.signs)?;
        let (done, said) = (AtomicBool::new(false), Mutex::new(None));
        let looked = Cell::new(Instant::now());
        // Whether it is locked can take a moment to find out, and this is asked every few milliseconds.
        let locked = || {
            looked.get().elapsed() >= LOOK && {
                looked.set(Instant::now());
                self.signs.locked()
            }
        };
        let phones = Phones {
            question: &signed,
            keys: &|| self.connected.keys(),
            window: &|| match *lock(&said) {
                Some(Said::Once | Said::Always) => Some(Answer::Yes(Word::Once)),
                Some(Said::Job) => Some(Answer::Yes(Word::Job)),
                Some(Said::No) => Some(Answer::No),
                _ => None,
            },
            stops: &|| if locked() { Some(Stops::Locked) } else { over().then_some(Stops::Stopped) },
            most: self.most,
        };
        Some(std::thread::scope(|scope| {
            scope.spawn(|| {
                let answer = self.signs.ask(question, &shown, &|| done.load(Ordering::SeqCst));
                *lock(&said) = Some(answer);
            });
            let answer = self.chat.ask_phones(&phones, self.signs);
            done.store(true, Ordering::SeqCst);
            answer
        }))
    }
}

impl Ask for AtPhones<'_> {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        if self.connected.keys().is_empty() {
            return self.window.ask(question, over);
        }
        let same = (heading(question), lines(question, BY, false));
        if let Some((said, until)) = self.connected.answered(self.connection, &same) {
            *lock(&self.until) = Some(until);
            return said;
        }
        if self.signs.locked() {
            return Said::Unanswered(Why::Locked.words());
        }
        if !self.window.holds(true) {
            return Said::Busy;
        }
        let Some(answer) = self.both(question, over) else { return self.window.ask(question, over) };
        if let Some(calls) = self.chat.newest() {
            *lock(&self.newest) = Some(calls.known.caller);
        }
        let said = match answer {
            // Also for a lock that came between two looks.
            Answer::Yes(_) if self.signs.locked() => Said::Unanswered(Why::Locked.words()),
            Answer::Yes(Word::Job) => Said::Job,
            Answer::Yes(_) => Said::Once,
            Answer::No => Said::No,
            Answer::Unanswered(why) => Said::Unanswered(why.words()),
        };
        if matches!(answer, Answer::No | Answer::Unanswered(Why::Refused | Why::Timeout)) {
            let until = Instant::now() + self.most;
            let (connection, question) = (self.connection, same);
            lock(&self.connected.answered).push(Answered { connection, question, said, until });
            *lock(&self.until) = Some(until);
        }
        said
    }

    fn newest(&self) -> Option<Caller> {
        lock(&self.newest).take()
    }

    fn settled(&self) {
        self.window.settled();
    }

    fn allows(&self, app: &App, level: Level, over: &dyn Fn() -> bool) -> Result<bool, String> {
        self.window.allows(app, level, over)
    }
}

#[cfg(test)]
#[path = "../tests/unit/phones.rs"]
mod tests;
