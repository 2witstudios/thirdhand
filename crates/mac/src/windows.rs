//! The order of the person's windows. An app that comes forward for a moment lands on top of all of them, and giving
//! the front back raises only those of the app that had it. The rest are put back here, afterwards, and nobody
//! waits for it.

use std::sync::Mutex;

use hands::Moment;
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_graphics::*;

use crate::ax::El;
use crate::{clock, ears, front, lock, quirks};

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
    /// Which lending it is, so that putting back stops when the next begins.
    turn: usize,
}

static ORDER: Mutex<Option<Order>> = Mutex::new(None);

/// All windows on the screen, the front one first, each with its level. No app is asked. Nothing if it can't be known.
fn shown() -> Vec<(Window, i64)> {
    let Some(all) = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0) else {
        return Vec::new();
    };
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(all) };
    let told = all.iter().filter_map(|w| {
        let number = |key| w.get(key).and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_i64));
        // SAFETY: names that the system defines and never changes.
        let (id, owner, level) =
            unsafe { (number(kCGWindowNumber), number(kCGWindowOwnerPID), number(kCGWindowLayer)) };
        Some((Window { id: id?, pid: i32::try_from(owner?).ok()? }, level?))
    });
    told.collect()
}

/// Whether the app has a menu on the screen. If it can't be known, it isn't taken to be shut.
pub(crate) fn menu_is_open(pid: i32) -> bool {
    let all = shown();
    let level = i64::from(CGWindowLevelForKey(CGWindowLevelKey::PopUpMenuWindowLevelKey));
    all.is_empty() || all.iter().any(|(w, at)| w.pid == pid && *at == level)
}

/// The ordinary windows over the app's own. None if it has none on the screen: then nothing was covered in order.
fn over(pid: i32) -> Vec<Window> {
    let all: Vec<Window> = shown().into_iter().filter(|(_, level)| *level == 0).map(|(w, _)| w).collect();
    all.iter().position(|w| w.pid == pid).map_or_else(|| all.clone(), |first| all[..first].to_vec())
}

/// Whether those of these windows that are still there lie over the app's own as they did. Others may have come since:
/// Finder shows two for a moment as it opens one. Otherwise the order they lie in now.
fn is_as_it_was(pid: i32, lay: &[Window]) -> Result<(), Vec<Window>> {
    let there: Vec<Window> = shown().into_iter().map(|(w, _)| w).collect();
    let mut now = over(pid);
    now.retain(|w| lay.contains(w));
    let same = now.iter().eq(lay.iter().filter(|w| there.contains(w)));
    if same { Ok(()) } else { Err(now) }
}

/// What to raise, one after another, and how those raised so far lie after each. A window of an app that isn't in front
/// goes just under the top window of the app that is, and over that app's others. So that one is kept on top, and all
/// go under it from the lowest up. Its own app's others land on top, so it is raised once more after them.
fn steps(lay: &[Window], in_front: i32) -> Vec<(Window, Vec<Window>)> {
    let top = lay.iter().find(|w| w.pid == in_front);
    let mut placed: Vec<Window> = top.copied().into_iter().collect();
    let mut steps: Vec<_> = top.map(|t| (*t, placed.clone())).into_iter().collect();
    let mut put = |w: Window, placed: &mut Vec<Window>, at| {
        placed.retain(|p| *p != w);
        placed.insert(at, w);
        steps.push((w, placed.clone()));
    };
    for w in lay.iter().rev().filter(|w| Some(*w) != top) {
        match top {
            Some(top) if w.pid != in_front => {
                if placed[0] != *top {
                    put(*top, &mut placed, 0);
                }
                put(*w, &mut placed, 1);
            }
            _ => put(*w, &mut placed, 0),
        }
    }
    if let Some(top) = top.filter(|t| placed[0] != **t) {
        put(*top, &mut placed, 0);
    }
    steps
}

/// Remembers what lies over this app's windows, which is about to come forward. If they weren't all put back since
/// the last time, that order still holds.
pub(crate) fn remember(pid: i32) {
    let mut order = lock(&ORDER);
    match &mut *order {
        Some(order) if order.pid == pid => order.turn += 1,
        _ => {
            let turn = order.as_ref().map_or(0, |o| o.turn + 1);
            *order = Some(Order { pid, over: over(pid), turn });
        }
    }
}

