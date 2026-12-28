//! Web pages in Chrome and the apps built on it, worked in from behind.
//!
//! Two things are different there. A page takes keys only in what has its focus, and the focus has to be
//! set the old way: UI Automation's own brings the browser forward. And a rich text box shows a text it is
//! given without telling its page, which would then save nothing, so there the text is typed.

use std::sync::Mutex;

use engine::hands::{Answer, LONGEST_CALL, Moment, What};
use engine::view::Role;
use windows::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardState, SetKeyboardState, VK_BACK, VK_ESCAPE, VK_LSHIFT, VK_RETURN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetWindowPlacement, HWND_BOTTOM, IsIconic, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SetWindowPlacement, SetWindowPos, WINDOWPLACEMENT, WM_CHAR, WM_KEYDOWN, WM_KEYUP,
};
use windows::core::{BOOL, BSTR};

use crate::act::after;
use crate::desk::{self, Win, at};
use crate::read::{self, Node, Walk};
use crate::uia::{self, Element};
use crate::{No, clock, ears, front, lock, preview};

/// The browser window that takes the keys.
pub(crate) fn browser(windows: &[Win]) -> Option<isize> {
    windows.iter().find(|w| w.class.starts_with("Chrome_WidgetWin")).map(|w| w.handle)
}

fn root(node: &Node) -> isize {
    // SAFETY: takes a handle; for none it gives none.
    unsafe { GetAncestor(at(node.host), GA_ROOT) }.0 as isize
}

/// The browser window a control is in. There can be several, and keys go to the one they are sent to.
pub(crate) fn browser_of(node: &Node, windows: &[Win]) -> Option<isize> {
    let root = root(node);
    if desk::class(root).starts_with("Chrome_WidgetWin") { Some(root) } else { browser(windows) }
}

/// Sees that a browser's pages can be read. True if they may still be coming.
pub(crate) fn wake(pid: u32, windows: &[Win]) -> bool {
    let Some(window) = browser(windows) else { return false };
    let folded = unfold(pid, window);
    let new = preview::show(pid);
    if folded && !new {
        preview::anew();
    }
    folded || new
}

/// Browsers whose window was minimised until now. Their page still says what has its focus, and takes no
/// keys before it is given that again.
static UNFOLDED: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// Puts a minimised window back, behind all others: it takes what is done to it and shows none of it.
fn unfold(pid: u32, window: isize) -> bool {
    // SAFETY: takes a handle.
    if !unsafe { IsIconic(at(window)) }.as_bool() {
        return false;
    }
    front::watch(pid, front::READING);
    let still = |on: bool| {
        let on = BOOL::from(on);
        // SAFETY: four bytes, as this attribute has.
        let _ = unsafe {
            DwmSetWindowAttribute(at(window), DWMWA_TRANSITIONS_FORCEDISABLED, (&raw const on).cast(), 4)
        };
    };
    let theirs = desk::front();
    still(true);
    let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    // SAFETY: the structure says its own size; the rest are numbers.
    unsafe {
        let _ = GetWindowPlacement(at(window), &mut place);
        place.showCmd = SW_SHOWNOACTIVATE.0 as u32;
        let _ = SetWindowPlacement(at(window), &place);
    }
    front::keep_back(pid, window, theirs);
    // SAFETY: a handle and numbers.
    unsafe {
        let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        let _ = SetWindowPos(at(window), Some(HWND_BOTTOM), 0, 0, 0, 0, how);
    }
    still(false);
    lock(&UNFOLDED).push(pid);
    true
}

/// Whether this only stands around a frame: Chrome puts each in a document that has no address, and the
/// frame's own in that. Until the frame's own is there, whose it is can't be told.
pub(crate) fn wraps(page: &Element, address: &str) -> bool {
    address.is_empty() && page.kids().iter().any(|k| read::sort(k) == UIA_DocumentControlTypeId)
}

/// Whether a page says that it is still loading. Chrome says so until the document and all it needs are
/// there, and also of the empty page it shows before it knows the real one. The older state for this,
/// `STATE_SYSTEM_BUSY`, is gone as soon as there is anything in the page.
pub(crate) fn busy(page: &Element) -> bool {
    // SAFETY: an ordinary call.
    let says = unsafe { page.0.CurrentAriaProperties() }.unwrap_or_default().to_string();
    says.split(';').any(|p| p == "busy=true")
}

