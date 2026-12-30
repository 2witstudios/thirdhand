//! Who is calling. PurePoint's daemon speaks for the person, once its app has introduced it (contract C14). Everyone
//! else is asked about, in thirdhand's own window.

use std::time::Duration;

use mac_app::introduce::{self, Introduced, Wants};
use mac_app::signature::{self, Wanted, own_team};
use server::{Known, Peer, Strangers, Who};

/// PurePoint's app.
const APP: &str = "com.2witstudios.PurePoint";
/// The first version of it that starts its daemon in an environment it made itself. Before that, an agent could have it
/// introduce a daemon of the agent's choice: `docs/questions.md`, part 5. Set last, to the version of exactly the
/// published PurePoint that passed `introduction.yml`. A signed candidate counts as its version for good, since somebody
/// may have a copy: if it had a fault, the mended one has a higher number, and that one goes here.
const SINCE: Option<&str> = Some("0.22.1");
const DAEMON: &str = "pu-engine";
/// How long its introduction gets if its first call is here before that. The app introduces it 1 s after we ended.
const WAIT: Duration = Duration::from_secs(5);

/// Who was introduced, or why nobody can be.
pub(crate) struct Callers {
    /// PurePoint's daemon by its signature, whoever started it.
    daemon: Result<Wanted, String>,
    introduced: Result<Introduced, String>,
}

impl Callers {
    /// Listens for introductions, each time launchd starts us: PurePoint's app introduces its daemon again whenever that
    /// connects, so a restart of either is no matter.
    pub(crate) fn hear(id: &str) -> Callers {
        let team = own_team().ok_or("this copy of thirdhand isn't signed by a team, so it trusts no program");
        let team = team.map_err(str::to_owned);
        let daemon = team.clone().and_then(|team| Wanted::from_team(&team, DAEMON, ""));
        let wants = team.and_then(|team| {
            let since = SINCE.ok_or("no version of PurePoint's app is trusted with your answers yet")?;
            let since = format!("and info [CFBundleShortVersionString] >= \"{since}\"");
            let (app, any) = (Wanted::from_team(&team, APP, &since)?, Wanted::from_team(&team, APP, "")?);
            Ok(Wants { app, any, daemon: daemon.clone()? })
        });
        // It is answered in any case, and with why nobody can be: launchd keeps starting us for one that isn't taken.
        let nobody = wants.as_ref().err().cloned();
        let heard = introduce::listen(&format!("{id}.introduce"), wants, |judged| match judged {
            Ok(token) => eprintln!("introduced: vouched for process {:?}", introduce::number(token)),
            Err(why) => eprintln!("introduced: not vouched for: {why}"),
        });
        let introduced = nobody.map_or(heard, Err);
        if let Err(why) = &introduced {
            eprintln!("nobody can be introduced: {why}");
        }
        Callers { daemon, introduced }
    }

    /// Whether it is PurePoint's daemon, by its signature.
    fn is_daemon(&self, peer: &Peer) -> Result<bool, &String> {
        let is = |daemon| peer.token.is_some_and(|token| signature::process(&token, daemon).is_ok());
        self.daemon.as_ref().map(is)
    }

    /// Why nobody vouches for a process, by whether it is PurePoint's daemon. If it isn't, it hears nothing of the others.
    fn says(&self, daemon: Result<bool, &String>) -> String {
        match (daemon, &self.introduced) {
            (Err(why), _) | (Ok(true), Err(why)) => why.clone(),
            (Ok(true), Ok(introduced)) => introduced.why(),
            (Ok(false), _) => Strangers.why(&Peer::default()),
        }
    }
}

impl Who for Callers {
    fn is(&self, peer: &Peer, says: &str) -> Known {
        let vouched =
            self.introduced.as_ref().ok().zip(peer.token).is_some_and(|(who, token)| who.is(&token));
        let mut known = Strangers.is(peer, says);
        if vouched {
            // Its rules come with each call. This computer has none of its own beside them.
            known.caller.layers.clear();
            known.speaks_for_person = true;
        }
        known
    }

    fn waits(&self, peer: &Peer, _: &dyn Fn(Duration), over: &dyn Fn() -> bool) -> bool {
        let Some((introduced, token)) = self.introduced.as_ref().ok().zip(peer.token) else { return false };
        introduced.comes(&token, || self.is_daemon(peer) == Ok(true), over, WAIT)
    }

    fn why(&self, peer: &Peer) -> String {
        self.says(self.is_daemon(peer))
    }
}

#[cfg(test)]
#[path = "../tests/unit/callers.rs"]
mod tests;
