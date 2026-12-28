//! One action on one control, by the way its toolkit hears.

use std::sync::mpsc::channel;

use engine::guard::Permit;
use engine::hands::{Action, Answer, Moment};
use engine::view::{Control, Role};
use windows::Win32::Foundation::{E_FAIL, E_NOTIMPL};
use windows::Win32::UI::Accessibility::*;
use windows::core::{BSTR, Error};

use crate::classic::{self, Sort};
use crate::desk::Win;
use crate::read::{self, Node};
use crate::session::Session;
use crate::uia::Element;
use crate::{No, bar, bars, claim, clicks, clock, desk, ears, front, held, keys, menus, pages, quirks, uia};

pub(crate) fn act(s: &mut Session, permit: &Permit, until: Moment) -> Result<Answer, No> {
    let action = permit.action();
    s.touch(action.control().map(|c| c.id));
    let (windows, tabs, began) = (s.in_order(), s.tabs(), clock::now());
    s.facts.look(&tabs);
    let top = windows.first().ok_or(No::Gone)?.handle;
    if matches!(action, Action::Front) {
        // To ask for the front closes their list.
        if desk::choosing() {
            return Err(No::CHOOSING);
        }
        // It was asked to, and may still come, whether it answers or not.
        return if front::bring(s.pid, top, permit.ticket()) { Ok(Answer::Shown) } else { Err(No::Hung) };
    }
    let most = quirks::CLOSING.min(clock::left(until));
    if !ears::until(s.pid, most, || desk::answers(top, until) || !desk::shown(top)) {
        return Err(No::Hung);
    }
    if !s.in_front() {
        held::no_more(s.pid);
        front::watch(s.pid, permit.ticket());
        if opens(action) {
            // Where the system refuses, the step goes on all the same.
            let _ = clicks::watch(s.pid);
        }
    }
    let window = action.control().and_then(|c| s.nodes.get(&c.id)).map(|n| desk::root(n.host));
    let window = window.map(|w| (w, claim::number(w), desk::titled(w)));
    let (had, up) = window.and_then(|w| tabs.get(&w.0).copied()).unwrap_or_default();
    // A browser can say for a moment that a tab is still there and up which is closed already.
    let on_a_tab = had > 0
        && action
            .control()
            .filter(|c| !c.in_page())
            .and_then(|c| s.nodes.get(&c.id))
            .is_some_and(|n| n.element.on_a_tab());
    let field = bar::used(s, action);
    let done = go_on(s, action, &windows, until);
    if let Some((window, number, titled)) = window.filter(|_| !matches!(action, Action::Keys(..))) {
        let chosen = action.control().filter(|c| c.role == Role::Tab && !c.in_page()).map(|c| c.id);
        let did = done.is_ok_and(|a| a != Answer::Silent);
        s.facts.used(did.then_some(number), field, began, (window, (had, chosen.or(up)), titled));
        // Nor can it be told whether a click without an answer closed one.
        let unsure = had > 0 && matches!(action, Action::Press(_)) && done.is_ok_and(|a| a == Answer::Silent);
        if unsure || on_a_tab && done.is_ok() {
            s.facts.closed(window);
        } else if chosen.is_some_and(|c| Some(c) != up) {
            s.facts.others_leave(window);
        }
    }
    done
}

fn go_on(s: &mut Session, action: &Action, windows: &[Win], until: Moment) -> Result<Answer, No> {
    match action {
        Action::Press(c) => press(&s.same(c)?, until),
        Action::Open(c) => by(&s.same(c)?, &[Way::Invoke, Way::Default], until),
        Action::Focus(c) => focus(s, c, until),
        Action::Write(c, text) => write(s, c, text, until),
        Action::Set(c, number) => set(&s.same(c)?, *number, until),
        Action::Unfold(c) => unfold(s, c, until),
        Action::Fold(c) => fold(s, c, until),
        Action::Pick { of, option } => pick(s, of, option, until),
        // Its commands would work on what the field holds.
        Action::Menu(_) if in_password(s, windows) => Err(No::Cannot("the cursor is in a password field")),
        Action::Menu(item) if menus::has_bar(windows) => menus::choose(s, windows, item, until),
        Action::Menu(item) => bars::choose(s, item, until),
        Action::Keys(chord, at) => keys::press(s, windows, chord, at.as_ref(), until),
        // Handled before: the first needs no running app.
        Action::Start(_) | Action::Front => Err(No::Gone),
    }
}

