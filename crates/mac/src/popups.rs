//! Choosing in an app's own list while that list is shut. It is opened once, from behind and in a pause of the person's, since an
//! open one takes their keyboard; read, and shut again at once. From then on its items can be pressed without opening it. Found
//! by the proof lane; why is in `docs/mac.md`.

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, channel};

use engine::hands::{Answer, Moment};
use engine::view::{Control, Role};

use crate::act::{self, No};
use crate::ax::{El, Lost};
use crate::session::Session;
use crate::windows::{Menus, Open};
use crate::{asking, clock, ears, front, helper, quirks, touch, typed, windows};

mod hands;
pub(crate) mod shut;

use hands::Hands;
use shut::Shut;

/// Whether a list that didn't come in time is still being looked out for.
static LOOKING: AtomicBool = AtomicBool::new(false);
/// Whether one came and won't shut.
static STANDS: AtomicBool = AtomicBool::new(false);

const MAY_OPEN: &str = "its list didn't open and shut again in time, so it can't be read. It may still open for a moment, and is shut then. No other is opened until that is over, 10 s at most";
const STILL_LOOKING: &str =
    "a list that was asked for just now may still open, so no other is opened. Try again in a few seconds";
const NOT_SHUT: &str = "its list opened and didn't shut again in time, so for now it may have the person's keyboard. It is told to shut, and no other is opened until it has";
const STILL_STANDS: &str = "a list that was opened for you still stands open and doesn't shut, so it may have the person's keyboard. Tell them. No other is opened until it is gone";
const IS_OPEN: &str = "a menu of that app is open already, so its list isn't opened. Try again in a moment";
const UNREAD: &str = "its list opened and was shut again, but the app doesn't say what is in it";
const ON_A_PAGE: &str = "this list can't be read without opening it over the person's work";

