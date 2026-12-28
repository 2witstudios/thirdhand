//! Whether the person called an app that comes forward. No system says who did it, and thirdhand listens to no key
//! (`docs/mac.md`). But a click is counted, and the app switcher is a window of the Dock's as large as the screen.

use std::sync::Mutex;
use std::time::Duration;

use engine::hands::Moment;
use engine::record::TOUCHED;

use crate::ax::El;
use crate::front::back::SEEN;
use crate::windows::Lying;
use crate::{apps, clock, lock, quirks, touch, windows};

/// For how long what was there is compared with. Longer than an app takes to come by what we did.
const COUNTS: Duration = Duration::from_secs(10);
/// The most lists of windows that are kept.
const MOST: usize = 8;

/// The windows there were lately, and when, the oldest first: before each thing we did to an app, after the front went back
/// and as one opened.
static BEFORE: Mutex<Vec<(Lying, Moment)>> = Mutex::new(Vec::new());

/// Notes which windows there are. Something is about to be done that can bring an app forward, or one has opened.
pub(crate) fn before() {
    let at = clock::now();
    let Some(all) = windows::lying() else { return };
    let mut before = lock(&BEFORE);
    before.retain(|(_, was)| at.since(*was) < COUNTS);
    if before.len() >= MOST {
        before.remove(1);
    }
    before.push((all, at));
}

/// The same, look by look while an app is being started, and whether someone looks. Its window can be new, and a click in it
/// counts only if it is known to have been there.
static LOOKS: Mutex<(Vec<(Lying, Moment)>, bool)> = Mutex::new((Vec::new(), false));

/// Looks again and again, for as long as something is being started.
pub(crate) fn look_on(starting: fn() -> bool) {
    if std::mem::replace(&mut lock(&LOOKS).1, true) {
        return;
    }
    std::thread::spawn(move || {
        let (mut count, mut all, mut longest) = (0, Duration::ZERO, Duration::ZERO);
        loop {
            let at = clock::now();
            let seen = crate::pool(windows::lying);
            let took = clock::now().since(at);
            (count, all, longest) = (count + 1, all + took, longest.max(took));
            {
                let mut looks = lock(&LOOKS);
                // Asked with the lock held: whoever starts the next one finds this thread there, or gone.
                if !starting() {
                    *looks = (Vec::new(), false);
                    break;
                }
                looks.0.extend(seen.map(|seen| (seen, at)));
                forget_old(&mut looks.0, at);
            }
            std::thread::park_timeout(quirks::LOOKS_AGAIN);
        }
        clock::trace(&format!(
            "{count} looks at the windows, {:.1?} each, {longest:.1?} at most",
            all / count
        ));
    });
}

/// Keeps what can still be from [`SEEN`] before a click that counts, and the newest that surely is.
fn forget_old<T>(looks: &mut Vec<(T, Moment)>, now: Moment) {
    let old = looks.iter().filter(|(_, at)| now.since(*at) >= TOUCHED + SEEN).count();
    looks.drain(..old.saturating_sub(1));
}

/// The last of these that was there before a click so long ago, or the first of all if none was.
fn last_before<'a, T>(
    looks: impl Iterator<Item = &'a (T, Moment)> + Clone,
    now: Moment,
    click: Duration,
) -> Option<&'a T> {
    let then = looks.clone().filter(|(_, at)| now.since(*at) >= click).max_by_key(|(_, at)| *at);
    then.or_else(|| looks.min_by_key(|(_, at)| *at)).map(|(all, _)| all)
}

/// Whether it was so when they clicked, so long ago, and had been for [`SEEN`]. What came up under their pointer just before
/// isn't what they meant.
fn meant<'a, T: 'a>(
    looks: impl Iterator<Item = &'a (T, Moment)> + Clone,
    now: Moment,
    click: Duration,
    so: impl Fn(&T) -> bool,
) -> bool {
    [click.saturating_add(SEEN), click]
        .iter()
        .all(|ago| last_before(looks.clone(), now, *ago).is_some_and(&so))
}