/// Whether a browser's page isn't all there. On the way from one page to the next there is none.
pub(crate) fn loading(walk: &Walk, windows: &[Win]) -> bool {
    walk.busy || walk.page.is_none() && browser(windows).is_some()
}

/// How much of a page there is.
pub(crate) fn size(walk: &Walk) -> usize {
    let inside = |n: &&Node| n.control.in_page() && n.control.role != Role::Page;
    walk.nodes.iter().filter(inside).count()
}

/// Whether a field of a page takes more than one line. An empty one doesn't show it otherwise.
pub(crate) fn takes_lines(e: &Element) -> bool {
    // SAFETY: an ordinary call.
    unsafe { e.0.CurrentAriaProperties() }.is_ok_and(|p| p.to_string().contains("multiline=true"))
}

/// Whether an option is in a list the page draws. Chrome calls those of a real drop-down list items.
pub(crate) fn draws(option: &Node) -> bool {
    // SAFETY: an ordinary call.
    option.control.in_page() && unsafe { option.element.0.CurrentAriaRole() }.is_ok_and(|r| r == "option")
}

pub(crate) fn has_focus(node: &Node) -> bool {
    // SAFETY: an ordinary call.
    unsafe { node.element.0.CurrentHasKeyboardFocus() }.is_ok_and(|b| b.as_bool())
}

/// Whether the person is in another window of this control's browser. All its windows share one keyboard focus: given to
/// a control, it takes what they type into the agent's page, for seconds, and brings that page's window in front of
/// theirs. Test: `shared.py`.
pub(crate) fn theirs(node: &Node) -> bool {
    front::theirs().is_some_and(|w| w != root(node) && desk::app_of(w) == desk::app_of(node.host))
}

/// Puts the page's focus on a control. The browser stays behind. While the person is in another window of that browser
/// it is [`No::THEIRS`], and what can do without the focus goes on. Whether they are is asked right before the call and
/// right after it: if they came in between, it ends there.
///
/// The focus stays where it was put: given back to the person's window from behind, it would be nowhere once they come
/// there with Alt+Tab, and their first keys would be lost
/// (https://github.com/2witstudios/thirdhand/actions/runs/52225678125).
pub(crate) fn focus(pid: u32, node: &Node, until: Moment) -> Result<Answer, No> {
    let has = has_focus(node) && !lock(&UNFOLDED).contains(&pid);
    let old = node.element.can::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId);
    if theirs(node) {
        return Err(No::THEIRS);
    }
    if has {
        return Ok(Answer::Shown);
    }
    let old = old.ok_or(No::Cannot("it doesn't take the cursor"))?;
    lock(&UNFOLDED).retain(|p| *p != pid);
    // SAFETY: an ordinary call. 1 is "take the focus".
    let said = unsafe { old.Select(1) };
    let mut came = theirs(node);
    if let Err(e) = said
        && !came
        && !has_focus(node)
    {
        return after(&e);
    }
    let there = ears::until(pid, clock::left(until), || {
        came = came || theirs(node);
        came || has_focus(node)
    });
    if came {
        return Err(No::CAME);
    }
    if !there {
        // It took the call, so the cursor may still come.
        return Ok(Answer::Silent);
    }
    to_the_end(pid, node, until);
    Ok(Answer::Shown)
}

fn all_text(node: &Node) -> Option<IUIAutomationTextRange> {
    let text = node.element.can::<IUIAutomationTextPattern>(UIA_TextPatternId)?;
    // SAFETY: an ordinary call.
    unsafe { text.DocumentRange() }.ok()
}

fn selects_nothing(node: &Node) -> bool {
    let Some(text) = node.element.can::<IUIAutomationTextPattern>(UIA_TextPatternId) else { return true };
    // SAFETY: ordinary calls.
    let picked = unsafe { text.GetSelection().and_then(|s| s.GetElement(0)).and_then(|r| r.GetText(1)) };
    picked.is_ok_and(|t| t.is_empty())
}

/// What a field holds. The line break a rich text box keeps at its end isn't part of its text.
fn held(node: &Node) -> String {
    let value = node.element.can::<IUIAutomationValuePattern>(UIA_ValuePatternId);
    // SAFETY: an ordinary call.
    let value = value.and_then(|v| unsafe { v.CurrentValue() }.ok()).unwrap_or_default();
    value.to_string().replace('\u{a0}', " ").replace("\r\n", "\n").trim_end_matches('\n').to_owned()
}

