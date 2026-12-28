//! The keyboard focus of other apps. All that gives it to something is here, and nowhere else: `rules` sees to that.
//!
//! The windows of an app share one focus. While the person is in one of them, giving it to a control in another brings that
//! window in front of theirs and takes what they type along, into the agent's form. So whoever wants it asks right before
//! whether they are there, and right after whether they came. Test: `app/windows/suite/same_app.py`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

use engine::hands::What;
use engine::record::Who;
use engine::view::Role;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{
    IUIAutomationLegacyIAccessiblePattern, UIA_LegacyIAccessiblePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{BM_CLICK, GA_ROOT, GA_ROOTOWNER, GetAncestor};
use windows::core;

use crate::desk::{self, Joined, at};
use crate::read::Node;
use crate::{No, clock, ears, front, quirks};

fn root(window: isize) -> isize {
    // SAFETY: takes a handle; for none it gives none.
    unsafe { GetAncestor(at(window), GA_ROOT) }.0 as isize
}

fn owner(window: isize) -> isize {
    // SAFETY: as above.
    unsafe { GetAncestor(at(window), GA_ROOTOWNER) }.0 as isize
}

/// The window that the person has in front in the app of this one. While we borrow the front they are elsewhere.
fn theirs_beside(window: isize) -> Option<isize> {
    let front = front::theirs().filter(|f| desk::app_of(*f) == desk::app_of(window))?;
    (!matches!(front::known().by, Who::Us(_))).then_some(front)
}

/// Whether the person is in this control's app, in whichever window.
pub(crate) fn is_theirs(node: &Node) -> bool {
    theirs_beside(node.host).is_some()
}

pub(crate) fn same_window(one: &Node, other: &Node) -> bool {
    root(one.host) == root(other.host)
}

/// What [`theirs_beside`] says of a control, or [`No::THEIRS`] if the person is in another window of its app.
fn free(node: &Node) -> Result<Option<isize>, No> {
    let there = theirs_beside(node.host);
    if there.is_some_and(|f| f != root(node.host)) { Err(No::THEIRS) } else { Ok(there) }
}

/// Whether the person is in another window than the one worked in last, for keys that go to whatever has the focus. A
/// dialog that came up over that window goes on with it.
pub(crate) fn is_elsewhere(worked_in: isize) -> bool {
    // The window that holds the controls of WinUI, inside the one on the screen, says it isn't shown.
    let mine = owner(worked_in);
    desk::shown(mine) && theirs_beside(mine).is_some_and(|f| owner(f) != mine)
}

/// A list or menu that an app draws itself takes the keys of the whole app while it is open, or brings its window in front.
/// Only the menus of WPF do neither.
pub(crate) fn may_open(node: &Node) -> Result<(), No> {
    let quiet = node.control.in_page() || node.control.role == Role::MenuItem && framework(node) == "WPF";
    if !quiet && is_elsewhere(node.host) { Err(No::THEIRS) } else { Ok(()) }
}

/// What the app was built with, as it says itself.
pub(crate) fn framework(node: &Node) -> String {
    // SAFETY: an ordinary call.
    unsafe { node.element.0.CurrentFrameworkId() }.map(|f| f.to_string()).unwrap_or_default()
}

/// Whether the person has come to this control's app since `before`, which is what [`theirs_beside`] said then. If the
/// control's own window came forward, it was called by the focus, from the one they had come to.
fn came(node: &Node, before: Option<isize>) -> bool {
    theirs_beside(node.host).is_some_and(|f| Some(f) != before)
}

/// Lets `take` give a control the focus, and waits for it no longer than `most`. Gives what `take` said, and whether the
/// control has the focus. An error of ours is [`No::THEIRS`] if it was left alone, and [`No::CAME`] if it wasn't.
fn give<T>(
    node: &Node,
    most: Duration,
    take: impl FnOnce() -> T,
    has: impl Fn() -> bool,
) -> Result<(T, bool), No> {
    let before = free(node)?;
    let said = take();
    let mut late = false;
    let there = ears::until(desk::app_of(node.host), most, || {
        late = late || came(node, before);
        late || has()
    });
    if late { Err(No::CAME) } else { Ok((said, there)) }
}

/// Whether it could be asked: what comes of that is seen by who has the focus.
fn set(window: isize) -> bool {
    // SAFETY: takes nothing.
    let me = unsafe { GetCurrentThreadId() };
    let Some(_joined) = Joined::new(me, desk::thread_of(window)) else { return false };
    // SAFETY: takes a handle.
    let _ = unsafe { SetFocus(Some(at(window))) };
    true
}

/// To a control that is a window of its own. Its app stays behind.
pub(crate) fn window(node: &Node) -> Result<bool, No> {
    let take = || is_on(node) || set(node.window);
    give(node, quirks::FRONT, take, || is_on(node)).map(|(_, there)| there)
}

/// Whether a control has the focus of its app.
pub(crate) fn is_on(node: &Node) -> bool {
    if node.window != 0 {
        return desk::focus_of(node.window) == Some(node.window);
    }
    // SAFETY: an ordinary call.
    unsafe { node.element.0.CurrentHasKeyboardFocus() }.is_ok_and(|b| b.as_bool())
}

/// To a control that stays behind, whatever its app does by that. If that is a message, the call ends only once it is closed.
/// So another thread asks, and until it is back it isn't there. One without a window of its own is asked the older way: 1 is
/// "take the focus".
pub(crate) fn within(node: &Node, most: Duration) -> Result<bool, No> {
    let (element, window, back) = (node.element.clone(), node.window, Arc::new(AtomicBool::new(false)));
    let tell = back.clone();
    let (host, name) = (node.host, node.control.label.clone());
    desk::probe(desk::process_of(host));
    let older = move || {
        if std::env::var("TRIED_WAY").is_ok_and(|w| w == "msaa") {
            ways(&element, host);
            return msaa(host, &name);
        }
        let old = element.can::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId);
        // SAFETY: an ordinary call.
        old.is_some_and(|old| unsafe { old.Select(1) }.is_ok())
    };
    let take =
        || std::thread::spawn(move || tell.store(if window == 0 { older() } else { set(window) }, SeqCst));
    give(node, most, take, || back.load(SeqCst) && is_on(node)).map(|(_, there)| there)
}

