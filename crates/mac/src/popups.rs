//! Choosing in an app's own list while that list is shut. An open one takes the person's keyboard, so it is opened
//! once, with the front lent to its app, read, and shut again at once. From then on its items can be pressed
//! without opening it. Found by the proof lane; why is in `docs/mac.md`.

use std::sync::mpsc::channel;

use engine::hands::{Answer, Moment};
use engine::view::{Control, Role};

use crate::act::{self, No};
use crate::ax::{El, Lost};
use crate::session::Session;
use crate::{clock, ears, front, helper, keys, quirks, touch, windows};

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
    if s.menu_of(&el, until).is_some_and(|menu| !items(&menu, until).is_empty()) {
        s.unfolded(Some(c.id), Vec::new());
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
    let (read, held) = open(s, &el, until);
    // While it is open the helper has to know of it.
    if !windows::menu_is_open(s.pid) {
        helper::over();
    }
    if read == Ok(Answer::Shown) {
        s.unfolded(Some(c.id), held);
    }
    read
}

/// Opens the list, waits until its options can be read, and shuts it. Gives what became of that, and the options.
fn open(s: &Session, el: &El, until: Moment) -> (Result<Answer, No>, Vec<El>) {
    let from = clock::now();
    let how = std::env::var("THIRDHAND_LIST").unwrap_or_default();
    let new = how.starts_with("new");
    let until = if how.ends_with("short") { until.min(from + std::time::Duration::from_millis(45)) } else { until };
    let pid = s.pid;
    let name = how.clone();
    std::thread::spawn(move || {
        let (mut was, mut seen) = (false, Vec::new());
        while clock::now().since(from).as_millis() < 1000 {
            let is = windows::menu_is_open(pid);
            if was != is {
                seen.push((clock::now().since(from).as_micros() as f64 / 1000.0, is));
                was = is;
            }
            std::thread::park_timeout(std::time::Duration::from_millis(1));
        }
        clock::trace(&format!("TRIAL {name}: on the screen {seen:?}"));
    });
    // The rest of the time is for shutting it.
    let most = until.min(from + clock::left(until) * 2 / 3);
    let (tell, told) = channel();
    let its = el.clone();
    let before = el.get("AXValue", until).map(|v| v.text());
    // It answers only once the list is shut.
    std::thread::spawn(move || {
        let did = its.perform("AXPress", until);
        clock::trace(&format!("TRIAL answered {did:?} at {:?}", clock::now().since(from)));
        let _ = tell.send(did);
        ears::ring();
    });
    // A click that is on its way would go into this app, so then it is broken off.
    // So would a key, which can choose an option there.
    let hand = touch::pointer();
    let moved = || touch::pointer() != hand || touch::idle() < clock::now().since(from);
    let shows = || el.get("AXValue", until).map(|v| v.text());
    let (mut menu, mut held) = (None, Vec::new());
    while held.is_empty() && !moved() && !clock::left(most).is_zero() {
        menu = s.menu_of(el, most);
        held = menu.as_ref().map(|menu| items(menu, most)).unwrap_or_default();
        if held.is_empty() {
            ears::next(most.min(clock::now() + quirks::WINDOW_SERVER));
        }
    }
    let (shown, moved) = (clock::now(), moved());
    // Broken off, it may still be about to open. So it is over only once the app has answered.
    let at = || clock::now().since(from).as_micros() as f64 / 1000.0;
    let (mut said, mut seen, mut asked) = (None, None, 0);
    while !clock::left(until).is_zero() {
        let on = windows::menu_is_open(s.pid);
        if on && seen.is_none() {
            seen = Some(at());
        }
        let answered = matches!(said, Some(Ok(())));
        if said.is_some() && (!new || !on && (seen.is_some() || !answered)) {
            break;
        }
        if on {
            asked += 1;
            shut(s.pid, menu.clone().or_else(|| s.menu_of(el, until)).as_ref(), until);
        }
        if said.is_none() {
            said = told.try_recv().ok();
        }
        if said.is_none() || new {
            ears::next(until.min(clock::now() + quirks::WINDOW_SERVER));
        }
    }
    let sure = said.is_some() && !windows::menu_is_open(pid) && (seen.is_some() || !matches!(said, Some(Ok(()))));
    clock::trace(&format!("TRIAL {how}: over at {}, first seen {seen:?}, told to shut {asked} times, sure {sure}, left {:?}", at(), clock::left(until)));
    if new && !sure {
        let its = menu.clone();
        std::thread::spawn(move || {
            let end = from + std::time::Duration::from_millis(1000);
            while !clock::left(end).is_zero() {
                if windows::menu_is_open(pid) {
                    let done = shut(pid, its.as_ref(), end);
                    clock::trace(&format!("TRIAL shut late: {done} at {:?}", clock::now().since(from)));
                }
                std::thread::park_timeout(std::time::Duration::from_millis(5));
            }
        });
    }
    let shut = said.is_some() && !windows::menu_is_open(s.pid);
    // What the person did while it was open went into it.
    let moved = moved || touch::idle() < clock::now().since(from) || shows() != before;
    clock::trace(&format!(
        "a list: read {} after {:?}, shut {shut} after {:?}",
        !held.is_empty(),
        shown.since(from),
        clock::now().since(from)
    ));
    let read = match held.first() {
        _ if said == Some(Err(Lost::Refused)) => Err(Lost::Refused.into()),
        _ if said == Some(Err(Lost::Nothing)) => Err(No::Cannot("it opens no list from behind")),
        Some(_) if shut && !moved => Ok(Answer::Shown),
        // Broken off, or it did something else than open a list. If one is still open, the helper knows of it, and
        // shuts it if we end.
        _ => Ok(Answer::Silent),
    };
    (read, held)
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
