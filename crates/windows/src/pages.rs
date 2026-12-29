//! Web pages in Chrome and the apps built on it, worked in from behind.
//!
//! Two things are different there. A page takes keys only in what has its focus, and the focus has to be
//! set the old way: UI Automation's own brings the browser forward. And a rich text box shows a text it is
//! given without telling its page, which would then save nothing, so there the text is typed.

use std::sync::Mutex;

use engine::hands::{Answer, LONGEST_CALL, Moment};
use engine::view::Role;
use windows::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardState, SetKeyboardState, VK_BACK, VK_ESCAPE, VK_LSHIFT, VK_RETURN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowPlacement, HWND_BOTTOM, IsIconic, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SetWindowPlacement, SetWindowPos, WINDOWPLACEMENT, WM_CHAR, WM_KEYDOWN, WM_KEYUP, WS_MINIMIZEBOX,
};
use windows::core::{BOOL, BSTR};

use crate::act::after;
use crate::desk::{self, Win, at};
use crate::read::{self, Node, Walk};
use crate::rows::Lists;
use crate::session::{Session, walk};
use crate::uia::{self, Element};
use crate::{No, clock, drawn, ears, front, lock, preview, quirks, sight};

/// The browser window that takes the keys.
pub(crate) fn browser(windows: &[Win]) -> Option<isize> {
    windows.iter().find(|w| w.class.starts_with("Chrome_WidgetWin")).map(|w| w.handle)
}

/// The browser window a control is in. There can be several, and keys go to the one they are sent to.
pub(crate) fn browser_of(node: &Node, windows: &[Win]) -> Option<isize> {
    let root = desk::root(node.host);
    if desk::class(root).starts_with("Chrome_WidgetWin") { Some(root) } else { browser(windows) }
}

/// Sees that a browser's pages can be read. True if they may still be coming.
pub(crate) fn wake(pid: u32, windows: &[Win]) -> bool {
    let Some(window) = browser(windows) else { return false };
    // With the display off it would be drawn no more than before, and a second window stays as the person left it.
    let folded = !drawn::display_off() && !other_open(windows) && unfold(pid, window);
    let new = preview::show(pid);
    if folded && !new {
        preview::anew();
    }
    folded || new
}