/// Shows an agent the options. The list itself is shut by then.
pub(crate) fn unfold(
    s: &mut Session,
    c: &Control,
    paused: Option<Moment>,
    until: Moment,
) -> Result<Answer, No> {
    let el = s.same(c, until)?;
    if c.place.is_page() {
        if s.is_browsers_list(c, &el, until)? {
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
        return Err(No::Cannot(if STANDS.load(SeqCst) { STILL_STANDS } else { STILL_LOOKING }));
    }
    // Before the pause: starting it takes a moment.
    let ready = helper::ready();
    let paused = paused.ok_or(No::Pause)?;
    // It would be taken for the list, and shut.
    if windows::menu_is_open(s.pid) {
        return Err(No::Cannot(IS_OPEN));
    }
    let menus = Menus::of(s.pid, asking::window(&el, until).ok().and_then(|w| w.window()));
    if !ready || !helper::about(&menus) {
        return Err(No::Cannot("what would shut its list if thirdhand ended isn't running"));
    }
    let before = shown(&el, until);
    // Its window comes over theirs with the list, though the front stays where it is.
    windows::remember(s.pid);
    // Last, since all of that takes a moment.
    if touch::still() < clock::now().since(paused) {
        clock::trace("a list: not asked for, the person has begun again");
        windows::forget();
        helper::over();
        return Err(No::Changed);
    }
    let from = clock::now();
    let mut list = List::ask(menus, &el, before, until);
    let (held, moved) = list.read(until);
    let read = clock::now();
    // If nothing of it was seen yet, it isn't waited for any longer.
    let over = list.settle(if list.at.is_some() { read + quirks::LIST_STANDS } else { read });
    // What the person did while it was open went into it.
    let moved = list.chose() || moved || touch::idle() < clock::now().since(from);
    clock::trace(&format!(
        "a list: {} options read after {:?}, seen after {:?}, over {over} after {:?}, touched {moved}",
        held.len(),
        read.since(from),
        list.at.map(|at| at.since(from)),
        clock::now().since(from)
    ));
    let (none, came) = (list.none(), list.at.is_some());
    // For as long as it can be open the helper has to know of it.
    if over {
        list.gone()
    } else {
        look_out(list, from)
    }
    match none {
        _ if !over => Err(No::Cannot(if came { NOT_SHUT } else { MAY_OPEN })),
        Some(Lost::Refused) => Err(Lost::Refused.into()),
        Some(_) => Err(No::Cannot("it opens no list from behind")),
        // Broken off, or they may have chosen in it.
        None if moved => Ok(Answer::Silent),
        None if held.is_empty() => Err(No::Cannot(UNREAD)),
        None => {
            s.unfolded(Some(c.id), held);
            Ok(Answer::Shown)
        }
    }
}

/// An app's own list, from the press that asks for it until it is certain that it is gone.
struct List {
    menus: Menus,
    el: El,
    /// What the app answers to the press. It answers at once or once the list is shut, so that says nothing of the list. Only
    /// that there is none does.
    told: Receiver<Result<(), Lost>>,
    said: Option<Result<(), Lost>>,
    /// When it was asked for, or what they chose in it was last told.
    asked: Moment,
    /// The option that its button showed then.
    shows: Option<String>,
    /// When its window was first there, on whichever desktop.
    at: Option<Moment>,
    /// When it wasn't there yet, by the last look.
    before: Moment,
    shut: Shut,
    hands: Hands,
}

impl List {
    fn ask(menus: Menus, el: &El, shows: Option<String>, until: Moment) -> List {
        // Before the press: that can be out before this goes on.
        let now = clock::now();
        let (tell, told) = channel();
        let its = el.clone();
        std::thread::spawn(move || {
            let _ = tell.send(its.perform("AXPress", until));
            ears::ring();
        });
        List {
            menus,
            el: el.clone(),
            told,
            said: None,
            asked: now,
            shows,
            at: None,
            before: now,
            shut: Shut::default(),
            hands: Hands::since(now),
        }
    }

    /// Whether it is open now.
    fn look(&mut self) -> Open {
        self.hands.look(self.menus.pid);
        let now = clock::now();
        let open = self.menus.open();
        if open == Open::Yes {
            self.is_there();
        }
        self.before = now;
        open
    }

    fn is_there(&mut self) {
        if self.at.is_none() {
            self.at = Some(clock::now());
            typed::list_opened(self.menus.pid, earliest(self.before, self.asked));
        }
    }

    /// Whether it shows another option than when this was last asked. If it was never seen they were quicker than the window server,
    /// and their key is told all the same. It doesn't count as seen: the app can have changed that itself, and the list still comes.
    fn chose(&mut self) -> bool {
        let now = shown(&self.el, clock::now() + quirks::ASKS);
        let another = is_another(self.shows.as_ref(), now.as_ref());
        if is_unseen(self.at, another) {
            typed::list_opened(self.menus.pid, self.asked);
            typed::list_closed(self.menus.pid);
            self.asked = clock::now();
        }
        self.shows = now.or(self.shows.take());
        another
    }

    /// Why the app has no list, if it said so.
    fn none(&mut self) -> Option<Lost> {
        self.said = self.said.or_else(|| self.told.try_recv().ok());
        self.said?.err().filter(|lost| matches!(lost, Lost::Refused | Lost::Nothing))
    }

    /// Its options, as soon as they can be read, and whether the person did something meanwhile. Until it is there it takes nothing
    /// from them, so it may take its time. Once it is, there is little.
    fn read(&mut self, until: Moment) -> (Vec<El>, bool) {
        // A click that is on its way would go into this app, so then it is broken off.
        // So would a key, which can choose an option there.
        let (from, hand) = (clock::now(), touch::pointer());
        let moved = || touch::pointer() != hand || touch::idle() < clock::now().since(from);
        let (mut held, mut answers) = (Vec::new(), true);
        // The last of the time is for shutting it.
        let last = from + clock::left(until).saturating_sub(quirks::LIST_STANDS);
        while held.is_empty() && !moved() && self.none().is_none() {
            let open = self.look() == Open::Yes;
            let end = self.at.map_or(last, |at| at + quirks::LIST_STANDS * 3 / 4);
            if clock::left(end).is_zero() {
                break;
            }
            // An app that is busy with bringing it up isn't asked over and over: it would answer all of that later.
            if open || answers {
                let soon = end.min(clock::now() + quirks::ASKS);
                let menu = menu_of(&self.el, soon);
                self.shut.had |= menu.is_some();
                held = menu.map(|menu| items(&menu, soon)).unwrap_or_default();
                answers = !clock::left(soon).is_zero();
            }
            if !held.is_empty() {
                // Its window can come a moment after its options.
                self.is_there();
            } else {
                ears::next(end.min(clock::now() + quirks::WINDOW_SERVER));
            }
        }
        (held, moved())
    }

    /// Shuts it as soon as it is there. True once it was there and is gone, or there is none; not in time isn't never. It is told
    /// to also if its window wasn't seen: that shut it 400 of 400 times, and did nothing when none was open (runs 52220455748 and
    /// 52221833586).
    fn settle(&mut self, end: Moment) -> bool {
        if self.at.is_some() {
            self.shut(end);
        }
        loop {
            let open = self.look();
            if open == Open::No && (self.at.is_some() || self.none().is_some()) {
                return true;
            }
            if clock::left(end).is_zero() {
                return false;
            }
            if open == Open::Yes {
                self.shut(end);
            }
            ears::next(end.min(clock::now() + quirks::WINDOW_SERVER));
        }
    }

    /// Whether they clicked in the app while the list was there. What stands there from then on is theirs to use.
    fn is_theirs(&self) -> bool {
        self.at.zip(self.hands.there).is_some_and(|(at, click)| click >= at)
    }

    fn shut(&mut self, until: Moment) {
        if !self.is_theirs() {
            let menu = menu_in(&self.el, until);
            let seen = self.at.unwrap_or_else(clock::now);
            let menu = menu.as_ref().map(Option::as_ref).map_err(|e| *e);
            self.shut.tell(&mut self.menus, menu, seen, !self.hands.maybe, until);
        }
    }

    /// Nothing of it is there any more. What it did to the person's keys and windows is told and set right.
    fn gone(&self) {
        helper::over();
        typed::list_closed(self.menus.pid);
        front::now().app.and_then(|a| i32::try_from(a).ok()).into_iter().for_each(windows::put_back);
    }
}

/// From when on a list may have had their keys, if it wasn't there at `before` by the last look. The window server names it later than
/// that, most of all on a desktop where they aren't.
fn earliest(before: Moment, asked: Moment) -> Moment {
    Moment(before.0.saturating_sub(quirks::MENU_NAMED)).max(asked)
}

/// Whether they may have chosen in a list that nobody saw.
fn is_unseen(at: Option<Moment>, another: bool) -> bool {
    at.is_none() && another
}

/// The option that the button of a list shows.
fn shown(el: &El, until: Moment) -> Option<String> {
    el.get("AXValue", until).map(|v| v.text()).ok()
}

/// Whether the list shows another option than before. If one of the two couldn't be read, that says nothing: when the list has
/// taken all its time to shut, none is left to ask, and its options were thrown away for that (runs 52183608792 and 52182148784).
fn is_another(before: Option<&String>, now: Option<&String>) -> bool {
    before.zip(now).is_some_and(|(before, now)| before != now)
}

/// Goes on looking for a list that hasn't come yet, or didn't shut, while nobody waits for it: it would come up over the
/// person's work. A click of theirs elsewhere changes nothing in that. One that came and stands counts as open until it is seen
/// to be gone, however long that takes.
fn look_out(mut list: List, from: Moment) {
    LOOKING.store(true, SeqCst);
    std::thread::spawn(move || {
        let end = from + quirks::LIST_LATE;
        let mut over = false;
        while !over && (list.at.is_some() || !clock::left(end).is_zero()) {
            if clock::left(end).is_zero() || list.is_theirs() {
                STANDS.store(true, SeqCst);
                // Its app can have hung, and hear it only now.
                list.shut(clock::now() + quirks::LIST_STANDS);
                ears::next(clock::now() + quirks::LOOKS_AGAIN);
                over = list.look() == Open::No;
            } else {
                over = list.settle(end.min(clock::now() + quirks::LIST_STANDS));
            }
        }
        clock::trace(&format!("a late list: over {over} after {:?}", clock::now().since(from)));
        if list.hands.any {
            // The order of the windows is theirs by now.
            windows::forget();
        }
        list.chose();
        list.gone();
        STANDS.store(false, SeqCst);
        LOOKING.store(false, SeqCst);
    });
}

/// The menu inside a pop-up button, if the app says that it has one now.
fn menu_in(el: &El, until: Moment) -> Result<Option<El>, Lost> {
    let inside = match el.get("AXChildren", until) {
        Ok(inside) => inside.elements(),
        Err(Lost::Nothing) => return Ok(None),
        Err(lost) => return Err(lost),
    };
    for one in inside {
        match one.get("AXRole", until) {
            Ok(role) if role.text() == "AXMenu" => return Ok(Some(one)),
            Ok(_) | Err(Lost::Nothing) => {}
            Err(lost) => return Err(lost),
        }
    }
    Ok(None)
}

/// The same, or nothing if the app doesn't say.
fn menu_of(el: &El, until: Moment) -> Option<El> {
    menu_in(el, until).ok().flatten()
}

/// The items of a menu that have a name now. One whose window is another by now names none.
fn items(menu: &El, until: Moment) -> Vec<El> {
    let items = menu.get("AXChildren", until).map(|c| c.elements()).unwrap_or_default();
    named(items, |i| i.get("AXTitle", until).map(|t| t.text())).unwrap_or_default()
}

/// Those that have a name. Nothing if one couldn't say: the rest would be taken for all that there are.
fn named<T>(all: Vec<T>, name: impl Fn(&T) -> Result<String, Lost>) -> Option<Vec<T>> {
    let mut named = Vec::new();
    for one in all {
        match name(&one) {
            Ok(name) if !name.is_empty() => named.push(one),
            Ok(_) | Err(Lost::Nothing) => {}
            Err(_) => return None,
        }
    }
    Some(named)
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
#[path = "../tests/unit/popups.rs"]
mod tests;
