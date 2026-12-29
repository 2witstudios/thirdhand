//! Connecting a phone: the person compares the code of the key that came with the one on their phone, since whoever carried
//! it could have exchanged it. `docs/questions.md`, part 7.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use asking::{Crypto, Key, flat};
use serde_json::{Value, json};

use crate::host::Host;
use crate::phones::{Looks, MOST, Phone, Signs, lock};

/// How long a key is taken once the person asked for it.
const OPEN: Duration = Duration::from_secs(5 * 60);
/// The longest name of a phone, in characters.
const NAME: usize = 40;
const LETTERS: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// Whether a key is taken now, and whether one is being looked at.
#[derive(Default)]
pub(crate) struct Connecting(Mutex<(Option<Instant>, bool)>);

/// The one that is looked at, until this is dropped.
struct Looking<'a>(&'a Connecting, Instant);

impl Connecting {
    /// Only one key is taken for each time that the person asked.
    fn take(&self) -> Result<Looking<'_>, &'static str> {
        let mut now = lock(&self.0);
        if now.1 {
            return Err("busy");
        }
        let until = now.0.take().filter(|until| Instant::now() < *until).ok_or("not-open")?;
        now.1 = true;
        Ok(Looking(self, until))
    }
}

impl Drop for Looking<'_> {
    fn drop(&mut self) {
        lock(&self.0.0).1 = false;
    }
}

impl Host {
    /// Takes one phone's key within the next 5 minutes. For the person's own hand, in a window that no program can press. An
    /// error is for them to read.
    pub fn connects(&self) -> Result<(), &'static str> {
        if self.connected.phones().len() >= MOST {
            return Err("16 phones are connected. Take one off first.");
        }
        lock(&self.connecting.0).0 = Some(Instant::now() + self.in_chat.min(OPEN));
        Ok(())
    }

    /// The phones that can answer.
    pub fn phones(&self) -> Vec<Phone> {
        self.connected.phones()
    }

    /// The one with this key can't answer any more, also a question that is open.
    pub fn take_off(&self, id: &str) {
        self.connected.take_off(id);
    }

    /// Looks at a key that came, with the person. `gone` says that whoever brought it is.
    pub(crate) fn connect(&self, signs: &dyn Signs, given: &Value, gone: &dyn Fn() -> bool) -> Value {
        match self.look_at(signs, given, gone) {
            Ok(()) => json!({"connected": true, "kept": false}),
            Err(why) => json!({"connected": false, "why": why}),
        }
    }

    fn look_at(&self, signs: &dyn Signs, given: &Value, gone: &dyn Fn() -> bool) -> Result<(), &'static str> {
        let name = given["name"].as_str().filter(|n| n.chars().count() <= NAME).map(flat);
        let name = name.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()).ok_or("wrong")?;
        let key = given["key"].as_str().and_then(|key| Key::read(key, signs)).ok_or("wrong")?;
        let looking = self.connecting.take()?;
        let looks = Looks::new(signs);
        let why = || {
            if looks.locked() || signs.locked() {
                "locked"
            } else if Instant::now() >= looking.1 {
                "time"
            } else {
                "refused"
            }
        };
        let over = || gone() || Instant::now() >= looking.1 || looks.locked();
        if signs.locked() {
            return Err("locked");
        }
        let _held = self.connected.place.own();
        let mut right = true;
        for (n, group) in key.code().iter().enumerate() {
            let (three, at) = among(group, signs).ok_or("refused")?;
            let said = signs.pick(&name, n + 1, &three, &over).ok_or_else(why)?;
            // Said only after the last, unless they find theirs nowhere.
            right &= said == Some(at);
            if said.is_none() {
                break;
            }
        }
        // Also for a lock that came between two looks.
        if over() || signs.locked() {
            return Err(why());
        }
        if !right {
            signs.tell("This isn't your phone's code. Something on the way may have exchanged it. Nothing was connected.");
            return Err("refused");
        }
        let mut old = self.connected.phones();
        old.retain(|phone| phone.name == name && phone.key != key);
        let words = "A phone that is connected once more counts twice. Allow takes the older one off.";
        let heading = format!("Take off the older phone named “{name}”?");
        if !old.is_empty() && !self.confirmed(&heading, words, &over) {
            old.clear();
        }
        // The last look at all of it, right before it counts.
        if over() || signs.locked() {
            return Err(why());
        }
        if !self.connected.connect(key, name) {
            return Err("refused");
        }
        // Only now: a try that fails takes nothing away.
        old.iter().for_each(|phone| self.connected.take_off(phone.key.id()));
        Ok(())
    }
}

/// This group among two drawn at random, in a random order, and where it is.
fn among(group: &str, crypto: &dyn Crypto) -> Option<([String; 3], usize)> {
    let drawn = crypto.random()?;
    let at = usize::from(drawn[31]) % 3;
    let mut others = drawn[..28].chunks(4).map(|four| -> String {
        four.iter().map(|byte| char::from(LETTERS[usize::from(byte % 32)])).collect()
    });
    let first = others.find(|other| other != group)?;
    let second = others.find(|other| other != group && *other != first)?;
    let mut three = [first, second, group.to_owned()];
    three.swap(at, 2);
    Some((three, at))
}

#[cfg(test)]
#[path = "../tests/unit/connect.rs"]
mod tests;
