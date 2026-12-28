//! Choosing in an app's own list while that list is shut. An open one takes the person's keyboard, so it is opened
//! once, with the front lent to its app, read, and shut again at once. From then on its items can be pressed
//! without opening it. Found by the proof lane; why is in `docs/mac.md`.

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::channel;

use engine::hands::{Answer, Moment};
use engine::view::{Control, Role};

use crate::act::{self, No};
use crate::ax::{El, Lost};
use crate::session::Session;
use crate::{clock, ears, front, helper, keys, quirks, touch, windows};

/// Whether a list that didn't come in time is still being looked out for.
static LOOKING: AtomicBool = AtomicBool::new(false);

const MAY_OPEN: &str = "its list didn't open and shut again in time, so it can't be read. It may still open for a moment, and is shut then";
const STILL_LOOKING: &str =
    "a list that was asked for just now may still open, so no other is opened. Try again in a few seconds";
const ON_A_PAGE: &str = "this list can't be read without opening it over the person's work";

/// Shows an agent the options. The list itself is shut by then.
pub(crate) fn unfold(s: &mut Session, c: &Control, until: Moment) -> Result<Answer, No> {
    let el = s.same(c, until)?;
    if c.place.is_page() {
        if s.is_browsers_list(&el, until)? {
            return Err(No::Cannot(ON_A_PAGE));
        }
        // A button that brings up more of the page.
        return act::perform(s, &el, &["AXPress"], until);
    }
    if c.role == Role::Combo {
        return Err(No::Cannot("write into it instead; its list would open over the person's work"));
    }
    if menu_of(&el, until).is_some_and(|menu| !items(&menu, until).is_empty()) {
        s.unfolded(Some(c.id), Vec::new());
        return Ok(Answer::Shown);
    }
    if LOOKING.load(SeqCst) {
        return Err(No::Cannot(STILL_LOOKING));
    }
    // Before the front is taken: starting it takes a moment.
    clock::trace("T unfold: it is the same");
    let ready = helper::ready();
    clock::trace("T unfold: helper runs");
    if !front::has(s.pid) {
        return Err(No::Front);
    }
    if !ready || !helper::about(s.pid, front::now().theirs) {
        return Err(No::Cannot("what would shut its list if thirdhand ended isn't running"));
    }
    let from = clock::now();
    clock::trace("T unfold: helper knows, pressing");
    let (read, held, over) = open(s, &el, from, until);
    // For as long as it can be open the helper has to know of it.
    if over {
        helper::over();
    } else {
        look_out(s.pid, el, from);
    }
    if read == Ok(Answer::Shown) {
        s.unfolded(Some(c.id), held);
    }
    read
}

/// Opens the list, waits until its options can be read, and shuts it. Gives what became of that, the options, and whether
/// it is certain that nothing is open or will be.
fn open(s: &Session, el: &El, from: Moment, until: Moment) -> (Result<Answer, No>, Vec<El>, bool) {
    // It is waited for that long in any case, and the last of it is for shutting it.
    let end = until.max(from + quirks::LIST_COMES);
    let most = from + clock::left(end) * 3 / 4;
    let (tell, told) = channel();
    let its = el.clone();
    let before = el.get("AXValue", end).map(|v| v.text());
    // It answers at once or once the list is shut, so that says nothing of the list. Only that there is none does.
    std::thread::spawn(move || {
        let _ = tell.send(its.perform("AXPress", end));
        ears::ring();
    });
    // A click that is on its way would go into this app, so then it is broken off.
    // So would a key, which can choose an option there.
    let hand = touch::pointer();
    let moved = || touch::pointer() != hand || touch::idle() < clock::now().since(from);
    let shows = || el.get("AXValue", end).map(|v| v.text());
    let (mut held, mut seen) = (Vec::new(), false);
    while held.is_empty() && !moved() && !clock::left(most).is_zero() {
        held = menu_of(el, most).map(|menu| items(&menu, most)).unwrap_or_default();
        if !seen && windows::menu_is_open(s.pid) {
            clock::trace("T list on the screen");
            seen = true;
        }
        if held.is_empty() {
            ears::next(most.min(clock::now() + quirks::WINDOW_SERVER));
        }
    }
    let (shown, moved) = (clock::now(), moved());
    let mut said = None;
    let mut none = || {
        said = said.or_else(|| told.try_recv().ok());
        matches!(said, Some(Err(Lost::Refused | Lost::Nothing)))
    };
    let over = settle(s.pid, el, &mut seen, end, &mut none);
    // What the person did while it was open went into it.
    let moved =
        moved || touch::idle() < clock::now().since(from) || is_another(before.as_ref().ok(), shows().ok());
    clock::trace(&format!(
        "a list: read {} after {:?}, seen {seen}, over {over} after {:?}, touched {moved}",
        !held.is_empty(),
        shown.since(from),
        clock::now().since(from)
    ));
    let read = match said {
        _ if !over => Err(No::Cannot(MAY_OPEN)),
        Some(Err(Lost::Refused)) => Err(Lost::Refused.into()),
        Some(Err(Lost::Nothing)) => Err(No::Cannot("it opens no list from behind")),
        _ if !held.is_empty() && !moved => Ok(Answer::Shown),
        // Broken off, or shut before it could be read.
        _ => Ok(Answer::Silent),
    };
    (read, held, over)
}

