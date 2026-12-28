//! The keyboard focus of other apps. All that gives it to something is here, and nowhere else: `rules` sees to that.
//!
//! The windows of an app share one focus. While the person is in one of them, giving it to a control in another brings that
//! window in front of theirs and takes what they type along, into the agent's form. So whoever wants it asks right before
//! whether they are there, and right after whether they came. Test: `app/windows/suite/same_app.py`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

use engine::hands::What;
use engine::view::Role;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{
    IUIAutomationLegacyIAccessiblePattern, UIA_LegacyIAccessiblePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{BM_CLICK, GA_ROOT, GW_OWNER, GetAncestor, GetWindow};
use windows::core;

use crate::desk::{self, Joined, at};
use crate::read::Node;
use crate::{No, clock, ears, front, quirks};

fn root(window: isize) -> isize {
    // SAFETY: takes a handle; for none it gives none.
    unsafe { GetAncestor(at(window), GA_ROOT) }.0 as isize
}

/// Whether a window is this one or came up over it, as a dialog does. To have the same owner says nothing: it can be hidden,
/// and all windows of the app have it.
fn is_over(window: isize, below: isize) -> bool {
    // SAFETY: as above.
    let owner = |w: &isize| unsafe { GetWindow(at(*w), GW_OWNER) }.ok().map(|o| o.0 as isize);
    std::iter::successors(Some(window), owner).any(|w| w == below)
}

/// The window that the person has in front in the app of this one. While we borrow the front they are elsewhere. Who brought
/// their app there says nothing: once we have given the front back, that was us.
fn theirs_beside(window: isize) -> Option<isize> {
    let app = desk::app_of(window);
    let front = front::theirs().filter(|f| desk::app_of(*f) == app)?;
    (front::known().theirs == Some(app.into())).then_some(front)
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
    let mine = root(worked_in);
    desk::shown(mine) && theirs_beside(mine).is_some_and(|f| !is_over(f, mine))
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
    node.element.ask(|e| unsafe { e.CurrentFrameworkId() }).map(|f| f.to_string()).unwrap_or_default()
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
    node.element.ask(|e| unsafe { e.CurrentHasKeyboardFocus() }).is_ok_and(|b| b.as_bool())
}

/// To a control that stays behind, whatever its app does by that. If that is a message, the call ends only once it is closed.
/// So another thread asks, and until it is back it isn't there. One without a window of its own is asked the older way: 1 is
/// "take the focus".
pub(crate) fn within(node: &Node, most: Duration) -> Result<bool, No> {
    let (element, window, back) = (node.element.clone(), node.window, Arc::new(AtomicBool::new(false)));
    let tell = back.clone();
    let older = move || {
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
    give(node, Duration::ZERO, || node.element.ask(|e| unsafe { e.SetFocus() }), || true)
        .map(|(said, _)| said)
}

/// A click or a press that is posted to a control, which takes the focus when it hears of it. That is a moment later, and
/// what is pressed is pressed: if the person comes in between, they are told of it. Nothing is posted while they are in
/// another window. In the control's own nothing is taken from them, and a dialog may well come over it.
fn posted(node: &Node, post: impl FnOnce() -> bool) -> Result<bool, No> {
    let before = free(node)?;
    let went = post();
    let node = node.clone();
    if !went || before.is_some() {
        return Ok(went);
    }
    drop(std::thread::spawn(move || {
        // That it answers says nothing: it does so before it looks at what is posted. A control that had the focus before
        // takes none when it is pressed, and then nothing went astray (Win32, 10 of 10, run 52295599872).
        let (app, mut late) = (desk::app_of(node.host), false);
        ears::until(app, quirks::FRONT, || {
            late = came(&node, before);
            late || desk::focus_of(node.host) == Some(node.host)
        });
        if late {
            ears::tell(app, What::KeyWent);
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
    let Ok(r) = node.element.ask(|e| unsafe { e.CurrentBoundingRectangle() }) else {
        return Ok(false);
    };
    clock::trace("a click is posted");
    posted(node, || desk::click(node.host, (r.left + r.right) / 2, (r.top + r.bottom) / 2))
}
