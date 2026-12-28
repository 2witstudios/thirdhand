//! The order of the person's windows. An app that comes forward for a moment lands on top of all of them, and giving
//! the front back raises only those of the app that had it. The rest are put back here, afterwards, and nobody
//! waits for it.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Duration;

use engine::hands::Moment;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSRunningApplication, NSScreen};
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect};
use objc2_core_graphics::*;
use objc2_foundation::NSString;

use crate::allowed::may_use_pid;
use crate::ax::El;
use crate::{called, clock, ears, front, lock, quirks, touch};

/// A window on the screen, by the window server's number, and whose it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Window {
    id: i64,
    pid: i32,
}

/// What lay over the windows of the app that has the front from us.
struct Order {
    pid: i32,
    over: Vec<Window>,
    /// When it was so.
    at: Moment,
    /// Which lending it is, so that putting back stops when the next begins.
    turn: usize,
}

static ORDER: Mutex<Option<Order>> = Mutex::new(None);

/// The windows on the screen.
const HERE: CGWindowListOption = CGWindowListOption::OptionOnScreenOnly;

/// What the window server says of these windows, the front one first. No app is asked.
fn told(which: CGWindowListOption) -> Option<CFRetained<CFArray<CFDictionary<CFString, CFType>>>> {
    let all = CGWindowListCopyWindowInfo(which, 0)?;
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    Some(unsafe { CFRetained::cast_unchecked(all) })
}

/// The same windows, each with its level. Nothing if it can't be known.
fn shown(which: CGWindowListOption) -> Vec<(Window, i64)> {
    let Some(all) = told(which) else { return Vec::new() };
    let windows = all.iter().filter_map(|w| {
        let number = |key| w.get(key).and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_i64));
        // SAFETY: names that the system defines and never changes.
        let (id, owner, level) =
            unsafe { (number(kCGWindowNumber), number(kCGWindowOwnerPID), number(kCGWindowLayer)) };
        Some((Window { id: id?, pid: i32::try_from(owner?).ok()? }, level?))
    });
    windows.collect()
}

/// Whether the app has a menu on the screen. If it can't be known, it isn't taken to be shut.
pub(crate) fn menu_is_open(pid: i32) -> bool {
    let all = shown(HERE);
    all.is_empty() || menus(&all, pid).next().is_some()
}

/// The numbers of the menus among these that are this app's.
fn menus(all: &[(Window, i64)], pid: i32) -> impl Iterator<Item = i64> {
    let level = i64::from(CGWindowLevelForKey(CGWindowLevelKey::PopUpMenuWindowLevelKey));
    all.iter().filter(move |(w, at)| w.pid == pid && *at == level).map(|(w, _)| w.id)
}

/// The menus an app has before a list of its opens, on any desktop. macOS 26 keeps one that nobody can see, so there an open one is
/// known only by being new (run 52221833586).
pub(crate) struct Menus {
    pub(crate) pid: i32,
    pub(crate) before: Vec<i64>,
}

impl Menus {
    pub(crate) fn of(pid: i32) -> Menus {
        Menus { pid, before: menus(&shown(CGWindowListOption::OptionAll), pid).collect() }
    }

    /// Whether another one is open now, on this desktop or on another, where it takes the person's keys unseen.
    pub(crate) fn open(&self) -> bool {
        if menu_is_open(self.pid) {
            return true;
        }
        let all = shown(CGWindowListOption::OptionAll);
        all.is_empty() || menus(&all, self.pid).any(|id| !self.before.contains(&id))
    }
}

/// Which windows there are, as far as it matters for whether the person called an app.
pub(crate) struct Lying {
    /// How many windows as large as the screen the Dock has over the apps' own.
    pub(crate) of_the_dock: usize,
    /// The others that can be seen, the front one first: whose each is, and where.
    all: Vec<(i32, CGRect)>,
}

impl Lying {
    /// Whose window is the first at this place.
    pub(crate) fn whose(&self, at: CGPoint) -> Option<i32> {
        let holds = |r: &CGRect| {
            let (x, y) = (at.x - r.origin.x, at.y - r.origin.y);
            x >= 0.0 && y >= 0.0 && x < r.size.width && y < r.size.height
        };
        self.all.iter().find(|(_, r)| holds(r)).map(|(pid, _)| *pid)
    }
}