/// Whether the list shows another option than before. If one of the two couldn't be read, that says nothing: when the list has
/// taken all its time to shut, none is left to ask, and its options were thrown away for that (runs 52183608792 and 52182148784).
fn is_another(before: Option<&String>, now: Option<String>) -> bool {
    before.zip(now).is_some_and(|(before, now)| *before != now)
}

/// Shuts the list as soon as it is there. True once it was seen and is gone, or there is `none`; not in time isn't never.
fn settle(pid: i32, el: &El, seen: &mut bool, end: Moment, none: &mut dyn FnMut() -> bool) -> bool {
    loop {
        let open = windows::menu_is_open(pid);
        *seen |= open;
        if !open && (*seen || none()) {
            return true;
        }
        if clock::left(end).is_zero() {
            return false;
        }
        if open {
            shut(pid, menu_of(el, end).as_ref(), end);
        } else {
            ears::next(end.min(clock::now() + quirks::WINDOW_SERVER));
        }
    }
}

/// Goes on looking for a list that hasn't come yet, or didn't shut, while nobody waits for it: it would come up over the
/// person's work. Once they have clicked, a menu of that app can be one that they opened.
fn look_out(pid: i32, el: El, from: Moment) {
    LOOKING.store(true, SeqCst);
    std::thread::spawn(move || {
        let end = from + quirks::LIST_LATE;
        let clicked = || touch::since_click() < clock::now().since(from);
        let (mut seen, mut over) = (false, false);
        while !over && !clicked() && !clock::left(end).is_zero() {
            let soon = end.min(clock::now() + quirks::LIST_COMES);
            over = settle(pid, &el, &mut seen, soon, &mut || false);
        }
        clock::trace(&format!("a late list: over {over} after {:?}", clock::now().since(from)));
        helper::over();
        LOOKING.store(false, SeqCst);
    });
}

/// Shuts an app's open menu, and says whether none is open any more.
pub(crate) fn shut(pid: i32, menu: Option<&El>, until: Moment) -> bool {
    let done = |until| {
        while windows::menu_is_open(pid) {
            if clock::left(until).is_zero() {
                return false;
            }
            ears::next(until.min(clock::now() + quirks::WINDOW_SERVER));
        }
        true
    };
    if let Some(menu) = menu {
        let _ = menu.perform("AXCancel", until);
        if done(until.min(clock::now() + quirks::MENU_CLOSES)) {
            return true;
        }
    } else if !windows::menu_is_open(pid) {
        return true;
    }
    // A browser's menus don't take that, only the key.
    keys::escape(pid) && done(until)
}

/// The menu inside a pop-up button, if it has one now.
fn menu_of(el: &El, until: Moment) -> Option<El> {
    let inside = el.get("AXChildren", until).ok()?.elements();
    inside.into_iter().find(|c| c.get("AXRole", until).is_ok_and(|r| r.text() == "AXMenu"))
}

/// The items of a menu that have a name now. One whose window is another by now names none.
fn items(menu: &El, until: Moment) -> Vec<El> {
    let mut items = menu.get("AXChildren", until).map(|c| c.elements()).unwrap_or_default();
    items.retain(|i| i.get("AXTitle", until).is_ok_and(|t| !t.text().is_empty()));
    items
}

/// Presses an option. Its name was read again just before: an item is a place in the list, and not a name.
pub(crate) fn pick(s: &mut Session, of: &Control, option: &Control, until: Moment) -> Result<Answer, No> {
    if option.of != Some(of.id) {
        return Err(No::Changed);
    }
    s.same(of, until)?;
    let item = s.same(option, until)?;
    let answer = act::perform(s, &item, &["AXPress"], until)?;
    s.unfolded(None, Vec::new());
    Ok(answer)
}

/// Shows the options no longer.
pub(crate) fn fold(s: &mut Session, c: &Control, until: Moment) -> Result<Answer, No> {
    let el = s.same(c, until)?;
    let open = || el.get("AXExpanded", until).ok().and_then(|v| v.flag()) == Some(true);
    if c.place.is_page() && open() {
        return act::perform(s, &el, &["AXPress"], until);
    }
    s.unfolded(None, Vec::new());
    Ok(Answer::Shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_cant_be_read_is_no_other_option() {
        let (free, team) = ("Free".to_owned(), "Team".to_owned());
        assert!(is_another(Some(&free), Some(team.clone())));
        assert!(!is_another(Some(&free), Some(free.clone())));
        assert!(!is_another(Some(&free), None) && !is_another(None, Some(team)));
    }
}
