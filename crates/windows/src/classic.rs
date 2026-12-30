//! Controls of Windows' own toolkit. They are set by message, and then their app is told the way the
//! control itself would tell it: a value set from outside is shown and never told.

use engine::hands::{Answer, Moment, What};
use engine::view::{Control, Role};
use windows::Win32::UI::Controls::{EM_REPLACESEL, EM_SETSEL};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::act::{Way, by};
use crate::desk::{ask, class, id_in_parent, parent, post, style};
use crate::files::text;
use crate::read::Node;
use crate::{No, clock, desk, ears, focus, lock, person};

const TRACKBAR_LOWEST: u32 = WM_USER + 1;
const TRACKBAR_HIGHEST: u32 = WM_USER + 2;
const TRACKBAR_SET: u32 = WM_USER + 5;
/// The styles that make a slider stand upright, and a pop-up keep its options as text.
const UPRIGHT: u32 = 2;
const AS_TEXT: u32 = 0x200;
/// Marks the key of an option that was read from its pop-up and has no control of its own.
const READ: i32 = -2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sort {
    Button,
    Edit,
    Popup,
    Slider,
}

/// What sort of classic control it is, and whether it is the system's own rather than made from it:
/// only then is it known that its app hears of it.
pub(crate) fn sort(node: &Node) -> Option<(Sort, bool)> {
    if node.window == 0 { None } else { sort_of(node.window) }
}

fn sort_of(window: isize) -> Option<(Sort, bool)> {
    let class = class(window).to_lowercase();
    let own = !class.starts_with("windowsforms10.");
    let base = class.strip_prefix("windowsforms10.").and_then(|c| c.split('.').next()).unwrap_or(&class);
    let sort = match base {
        "button" => Sort::Button,
        "edit" => Sort::Edit,
        "combobox" => Sort::Popup,
        "msctls_trackbar32" => Sort::Slider,
        _ => return None,
    };
    Some((sort, own))
}

fn told(own: bool) -> Answer {
    if own { Answer::Told } else { Answer::Shown }
}

/// Presses a button, checkbox or radio button. What the person or the agent wrote before may only count once the focus goes on,
/// so the button gets it first. While the person is in another window of the app it is done without: [`No::THEIRS`] where that
/// can't be.
pub(crate) fn press(node: &Node, own: bool, until: Moment) -> Result<Answer, No> {
    // One of a message box has no need of the focus.
    if node.element.0.is_none() {
        return press_unfocused(node, until);
    }
    let kind = style(node.window) as i32 & BS_TYPEMASK;
    // One that its app draws itself may go by the mouse and nothing else, so it gets the click or nothing.
    let clicked = [BS_AUTORADIOBUTTON, BS_OWNERDRAW].contains(&kind);
    // A radio button that marks itself is chosen by having the focus.
    if kind != BS_AUTORADIOBUTTON && (own || node.control.role != Role::Radio) {
        // A click that is posted would take the focus once the app hears of it. If it was busy and the person has come to another
        // window of it meanwhile, this one would come over theirs. And in a dialog that isn't active a click does nothing.
        let left = match leave_for(node, until) {
            Err(no @ (No::CAME | No::UNLEFT)) => return Err(no),
            Err(No::Hung) => return Ok(Answer::Silent),
            left => left != Ok(false),
        };
        still_can(node)?;
        if !left {
            ears::tell(desk::app_of(node.window), What::LeaveUnheard, clock::now());
        }
        if own && !clicked {
            return press_unfocused(node, until);
        }
    }
    match focus::press(node) {
        // The code of Windows Forms decides what a press does, and hears nothing of a message to its window.
        Err(No::THEIRS) if !own => by(node, &[Way::Invoke, Way::Toggle, Way::Select, Way::Default], until),
        // One of a group of radio buttons would have to change the others as well.
        Err(No::THEIRS) if !clicked => press_unfocused(node, until),
        pressed => pressed?.then(|| told(own)).ok_or(No::Gone),
    }
}

/// The fields that a text went into, with it, and that weren't left by us since. Their app may not have taken it yet.
static UNLEFT: std::sync::Mutex<Vec<(Node, isize, Option<String>)>> = std::sync::Mutex::new(Vec::new());

pub(crate) fn unleft(node: &Node, field: isize, until: Moment) {
    let (kept, mut all) = ((node.clone(), field, text(field, until)), lock(&UNLEFT));
    all.retain(|u| u.1 != field && desk::process_of(u.1) != 0);
    all.push(kept);
}

