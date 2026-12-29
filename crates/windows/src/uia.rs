//! UI Automation: one request brings a whole window with everything we ask of its controls.

use std::sync::OnceLock;
use std::sync::mpsc::channel;
use std::time::Duration;

use engine::view::Tick;
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::PtInRect;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoIncrementMTAUsage};
use windows::Win32::System::Ole::{
    SafeArrayDestroy, SafeArrayGetElement, SafeArrayGetLBound, SafeArrayGetUBound,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::core::{BSTR, Interface, Result};

use crate::clock;

/// A control, as the system hands it out. Nothing for one that was read without UI Automation.
#[derive(Clone)]
pub(crate) struct Element(pub(crate) Option<IUIAutomationElement>);
// SAFETY: every thread is in the process's one multithreaded apartment, which `start` keeps open.
unsafe impl Send for Element {}
// SAFETY: as above.
unsafe impl Sync for Element {}

pub(crate) struct Uia {
    pub(crate) api: IUIAutomation,
    /// A control with everything in it.
    pub(crate) whole: IUIAutomationCacheRequest,
    /// The same, without what is out of view.
    near: IUIAutomationCacheRequest,
    /// A row that its list keeps back.
    row: IUIAutomationCacheRequest,
    /// What is right inside a control, and no more.
    pub(crate) first: IUIAutomationCacheRequest,
}
// SAFETY: as for `Element`.
unsafe impl Send for Uia {}
// SAFETY: as for `Element`.
unsafe impl Sync for Uia {}

const ASKED: &[UIA_PROPERTY_ID] = &[
    UIA_RuntimeIdPropertyId,
    UIA_ControlTypePropertyId,
    UIA_NamePropertyId,
    UIA_HasKeyboardFocusPropertyId,
    UIA_IsEnabledPropertyId,
    UIA_HelpTextPropertyId,
    UIA_IsPasswordPropertyId,
    UIA_NativeWindowHandlePropertyId,
    UIA_IsOffscreenPropertyId,
    UIA_ClassNamePropertyId,
    UIA_AcceleratorKeyPropertyId,
    UIA_ValueValuePropertyId,
    UIA_ValueIsReadOnlyPropertyId,
    UIA_ToggleToggleStatePropertyId,
    UIA_SelectionItemIsSelectedPropertyId,
    UIA_ExpandCollapseExpandCollapseStatePropertyId,
    UIA_RangeValueValuePropertyId,
    UIA_WindowIsModalPropertyId,
    UIA_IsInvokePatternAvailablePropertyId,
    UIA_IsTogglePatternAvailablePropertyId,
    UIA_IsSelectionItemPatternAvailablePropertyId,
    UIA_IsExpandCollapsePatternAvailablePropertyId,
    UIA_IsValuePatternAvailablePropertyId,
    UIA_IsTextPatternAvailablePropertyId,
    UIA_IsRangeValuePatternAvailablePropertyId,
    UIA_IsItemContainerPatternAvailablePropertyId,
    UIA_IsVirtualizedItemPatternAvailablePropertyId,
];

/// What can be known of a row that isn't made yet. For each thing it can't say, WPF takes longer.
const OF_A_ROW: &[UIA_PROPERTY_ID] = &[
    UIA_RuntimeIdPropertyId,
    UIA_ControlTypePropertyId,
    UIA_NamePropertyId,
    UIA_IsEnabledPropertyId,
    UIA_IsPasswordPropertyId,
    UIA_IsOffscreenPropertyId,
    UIA_ClassNamePropertyId,
    UIA_SelectionItemIsSelectedPropertyId,
    UIA_IsSelectionItemPatternAvailablePropertyId,
    UIA_IsVirtualizedItemPatternAvailablePropertyId,
];

static UIA: OnceLock<Result<Uia>> = OnceLock::new();

/// UI Automation, if this Windows has it. Every one has.
pub(crate) fn uia() -> Result<&'static Uia> {
    UIA.get_or_init(make).as_ref().map_err(Clone::clone)
}

/// The first window read in a process takes long on a slow machine, whichever it is. The desktop's own is
/// read right away, so that no app's is the first.
pub(crate) fn start() {
    let _ = uia();
    drop(std::thread::spawn(|| window(crate::desk::shell(), true).is_ok()));
}