/// Only a rich text box has its text as parts.
fn in_parts(node: &Node) -> bool {
    node.element.again().is_ok_and(|e| !e.kids().is_empty())
}

/// Whether it is a field that takes its text from outside and tells the page so. A rich text box takes it too, but
/// doesn't tell. Chrome says of a field alone whether what it holds is valid.
fn is_field(node: &Node) -> bool {
    // SAFETY: ordinary calls.
    let (valid, says) =
        unsafe { (node.element.0.CurrentIsDataValidForForm(), node.element.0.CurrentAriaProperties()) };
    valid.is_ok_and(|v| v.as_bool()) || says.is_ok_and(|s| s.to_string().contains("invalid=true"))
}

/// Replaces what a field of a page holds. What is typed next goes to its end.
pub(crate) fn write(pid: u32, browser: isize, node: &Node, text: &str, until: Moment) -> Result<Answer, No> {
    let field = is_field(node) && !in_parts(node);
    let without = match focus(pid, node, until) {
        Err(No::THEIRS) if field => true,
        Ok(Answer::Silent) => return Ok(Answer::Silent),
        other => other.map(|_| false)?,
    };
    let text = text.replace("\r\n", "\n");
    let holds = || held(node) == text.trim_end_matches('\n');
    let unheard = || {
        if without {
            ears::tell(pid, What::LeaveUnheard)
        }
    };
    let mut given = false;
    let value = node.element.can::<IUIAutomationValuePattern>(UIA_ValuePatternId);
    if let Some(value) = value.filter(|_| !in_parts(node)) {
        // SAFETY: an ordinary call.
        if let Err(e) = unsafe { value.SetValue(&BSTR::from(text.as_str())) } {
            // What it holds says more than the error does.
            let answer = after(&e)?;
            unheard();
            return Ok(if holds() { Answer::Shown } else { answer });
        }
        unheard();
        let there = ears::until(pid, clock::left(until), holds);
        if text.is_empty() || !in_parts(node) {
            if !without && !theirs(node) {
                to_the_end(pid, node, until);
            }
            return Ok(if there { Answer::Shown } else { Answer::Silent });
        }
        given = true;
        // It was a rich text box after all.
        if without {
            return Ok(Answer::Silent);
        }
    }
    // It has the text already, so whatever fails from here on isn't "nothing was done".
    let refused = |why| if given { Ok(Answer::Silent) } else { Err(No::Cannot(why)) };
    let Some(all) = all_text(node) else { return refused("it takes no text from behind") };
    if !held(node).is_empty() {
        // SAFETY: an ordinary call. What is typed replaces what is selected.
        if unsafe { all.Select() }.is_err() {
            return refused("its text can't be selected");
        }
        if !ears::until(pid, clock::left(until), || !selects_nothing(node)) {
            return Ok(Answer::Silent);
        }
        if text.is_empty() {
            tap(browser, VK_BACK.0, 0x0E, None, until);
        }
    }
    let typed = text.encode_utf16().all(|unit| {
        if unit == 10 { new_line(browser, until) } else { say(browser, WM_CHAR, unit.into(), 1, until) }
    });
    Ok(if typed && ears::until(pid, clock::left(until), holds) { Answer::Shown } else { Answer::Silent })
}

/// Focus and a value from outside leave all text selected, and the next key would replace it.
pub(crate) fn to_the_end(pid: u32, node: &Node, until: Moment) {
    if selects_nothing(node) {
        return;
    }
    let Some(all) = all_text(node) else { return };
    // SAFETY: ordinary calls on a range of our own.
    let moved = unsafe {
        all.MoveEndpointByRange(TextPatternRangeEndpoint_Start, &all, TextPatternRangeEndpoint_End)
            .and_then(|()| all.Select())
    };
    if moved.is_ok() {
        ears::until(pid, clock::left(until), || selects_nothing(node));
    }
}