/// Enters each such field of a window, in the order they were written, unless it was changed since, and then this control of it.
/// Gives whether each got the focus. If one can't be left it is [`No::UNLEFT`].
fn leave_for(node: &Node, until: Moment) -> Result<bool, No> {
    let (mut all, here) = (lock(&UNLEFT).clone(), |u: isize| desk::root(u) == desk::root(node.window));
    all.retain(|u| here(u.1) && text(u.1, until).is_none_or(|t| Some(t) == u.2));
    let mut each = true;
    for next in all.iter().map(|u| &u.0).chain([node]) {
        each &= match focus::window(next, until) {
            // Another field can have the focus, and isn't left then.
            Err(No::Front) if all.is_empty() => false,
            Err(no) if all.is_empty() || matches!(no, No::Hung | No::CAME) => return Err(no),
            // Else no button of it could be pressed as long as they are there. The agent is told.
            Err(No::THEIRS) if focus::is_behind_its_own(node.window) => false,
            has => has.map_err(|_| No::UNLEFT)?,
        };
    }
    lock(&UNLEFT).retain(|u| !(each && here(u.1)));
    Ok(each)
}

/// As the focus left a field, the app can have switched the button off, or opened something over the window. And the computer can be
/// locked by now. The app would hear of the press all the same.
fn still_can(node: &Node) -> Result<(), No> {
    person::can_work(false)?;
    if !desk::usable(node.window) {
        return Err(No::Disabled);
    }
    if desk::usable(desk::root(node.window)) { Ok(()) } else { Err(No::Changed) }
}

/// What a button does when it is pressed, but for taking the focus: it changes its check mark, and its window hears of it.
fn press_unfocused(node: &Node, until: Moment) -> Result<Answer, No> {
    let marks = match style(node.window) as i32 & BS_TYPEMASK {
        BS_AUTOCHECKBOX => 2,
        BS_AUTO3STATE => 3,
        _ => 0,
    };
    let get = || ask(node.window, BM_GETCHECK, 0, 0, until).ok_or(No::Hung);
    let is = if marks > 0 { get()? } else { 0 };
    if node.element.0.is_some() {
        still_can(node)?;
    }
    if marks > 0 && ask(node.window, BM_SETCHECK, (is + 1) % marks, 0, until).is_none() {
        // It may still change when it wakes.
        return Ok(Answer::Silent);
    }
    let up = parent(node.window).ok_or(No::Gone)?;
    let pressed = (BN_CLICKED as usize) << 16 | id_in_parent(node.window) & 0xFFFF;
    if post(up, WM_COMMAND, pressed, node.window) { Ok(Answer::Told) } else { Err(No::Gone) }
}

/// The field to write in, and whether it and its box are the system's own: the control itself, or the only one in a box with a list.
/// A text set on such a box is shown at most, and a file window's opens nothing.
pub(crate) fn field(node: &Node) -> Option<(isize, bool)> {
    let own = |w: isize| sort_of(w).filter(|(sort, _)| *sort == Sort::Edit).map(|(_, own)| (w, own));
    // Inside no window are those of all apps.
    if node.window == 0 || node.control.role != Role::Combo {
        return own(node.window);
    }
    let ours = !class(node.window).to_lowercase().starts_with("windowsforms10.");
    let mut all = desk::inside(node.window).into_iter().filter_map(own);
    // With two of them the one that is read could be the other.
    all.next().filter(|_| all.next().is_none()).map(|(w, own)| (w, own && ours))
}

/// Replaces all text of a field, as typing over it does. The app hears of that; of a text that was set
/// outright, a field of several lines says nothing.
pub(crate) fn write(field: isize, lines: bool, text: &str, own: bool, until: Moment) -> Result<Answer, No> {
    // Its box can say that it holds no password.
    if style(field) & ES_READONLY as u32 != 0 || desk::hides_text(field) {
        return Err(No::Cannot("it can't be written in"));
    }
    let text = text.replace("\r\n", "\n");
    let text = if lines { text.replace('\n', "\r\n") } else { text };
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    if ask(field, EM_SETSEL, 0, -1, until).is_none() {
        // It may still select its text when it wakes.
        return Ok(Answer::Silent);
    }
    let done = ask(field, EM_REPLACESEL, 1, wide.as_ptr() as isize, until);
    Ok(if done.is_some() { told(own) } else { Answer::Silent })
}