/// To a control of the app in front.
pub(crate) fn control(node: &Node) -> Result<core::Result<()>, No> {
    // SAFETY: an ordinary call.
    give(node, Duration::ZERO, || unsafe { node.element.0.SetFocus() }, || true).map(|(said, _)| said)
}

/// A click or a press that is posted to a control, which takes the focus when it hears of it. That is a moment later, and
/// what is pressed is pressed: if the person comes in between, they are told of it. Nothing is posted while they are there.
fn posted(node: &Node, post: impl FnOnce() -> bool) -> Result<bool, No> {
    let before = free(node)?;
    let went = post();
    let node = node.clone();
    drop(std::thread::spawn(move || {
        // It has heard of it once it answers. A dialog that the press opened answers too.
        desk::answers(node.host, clock::now() + quirks::FRONT);
        if went && came(&node, before) {
            ears::tell(desk::app_of(node.host), What::KeyWent);
        }
    }));
    Ok(went)
}

/// Presses a classic button. Posted: an app that answers a message can't open every dialog, and a press may well open one.
pub(crate) fn press(node: &Node) -> Result<bool, No> {
    posted(node, || desk::post(node.window, BM_CLICK, 0, 0))
}

/// A click sent to the window the control is drawn in. The pointer stays where it is.
pub(crate) fn click(node: &Node) -> Result<bool, No> {
    // SAFETY: an ordinary call.
    let Ok(r) = (unsafe { node.element.0.CurrentBoundingRectangle() }) else { return Ok(false) };
    clock::trace("a click is posted");
    posted(node, || desk::click(node.host, (r.left + r.right) / 2, (r.top + r.bottom) / 2))
}