fn make() -> Result<Uia> {
    // SAFETY: ordinary calls. The apartment made first stays open for the whole process.
    unsafe {
        CoIncrementMTAUsage()?;
        let api: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        if let Ok(a) = api.cast::<IUIAutomation2>() {
            // An app that hangs must not hold a call for the 20 seconds it otherwise takes.
            a.SetConnectionTimeout(1000)?;
            a.SetTransactionTimeout(1300)?;
            // Its own idea of helping: the focus before each action, and with it the front.
            a.SetAutoSetFocus(false)?;
        }
        let all = api.ControlViewCondition()?;
        let shown = api.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &false.into())?;
        let shown = api.CreateAndCondition(&all, &shown)?;
        let request = |filter: &IUIAutomationCondition, scope, asked: &[UIA_PROPERTY_ID]| {
            let request = api.CreateCacheRequest()?;
            for p in asked {
                request.AddProperty(*p)?;
            }
            request.SetTreeFilter(filter)?;
            request.SetTreeScope(scope)?;
            Ok::<_, windows::core::Error>(request)
        };
        let (whole, near) =
            (request(&all, TreeScope_Subtree, ASKED)?, request(&shown, TreeScope_Subtree, ASKED)?);
        let row = request(&all, TreeScope_Element, OF_A_ROW)?;
        let first = request(&all, TreeScope_Children, &[UIA_RuntimeIdPropertyId])?;
        Ok(Uia { api, whole, near, row, first })
    }
}

/// What of an app is seen: all there is, or what it means to be told, as a look reads it.
#[derive(Clone, Copy, PartialEq)]
enum View {
    All,
    #[cfg_attr(not(test), expect(dead_code, reason = "what it must not be, for the test"))]
    Told,
}

/// Where the window of a page is looked for. A browser doesn't mean it to be told.
const LIES_IN: View = View::All;

/// The first window on the way up, or 0 if there is none, one can't be asked or it takes a second.
fn nearest<T>(from: T, up: impl Fn(&T) -> Option<T>, window: impl Fn(&T) -> Option<isize>) -> isize {
    let end = clock::now() + Duration::from_secs(1);
    let around = std::iter::successors(Some(from), up).take_while(|_| clock::now() < end);
    around.map_while(|e| window(&e)).find(|w| *w != 0).unwrap_or(0)
}

impl From<IUIAutomationElement> for Element {
    fn from(e: IUIAutomationElement) -> Element {
        Element(Some(e))
    }
}