/// Whether it is one of the browser's own drop-downs. What can't be told counts as drawn by the page.
pub(crate) fn real(node: &Node) -> bool {
    let e = &node.element.0;
    // SAFETY: ordinary calls.
    unsafe {
        let offers = e.GetCurrentPropertyValue(UIA_IsSelectionPatternAvailablePropertyId);
        e.CurrentControlType() == Ok(UIA_ComboBoxControlTypeId)
            && offers.and_then(|o| bool::try_from(&o)).is_ok_and(|o| !o)
    }
}

fn say(browser: isize, message: u32, w: usize, l: isize, until: Moment) -> bool {
    !clock::left(until).is_zero()
        && desk::ask(browser, message, w, l, until.min(clock::now() + LONGEST_CALL)).is_some()
}

fn tap(browser: isize, key: u16, scan: u32, char: Option<u16>, until: Moment) -> bool {
    let down = (scan << 16 | 1) as isize;
    let up = (scan << 16 | 0xC000_0001) as i32 as isize;
    say(browser, WM_KEYDOWN, key.into(), down, until)
        && char.is_none_or(|c| say(browser, WM_CHAR, c.into(), down, until))
        && say(browser, WM_KEYUP, key.into(), up, until)
}

/// Whether something is in there. If that can't be told, it may be.
fn may_have(find: impl FnOnce() -> windows::core::Result<IUIAutomationElement>) -> bool {
    // Where nothing is found, there is no element, and no error either.
    find().map_or_else(|e| e.code().is_err(), |_| true)
}

/// Whether a control of a page, or something inside it, can be typed in. Chrome says of every pop-up that its value can be
/// changed, but has text to work with only in a field, and in plain text.
pub(crate) fn takes_text(node: &Node) -> bool {
    may_have(|| {
        let api = &uia::uia()?.api;
        // SAFETY: ordinary calls.
        unsafe {
            let text = api.CreatePropertyCondition(UIA_IsTextPatternAvailablePropertyId, &true.into())?;
            let plain =
                api.CreatePropertyCondition(UIA_ControlTypePropertyId, &UIA_TextControlTypeId.0.into())?;
            let field = api.CreateAndCondition(&text, &api.CreateNotCondition(&plain)?)?;
            node.element.0.FindFirst(TreeScope_Subtree, &field)
        }
    })
}

/// Whether nobody else's list can be taken for this pop-up's: the page links it to one, or it is a real drop-down, which
/// has its options inside. Chrome 159 doesn't show those while it is closed. But it offers what is chosen of every pop-up
/// that a page draws (`IsContainerWithSelectableChildren` in Chromium), and not of a real one or of a field with a list.
/// Other browsers and toolkits needn't. Tests: `beside.py`, "Category", "Build" and "Street".
pub(crate) fn says_whose(node: &Node) -> bool {
    !node.element.lists().is_empty()
        || desk::class(node.host).starts_with("Chrome_") && !takes_text(node) && real(node)
}

/// Whether there is a dialog in a browser's window, the page's or its own.
pub(crate) fn shows_a_dialog(browser: isize) -> bool {
    may_have(|| {
        let api = &uia::uia()?.api;
        // SAFETY: ordinary calls.
        unsafe {
            let dialog = api.CreatePropertyCondition(UIA_IsDialogPropertyId, &true.into())?;
            api.ElementFromHandle(at(browser))?.FindFirst(TreeScope_Descendants, &dialog)
        }
    })
}

/// The Escape key, for the page alone.
pub(crate) fn escape(browser: isize, until: Moment) -> bool {
    tap(browser, VK_ESCAPE.0, 1, None, until)
}

/// A new line with Shift held, as only the browser sees it: Return alone sends in many boxes.
fn new_line(browser: isize, until: Moment) -> bool {
    // SAFETY: takes nothing.
    let me = unsafe { GetCurrentThreadId() };
    let Some(_joined) = desk::Joined::new(me, desk::thread_of(browser)) else { return false };
    let mut was = [0u8; 256];
    // SAFETY: the arrays are as long as these calls take them to be, and what was held is put back.
    unsafe {
        if GetKeyboardState(&mut was).is_err() {
            return false;
        }
        let mut with = was;
        with[usize::from(VK_SHIFT.0)] = 0x80;
        with[usize::from(VK_LSHIFT.0)] = 0x80;
        if SetKeyboardState(&with).is_err() {
            return false;
        }
        let done = tap(browser, VK_RETURN.0, 0x1C, Some(13), until);
        let _ = SetKeyboardState(&was);
        done
    }
}