/// The front is back with this app. Puts the windows back that lay over the other's, in a thread of its own.
pub(crate) fn put_back(theirs: i32) {
    lock(&ORDER).take();
    if theirs != 0 { return; }
    let Some((pid, lay, turn)) = lock(&ORDER).as_ref().map(|o| (o.pid, o.over.clone(), o.turn)) else {
        return;
    };
    std::thread::spawn(move || {
        let from = clock::now();
        // Someone who has clicked since may have put them in this order. So may the next lending.
        let ours = || {
            let turned = lock(&ORDER).as_ref().is_none_or(|o| o.turn != turn);
            !turned && front::has(theirs) && front::since_click() > clock::now().since(from)
        };
        let end = from + quirks::PUTTING_BACK;
        let mut raised = 0;
        // Twice, for an app that was slow at first. All of them again, since the order counts.
        for _ in 0..2 {
            if stays(pid, &lay) {
                break;
            }
            for (w, placed) in steps(&lay, theirs) {
                if !ours() || clock::left(end).is_zero() || is_as_it_was(pid, &lay).is_ok() {
                    break;
                }
                raised += usize::from(raise(w, pid, &placed, end));
            }
        }
        let how = match is_as_it_was(pid, &lay) {
            Ok(()) => "in order".to_owned(),
            Err(now) => format!("{now:?} and not {lay:?}"),
        };
        clock::trace(&format!("{raised} windows put back in {:?}, {how}", clock::now().since(from)));
        lock(&ORDER).take_if(|o| o.turn == turn);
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

/// Has its app raise a window, and waits until those raised so far lie like this over this app's. That the app says it
/// is done means nothing: it says so too when the window stayed where it was.
fn raise(w: Window, pid: i32, placed: &[Window], end: Moment) -> bool {
    if is_as_it_was(pid, placed).is_ok() {
        return false;
    }
    let until = end.min(clock::now() + quirks::RAISING);
    let all = El::app(w.pid).get("AXWindows", until).map(|v| v.elements());
    let known = all.as_ref().map(Vec::len);
    let Some(el) = all.iter().flatten().find(|el| el.window() == Some(w.id)) else {
        clock::trace(&format!("{w:?} isn't among its app's windows: {known:?}"));
        return false;
    };
    let done = el.perform("AXRaise", until);
    if done.is_err() {
        clock::trace(&format!("{w:?} wasn't raised: {done:?}"));
        return false;
    }
    while let Err(now) = is_as_it_was(pid, placed) {
        if clock::left(until).is_zero() {
            clock::trace(&format!("{w:?} was raised, but it is {now:?} and not {placed:?}"));
            return false;
        }
        ears::next(until.min(clock::now() + quirks::WINDOW_SERVER));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The borrowed app, and the one in front.
    const LENT: i32 = 1;
    const FRONT: i32 = 7;

    /// What macOS does with a window whose app raises it, as measured.
    fn raised(w: Window, all: &mut Vec<Window>) {
        all.retain(|a| *a != w);
        let under = all.iter().position(|a| a.pid == FRONT).map_or(all.len(), |top| top + 1);
        all.insert(if w.pid == FRONT { 0 } else { under }, w);
    }

    fn every_order(of: &[Window]) -> Vec<Vec<Window>> {
        if of.is_empty() {
            return vec![Vec::new()];
        }
        let others = |w: &Window| every_order(&of.iter().copied().filter(|o| o != w).collect::<Vec<_>>());
        of.iter().flat_map(|w| others(w).into_iter().map(|o| [vec![*w], o].concat())).collect()
    }

    #[test]
    fn whatever_order_the_windows_had_they_get_it_back() {
        let windows =
            [(1, FRONT), (2, FRONT), (3, FRONT), (4, 8), (5, 9)].map(|(id, pid)| Window { id, pid });
        let lent = Window { id: 6, pid: LENT };
        // Of the app in front, the top window is the top one of all.
        for lay in every_order(&windows).into_iter().filter(|lay| lay[0].pid == FRONT) {
            // The front is back, which raised that one alone.
            let mut now = [&lay[..1], &[lent], &lay[1..]].concat();
            for (w, placed) in steps(&lay, FRONT) {
                raised(w, &mut now);
                let over = now.iter().take_while(|w| **w != lent).filter(|w| placed.contains(w));
                assert!(over.eq(&placed), "{w:?} for {lay:?}");
            }
            assert_eq!(now, [&lay[..], &[lent]].concat());
        }
    }

    #[test]
    fn without_a_window_in_front_each_goes_over_the_next() {
        let lay = [(2, 8), (3, 8), (4, 9)].map(|(id, pid)| Window { id, pid });
        let order: Vec<_> = steps(&lay, FRONT).iter().map(|(w, _)| w.id).collect();
        assert_eq!(order, [4, 3, 2]);
        assert!(steps(&[], FRONT).is_empty());
    }
}
