//! An app that came forward by our doing goes back, also when macOS lets the first request pass. As long as it stays, the
//! person types into an app they didn't choose.

use std::time::Duration;

use engine::hands::Moment;
use engine::record::{Front, TOUCHED};
use objc2_foundation::NSString;

use super::*;
use crate::called::Clicked;

/// After how long without a change it is asked for again, each time counted from the last request.
const GAPS: [Duration; 5] = [
    Duration::from_millis(100),
    Duration::from_millis(300),
    Duration::from_millis(600),
    Duration::from_millis(1200),
    Duration::from_millis(2400),
];

/// So long an app has to be there before a click or a key can be meant for it. Until then it is what they were doing before
/// they saw it [guess].
pub(crate) const SEEN: Duration = Duration::from_millis(400);

/// The person's hands at one moment: how long ago the last click and the last key were. Never which key.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hands {
    pub(crate) at: Moment,
    pub(crate) click: Duration,
    pub(crate) key: Duration,
}

/// Whether they went on in the app that has been in front since `came`, so that it is theirs now. A click says so
/// once they could see it. A key does only if they began to type then: whoever goes on typing still means their own app.
fn chose(came: Moment, before: Hands, now: Hands) -> bool {
    let clicked = now.click + SEEN <= now.at.since(came);
    let paused = before.at.since(came) >= SEEN && before.key >= TOUCHED;
    clicked || paused && now.key < now.at.since(before.at)
}

/// Whether macOS has the front for a question of its own, such as the one after an app has crashed, or for the locked screen.
/// The login window without a lock only says that the app in front has ended and no other came.
fn macos_asks(system: Option<&str>, locked: bool) -> bool {
    locked || system.is_some_and(|name| name != SYSTEM[0])
}

/// Whether the person's own app has ended and nobody came, and their hands are still: Spotlight has their keys and isn't told as in front.
fn nobody(front: Front, now: Moment, system: Option<&str>, still: Duration) -> bool {
    let long = now.since(front.since).min(still) >= quirks::NOBODY_COMES;
    front.app.is_none() && front.theirs.is_none() && long && system == Some(SYSTEM[0])
}

/// Then there is nobody to give the front back to, and none was lent until they clicked something (macOS 15, run 52488502846). So Finder is
/// asked for once the engine wants to know whose the front is, and again if the request was passed over. macOS 26 does it by itself.
pub(crate) fn somebody() {
    let (at, system) = (clock::now(), *lock(&ASKING));
    // One more would come late, over the app that is lent the front next.
    let asked = lock(&EXPECTED).is_some_and(|(_, asked)| at.since(asked) < GAPS[2]);
    if !asked && nobody(now(), at, system, touch::still()) && nobody_can_come(at + quirks::ASKS).is_none() {
        let finder = NSString::from_str("com.apple.finder");
        let finder = NSRunningApplication::runningApplicationsWithBundleIdentifier(&finder).firstObject();
        finder.and_then(|app| u64::try_from(app.processIdentifier()).ok()).into_iter().for_each(ask);
    }
}

/// The app that came is theirs from here on: it isn't taken back any more, and the next lending goes back to it.
fn kept(came: Front) {
    if let Some(run) = came.app {
        record().get_or_insert_default().kept(run);
    }
    if let Who::Us(ticket) = came.by {
        lock(&OPENING).over(ticket);
    }
    typed::by_front(now(), clock::now());
    windows::forget();
}

/// This app has ended while it had the front from us, and no other came. Theirs is asked for, or what they clicked meanwhile: theirs
/// would come over what they have just chosen, before that has come itself.
pub(super) fn after_its_end(ended: u64, to: u64, front: Front) {
    let clicked = typed::lent_since().map_or(Clicked::Nothing, |since| called::clicked(since, ended, to));
    clock::trace(&format!("the app in front has ended, clicked meanwhile: {clicked:?}"));
    let to = match clicked {
        Clicked::Nothing | Clicked::Unknown => to,
        // Their click can be lost as the app ends, and then nobody is in front (macOS 15, run 52222673159).
        Clicked::Another(Some(app)) => app,
        Clicked::Another(None) => return unless_one_comes(to),
    };
    if clicked != Clicked::Unknown {
        ask(to);
    }
    see_it_back(to, front);
}

/// They clicked something in the Dock that is no running app: one that starts by it, a folder, the Trash. If nobody comes forward by that,
/// what they type goes nowhere. So then theirs is asked for.
fn unless_one_comes(theirs: u64) {
    let lent = LENT.load(SeqCst);
    std::thread::spawn(move || {
        let from = clock::now();
        let nobody = |r: &mut Option<FrontRecord>| r.get_or_insert_default().front().app.is_none();
        drop(CAME.wait_timeout_while(record(), quirks::NOBODY_COMES, nobody));
        let known = look_from_anywhere();
        let front = now();
        if !known
            || front.app.is_some()
            || LENT.load(SeqCst) != lent
            || macos_asks(*lock(&ASKING), quirks::locked())
        {
            return;
        }
        clock::trace(&format!(
            "the front: nobody came in {:.1?}, so theirs is asked for",
            clock::now().since(from)
        ));
        ask(theirs);
        see_it_back(theirs, front);
    });
}

/// This app has ended while it had the front from us, and macOS put theirs there by itself. It does so up to 90 ms later, also over
/// what they have clicked meanwhile (macOS 26, run 52218294024). Then the app they clicked is asked for, again and again: the first
/// request was passed over once (macOS 15, run 52240819867).
pub(super) fn put_there_after(ended: u64, front: Front) {
    let (Some(since), Some(theirs)) = (typed::lent_since(), front.app) else { return };
    if front.by != Who::Person
        && let Clicked::Another(Some(app)) = called::clicked(since, ended, theirs)
    {
        clock::trace(&format!(
            "the app in front has ended, and they clicked process {app}, so it is asked for"
        ));
        ask(app);
        see_it_back(app, front);
    }
}

/// Asks again and again until this app is back, and stops for good once another has come, the front was lent anew or the
/// person has gone on in the one that is there. The first request was passed over once (macOS 15, run 52157249970), and once
/// when the app in front had ended and none was there (macOS 15, run 52198521034).
pub fn see_it_back(to: u64, came: Front) {
    let lent = LENT.load(SeqCst);
    std::thread::spawn(move || {
        let mut before = touch::hands();
        for gap in GAPS {
            let same = |r: &mut Option<FrontRecord>| r.get_or_insert_default().front() == came;
            drop(CAME.wait_timeout_while(record(), gap, same));
            // A report can be late, but not what is so now. If that isn't known, they may have gone elsewhere.
            let known = look_from_anywhere();
            let hands = touch::hands();
            if now() != came || LENT.load(SeqCst) != lent {
                return clock::trace(&format!("the front: no longer asked for, {:?} has it", now().app));
            }
            // Asked for now, their app would cover what they have to answer.
            if came.app.is_none() && macos_asks(*lock(&ASKING), quirks::locked()) {
                return clock::trace("the front: macOS asks the person something, so nobody is asked for");
            }
            if came.app.is_some() && chose(came.since, before, hands) {
                clock::trace("the front: they went on in the app that came, so it stays");
                return kept(came);
            }
            before = hands;
            if !known {
                continue;
            }
            let other_way = quirks::bring_without_windows(to);
            if !other_way {
                ask(to);
            }
            let after = hands.at.since(came.since);
            clock::trace(&format!(
                "the front: not back after {after:.0?}, asked again, SkyLight: {other_way}"
            ));
        }
    });
}

#[cfg(test)]
#[path = "../../tests/unit/back.rs"]
mod tests;