/// Whether it is known to open a menu or a dialog. The dots at the end of a name say so. Lists and the
/// menus an app draws itself are opened elsewhere, and looked after there.
fn opens(action: &Action) -> bool {
    let asks = |name: &str| name.ends_with('…') || name.ends_with("...");
    match action {
        Action::Press(c) => matches!(c.role, Role::Popup | Role::MenuButton) || asks(&c.label),
        Action::Menu(item) => item.path.last().is_some_and(|name| asks(name)),
        _ => false,
    }
}

/// Whether the cursor is in a password field. Also if the control that has it doesn't say.
fn in_password(s: &Session, windows: &[Win]) -> bool {
    let focus = windows.first().and_then(|w| desk::focus_of(w.handle));
    if focus.is_some_and(desk::hides_text) {
        return true;
    }
    // Behind other apps only classic windows have a cursor, and those were just asked.
    s.in_front() && uia::focused().is_some_and(|e| e.secure())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Way {
    Invoke,
    Toggle,
    Select,
    Expand,
    Collapse,
    Default,
}

/// Uses the first of these ways the control has. An app that opens a dialog may answer only when that
/// closes, so another thread does it and this one goes on in time.
pub(crate) fn by(node: &Node, ways: &[Way], until: Moment) -> Result<Answer, No> {
    done(node, ways, until, after)
}

/// Opens or closes a menu. That does nothing in its app, so after any error another way may follow.
pub(crate) fn turn(node: &Node, ways: &[Way], until: Moment) -> Result<Answer, No> {
    done(node, ways, until, |e| match e.code().0 as u32 {
        UIA_E_TIMEOUT => Ok(Answer::Silent),
        UIA_E_ELEMENTNOTENABLED => Err(No::Disabled),
        UIA_E_ELEMENTNOTAVAILABLE => Err(No::Gone),
        _ => Err(No::Cannot("it refused")),
    })
}

fn done(
    node: &Node,
    ways: &[Way],
    until: Moment,
    after: fn(&Error) -> Result<Answer, No>,
) -> Result<Answer, No> {
    let (tell, done) = channel();
    let (element, ways) = (node.element.clone(), ways.to_vec());
    let chromium = desk::class(node.host).starts_with("Chrome_");
    std::thread::spawn(move || {
        let done = ways.into_iter().find_map(|w| {
            // Chromium's own menu buttons say they expand, and only know how to be pressed. Of anybody else
            // this error can come after it was done, and then the next way would do it twice.
            let skip = |e: &Error| w == Way::Expand && chromium && e.code() == E_FAIL;
            let done = go(&element, w)?;
            clock::trace(&format!("{w:?}: {:?}", done.as_ref().map_err(Error::code)));
            Some(done).filter(|r| !r.as_ref().is_err_and(skip))
        });
        let _ = tell.send(done);
    });
    match done.recv_timeout(clock::left(until)) {
        Ok(None) => Err(No::Cannot("it offers no way to do that from behind")),
        Err(_) => Ok(Answer::Silent),
        Ok(Some(done)) => done.map_or_else(|e| after(&e), |()| Ok(Answer::Shown)),
    }
}

/// What an error means that came once the app was told to do something. Only a few say that it did nothing:
/// a button that closes its window is gone by the time it answers, and an app can fail after its work is
/// done. After anything called an error here an agent does it another way. Nor may the next step count on it:
/// "Send" must not follow an "Attach" that failed.
pub(crate) fn after(e: &Error) -> Result<Answer, No> {
    match e.code().0 as u32 {
        UIA_E_ELEMENTNOTENABLED => Err(No::Disabled),
        UIA_E_NOTSUPPORTED => Err(No::Cannot("it refused")),
        _ if e.code() == E_NOTIMPL => Err(No::Cannot("it refused")),
        _ => Ok(Answer::Silent),
    }
}

/// Nothing if the control doesn't have this way.
fn go(e: &Element, way: Way) -> Option<windows::core::Result<()>> {
    // SAFETY: ordinary calls on interfaces the control gave out.
    unsafe {
        Some(match way {
            Way::Invoke => e.can::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?.Invoke(),
            Way::Toggle => e.can::<IUIAutomationTogglePattern>(UIA_TogglePatternId)?.Toggle(),
            Way::Select => e.can::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)?.Select(),
            Way::Expand => e.can::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId)?.Expand(),
            Way::Collapse => {
                e.can::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId)?.Collapse()
            }
            Way::Default => {
                let old = e.can::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId)?;
                if old.CurrentDefaultAction().is_ok_and(|a| !a.is_empty()) {
                    old.DoDefaultAction()
                } else {
                    return None;
                }
            }
        })
    }
}

