//! Who is at the other end of a connection, as far as that can be known.

use std::time::Duration;

use engine::rules::{Caller, Level};
use serde_json::Value;

/// The other end of a connection, as the system knows it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Peer {
    /// Its process, if the platform could tell.
    pub process: Option<u32>,
    /// A name for the process that no other can come to have, where the platform has one: on the Mac its audit token.
    pub token: Option<[u8; 32]>,
}

/// Says who an agent is.
pub trait Who: Send + Sync {
    /// Who is at the other end. `says` is what it calls itself, which proves nothing.
    fn is(&self, peer: &Peer, says: &str) -> Known;

    /// For one that isn't known to speak for the person, and may only be early: waits until that is known, or `over`. Whether
    /// it is known now. If the person has to say so first, the client is told, and for how long they are asked.
    fn waits(&self, _peer: &Peer, _tells: &dyn Fn(Duration), _over: &dyn Fn() -> bool) -> bool {
        false
    }

    /// Why whoever is at the other end doesn't speak for the person, for a person to read. A stranger hears this and no more.
    fn why(&self, _: &Peer) -> String {
        "thirdhand can't tell that this program speaks for you".to_owned()
    }
}

/// What is known of whoever is calling.
#[derive(Clone, Debug, Default)]
pub struct Known {
    /// What the engine goes by. For one that speaks for the person its layers are this computer's own, beside those
    /// that come with each call.
    pub caller: Caller,
    /// Whether what comes through the client in the person's name is the person's: their answers, and the rules of its
    /// agents. Any program can write either, so this is never taken from what the client says. What it takes to know
    /// is in `docs/questions.md`.
    pub speaks_for_person: bool,
}

/// Nobody is known: everyone is asked about, in the platform's own window.
#[derive(Clone, Copy, Debug, Default)]
pub struct Strangers;

impl Who for Strangers {
    fn is(&self, _: &Peer, says: &str) -> Known {
        let caller = Caller { name: says.to_owned(), ..Caller::at(Level::Ask) };
        Known { caller, speaks_for_person: false }
    }
}

/// Who uses a tool, and what it said of itself, for when more is known of it.
pub(crate) struct Calls {
    pub(crate) known: Known,
    pub(crate) says: String,
    pub(crate) given: Option<Value>,
}
