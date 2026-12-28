//! The ways in which UI Automation tells a control to do something, and what their errors mean.

use std::sync::mpsc::channel;

use engine::hands::{Answer, Moment};
use windows::Win32::Foundation::{E_FAIL, E_NOTIMPL};
use windows::Win32::UI::Accessibility::*;
use windows::core::Error;

use crate::read::Node;
use crate::uia::Element;
use crate::{No, boxes, clock, desk, quirks};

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
    let (element, ways, app) = (node.element.clone(), ways.to_vec(), desk::owner(node.host));
    let before = boxes::how_many(app);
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
    let answer = loop {
        let answer = done.recv_timeout(quirks::UNANNOUNCED.min(clock::left(until)));
        // An app that asks something in a message box answers only once that is closed.
        if answer.is_ok() || clock::left(until).is_zero() || boxes::how_many(app) > before {
            break answer;
        }
    };
    match answer {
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

#[cfg(test)]
#[path = "../tests/unit/ways.rs"]
mod tests;