fn press(node: &Node, until: Moment) -> Result<Answer, No> {
    if let Some((Sort::Button, own)) = classic::sort(node) {
        clock::trace("a press is posted");
        return classic::press(node, own);
    }
    let role = node.control.role;
    // Selected through UI Automation, these show it and don't tell their app. A click does both.
    let host = desk::class(node.host).to_lowercase();
    let clicked = ["systabcontrol32", "listbox"].iter().any(|c| host.contains(c));
    if matches!(role, Role::Tab | Role::Row) && clicked && (click(node) || scrolled_to(node) && click(node)) {
        let own = ["systabcontrol32", "listbox"].contains(&host.as_str());
        return Ok(if own { Answer::Told } else { Answer::Shown });
    }
    let ways: &[Way] = match role {
        Role::Row | Role::Tab | Role::Radio | Role::Option => {
            &[Way::Select, Way::Invoke, Way::Toggle, Way::Default]
        }
        _ => &[Way::Invoke, Way::Toggle, Way::Expand, Way::Select, Way::Default],
    };
    let answer = by(node, ways, until)?;
    // This one tells its app of every change, whoever made it. The two above don't.
    let told = host == "syslistview32" && role == Role::Row && answer == Answer::Shown;
    Ok(if told { Answer::Told } else { answer })
}

/// Brings a row into view, where it can be clicked.
fn scrolled_to(node: &Node) -> bool {
    let scroll = node.element.can::<IUIAutomationScrollItemPattern>(UIA_ScrollItemPatternId);
    // SAFETY: an ordinary call.
    scroll.is_some_and(|s| unsafe { s.ScrollIntoView() }.is_ok())
}

/// A click sent to the window the control is drawn in. The pointer stays where it is.
fn click(node: &Node) -> bool {
    // SAFETY: an ordinary call.
    let Ok(r) = (unsafe { node.element.0.CurrentBoundingRectangle() }) else { return false };
    clock::trace("a click is posted");
    desk::click(node.host, (r.left + r.right) / 2, (r.top + r.bottom) / 2)
}

fn focus(s: &Session, c: &Control, until: Moment) -> Result<Answer, No> {
    let node = s.same(c)?;
    if classic::sort(&node).is_some() {
        return classic::focus(&node);
    }
    if node.control.in_page() {
        return pages::focus(s.pid, &node, until);
    }
    if !s.in_front() {
        return Err(No::Front);
    }
    // SAFETY: an ordinary call.
    unsafe { node.element.0.SetFocus() }.map_or_else(|e| after(&e), |()| Ok(Answer::Shown))
}

fn write(s: &Session, c: &Control, text: &str, until: Moment) -> Result<Answer, No> {
    let node = s.same(c)?;
    if node.control.secure {
        return Err(No::Cannot("it holds a password"));
    }
    if let Some((Sort::Edit, own)) = classic::sort(&node) {
        // Keys that come next go here. Where that fails they are refused, so nothing is lost.
        let _ = classic::focus(&node);
        return classic::write(&node, text, own, until);
    }
    if let Some(browser) = pages::browser_of(&node, &s.windows()).filter(|_| node.control.in_page()) {
        return pages::write(s.pid, browser, &node, text, until);
    }
    let Some(value) = node.element.can::<IUIAutomationValuePattern>(UIA_ValuePatternId) else {
        return Err(No::Cannot("it takes no text from behind"));
    };
    // SAFETY: an ordinary call.
    unsafe { value.SetValue(&BSTR::from(text)) }.map_or_else(|e| after(&e), |()| Ok(Answer::Shown))
}

fn set(node: &Node, number: f64, until: Moment) -> Result<Answer, No> {
    if let Some((Sort::Slider, own)) = classic::sort(node) {
        return classic::set(node, number, own, until);
    }
    let Some(range) = node.element.can::<IUIAutomationRangeValuePattern>(UIA_RangeValuePatternId) else {
        return Err(No::Cannot("it takes no number from behind"));
    };
    // SAFETY: ordinary calls.
    unsafe {
        let (from, to) = (range.CurrentMinimum(), range.CurrentMaximum());
        if let (Ok(from), Ok(to)) = (from, to)
            && from < to
            && !(from..=to).contains(&number)
        {
            return Err(No::Cannot("that number is outside its range"));
        }
        range.SetValue(number).map_or_else(|e| after(&e), |()| Ok(Answer::Shown))
    }
}