impl Element {
    /// Asks the system's own. One that was read without it is as one that is gone.
    pub(crate) fn ask<T>(&self, what: impl FnOnce(&IUIAutomationElement) -> Result<T>) -> Result<T> {
        what(self.0.as_ref().ok_or(windows::core::HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32))?)
    }

    fn get(&self, id: UIA_PROPERTY_ID) -> VARIANT {
        // SAFETY: reads what was brought already.
        self.ask(|e| unsafe { e.GetCachedPropertyValue(id) }).unwrap_or_default()
    }

    pub(crate) fn yes(&self, id: UIA_PROPERTY_ID) -> bool {
        bool::try_from(&self.get(id)).unwrap_or(false)
    }

    pub(crate) fn int(&self, id: UIA_PROPERTY_ID) -> i32 {
        i32::try_from(&self.get(id)).unwrap_or(0)
    }

    pub(crate) fn number(&self, id: UIA_PROPERTY_ID) -> f64 {
        f64::try_from(&self.get(id)).unwrap_or(0.0)
    }

    pub(crate) fn text(&self, id: UIA_PROPERTY_ID) -> String {
        BSTR::try_from(&self.get(id)).map(|b| b.to_string()).unwrap_or_default()
    }

    /// The whole text of what has no value but a text.
    pub(crate) fn document(&self) -> String {
        let Some(text) = self.can::<IUIAutomationTextPattern>(UIA_TextPatternId) else {
            return String::new();
        };
        // SAFETY: ordinary calls.
        unsafe { text.DocumentRange().and_then(|all| all.GetText(100_000)) }
            .map(|t| t.to_string())
            .unwrap_or_default()
    }

    /// Whether a box or a radio button is on. Nothing if it doesn't say: taken for off, it would be pressed the wrong way.
    /// The other ways to ask give what Windows holds for usual then.
    pub(crate) fn tick(&self, radio: bool) -> Option<Tick> {
        // SAFETY: reads what was brought already.
        let said = |id| self.ask(|e| unsafe { e.GetCachedPropertyValueEx(id, true) }).ok();
        if radio {
            let on = bool::try_from(&said(UIA_SelectionItemIsSelectedPropertyId)?).ok()?;
            return Some(if on { Tick::On } else { Tick::Off });
        }
        Some(match i32::try_from(&said(UIA_ToggleToggleStatePropertyId)?).ok()? {
            0 => Tick::Off,
            1 => Tick::On,
            _ => Tick::Mixed,
        })
    }

    /// A password field says so. One that can't be asked counts as one.
    pub(crate) fn secure(&self) -> bool {
        bool::try_from(&self.get(UIA_IsPasswordPropertyId)).unwrap_or(true)
    }

    /// Its own window, 0 if it is drawn in another's.
    pub(crate) fn window(&self) -> isize {
        // SAFETY: reads what was brought already.
        self.ask(|e| unsafe { e.CachedNativeWindowHandle() }).map_or(0, |h| h.0 as isize)
    }

    /// The nearest window that it lies in, as it says itself now, or 0. A browser leaves the one that a page is drawn in out of
    /// what a look reads, so it is asked for by going up in all there is.
    pub(crate) fn window_around(&self) -> isize {
        // SAFETY: ordinary calls.
        let found = self.ask(|e| unsafe {
            let api = &uia()?.api;
            let up = match LIES_IN {
                View::All => api.RawViewWalker()?,
                View::Told => api.ControlViewWalker()?,
            };
            let window = |e: &IUIAutomationElement| Some(e.CurrentNativeWindowHandle().ok()?.0 as isize);
            Ok(nearest(e.clone(), |e| up.GetParentElement(e).ok(), window))
        });
        found.unwrap_or(0)
    }

    pub(crate) fn kids(&self) -> Vec<Element> {
        // SAFETY: reads what was brought already.
        unsafe {
            let Ok(all) = self.ask(|e| e.GetCachedChildren()) else { return Vec::new() };
            (0..all.Length().unwrap_or(0)).filter_map(|i| all.GetElement(i).ok()).map(Element::from).collect()
        }
    }

    /// The system's number for it, which it keeps for as long as it lives.
    pub(crate) fn number_in_system(&self) -> Vec<i32> {
        // SAFETY: the array is ours to read and to destroy, and only read within its bounds.
        unsafe {
            let Ok(a) = self.ask(|e| e.GetRuntimeId()) else { return Vec::new() };
            let bounds = (SafeArrayGetLBound(a, 1).unwrap_or(0), SafeArrayGetUBound(a, 1).unwrap_or(-1));
            let one = |i: i32| {
                let mut n = 0i32;
                let _ = SafeArrayGetElement(a, &i, (&raw mut n).cast());
                n
            };
            let all = (bounds.0..=bounds.1).map(one).collect();
            let _ = SafeArrayDestroy(a);
            all
        }
    }

    /// Whether it stands on a tab itself, as the button does that closes one. What some apps show under a tab is said to be
    /// inside it as well, but lies elsewhere.
    pub(crate) fn on_a_tab(&self) -> bool {
        // SAFETY: ordinary calls, and rectangles that live here.
        let on = |e: &IUIAutomationElement| unsafe {
            let walker = uia()?.api.ControlViewWalker()?;
            let (mut up, own) = (e.clone(), e.CurrentBoundingRectangle()?);
            for _ in 0..3 {
                up = walker.GetParentElement(&up)?;
                if up.CurrentControlType()? == UIA_TabItemControlTypeId {
                    let middle = POINT { x: (own.left + own.right) / 2, y: (own.top + own.bottom) / 2 };
                    return Ok(PtInRect(&up.CurrentBoundingRectangle()?, middle).as_bool());
                }
            }
            Ok(false)
        };
        self.ask(on).unwrap_or(false)
    }

    /// What it lies in.
    pub(crate) fn around(&self) -> Option<Element> {
        // SAFETY: ordinary calls.
        self.ask(|e| unsafe { uia()?.api.ControlViewWalker()?.GetParentElement(e) }).ok().map(Element::from)
    }

    /// The same control as it is now, or nothing if it is gone.
    pub(crate) fn again(&self) -> Result<Element> {
        // SAFETY: an ordinary call.
        self.ask(|e| unsafe { e.BuildUpdatedCache(&uia()?.whole) }).map(Element::from)
    }

    /// The same row, with what one that isn't made yet can say.
    pub(crate) fn as_a_row(&self) -> Result<Element> {
        // SAFETY: an ordinary call.
        self.ask(|e| unsafe { e.BuildUpdatedCache(&uia()?.row) }).map(Element::from)
    }

    /// Whether its list keeps it back: named, but not made yet.
    pub(crate) fn unmade(&self) -> bool {
        self.yes(UIA_IsVirtualizedItemPatternAvailablePropertyId)
    }

    /// Has an item that its list keeps back made for real, which also scrolls to it.
    pub(crate) fn realize(&self) {
        if let Some(held) = self.can::<IUIAutomationVirtualizedItemPattern>(UIA_VirtualizedItemPatternId) {
            // SAFETY: an ordinary call.
            let _ = unsafe { held.Realize() };
        }
    }

    /// The lists it says are its own, as a page does with `aria-controls`, by their numbers and sort.
    pub(crate) fn lists(&self) -> Vec<(Vec<i32>, i32)> {
        // SAFETY: ordinary calls, within the array's bounds.
        unsafe {
            let Ok(all) = self.ask(|e| e.CurrentControllerFor()) else { return Vec::new() };
            let each = (0..all.Length().unwrap_or(0)).filter_map(|i| all.GetElement(i).ok());
            let lists = each.filter(|e| e.CurrentControlType() == Ok(UIA_ListControlTypeId));
            lists.map(|e| (Element::from(e).number_in_system(), UIA_ListControlTypeId.0)).collect()
        }
    }

    /// Something it can do, if it can.
    pub(crate) fn can<T: Interface>(&self, pattern: UIA_PATTERN_ID) -> Option<T> {
        // SAFETY: an ordinary call; the type is checked by the interface's own query.
        self.ask(|e| unsafe { e.GetCurrentPatternAs::<T>(pattern) }).ok()
    }

    /// Brings a row into view, where it can be clicked.
    pub(crate) fn scrolled_to(&self) -> bool {
        let scroll = self.can::<IUIAutomationScrollItemPattern>(UIA_ScrollItemPatternId);
        // SAFETY: an ordinary call.
        scroll.is_some_and(|s| unsafe { s.ScrollIntoView() }.is_ok())
    }
}

