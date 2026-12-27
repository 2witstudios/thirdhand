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

/// The order to raise them in, so that each ends up over the next. A window of an app that isn't in front goes no
/// higher than under those of the app that is, so that app's come first.
fn to_raise(over: &[Window], in_front: i32) -> Vec<Window> {
    let (theirs, others): (Vec<Window>, Vec<Window>) = over.iter().rev().partition(|w| w.pid == in_front);
    [theirs, others].concat()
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
            if is_as_it_was(pid, &lay).is_ok() {
                break;
            }
            for w in to_raise(&lay, theirs) {
                if !ours() || clock::left(end).is_zero() {
                    break;
                }
                raised += usize::from(raise(w, pid, end));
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

/// Has its app raise a window, and waits until it lies over this app's.
fn raise(w: Window, pid: i32, end: Moment) -> bool {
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
    while !over(pid).contains(&w) {
        if clock::left(until).is_zero() {
            clock::trace(&format!("{w:?} was raised, but not over {pid}: {:?}", shown()));
            return false;
        }
        ears::next(until.min(clock::now() + quirks::WINDOW_SERVER));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_in_front_goes_first_and_the_lowest_window_before_those_above_it() {
        let w = |id, pid| Window { id, pid };
        let raised = |in_front| {
            to_raise(&[w(1, 7), w(2, 8), w(3, 7), w(4, 9)], in_front).iter().map(|w| w.id).collect::<Vec<_>>()
        };
        assert_eq!(raised(7), [3, 1, 4, 2]);
        assert_eq!(raised(8), [2, 4, 3, 1], "the app in front needn't have the topmost window");
        assert_eq!(raised(5), [4, 3, 2, 1], "nor any window");
    }
}