/// Whether this is in the Dock or in the menu bar: the part of a screen that no window of an app's gets. A Dock that hides has
/// none. Only on the main thread; elsewhere it isn't known, and the answer is no.
pub(crate) fn in_the_margin(at: CGPoint) -> bool {
    let Some(main) = MainThreadMarker::new() else { return false };
    // AppKit counts from the bottom of the first screen.
    let at = CGPoint::new(at.x, CGDisplayBounds(CGMainDisplayID()).size.height - at.y);
    let holds = |r: &CGRect| {
        at.x >= r.origin.x
            && at.x < r.origin.x + r.size.width
            && at.y >= r.origin.y
            && at.y <= r.origin.y + r.size.height
    };
    NSScreen::screens(main).to_vec().iter().any(|s| holds(&s.frame()) && !holds(&s.visibleFrame()))
}

/// The windows there are now. Nothing if it can't be known.
pub(crate) fn lying() -> Option<Lying> {
    let dock =
        NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str("com.apple.dock"));
    let dock = dock.firstObject()?.processIdentifier();
    let all = told(HERE)?;
    // SAFETY: names that the system defines and never changes.
    let (owner, layer, alpha, bounds) =
        unsafe { (kCGWindowOwnerPID, kCGWindowLayer, kCGWindowAlpha, kCGWindowBounds) };
    let screen = CGDisplayBounds(CGMainDisplayID()).size;
    let pointer = i64::from(CGWindowLevelForKey(CGWindowLevelKey::CursorWindowLevelKey));
    let mut lying = Lying { of_the_dock: 0, all: Vec::new() };
    for w in all.iter() {
        let number = |key| w.get(key).and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_f64));
        let mut at = CGRect::default();
        let found = w.get(bounds);
        let found = found.as_ref().and_then(|b| b.downcast_ref());
        // SAFETY: a dictionary that the system made of a rectangle, and a place of ours to write to.
        let known = unsafe { CGRectMakeWithDictionaryRepresentation(found, &raw mut at) };
        let (Some(pid), Some(level)) = (number(owner), number(layer)) else { continue };
        if !known || number(alpha) == Some(0.0) || level == pointer as f64 {
            continue;
        }
        if pid == f64::from(dock) && at.size == screen {
            lying.of_the_dock += usize::from(level > 0.0);
        } else {
            lying.all.push((pid as i32, at));
        }
    }
    Some(lying)
}

/// The ordinary windows over the app's own. None if it has none on the screen: then nothing was covered in order.
fn over(pid: i32) -> Vec<Window> {
    let all: Vec<Window> = shown(HERE).into_iter().filter(|(_, level)| *level == 0).map(|(w, _)| w).collect();
    all.iter().position(|w| w.pid == pid).map_or_else(|| all.clone(), |first| all[..first].to_vec())
}

/// Whether those of these windows that are still there lie over the app's own as they did. Others may have come since:
/// Finder shows two for a moment as it opens one. Otherwise the order they lie in now.
fn is_as_it_was(pid: i32, lay: &[Window]) -> Result<(), Vec<Window>> {
    let there: Vec<Window> = shown(HERE).into_iter().map(|(w, _)| w).collect();
    let mut now = over(pid);
    now.retain(|w| lay.contains(w));
    let same = now.iter().eq(lay.iter().filter(|w| there.contains(w)));
    if same { Ok(()) } else { Err(now) }
}

/// One thing to do for the order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    /// A window's app raises it.
    Raise(Window),
    /// macOS raises all windows of the app in front.
    All,
}

/// What to do, one after another, and how the windows done so far lie after each. A window of an app that isn't in
/// front goes just under the top window of the app that is, and over that app's others. If its app raised one of
/// those others, it would have the keys for a moment, so macOS raises them all at once. That can't be right for a
/// window between two of those others: it ends up over both.
fn steps(lay: &[Window], in_front: i32) -> Vec<(Step, Vec<Window>)> {
    let own: Vec<Window> = lay.iter().filter(|w| w.pid == in_front).copied().collect();
    let last = lay.iter().rposition(|w| w.pid == in_front).map_or(0, |l| l + 1);
    let (above, below) = lay.split_at(last);
    let mut placed: Vec<Window> = own.first().copied().into_iter().collect();
    let mut steps: Vec<_> = placed.iter().map(|top| (Step::Raise(*top), vec![*top])).collect();
    let under = placed.len();
    for w in below.iter().rev() {
        placed.insert(under, *w);
        steps.push((Step::Raise(*w), placed.clone()));
    }
    if own.len() > 1 {
        placed.splice(..under, own);
        steps.push((Step::All, placed.clone()));
    }
    for w in above.iter().rev().filter(|w| w.pid != in_front) {
        placed.insert(under, *w);
        steps.push((Step::Raise(*w), placed.clone()));
    }
    steps
}

