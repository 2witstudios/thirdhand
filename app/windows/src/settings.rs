//! thirdhand's settings on this PC. They stand in the window that asks, so only the person's own hand changes them, and
//! make room for a question at once. `docs/questions.md`, part 7.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use crate::callers::{Callers, HEADING, Leave, WORDS};
use server::{Host, Phone};
use windows_hands::question::{self, Button, Pressed, ask};

const CONNECT: Pressed = Pressed::Choice(0);
const TAKE_OFF: Pressed = Pressed::Choice(1);
const NEVER: Pressed = Pressed::Choice(2);
const STOP: Pressed = Pressed::Choice(3);
const QUIT: Pressed = Pressed::Choice(4);
const PUREPOINT: Pressed = Pressed::Choice(5);

/// Beside "Never ask me".
const EVERY: &str = "This counts for every program on this PC that uses thirdhand, until thirdhand ends, but not for \
    PurePoint while that answers for you. Rules you made in PurePoint don’t hold for other programs. A rule that says never \
    still refuses.";
/// What an agent needs of the PC while the person is away, and what that costs.
const AWAY: &str = "While this PC is locked nothing is done. For web pages its display has to be on as well. \
    To keep it so, turn off in Windows’ Settings: sleep and screen timeouts (System › Power & battery), the screen saver \
    (Personalization › Lock screen), and signing in again after a while and Dynamic lock (Accounts › Sign-in options). \
    Whoever is at your PC can use it then.";

/// How many phones stand in one window, so that all of it fits on a small screen.
const PAGE: usize = 3;
const MORE: Pressed = Pressed::Choice(usize::MAX);

