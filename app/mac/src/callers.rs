//! Who is calling. PurePoint's daemon speaks for the person, once its app has introduced it (contract C14). Everyone
//! else is asked about, in thirdhand's own window.

use mac_app::introduce::{self, Introduced, Wants};
use mac_app::signature::{Wanted, own_team};
use server::{Known, Peer, Strangers, Who};

/// PurePoint's app.
const APP: &str = "com.2witstudios.PurePoint";
/// The first version of it that starts its daemon in an environment it made itself. Before that, an agent could have it
/// introduce a daemon of the agent's choice: `docs/questions.md`, part 5. None is out yet, so nobody is vouched for.
const SINCE: Option<&str> = None;
const DAEMON: &str = "pu-engine";

/// Who was introduced, if anyone can be.
pub(crate) struct Callers(Option<Introduced>);

impl Callers {
    /// Listens for introductions. Nobody can be introduced to a copy that has no team of its own, as one that was built
    /// here, or that launchd didn't start.
    pub(crate) fn hear(id: &str) -> Callers {
        let introduced = own_team().ok_or("it isn't signed by a team".to_owned()).and_then(|team| {
            let since = SINCE.ok_or("no version of PurePoint's app is trusted with it yet")?;
            let since = format!("and info [CFBundleShortVersionString] >= \"{since}\"");
            let app = Wanted::from_team(&team, APP, &since)?;
            let daemon = Wanted::from_team(&team, DAEMON, "")?;
            introduce::listen(&format!("{id}.introduce"), Wants { app, daemon }, |judged| match judged {
                Ok(()) => eprintln!("introduced: vouched for"),
                Err(why) => eprintln!("introduced: not vouched for: {why}"),
            })
        });
        if let Err(why) = &introduced {
            eprintln!("nobody can be introduced: {why}");
        }
        Callers(introduced.ok())
    }
}

impl Who for Callers {
    fn is(&self, peer: &Peer, says: &str) -> Known {
        let vouched =
            self.0.as_ref().zip(peer.token).is_some_and(|(introduced, token)| introduced.is(&token));
        let mut known = Strangers.is(peer, says);
        if vouched {
            // Its rules come with each call. This computer has none of its own beside them.
            known.caller.layers.clear();
            known.speaks_for_person = true;
        }
        known
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On the list for the first release: the number of the first PurePoint with #803 and an environment of the daemon's
    /// own. Whoever fills it in finds this.
    #[test]
    fn no_version_of_purepoint_is_trusted_yet_and_one_will_be_a_whole_number() {
        let whole = |v: &str| v.split('.').count() == 3 && v.split('.').all(|n| n.parse::<u32>().is_ok());
        assert!(SINCE.is_none_or(whole));
        assert!(whole("0.22.0") && !whole("0.22") && !whole("0.22.0-beta"));
    }

    #[test]
    fn nobody_is_vouched_for_who_wasnt_introduced() {
        let callers = Callers(Some(Introduced::default()));
        for token in [None, Some([0; 32])] {
            let known = callers.is(&Peer { process: Some(1), token }, "PurePoint");
            assert!(!known.speaks_for_person && known.caller.layers.len() == 1);
        }
        assert!(!Callers(None).is(&Peer::default(), "").speaks_for_person);
    }
}