fn unfold(s: &mut Session, c: &Control, until: Moment) -> Result<Answer, No> {
    let node = s.same(c)?;
    if node.open && s.popups.unsure(&node.key) && node.element.lists().is_empty() {
        let waiting = s.popups.give_up();
        let mut open = s.nodes.values().filter(|n| n.open && waiting.contains(&n.key));
        // All of them, whatever becomes of one.
        let left = open.by_ref().filter(|n| !shut(s, n, until)).count();
        return Err(No::Cannot(if left == 0 {
            "nobody can tell which options are its: something else was opened or done before they came; try again"
        } else {
            "nobody can tell which options are its: a list that was opened before, maybe its own, is still open and doesn't close; look, and click the row itself"
        }));
    }
    if node.open || s.unfolded.contains(&c.id) {
        return Ok(Answer::Shown);
    }
    if matches!(classic::sort(&node), Some((Sort::Popup, _))) && classic::unfold(&node, until) {
        s.unfolded.push(c.id);
        return Ok(Answer::Shown);
    }
    if node.control.in_page() {
        // A list that comes now could be the person's. Once this one is open that can't be told any more, and not every
        // list can be closed again. The engine asks again, so half the time is left for opening it.
        let theirs =
            || ears::used_since(s.pid, ears::tick().saturating_sub(quirks::THEIRS.as_millis() as u64));
        if !pages::says_whose(&node) {
            let since = s.waits.take().filter(|w| w.0 == node.key).map_or_else(clock::now, |w| w.1);
            if !ears::until(s.pid, clock::left(until) / 2, || !theirs()) {
                if clock::now().since(since) >= quirks::THEIRS {
                    return Err(No::Cannot(
                        "the person is busy in this browser, and nobody could tell whose list comes. Nothing was opened. Try again in a few seconds",
                    ));
                }
                s.waits = Some((node.key.clone(), since));
                return Err(No::Changed);
            }
        }
        // Without the page's focus its list closes again at once.
        let _ = pages::focus(s.pid, &node, until);
    }
    s.opens(&node);
    let _ = clicks::watch(s.pid);
    by(&node, &[Way::Expand], until)
}

fn fold(s: &mut Session, c: &Control, until: Moment) -> Result<Answer, No> {
    let node = s.same(c)?;
    if s.unfolded.contains(&c.id) {
        s.unfolded.retain(|id| *id != c.id);
        classic::fold(&node);
    }
    if node.open && !shut(s, &node, until) { Ok(Answer::Silent) } else { Ok(Answer::Shown) }
}

/// Closes a pop-up, and says whether it is closed. A page's control may only know how to open its list. Then it is
/// Escape that closes it, as for the person; the browser's window gets that key, and nobody else.
fn shut(s: &Session, node: &Node, until: Moment) -> bool {
    let closed = || read::again(node).is_none_or(|n| !n.open);
    let done = by(node, &[Way::Collapse], until);
    let browser = pages::browser_of(node, &s.windows()).filter(|_| node.control.in_page());
    let Some(browser) = browser else { return done.is_ok() };
    let most = quirks::SHUTS.min(clock::left(until));
    if ears::until(s.pid, most, closed) {
        return true;
    }
    // It would empty a field, or be for what the person is just in. The list stays open then.
    if pages::takes_text(node) || desk::front() == Some(browser) {
        return false;
    }
    // Without the focus it would go to something else. That takes a while: the list may have closed by then, or a dialog
    // have come, which it would close as well.
    let there = pages::focus(s.pid, node, until) == Ok(Answer::Shown);
    closed()
        || there
            && !pages::shows_a_dialog(browser)
            && pages::escape(browser, until)
            && ears::until(s.pid, most, closed)
}

fn pick(s: &mut Session, of: &Control, option: &Control, until: Moment) -> Result<Answer, No> {
    let popup = s.same(of)?;
    let node = s.same(option)?;
    // As the last look had it, which is what was judged.
    if option.of != Some(of.id) || s.nodes.get(&option.id).is_none_or(|n| n.control.of != option.of) {
        return Err(No::Changed);
    }
    if classic::is_option(&node) {
        let own = classic::sort(&popup).is_some_and(|(_, own)| own);
        s.unfolded.retain(|id| *id != of.id);
        return classic::pick(&node, own, until);
    }
    let answer = by(&node, &[Way::Select, Way::Invoke, Way::Default], until)?;
    // Chosen from outside, an option leaves its list open. One the page draws is closed by the page,
    // a moment later: closing it now would open it again.
    if !pages::draws(&node) {
        let _ = by(&popup, &[Way::Collapse], until);
    }
    Ok(answer)
}

#[cfg(test)]
#[path = "../tests/unit/act.rs"]
mod tests;