/// Whether the browser has a window that isn't minimised. One that can't be, as a notice or a small video on top, doesn't count.
fn other_open(windows: &[Win]) -> bool {
    // SAFETY: takes a handle.
    let folded = |w: &Win| unsafe { IsIconic(at(w.handle)) }.as_bool();
    let folds = |w: &Win| desk::style(w.handle) & WS_MINIMIZEBOX.0 != 0;
    windows.iter().any(|w| w.class.starts_with("Chrome_WidgetWin") && folds(w) && !folded(w))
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
/// `STATE_SYSTEM_BUSY`, is gone as soon as there is anything in the page. One that can't be asked isn't known to be all there.
pub(crate) fn busy(page: &Element) -> bool {
    // SAFETY: an ordinary call.
    let says = page.ask(|e| unsafe { e.CurrentAriaProperties() });
    says.map_or(true, |says| says.to_string().split(';').any(|p| p == "busy=true"))
}

/// Whether a browser's page isn't all there. On the way from one page to the next there is none.
pub(crate) fn loading(walk: &Walk, windows: &[Win]) -> bool {
    walk.busy || walk.page.is_none() && browser(windows).is_some()
}

impl Session {
    /// Reads on until the page says it has loaded, and has stopped growing.
    pub(crate) fn await_page(&mut self, windows: &[Win], all: &mut Walk, until: Moment) {
        let mut much = size(all);
        let again = clock::now() + quirks::MISSED;
        ears::until(self.pid, clock::left(until), || {
            let (these, none) = (windows.to_vec(), Vec::new());
            let Ok(now) = walk(these, None, None, Lists::new(), none, until) else { return true };
            *all = now;
            let was = std::mem::replace(&mut much, size(all));
            // A page that a link led to may only have come with this one. It needn't wait after all, but this look left it out.
            if drawn::led(all) {
                return false;
            }
            // One that has loaded and still has nothing in it after that is empty.
            let mut empty = false;
            if much == 0 && clock::left(again).is_zero() {
                empty = !all.drawing.read.iter().any(|r| sight::misses(r.1));
                if !empty {
                    preview::anew();
                }
            }
            let hidden = !all.drawing.lacking.is_empty() && !all.drawing.back();
            !loading(all, windows) && (empty || hidden || much > 0 && much == was)
        });
        if loading(all, windows) {
            self.waited = Some(all.page.clone());
        }
    }
}

/// How much of a page there is.
pub(crate) fn size(walk: &Walk) -> usize {
    let inside = |n: &&Node| n.control.in_page() && n.control.role != Role::Page;
    walk.nodes.iter().filter(inside).count()
}

/// Whether a field of a page takes more than one line. An empty one doesn't show it otherwise.
pub(crate) fn takes_lines(e: &Element) -> bool {
    // SAFETY: an ordinary call.
    e.ask(|e| unsafe { e.CurrentAriaProperties() }).is_ok_and(|p| p.to_string().contains("multiline=true"))
}

/// Whether an option is in a list the page draws. Chrome calls those of a real drop-down list items.
pub(crate) fn draws(option: &Node) -> bool {
    option.control.in_page() && option.element.text(UIA_AriaRolePropertyId) == "option"
}

/// Windows tells rows and options alike. One of a list that the page draws and keeps open can do anything when it is chosen,
/// and no row says that. Those of a list that something opened are known before this. Test: `app/windows/suite/web/lists.py`.
pub(crate) fn option(mut node: Node) -> Node {
    if node.control.role == Role::Row && draws(&node) {
        node.control.role = Role::Option;
    }
    node
}

fn has_focus(node: &Node) -> bool {
    // SAFETY: an ordinary call.
    node.element.ask(|e| unsafe { e.CurrentHasKeyboardFocus() }).is_ok_and(|b| b.as_bool())
}

/// Puts the page's focus on a control. The browser stays behind.
pub(crate) fn focus(pid: u32, node: &Node, until: Moment) -> Result<Answer, No> {
    let unfolded = std::mem::take(&mut *lock(&UNFOLDED));
    let anew = unfolded.contains(&pid);
    lock(&UNFOLDED).extend(unfolded.into_iter().filter(|p| *p != pid));
    if !anew && has_focus(node) {
        return Ok(Answer::Shown);
    }
    let old = node.element.can::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId);
    let old = old.ok_or(No::Cannot("it doesn't take the cursor"))?;
    // SAFETY: an ordinary call. 1 is "take the focus".
    if let Err(e) = unsafe { old.Select(1) }
        && !has_focus(node)
    {
        return after(&e);
    }
    if !ears::until(pid, clock::left(until), || has_focus(node)) {
        // It took the call, so the cursor may still come.
        return Ok(Answer::Silent);
    }
    // The browser may select all of a text that gets the cursor, and the person's next letter would replace it.
    if anew || node.control.role.writes() {
        to_the_end(pid, node, until);
    }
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

/// Replaces what a field of a page holds. What is typed next goes to its end.
pub(crate) fn write(pid: u32, browser: isize, node: &Node, text: &str, until: Moment) -> Result<Answer, No> {
    if focus(pid, node, until)? == Answer::Silent {
        return Ok(Answer::Silent);
    }
    let text = text.replace("\r\n", "\n");
    let holds = || held(node) == text.trim_end_matches('\n');
    let mut given = false;
    let value = node.element.can::<IUIAutomationValuePattern>(UIA_ValuePatternId);
    if let Some(value) = value.filter(|_| !in_parts(node)) {
        // SAFETY: an ordinary call.
        if let Err(e) = unsafe { value.SetValue(&BSTR::from(text.as_str())) } {
            // What it holds says more than the error does.
            return after(&e).map(|answer| if holds() { Answer::Shown } else { answer });
        }
        let there = ears::until(pid, clock::left(until), holds);
        if text.is_empty() || !in_parts(node) {
            to_the_end(pid, node, until);
            return Ok(if there { Answer::Shown } else { Answer::Silent });
        }
        given = true;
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
            node.element.ask(|e| e.FindFirst(TreeScope_Subtree, &field))
        }
    })
}

/// Whether nobody else's list can be taken for this pop-up's: the page links it to one, or it is a real drop-down, which
/// has its options inside. Chrome 159 doesn't show those while it is closed. But it offers what is chosen of every pop-up
/// that a page draws (`IsContainerWithSelectableChildren` in Chromium), and not of a real one or of a field with a list.
/// Other browsers and toolkits needn't. Tests: `beside.py`, "Category", "Build" and "Street".
pub(crate) fn says_whose(node: &Node) -> bool {
    let Some(e) = &node.element.0 else { return false };
    let chromium = desk::class(node.host).starts_with("Chrome_");
    // SAFETY: ordinary calls. What can't be told counts as drawn.
    let real = || unsafe {
        let offers = e.GetCurrentPropertyValue(UIA_IsSelectionPatternAvailablePropertyId);
        e.CurrentControlType() == Ok(UIA_ComboBoxControlTypeId)
            && offers.and_then(|o| bool::try_from(&o)).is_ok_and(|o| !o)
    };
    !node.element.lists().is_empty() || chromium && !takes_text(node) && real()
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