/// A window with everything in it, or with what is in view.
pub(crate) fn window(handle: isize, near: bool) -> Result<Element> {
    let uia = uia()?;
    let request = if near { &uia.near } else { &uia.whole };
    // SAFETY: an ordinary call; a window that is gone gives an error.
    unsafe { uia.api.ElementFromHandleBuildCache(crate::desk::at(handle), request) }.map(Element::from)
}

/// Whether UI Automation has an answer about a window within this time.
pub(crate) fn answers(handle: isize, most: Duration) -> bool {
    let (tell, said) = channel();
    std::thread::spawn(move || {
        // SAFETY: an ordinary call; a window that is gone gives an error.
        let one = |u: &Uia| unsafe { u.api.ElementFromHandleBuildCache(crate::desk::at(handle), &u.row) };
        let _ = tell.send(uia().and_then(one).is_ok());
    });
    said.recv_timeout(most).unwrap_or(false)
}

/// What has the keyboard, as Windows itself says.
pub(crate) struct Cursor {
    pub(crate) number: Vec<i32>,
    /// Whether it is a web page or something in one.
    pub(crate) in_page: bool,
}

/// Nothing if it can't be told.
pub(crate) fn cursor() -> Option<Cursor> {
    let uia = uia().ok()?;
    // SAFETY: ordinary calls.
    let (at, up) = unsafe { (uia.api.GetFocusedElement().ok()?, uia.api.ControlViewWalker().ok()?) };
    // SAFETY: as above. The desktop has nothing around it.
    let around = std::iter::successors(Some(at.clone()), |e| unsafe { up.GetParentElement(e) }.ok());
    // SAFETY: as above.
    let page = |e: IUIAutomationElement| unsafe { e.CurrentControlType() } == Ok(UIA_DocumentControlTypeId);
    Some(Cursor { in_page: around.take(200).any(page), number: Element::from(at).number_in_system() })
}

/// What a program calls the control at this place, for itself. That is no text on the screen, so it isn't translated.
pub(crate) fn id_at((x, y): (i32, i32)) -> Option<String> {
    // SAFETY: ordinary calls.
    unsafe { uia().ok()?.api.ElementFromPoint(POINT { x, y }).ok()?.CurrentAutomationId() }
        .ok()
        .map(|id| id.to_string())
        .filter(|id| !id.is_empty())
}

/// The control with the keyboard, whichever app it is in, without what is in it: that can be a whole page.
pub(crate) fn focused() -> Option<Element> {
    let uia = uia().ok()?;
    // SAFETY: an ordinary call.
    unsafe { uia.api.GetFocusedElementBuildCache(&uia.row) }.ok().map(Element::from)
}

pub(crate) fn focused_whole() -> Option<Element> {
    let uia = uia().ok()?;
    // SAFETY: an ordinary call.
    unsafe { uia.api.GetFocusedElementBuildCache(&uia.whole) }.ok().map(Element::from)
}

#[cfg(test)]
#[path = "../tests/unit/uia.rs"]
mod tests;