/// Something to put to the person: the heading, the words, the buttons, and whether these words are out of date. Then it
/// closes, and gives nothing.
type Put<'a> = &'a dyn Fn(&str, &str, &[Button<'_>], &dyn Fn() -> bool) -> Pressed;

/// Whether they are there, until this is dropped.
struct Shown;
static SHOWN: AtomicBool = AtomicBool::new(false);

impl Drop for Shown {
    fn drop(&mut self) {
        SHOWN.store(false, Ordering::SeqCst);
    }
}

/// Shows them until they are closed. One at a time.
pub(crate) fn show(host: &Host, callers: Option<&Callers>) {
    if SHOWN.swap(true, Ordering::SeqCst) {
        return;
    }
    let _shown = Shown;
    let put = |heading: &str, words: &str, buttons: &[Button<'_>], old: &dyn Fn() -> bool| loop {
        question::wait_for_others();
        let said = ask(heading, words, buttons, false, &|| question::others_wait() || old());
        if said != Pressed::Nothing || old() {
            return said;
        }
    };
    while turn(host, callers, &put) {}
}

/// Shows them once, and does what was pressed. False once they are closed.
fn turn(host: &Host, callers: Option<&Callers>, put: Put<'_>) -> bool {
    let leave = || callers.and_then(Callers::leave);
    let now = || (phones(host), host.never_asks(), host.is_stopped(), leave());
    let shown = now();
    let (phones, never, stopped) = (&shown.0, shown.1, shown.2);
    let speaks = shown.3.map(|leave| leave == Leave::Yes);
    let words = format!(
        "{}{}\n{}{}\n{AWAY}\nPhones that can answer for you, until thirdhand ends: {}{}",
        if stopped { "Agents are stopped." } else { "Agents can use this PC’s apps." },
        host.stop_key().map(|lost| format!("\n{lost}")).unwrap_or_default(),
        if never {
            "“Never ask me” is on: they do it unasked."
        } else {
            "You are asked about what matters."
        },
        match speaks {
            Some(true) => "\nPurePoint may answer for you, with its own level and rules.",
            _ => "",
        },
        phones.len(),
        // One fewer makes room for what is said of PurePoint.
        listed(phones, 0, PAGE - usize::from(speaks.is_some()))
    );
    let mut buttons = vec![("Connect a phone", CONNECT), ("Take off a phone", TAKE_OFF)];
    buttons.push((if never { "Ask me again" } else { "Never ask me" }, NEVER));
    buttons.push((if stopped { "Let agents go on" } else { "Stop agents" }, STOP));
    buttons.extend(
        speaks.map(|speaks| (if speaks { "Take off PurePoint" } else { "Let PurePoint answer" }, PUREPOINT)),
    );
    buttons.extend([("Quit thirdhand", QUIT), ("Close", Pressed::Dont)]);
    let tell = |words: &str| put("thirdhand", words, &[("OK", Pressed::Dont)], &|| false);
    let done = match put("thirdhand’s settings", &words, &buttons, &|| now() != shown) {
        CONNECT => host.connects().map(|()| {
            tell("Choose this PC on your phone now. For 5 minutes thirdhand takes one phone.");
        }),
        TAKE_OFF => {
            take_off(host, put);
            Ok(())
        }
        NEVER => {
            let buttons = [("Don’t", Pressed::Dont), ("Never ask me", Pressed::Allow)];
            let on = !never
                && put("Never ask you on this PC again?", EVERY, &buttons, &|| false) == Pressed::Allow;
            host.never_ask(on)
        }
        PUREPOINT => match callers {
            Some(callers) if speaks == Some(true) => callers.take_back(host),
            Some(callers) => {
                let buttons = [("Don’t Allow", Pressed::Dont), ("Allow", Pressed::Allow)];
                if put(HEADING, WORDS, &buttons, &|| false) == Pressed::Allow {
                    callers.give();
                }
                Ok(())
            }
            None => Ok(()),
        },
        STOP if stopped => host.go_on().map(drop),
        STOP => {
            host.stop();
            Ok(())
        }
        QUIT => {
            // It says so to this process as anybody would, and ends it.
            if let Some(Err(why)) = crate::stays::ask("quit") {
                tell(&why);
            }
            return false;
        }
        Pressed::Nothing => Ok(()),
        _ => return false,
    };
    if let Err(why) = done {
        tell(why);
    }
    true
}

/// The newest first.
fn phones(host: &Host) -> Vec<Phone> {
    host.phones().into_iter().rev().collect()
}

/// Shows the phones, a few at a time, and takes one off.
fn take_off(host: &Host, put: Put<'_>) {
    let mut from = 0;
    loop {
        let phones = phones(host);
        from = if from < phones.len() { from } else { 0 };
        let names: Vec<String> = (from..phones.len().min(from + PAGE)).map(|n| (n + 1).to_string()).collect();
        let mut buttons = vec![("None", Pressed::Dont)];
        buttons.extend((phones.len() > PAGE).then_some(("Show others", MORE)));
        buttons.extend(names.iter().zip(from..).map(|(name, n)| (&**name, Pressed::Choice(n))));
        let words = format!("Connected: {}{}", phones.len(), listed(&phones, from, PAGE));
        match put("Which phone can’t answer any more?", &words, &buttons, &|| self::phones(host) != phones)
        {
            MORE => from += PAGE,
            Pressed::Choice(n) => {
                return phones.get(n).into_iter().for_each(|phone| host.take_off(phone.key.id()));
            }
            Pressed::Nothing => {}
            _ => return,
        }
    }
}

/// One page of them, each with its number, name, code and when it was connected.
fn listed(phones: &[Phone], from: usize, page: usize) -> String {
    let line = |(n, phone): (usize, &Phone)| {
        let ago = SystemTime::now().duration_since(phone.since).unwrap_or_default();
        let (name, code) = (&phone.name, phone.key.code().join(" "));
        format!("\n{}. “{name}”, code {code}, connected {}", n + 1, since(ago))
    };
    let shown: String = phones.iter().enumerate().skip(from).take(page).map(line).collect();
    let others = phones.len() - phones.len().min(page);
    if others > 0 { format!("{shown}\nand {others} more") } else { shown }
}

fn since(ago: Duration) -> String {
    match ago.as_secs() / 3600 {
        0 => "within the last hour".to_owned(),
        hours @ 1..48 => format!("{hours} h ago"),
        hours => format!("{} days ago", hours / 24),
    }
}

#[cfg(test)]
#[path = "../tests/unit/settings.rs"]
mod tests;