/// Remembers what lies over this app's windows, which is about to come forward.
pub(crate) fn remember(pid: i32) {
    noted(&mut lock(&ORDER), pid, clock::now(), touch::since_click(), || over(pid));
}

/// If they weren't all put back since the last time, that order still holds, unless the person has clicked since.
fn noted(
    order: &mut Option<Order>,
    pid: i32,
    now: Moment,
    since_click: Duration,
    lies: impl FnOnce() -> Vec<Window>,
) {
    static TURN: AtomicUsize = AtomicUsize::new(0);
    let turn = TURN.fetch_add(1, Relaxed);
    match order {
        Some(order) if order.pid == pid && since_click > now.since(order.at) => order.turn = turn,
        _ => *order = Some(Order { pid, over: lies(), at: now, turn }),
    }
}

/// Lets go of that order: the app doesn't come forward after all, or the person has chosen what is in front.
pub(crate) fn forget() {
    *lock(&ORDER) = None;
}

/// The front is back with this app. Puts the windows back that lay over the other's, in a thread of its own.
pub(crate) fn put_back(theirs: i32) {
    let Some((pid, lay, turn)) = lock(&ORDER).as_ref().map(|o| (o.pid, o.over.clone(), o.turn)) else {
        return;
    };
    std::thread::spawn(move || {
        let from = clock::now();
        // Someone who has clicked since may have put them in this order. So may the next lending.
        let ours = || {
            let turned = lock(&ORDER).as_ref().is_none_or(|o| o.turn != turn);
            !turned && front::has(theirs) && touch::since_click() > clock::now().since(from)
        };
        let end = from + quirks::PUTTING_BACK;
        let mut raised = 0;
        // Twice, for an app that was slow at first. All of them again, since the order counts.
        for _ in 0..2 {
            if stays(pid, &lay) {
                break;
            }
            for (step, placed) in steps(&lay, theirs) {
                if !ours() || clock::left(end).is_zero() || is_as_it_was(pid, &lay).is_ok() {
                    break;
                }
                raised += usize::from(take(step, theirs, pid, &placed, end, &ours));
            }
        }
        let how = match is_as_it_was(pid, &lay) {
            Ok(()) => "in order".to_owned(),
            Err(now) => format!("{now:?} and not {lay:?}"),
        };
        clock::trace(&format!(
            "windows put back in {raised} steps and {:?}, {how}",
            clock::now().since(from)
        ));
        lock(&ORDER).take_if(|o| o.turn == turn);
        // So they lie now, and the person may click there.
        called::before();
    });
}

/// Whether they lie as they did, and still do a moment later: an app that was slow may only now do what it was told.
fn stays(pid: i32, lay: &[Window]) -> bool {
    is_as_it_was(pid, lay).is_ok() && {
        let end = clock::now() + quirks::SETTLED;
        while !clock::left(end).is_zero() {
            ears::next(end);
        }
        is_as_it_was(pid, lay).is_ok()
    }
}

/// Does it, and waits until those done so far lie like this over this app's. That the app says it is done means nothing:
/// it says so too when the window stayed where it was.
fn take(
    step: Step,
    in_front: i32,
    pid: i32,
    placed: &[Window],
    end: Moment,
    ours: &dyn Fn() -> bool,
) -> bool {
    if is_as_it_was(pid, placed).is_ok() {
        return false;
    }
    let until = end.min(clock::now() + quirks::RAISING);
    match step {
        Step::All => front::raise_all(in_front),
        Step::Raise(w) if raise(w, until, ours) => {}
        Step::Raise(_) => return false,
    }
    while let Err(now) = is_as_it_was(pid, placed) {
        if clock::left(until).is_zero() {
            clock::trace(&format!("after {step:?} it is {now:?} and not {placed:?}"));
            return false;
        }
        ears::next(until.min(clock::now() + quirks::WINDOW_SERVER));
    }
    true
}

