//! Choosing in an app's own list while that list is shut. An open one takes the person's keyboard, so it is opened
//! once, with the front lent to its app, read, and shut again at once. From then on its items can be pressed
//! without opening it. Found by the proof lane; why is in `docs/mac.md`.

use std::sync::mpsc::channel;

use hands::{Answer, Control, Moment, Role};
use objc2_core_graphics::*;

use crate::act::{self, No};
use crate::ax::El;
use crate::session::Session;
use crate::{clock, ears, front, helper, keys, quirks};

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
    if s.menu_of(&el, until).is_some_and(|menu| !names(&menu, until).is_empty()) {
        s.unfolded(Some(c.id));
        return Ok(Answer::Shown);
    }
    // Before the front is taken: starting it takes a moment.
    let ready = helper::ready();
    if !front::has(s.pid) {
        return Err(No::Front);
    }
    if !ready || !helper::about(s.pid, front::now().theirs) {
        return Err(No::Cannot("what would shut its list if thirdhand ended isn't running"));
    }
    let read = open(s, &el, until);
    if read.is_ok() {
        helper::over();
        s.unfolded(Some(c.id));
    }
    read
}

/// Opens the list, waits until its options can be read, and shuts it.
fn open(s: &Session, el: &El, until: Moment) -> Result<Answer, No> {
    let from = clock::now();
    // The rest of the time is for shutting it.
    let most = until.min(from + clock::left(until) * 2 / 3);
    let (tell, told) = channel();
    let its = el.clone();
    // It answers only once the list is shut.
    std::thread::spawn(move || {
        let _ = tell.send(its.perform("AXPress", until));
        ears::ring();
    });
    // A click that is on its way would go into this app, so then it is broken off.
    let hand = front::pointer();
    let moved = || front::pointer() != hand;
    let mut menu = None;
    while menu.is_none() && !moved() && !clock::left(most).is_zero() {
        menu = s.menu_of(el, most).filter(|menu| !names(menu, most).is_empty());
        if menu.is_none() {
            ears::next(most.min(clock::now() + quirks::WINDOW_SERVER));
        }
    }
    let (shown, moved) = (clock::now(), moved());
    // Broken off, it may still be about to open. So it is over only once the app has answered.
    let mut over = false;
    while !over && !clock::left(until).is_zero() {
        if is_open(s.pid) {
            shut(s.pid, menu.clone().or_else(|| s.menu_of(el, until)).as_ref(), until);
        }
        over = told.try_recv().is_ok();
        if !over {
            ears::next(until.min(clock::now() + quirks::WINDOW_SERVER));
        }
    }
    let shut = over && !is_open(s.pid);
    clock::trace(&format!(
        "a list: read {} after {:?}, shut {shut} after {:?}",
        menu.is_some(),
        shown.since(from),
        clock::now().since(from)
    ));
    match (menu, shut) {
        (_, true) if moved => Err(No::Changed),
        (Some(_), true) => Ok(Answer::Shown),
        (None, true) => Err(No::Cannot("it opened no list")),
        // The helper still knows of it, and shuts it if we end.
        (_, false) => Ok(Answer::Silent),
    }
}

/// Shuts an app's open menu, and says whether none is open any more.
pub(crate) fn shut(pid: i32, menu: Option<&El>, until: Moment) -> bool {
    let done = |until| {
        while is_open(pid) {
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
    } else if !is_open(pid) {
        return true;
    }
    // A browser's menus don't take that, only the key.
    keys::escape(pid) && done(until)
}

/// Whether the app has a menu on the screen, by the window server.
pub(crate) fn is_open(pid: i32) -> bool {
    use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};
    // It can't be known, so it isn't taken to be shut.
    let Some(all) = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0) else {
        return true;
    };
    let level = CGWindowLevelForKey(CGWindowLevelKey::PopUpMenuWindowLevelKey);
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(all) };
    all.iter().any(|w| {
        let number = |key| w.get(key).and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_i64));
        // SAFETY: names that the system defines and never changes.
        let (owner, layer) = unsafe { (number(kCGWindowOwnerPID), number(kCGWindowLayer)) };
        owner == Some(pid.into()) && layer == Some(level.into())
    })
}

/// What the items of a menu are called now. A list that changed since, or whose window is another one, names none.
fn names(menu: &El, until: Moment) -> Vec<String> {
    let items = menu.get("AXChildren", until).map(|c| c.elements()).unwrap_or_default();
    let named = items.iter().filter_map(|i| i.get("AXTitle", until).ok()).map(|t| t.text());
    named.filter(|n| !n.is_empty()).collect()
}

/// Presses an option. Its name was read again just before: an item is a place in the list, and not a name.
pub(crate) fn pick(s: &mut Session, of: &Control, option: &Control, until: Moment) -> Result<Answer, No> {
    if option.of != Some(of.id) {
        return Err(No::Changed);
    }
    s.same(of, until)?;
    let item = s.same(option, until)?;
    let answer = act::perform(s, &item, &["AXPress"], until)?;
    s.unfolded(None);
    Ok(answer)
}

/// Shows the options no longer.
pub(crate) fn fold(s: &mut Session, c: &Control, until: Moment) -> Result<Answer, No> {
    let el = s.same(c, until)?;
    let open = || el.get("AXExpanded", until).ok().and_then(|v| v.flag()) == Some(true);
    if c.place.is_page() && open() {
        return act::perform(s, &el, &["AXPress"], until);
    }
    s.unfolded(None);
    Ok(Answer::Shown)
}