/// How long ago the person did something that called this app, which comes forward now.
///
/// A click counts only in one of its windows, in the Dock or in the menu bar. Anywhere else they went on with something of
/// their own, and it came by itself. So a link in their own window that opens it doesn't count, and it goes back once.
/// Looks closer only if we did something just before.
pub(crate) fn since(run: u64) -> Duration {
    let (now, click) = (clock::now(), touch::since_click());
    let (before, looks) = (lock(&BEFORE), lock(&LOOKS));
    let lately = || before.iter().chain(&looks.0).filter(|(_, at)| now.since(*at) < COUNTS);
    let Some(least) = lately().map(|(all, _)| all.of_the_dock).min() else { return click };
    let Some(lie) = windows::lying() else { return Duration::MAX };
    if lie.of_the_dock > least {
        return Duration::ZERO;
    }
    // As they lay when it was clicked: since then this app has come up, and may lie over what they clicked in.
    let at = touch::pointer();
    let its = |all: &Lying| all.whose(at).and_then(|pid| u64::try_from(pid).ok()) == Some(run);
    let its = its(&lie) && meant(lately(), now, click, its);
    if its || windows::in_the_margin(at) { click } else { Duration::MAX }
}

/// Where a click was that the person made while an app had the front from us.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Clicked {
    /// Nowhere, or in an app that they didn't choose by it: their own, or the one that has the front.
    Nothing,
    /// In a window of this other app, or on something in the Dock, so that is their choice.
    Another(Option<u64>),
    /// It can't be known in what.
    Unknown,
}

/// Whether they clicked since this app came forward, and in whose window.
pub(crate) fn clicked(since: Moment, ours: u64, theirs: u64) -> Clicked {
    let (now, click) = (clock::now(), touch::since_click());
    if click > now.since(since) {
        return Clicked::Nothing;
    }
    let at = touch::pointer();
    if windows::in_the_margin(at) {
        // The Dock's own windows don't say it: they are as large as the screen.
        let until = now + quirks::ASKS;
        let on = El::everything().at(at, until).ok();
        let says = |name| on.as_ref()?.get(name, until).ok().map(|v| v.text());
        if says("AXRole").as_deref() != Some("AXDockItem") {
            return Clicked::Unknown;
        }
        return Clicked::Another(says("AXURL").and_then(|place| apps::runs_from(&place)));
    }
    let before = lock(&BEFORE);
    match last_before(before.iter(), now, click).and_then(|all| all.whose(at)) {
        Some(pid) => match u64::try_from(pid) {
            Ok(pid) if [ours, theirs].contains(&pid) => Clicked::Nothing,
            pid => Clicked::Another(pid.ok()),
        },
        None => Clicked::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Moment {
        Moment(Duration::from_millis(n))
    }

    #[test]
    fn a_click_is_judged_by_the_last_look_before_it() {
        let looks = [("early", ms(0)), ("notice", ms(8_000)), ("window", ms(8_300)), ("clicked", ms(8_400))];
        let then = |click| last_before(looks.iter(), ms(8_450), Duration::from_millis(click)).copied();
        assert_eq!([then(20), then(100), then(300)], [Some("clicked"), Some("window"), Some("notice")]);
        assert_eq!(then(60_000), Some("early"));
        assert_eq!(last_before([].iter(), ms(1), Duration::ZERO), None::<&u8>);
    }

    #[test]
    fn a_window_that_came_just_before_the_click_isnt_what_they_meant() {
        // Looked at every 50 ms, and there from 1.0 s on.
        let looks: Vec<_> = (0..60).map(|n| (n >= 20, ms(n * 50))).collect();
        let click_at =
            |at: u64| meant(looks.iter(), ms(2_000), Duration::from_millis(2_000 - at), |there| *there);
        assert_eq!([click_at(950), click_at(1_050), click_at(1_399)], [false; 3]);
        assert_eq!([click_at(1_400), click_at(1_450)], [true; 2]);
        // It was there once, and something else lay over it as they clicked.
        let looks = [(true, ms(0)), (false, ms(500))];
        assert!(!meant(looks.iter(), ms(600), Duration::from_millis(50), |there| *there));
    }

    #[test]
    fn looks_are_kept_as_long_as_a_click_counts_and_one_more() {
        let mut looks: Vec<_> = (0..40).map(|n| ((), ms(n * 100))).collect();
        forget_old(&mut looks, ms(3_900));
        assert_eq!((looks[0].1, looks.len()), (ms(2_500), 15));
        forget_old(&mut looks, ms(60_000));
        assert_eq!(looks.len(), 1);
    }
}