/// Has its app raise a window. False if it couldn't be asked, or says no, or it isn't ours to do any more by the time it
/// has said which windows it has: if the person has switched to it, that would change which of them gets their keys.
fn raise(w: Window, until: Moment, ours: &dyn Fn() -> bool) -> bool {
    // It is another app than the one that was used, and macOS would ask the person about it.
    if !may_use_pid(w.pid) {
        clock::trace(&format!("{w:?} is of an app that macOS doesn't allow"));
        return false;
    }
    let all = El::app(w.pid).get("AXWindows", until).map(|v| v.elements());
    let known = all.as_ref().map(Vec::len);
    let Some(el) = all.iter().flatten().find(|el| el.window() == Some(w.id)) else {
        clock::trace(&format!("{w:?} isn't among its app's windows: {known:?}"));
        return false;
    };
    if !ours() {
        return false;
    }
    let done = el.perform("AXRaise", until);
    if done.is_err() {
        clock::trace(&format!("{w:?} wasn't raised: {done:?}"));
    }
    done.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_is_in_the_first_window_at_its_place() {
        let r = |x, wide| CGRect::new(CGPoint::new(x, 0.0), objc2_core_foundation::CGSize::new(wide, 100.0));
        let lying = Lying { of_the_dock: 1, all: vec![(7, r(100.0, 50.0)), (8, r(0.0, 200.0))] };
        let whose = [99.0, 100.0, 149.0, 150.0, 200.0].map(|x| lying.whose(CGPoint::new(x, 50.0)));
        assert_eq!(whose, [Some(8), Some(7), Some(7), Some(8), None]);
    }

    /// The borrowed app, and the one in front.
    const LENT: i32 = 1;
    const FRONT: i32 = 7;

    /// What macOS does then, as measured.
    fn done(step: Step, all: &mut Vec<Window>) {
        match step {
            // They keep their order: this sort is a stable one.
            Step::All => all.sort_by_key(|w| w.pid != FRONT),
            Step::Raise(w) => {
                all.retain(|a| *a != w);
                let under = all.iter().position(|a| a.pid == FRONT).map_or(all.len(), |top| top + 1);
                all.insert(if w.pid == FRONT { 0 } else { under }, w);
            }
        }
    }

    fn every_order(of: &[Window]) -> Vec<Vec<Window>> {
        if of.is_empty() {
            return vec![Vec::new()];
        }
        let others = |w: &Window| every_order(&of.iter().copied().filter(|o| o != w).collect::<Vec<_>>());
        of.iter().flat_map(|w| others(w).into_iter().map(|o| [vec![*w], o].concat())).collect()
    }

    #[test]
    fn the_windows_get_the_order_back_that_they_had() {
        let windows =
            [(1, FRONT), (2, FRONT), (3, FRONT), (4, 8), (5, 9)].map(|(id, pid)| Window { id, pid });
        let lent = Window { id: 6, pid: LENT };
        // Of the app in front, the top window is the top one of all.
        for lay in every_order(&windows).into_iter().filter(|lay| lay[0].pid == FRONT) {
            // The front is back, which raised that one alone.
            let mut now = [&lay[..1], &[lent], &lay[1..]].concat();
            for (step, placed) in steps(&lay, FRONT) {
                assert!(
                    !matches!(step, Step::Raise(w) if w.pid == FRONT && w != lay[0]),
                    "it would have the keys"
                );
                done(step, &mut now);
                let over = now.iter().take_while(|w| **w != lent).filter(|w| placed.contains(w));
                assert!(over.eq(&placed), "{step:?} for {lay:?}");
            }
            assert_eq!(now.last(), Some(&lent), "nothing of the person's is under it");
            // Those of the app in front, but for the top one, lie together, or something lay between them.
            let whose: Vec<bool> = lay[1..].iter().map(|w| w.pid == FRONT).collect();
            let together = whose.iter().skip_while(|own| !**own).skip_while(|own| **own).all(|own| !*own);
            assert_eq!(now[..5] == lay[..], together, "{lay:?}");
        }
    }

    #[test]
    fn an_order_holds_for_the_next_lending_only_if_the_person_did_nothing_since() {
        let at = |s| Moment(Duration::from_secs(s));
        let [a, b] = [1, 2].map(|id| Window { id, pid: 8 });
        let lies = |o: &Option<Order>| o.as_ref().map(|o| o.over.clone());
        let mut order = None;
        noted(&mut order, 3, at(100), Duration::from_secs(50), || vec![a, b]);
        // Lent again before all were back.
        noted(&mut order, 3, at(101), Duration::from_secs(51), || vec![b, a]);
        assert_eq!(lies(&order), Some(vec![a, b]));
        // They clicked half a second ago, so it may be they who put them so.
        noted(&mut order, 3, at(102), Duration::from_millis(500), || vec![b, a]);
        assert_eq!(lies(&order), Some(vec![b, a]));
    }

    #[test]
    fn without_a_window_in_front_each_goes_over_the_next() {
        let lay = [(2, 8), (3, 8), (4, 9)].map(|(id, pid)| Window { id, pid });
        let order: Vec<_> = steps(&lay, FRONT).into_iter().map(|(s, _)| s).collect();
        assert_eq!(order, [lay[2], lay[1], lay[0]].map(Step::Raise));
        assert!(steps(&[], FRONT).is_empty());
    }
}
