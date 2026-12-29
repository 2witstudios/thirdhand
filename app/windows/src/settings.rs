//! thirdhand's settings on this PC. They stand in the window that asks, so only the person's own hand changes them, and
//! make room for a question at once. `docs/questions.md`, part 7.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use server::{Host, Phone};
use windows_hands::question::{self, Pressed, ask};

const CONNECT: Pressed = Pressed::Choice(0);
const TAKE_OFF: Pressed = Pressed::Choice(1);
const NEVER: Pressed = Pressed::Choice(2);
const STOP: Pressed = Pressed::Choice(3);
const QUIT: Pressed = Pressed::Choice(4);

/// Beside "Never ask me".
const EVERY: &str = "This counts for every program on this PC that uses thirdhand, until thirdhand ends. Rules you made \
    in PurePoint don’t hold for other programs. A rule that says never still refuses.";

type Button<'a> = (&'a str, Pressed);

/// Something to put to the person: the heading, the words and the buttons.
type Put<'a> = &'a dyn Fn(&str, &str, &[Button<'_>]) -> Pressed;

/// Shows them until they are closed. One at a time.
pub(crate) fn show(host: &Host) {
    static OPEN: AtomicBool = AtomicBool::new(false);
    if OPEN.swap(true, Ordering::SeqCst) {
        return;
    }
    let put = |heading: &str, words: &str, buttons: &[Button<'_>]| loop {
        question::wait_for_others();
        let said = ask(heading, words, buttons, &question::others_wait);
        if said != Pressed::Nothing {
            return said;
        }
    };
    while turn(host, &put) {}
    OPEN.store(false, Ordering::SeqCst);
}

/// Shows them once, and does what was pressed. False once they are closed.
fn turn(host: &Host, put: Put<'_>) -> bool {
    let phones = host.phones();
    let (never, stopped) = (host.never_asks(), host.is_stopped());
    let words = format!(
        "{}\n{}\nWhile this PC is locked nothing is done. It has to stay unlocked for agents to go on while you are \
         away.\nPhones that can answer for you, until thirdhand ends: {}\n{}",
        if stopped { "Agents are stopped." } else { "Agents can use this PC’s apps." },
        if never {
            "“Never ask me” is on: they do it unasked."
        } else {
            "You are asked about what matters."
        },
        phones.len(),
        listed(&phones)
    );
    let mut buttons = vec![("Connect a phone", CONNECT), ("Take off a phone", TAKE_OFF)];
    buttons.push((if never { "Ask me again" } else { "Never ask me" }, NEVER));
    buttons.push((if stopped { "Let agents go on" } else { "Stop agents" }, STOP));
    buttons.extend([("Quit thirdhand", QUIT), ("Close", Pressed::Dont)]);
    let tell = |words: &str| put("thirdhand", words, &[("OK", Pressed::Dont)]);
    let done = match put("thirdhand’s settings", &words, &buttons) {
        CONNECT => host.connects().map(|()| {
            tell("Choose this PC on your phone now. For 5 minutes thirdhand takes one phone.");
        }),
        TAKE_OFF => take_off(host, &phones, put),
        NEVER => {
            let buttons = [("Don’t", Pressed::Dont), ("Never ask me", Pressed::Allow)];
            host.never_ask(
                !never && put("Never ask you on this PC again?", EVERY, &buttons) == Pressed::Allow,
            )
        }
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
        _ => return false,
    };
    if let Err(why) = done {
        tell(why);
    }
    true
}

fn take_off(host: &Host, phones: &[Phone], put: Put<'_>) -> Result<(), &'static str> {
    let names: Vec<String> = (1..=phones.len()).map(|n| n.to_string()).collect();
    let mut buttons = vec![("None", Pressed::Dont)];
    buttons.extend(names.iter().enumerate().map(|(n, name)| (&**name, Pressed::Choice(n))));
    if let Pressed::Choice(n) = put("Which phone can’t answer any more?", &listed(phones), &buttons) {
        phones.get(n).into_iter().for_each(|phone| host.take_off(phone.key.id()));
    }
    Ok(())
}

/// Each with its number, name, code and when it was connected.
fn listed(phones: &[Phone]) -> String {
    let line = |(n, phone): (usize, &Phone)| {
        let ago = SystemTime::now().duration_since(phone.since).unwrap_or_default();
        format!("{}. “{}”, code {}, connected {}", n + 1, phone.name, phone.key.code().join(" "), since(ago))
    };
    phones.iter().enumerate().map(line).collect::<Vec<_>>().join("\n")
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
