//! A computer whose person answers at their phones as well. The cipher is made up.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use asking::Crypto;
use engine::guard::{Question, Said};
use engine::{Engine, Limits};
use hands::fake::apps;
use serde_json::{Value, json};
use server::{Host, Signs, Window};

use crate::cipher::{Fake, encoded, key, point};
use crate::common::mute::pause;
use crate::common::{Client, Desk, Friend, Paced, TheirWindow};

/// The computer with the window that phones answer beside.
pub(crate) struct Pc {
    pub(crate) window: TheirWindow,
    pub(crate) here: Arc<Here>,
}

#[derive(Default)]
pub(crate) struct Here {
    pub(crate) locked: AtomicBool,
    /// What stood in the window beside the phones, and how many stand there now.
    pub(crate) shown: Mutex<Vec<String>>,
    pub(crate) open: AtomicUsize,
    /// The number of the key whose code stands on their phone, and the group for which they press another than that.
    pub(crate) phone: AtomicUsize,
    pub(crate) wrong: AtomicUsize,
    /// They press nothing, or say that it is none of the three.
    pub(crate) idle: AtomicBool,
    pub(crate) none: AtomicBool,
    /// The window can't be shown.
    pub(crate) unseen: AtomicBool,
    /// It locks as they press the fourth group.
    pub(crate) locks: AtomicBool,
    /// It was locked while the second stood there, and isn't any more as they press it.
    pub(crate) locked_once: AtomicBool,
    /// What each of the groups stood among, and what was told besides.
    pub(crate) picked: Mutex<Vec<[String; 3]>>,
    pub(crate) told: Mutex<Vec<String>>,
}

struct Opened<'a>(&'a AtomicUsize);

impl Opened<'_> {
    fn new(open: &AtomicUsize) -> Opened<'_> {
        open.fetch_add(1, SeqCst);
        Opened(open)
    }
}

impl Drop for Opened<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, SeqCst);
    }
}

impl Crypto for Pc {
    fn random(&self) -> Option<[u8; 32]> {
        Fake.random()
    }
    fn hash(&self, of: &[u8]) -> Option<[u8; 32]> {
        Fake.hash(of)
    }
    fn is_point(&self, key: &[u8; 65]) -> bool {
        Fake.is_point(key)
    }
    fn signed(&self, key: &[u8; 65], hash: &[u8; 32], signature: &[u8; 64]) -> bool {
        Fake.signed(key, hash, signature)
    }
}

impl Signs for Pc {
    fn computer(&self) -> String {
        "p".repeat(63)
    }
    fn locked(&self) -> bool {
        self.here.locked.load(SeqCst)
    }
    fn ask(&self, question: &Question, words: &str, over: &dyn Fn() -> bool) -> Said {
        self.here.shown.lock().unwrap().push(words.to_owned());
        self.here.open.fetch_add(1, SeqCst);
        let said = self.window.ask(question, over);
        self.here.open.fetch_sub(1, SeqCst);
        said
    }
    fn pick(
        &self,
        name: &str,
        n: usize,
        three: &[String; 3],
        over: &dyn Fn() -> bool,
    ) -> Option<Option<usize>> {
        assert!((1..=4).contains(&n) && name.starts_with("Phone"), "{n} {name}");
        self.here.picked.lock().unwrap().push(three.clone());
        let _open = Opened::new(&self.here.open);
        while self.here.idle.load(SeqCst) && !over() {
            pause(5);
        }
        if over() || self.here.unseen.load(SeqCst) {
            return None;
        }
        if self.here.none.load(SeqCst) {
            return Some(None);
        }
        if n == 4 && self.here.locks.load(SeqCst) {
            self.here.locked.store(true, SeqCst);
        }
        if n == 2 && self.here.locked_once.load(SeqCst) {
            self.here.locked.store(true, SeqCst);
            while !over() {
                pause(5);
            }
            self.here.locked.store(false, SeqCst);
            // Until it is looked at once more.
            pause(1_100);
        }
        let theirs = key(self.here.phone.load(SeqCst).max(1) as u8);
        let Some(at) = three.iter().position(|group| *group == theirs.code()[n - 1]) else {
            return Some(None);
        };
        Some(Some(if self.here.wrong.load(SeqCst) == n { (at + 1) % 3 } else { at }))
    }
    fn tell(&self, words: &str) {
        self.here.told.lock().unwrap().push(words.to_owned());
    }
}

impl Window for Pc {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        self.window.ask(question, over)
    }
    fn confirm(&self, heading: &str, words: &str, over: &dyn Fn() -> bool) -> bool {
        self.window.confirm(heading, words, over)
    }
    fn signs(&self) -> Option<&dyn Signs> {
        Some(self)
    }
}

/// Nobody is at the window, and no phone is connected.
pub(crate) fn bare(most: u64) -> (Desk, Arc<Here>) {
    // Two agents in one app take turns there, before anyone is asked.
    let mut other = apps::form(2);
    (other.app.name, other.app.key) = ("Other".to_owned(), "other".to_owned());
    let mut desk = Desk::new(vec![apps::form(1), other]);
    let here = Arc::new(Here::default());
    let Desk { fake, person, note, .. } = &desk;
    let window = Pc { window: TheirWindow(Arc::clone(person)), here: Arc::clone(&here) };
    let paced = Paced(Arc::clone(fake), Arc::clone(&person.pace));
    let engine = Engine::new(Arc::new(paced), Limits::default());
    let host = Host::new(engine, Box::new(window), Box::new(Friend), note.clone());
    let most = Duration::from_millis(most);
    desk.host = Arc::new(host.waiting_at_most(most, most));
    desk.person.away.store(true, SeqCst);
    (desk, here)
}

/// The same with the phones 1 and 2 connected.
pub(crate) fn pc(most: u64) -> (Desk, Arc<Here>) {
    let (desk, here) = bare(most);
    for n in [1, 2] {
        assert_eq!(connects(&desk, &here, n), json!({"connected": true, "kept": false}));
    }
    here.picked.lock().unwrap().clear();
    (desk, here)
}

/// The person asks for it at the computer, and the phone with this key is there.
pub(crate) fn connects(desk: &Desk, here: &Here, n: u8) -> Value {
    here.phone.store(n.into(), SeqCst);
    desk.host.connects().unwrap();
    brings(&mut desk.client(), n)
}

/// The key of this phone comes.
pub(crate) fn brings(c: &mut Client, n: u8) -> Value {
    let mut said = c.ask("dev.thirdhand/connect", comes(n))["result"].take();
    for more in ["_meta", "resultType"] {
        said.as_object_mut().unwrap().remove(more);
    }
    said
}

pub(crate) fn comes(n: u8) -> Value {
    json!({"key": encoded(&point(n)), "name": format!("Phone {n}")})
}

pub(crate) fn reaches_phones(desk: &Desk) -> Client {
    let mut c = desk.client();
    c.can = json!({"elicitation": {}, "extensions": {"dev.purepoint/signed-question": {}}});
    c
}