/// Sets a slider, and tells its app as dragging does.
pub(crate) fn set(node: &Node, number: f64, own: bool, until: Moment) -> Result<Answer, No> {
    let get = |m| ask(node.window, m, 0, 0, until).map(|n| n as i32).ok_or(No::Hung);
    let (from, to) = (get(TRACKBAR_LOWEST)?, get(TRACKBAR_HIGHEST)?);
    if number.fract() != 0.0 {
        return Err(No::Cannot("it takes whole numbers only"));
    }
    if number < f64::from(from) || number > f64::from(to) {
        return Err(No::Cannot("that number is outside its range"));
    }
    let at = number as i32;
    if ask(node.window, TRACKBAR_SET, 1, at as isize, until).is_none() {
        return Ok(Answer::Silent);
    }
    let Some(up) = parent(node.window) else { return Ok(Answer::Shown) };
    let message = if style(node.window) & UPRIGHT != 0 { WM_VSCROLL } else { WM_HSCROLL };
    // 4: moved to a place, which the upper half says. 8: let go.
    let moved = post(up, message, (at as usize & 0xFFFF) << 16 | 4, node.window);
    let ended = post(up, message, 8, node.window);
    Ok(told(own && moved && ended))
}

fn say(popup: isize, code: u32, until: Moment, wait: bool) -> bool {
    let Some(up) = parent(popup) else { return false };
    let w = (code as usize) << 16 | id_in_parent(popup) & 0xFFFF;
    if wait { ask(up, WM_COMMAND, w, popup, until).is_some() } else { post(up, WM_COMMAND, w, popup) }
}

/// Has a pop-up's options brought up to date, as when its list opens. False if they can't be read.
pub(crate) fn unfold(node: &Node, until: Moment) -> bool {
    let style = style(node.window);
    let drawn = style & (CBS_OWNERDRAWFIXED | CBS_OWNERDRAWVARIABLE) as u32 != 0;
    if drawn && style & AS_TEXT == 0 {
        return false;
    }
    // Some apps fill a list only as it opens.
    say(node.window, CBN_DROPDOWN, until, true) && !texts(node.window, until).is_empty()
}

pub(crate) fn fold(node: &Node) {
    say(node.window, CBN_CLOSEUP, clock::now(), false);
}

fn text_at(popup: isize, at: usize, until: Moment) -> Option<String> {
    // -1 is an error, and nothing this long is an option.
    let n = ask(popup, CB_GETLBTEXTLEN, at, 0, until).filter(|n| *n < 4096)?;
    let mut b = vec![0u16; n + 1];
    let n = ask(popup, CB_GETLBTEXT, at, b.as_mut_ptr() as isize, until).filter(|got| *got <= n)?;
    Some(String::from_utf16_lossy(&b[..n]))
}

fn texts(popup: isize, until: Moment) -> Vec<String> {
    let n = ask(popup, CB_GETCOUNT, 0, 0, until).unwrap_or(0).min(1000);
    (0..n).map_while(|i| text_at(popup, i, until)).collect()
}

/// The options of a pop-up whose list isn't open.
pub(crate) fn options(popup: &Node) -> Vec<Node> {
    let until = clock::now() + engine::hands::LONGEST_CALL;
    let chosen = ask(popup.window, CB_GETCURSEL, 0, 0, until);
    let one = |(i, label): (usize, String)| {
        let mut key = popup.key.clone();
        key.0.extend([READ, i as i32]);
        let control = Control {
            role: Role::Option,
            label,
            selected: chosen == Some(i),
            depth: popup.control.depth + 1,
            place: popup.control.place.clone(),
            ..Control::default()
        };
        Node { key, control, of: Some(popup.key.clone()), focused: false, open: false, ..popup.clone() }
    };
    texts(popup.window, until).into_iter().enumerate().map(one).collect()
}

pub(crate) fn is_option(node: &Node) -> bool {
    place(node).is_some()
}

fn place(node: &Node) -> Option<usize> {
    let numbers = &node.key.0;
    let [.., READ, at] = numbers.as_slice() else { return None };
    usize::try_from(*at).ok()
}

/// An option as it is now.
pub(crate) fn again(option: &Node) -> Option<Node> {
    let label = text_at(option.window, place(option)?, clock::now() + engine::hands::LONGEST_CALL)?;
    Some(Node { control: Control { label, ..option.control.clone() }, ..option.clone() })
}

/// Picks an option, and tells the app as the list does.
pub(crate) fn pick(option: &Node, own: bool, until: Moment) -> Result<Answer, No> {
    let at = place(option).ok_or(No::Gone)?;
    match ask(option.window, CB_SETCURSEL, at, 0, until) {
        None => return Ok(Answer::Silent),
        // Its options have changed since. It may show none now, and that is for whoever looks to say.
        Some(now) if now != at => return Ok(Answer::Shown),
        Some(_) => {}
    }
    let told_all = [CBN_SELENDOK, CBN_SELCHANGE, CBN_CLOSEUP].map(|c| say(option.window, c, until, false));
    Ok(told(own && told_all == [true; 3]))
}