/// Measure: the focus by the older interface itself.
fn msaa(host: isize, name: &str) -> bool {
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{AccessibleChildren, AccessibleObjectFromWindow, IAccessible};
    use windows::core::Interface;
    fn find(at: &IAccessible, name: &str, deep: usize) -> Option<IAccessible> {
        // SAFETY: ordinary calls.
        unsafe {
            let me = VARIANT::from(0i32);
            let own = at.get_accName(&me).map(|n| n.to_string()).unwrap_or_default();
            let state = at.get_accState(&me).ok().and_then(|s| i32::try_from(&s).ok()).unwrap_or(0);
            crate::clock::trace(&format!("MSAA {deep} {own:?} {state:x}"));
            if own == name && state & 0x0010_0000 != 0 {
                return Some(at.clone());
            }
            if deep > 8 {
                return None;
            }
            let mut kids = vec![VARIANT::default(); at.accChildCount().unwrap_or(0).max(0) as usize];
            let mut got = 0;
            let _ = AccessibleChildren(at, 0, &mut kids, &mut got);
            let one = |k: &VARIANT| {
                windows::Win32::System::Com::IDispatch::try_from(k).ok()?.cast::<IAccessible>().ok()
            };
            kids.iter().filter_map(one).find_map(|k| find(&k, name, deep + 1))
        }
    }
    // SAFETY: ordinary calls.
    unsafe {
        let mut found: *mut std::ffi::c_void = std::ptr::null_mut();
        let got = AccessibleObjectFromWindow(at(host), 0xFFFF_FFFC, &IAccessible::IID, &mut found);
        if found.is_null() {
            crate::clock::trace(&format!("MSAA nothing {got:?}"));
            return false;
        }
        let e = find(&IAccessible::from_raw(found), name, 0);
        let said = e.map(|e| e.accSelect(1, &0i32.into()));
        crate::clock::trace(&format!("MSAA {name:?}: {said:?}"));
        said.is_some_and(|s| s.is_ok())
    }
}

/// Measure: ways to the older interface of one control, and how long each takes.
fn ways(e: &crate::uia::Element, host: isize) {
    use windows::Win32::System::Com::IDispatch;
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{AccessibleChildren, AccessibleObjectFromWindow, IAccessible};
    use windows::core::Interface;
    let began = std::time::Instant::now();
    let say =
        |what: String| crate::clock::trace(&format!("MSAA way {} us: {what}", began.elapsed().as_micros()));
    let me = VARIANT::from(0i32);
    let place = |a: &IAccessible| {
        let (mut x, mut y, mut w, mut h) = (0, 0, 0, 0);
        // SAFETY: an ordinary call.
        let _ = unsafe { a.accLocation(&mut x, &mut y, &mut w, &mut h, &me) };
        (x, y, w, h)
    };
    // SAFETY: ordinary calls.
    unsafe {
        let r = e.0.CurrentBoundingRectangle().unwrap_or_default();
        say(format!("wanted {:?}", (r.left, r.top, r.right - r.left, r.bottom - r.top)));
        let old = e.can::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId);
        say(format!("of the pattern {:?}", old.map(|o| o.GetIAccessible().map(|a| place(&a)))));
        let mut found: *mut std::ffi::c_void = std::ptr::null_mut();
        let _ = AccessibleObjectFromWindow(at(host), 0xFFFF_FFFC, &IAccessible::IID, &mut found);
        if found.is_null() {
            return say("no window".into());
        }
        let root = IAccessible::from_raw(found);
        let mut now = root.clone();
        for deep in 0..12 {
            let hit = now.accHitTest((r.left + r.right) / 2, (r.top + r.bottom) / 2);
            say(format!("hit {deep} {:?}", hit.as_ref().map(|h| h.vt())));
            let Some(next) = hit.ok().and_then(|h| IDispatch::try_from(&h).ok()?.cast::<IAccessible>().ok())
            else {
                break;
            };
            say(format!("  is {:?} {:?}", next.get_accName(&me).map(|n| n.to_string()), place(&next)));
            now = next;
        }
        let mut kids = vec![VARIANT::default(); root.accChildCount().unwrap_or(0).max(0) as usize];
        let mut got = 0;
        let _ = AccessibleChildren(&root, 0, &mut kids, &mut got);
        for kid in kids.iter().filter_map(|k| IDispatch::try_from(k).ok()?.cast::<IAccessible>().ok()) {
            let same = crate::uia::uia().and_then(|u| {
                let o = u.api.ElementFromIAccessible(&kid, 0)?;
                u.api.CompareElements(&o, &e.0)
            });
            say(format!(
                "kid {:?} role {:?}: as an element {same:?}",
                place(&kid),
                kid.get_accRole(&me).map(|v| v.to_string())
            ));
        }
    }
}
