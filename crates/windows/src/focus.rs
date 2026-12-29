//! The keyboard focus of other apps. All that gives it to something is here, and nowhere else: `rules` sees to that.
//!
//! The windows of an app share one focus. While the person is in one of them, giving it to a control in another brings that
//! window in front of theirs and takes what they type along, into the agent's form. So whoever wants it asks right before
//! whether they are there, and right after whether they came. Test: `app/windows/suite/same_app.py`.

use std::cell::Cell;
use std::time::Duration;

use engine::hands::{Moment, What};
use engine::view::Role;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{BM_CLICK, GW_OWNER, GetWindow};
use windows::core;

use crate::desk::{self, Joined, at, root};
use crate::read::Node;
use crate::{No, boxes, choice, classic, clock, ears, front, order, quirks};

/// Whether a window is this one or came up over it, as a dialog does. To have the same owner says nothing: it can be hidden,
/// and all windows of the app have it.
pub(crate) fn is_over(window: isize, below: isize) -> bool {
    owners(window).any(|w| w == below)
}

/// This window, the one it belongs to, and so on.
fn owners(window: isize) -> impl Iterator<Item = isize> {
    // SAFETY: takes a handle; for one without an owner it gives none.
    let owner = |w: &isize| unsafe { GetWindow(at(*w), GW_OWNER) }.ok().map(|o| o.0 as isize);
    std::iter::successors(Some(window), owner)
}

/// The window that a control is in, for the person: WinUI's lists are windows of their own, and the one that comes in front
/// is the one they belong to. An owner can be hidden, and is none then.
pub(crate) fn window_of(control: isize) -> isize {
    let mine = root(control);
    owners(mine).find(|w| desk::titled(*w) && desk::shown(*w)).unwrap_or(mine)
}

/// The window that the person has in front in the app of this one. While we borrow the front they are elsewhere. Who brought
/// their app there says nothing: once we have given the front back, that was us.
fn theirs_beside(window: isize) -> Option<isize> {
    let app = desk::app_of(window);
    let front = front::theirs().filter(|f| desk::app_of(*f) == app)?;
    (front::known().theirs == Some(app.into())).then_some(front)
}

/// What [`theirs_beside`] says of a control's window, or [`No::THEIRS`] if the person is in another window of its app, or a click of
/// theirs is just bringing the app forward. If the focus is asked for in the middle of that, nothing is in front after it, and what
/// they type goes nowhere.
fn free(host: isize) -> Result<Option<isize>, No> {
    let (there, app) = (theirs_beside(host), desk::app_of(host));
    let comes = || desk::front().is_none_or(|f| desk::app_of(f) != app) && choice::clicked_last(app) && !std::env::var_os("THIRDHAND_TRY").is_some_and(|t| t == "old");
    let taken = there.is_some_and(|f| f != root(host)) || comes() && ears::since_called() < quirks::FRONT;
    if taken { Err(No::THEIRS) } else { Ok(there) }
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
    let before = free(node.host)?;
    let said = take();
    let mut late = false;
    let there = ears::until(desk::app_of(node.host), most, || {
        late = late || came(node, before);
        late || has()
    });
    if late { Err(No::CAME) } else { Ok((said, there)) }
}

/// To a control that is a window of its own. A box gives it to its field. Its app stays behind. [`No::Hung`] if the app didn't let
/// go of it in time: one can ask something in a box as a field is left, and the focus goes on only once that is closed.
pub(crate) fn window(node: &Node, until: Moment) -> Result<bool, No> {
    let window = classic::field(node).map_or(node.window, |(field, _)| field);
    let (host, held, left) = (node.host, Cell::new(false), Cell::new(false));
    let has = || held.get() || left.get() || desk::focus_of(window) == Some(window);
    let take = || {
        if has() {
            return;
        }
        let app = desk::app_of(window);
        // The threads are parted before anything is laid back: while they are joined, that would wait for the app.
        let moves = move || {
            let mut asked = false;
            order::kept(app, || {
                // To get here takes some milliseconds, and they may have clicked in them.
                asked = free(host).is_ok() || std::env::var_os("THIRDHAND_TRY").is_some_and(|t| t == "old");
                if !asked { clock::trace("the focus: LEFT, they come"); }
                if !asked {
                    return;
                }
                // SAFETY: takes nothing.
                let me = unsafe { GetCurrentThreadId() };
                if let Some(_joined) = Joined::new(me, desk::thread_of(window)) {
                    clock::trace(&format!("the focus: joined, asks for {window}"));
                    // SAFETY: takes a handle.
                    let _ = unsafe { SetFocus(Some(at(window))) };
                    clock::trace("the focus: asked for, and back");
                }
            });
            asked
        };
        let asked = boxes::waited(app, until, moves);
        held.set(asked.is_none());
        left.set(asked == Some(false));
    };
    let gave = give(node, quirks::FRONT, take, has);
    if left.get() {
        return Err(No::THEIRS);
    }
    let (_, there) = gave?;
    if held.get() { Err(No::Hung) } else { Ok(there) }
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
    let host = root(node.host);
    let over = move |w: &&desk::Win| is_over(w.handle, host);
    let there: Vec<_> = desk::windows().iter().filter(over).map(|w| w.handle).collect();
    let before = free(node.host)?;
    let went = post();
    let node = node.clone();
    if !went || before.is_some() {
        return Ok(went);
    }
    drop(std::thread::spawn(move || {
        // That it answers says nothing: it does so before it looks at what is posted. A control that had the focus before
        // takes none when it is pressed, and then nothing went astray (Win32, 10 of 10, run 52295599872).
        let (app, mut late) = (desk::app_of(node.host), false);
        // A window that came up over the control's own since then keeps the focus, and most likely came because the press was
        // heard. A tooltip or the box of an earlier press can come, too, and then a key could be lost untold.
        let answered = || desk::windows().iter().any(|w| over(&w) && !there.contains(&w.handle));
        ears::until(app, quirks::FRONT, || {
            // Whether they came is asked last: a press that was heard after they came has taken a key.
            let heard = desk::focus_of(node.host) == Some(node.host) || answered();
            late = came(&node, before);
            late || heard
        });
        if late {
            ears::tell(app, What::KeyWent, clock::now());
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
