//! Reading windows through UI Automation: one cached request per window, turned into the same lines the Mac shows.
//! The one-request read, the timeouts and the order of patterns follow Freefall (see FINDINGS.md); the code is our own.
use std::collections::HashSet;
use std::sync::OnceLock;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{ES_MULTILINE, GWL_STYLE, GetWindowLongW};
use windows::core::{BSTR, Interface};

#[derive(Clone)]
pub struct El(pub IUIAutomationElement);
// All of it lives in the process's one multithreaded apartment.
unsafe impl Send for El {}
unsafe impl Sync for El {}

pub struct Uia { pub api: IUIAutomation, cache: IUIAutomationCacheRequest, one: IUIAutomationCacheRequest }
unsafe impl Send for Uia {}
unsafe impl Sync for Uia {}

/// Stays the same for as long as the control lives.
pub type Key = (Vec<i32>, i32);

#[derive(Clone)]
pub struct Node {
    pub el: El, pub id: Key, pub role: &'static str, pub label: String, pub value: String,
    pub enabled: bool, pub selected: bool, pub secure: bool, pub focused: bool, pub depth: usize, pub hwnd: isize,
    /// Alt+letter, and the shortcut it shows.
    pub key: String, pub shortcut: String,
    pub actionable: bool, pub default: bool, pub dialog: bool, pub open: bool,
}

pub fn is_text(role: &str) -> bool { ["textfield", "textarea", "combobox"].contains(&role) }

const PROPS: &[UIA_PROPERTY_ID] = &[
    UIA_RuntimeIdPropertyId, UIA_ControlTypePropertyId, UIA_NamePropertyId, UIA_HasKeyboardFocusPropertyId, UIA_IsEnabledPropertyId, UIA_HelpTextPropertyId,
    UIA_IsPasswordPropertyId, UIA_NativeWindowHandlePropertyId, UIA_IsOffscreenPropertyId, UIA_ClassNamePropertyId, UIA_AccessKeyPropertyId, UIA_AcceleratorKeyPropertyId,
    UIA_ValueValuePropertyId, UIA_ValueIsReadOnlyPropertyId, UIA_ToggleToggleStatePropertyId, UIA_SelectionItemIsSelectedPropertyId, UIA_ExpandCollapseExpandCollapseStatePropertyId,
    UIA_RangeValueValuePropertyId, UIA_WindowIsModalPropertyId, UIA_LegacyIAccessibleStatePropertyId,
    UIA_IsInvokePatternAvailablePropertyId, UIA_IsTogglePatternAvailablePropertyId, UIA_IsSelectionItemPatternAvailablePropertyId, UIA_IsExpandCollapsePatternAvailablePropertyId,
    UIA_IsValuePatternAvailablePropertyId, UIA_IsTextPatternAvailablePropertyId, UIA_IsRangeValuePatternAvailablePropertyId,
];

pub fn uia() -> &'static Uia {
    static ONE: OnceLock<Uia> = OnceLock::new();
    ONE.get_or_init(|| unsafe {
        // Kept for the whole process: every thread then shares one apartment.
        CoIncrementMTAUsage().expect("COM");
        let api: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).expect("UI Automation");
        if let Ok(a) = api.cast::<IUIAutomation2>() {
            // A hung app must not hold a call for the default 20 seconds.
            let _ = a.SetConnectionTimeout(2000);
            let _ = a.SetTransactionTimeout(4000);
            // Its own idea of helping: setting focus before acting, which would take the foreground.
            let _ = a.SetAutoSetFocus(false);
        }
        let make = |scope| {
            let c = api.CreateCacheRequest().expect("cache request");
            for p in PROPS { let _ = c.AddProperty(*p); }
            let _ = c.SetTreeFilter(&api.ControlViewCondition().expect("control view"));
            let _ = c.SetTreeScope(scope);
            c
        };
        let (cache, one) = (make(TreeScope_Subtree), make(TreeScope_Element));
        Uia { api, cache, one }
    })
}

unsafe fn prop(e: &IUIAutomationElement, id: UIA_PROPERTY_ID) -> VARIANT { unsafe { e.GetCachedPropertyValue(id) }.unwrap_or_default() }
fn yes(e: &IUIAutomationElement, id: UIA_PROPERTY_ID) -> bool { bool::try_from(&unsafe { prop(e, id) }).unwrap_or(false) }
fn int(e: &IUIAutomationElement, id: UIA_PROPERTY_ID) -> i32 { i32::try_from(&unsafe { prop(e, id) }).unwrap_or(0) }
fn str(b: windows::core::Result<BSTR>) -> String { b.map(|b| b.to_string()).unwrap_or_default() }
fn text(e: &IUIAutomationElement, id: UIA_PROPERTY_ID) -> String { BSTR::try_from(&unsafe { prop(e, id) }).map(|b| b.to_string()).unwrap_or_default() }

pub fn runtime_id(e: &IUIAutomationElement) -> Vec<i32> {
    unsafe {
        let Ok(a) = e.GetRuntimeId() else { return vec![] };
        let (lo, hi) = (SafeArrayGetLBound(a, 1).unwrap_or(0), SafeArrayGetUBound(a, 1).unwrap_or(-1));
        let v = (lo..=hi).map(|i| { let mut n = 0i32; let _ = SafeArrayGetElement(a, &i, &raw mut n as _); n }).collect();
        let _ = SafeArrayDestroy(a);
        v
    }
}

pub struct Walk { pub out: Vec<Node>, pub visited: usize, pub limit: usize, seen: HashSet<Vec<i32>> }
impl Walk {
    pub fn new(limit: usize) -> Walk { Walk { out: vec![], visited: 0, limit, seen: HashSet::new() } }

    pub fn window(&mut self, h: isize) {
        let u = uia();
        let at = windows::Win32::Foundation::HWND(h as _);
        unsafe {
            if let Ok(e) = u.api.ElementFromHandleBuildCache(at, &u.cache) { self.walk(&e, true, "", false, 0) }
            // Too much for one request: level by level, until the limit.
            else if let Ok(e) = u.api.ElementFromHandleBuildCache(at, &u.one) { self.walk(&e, false, "", false, 0) }
        }
    }

    fn kids(e: &IUIAutomationElement, whole: bool) -> Vec<IUIAutomationElement> {
        unsafe {
            let all = if whole { e.GetCachedChildren() } else { uia().api.ControlViewCondition().and_then(|c| e.FindAllBuildCache(TreeScope_Children, &c, &uia().one)) };
            all.map(|a| (0..a.Length().unwrap_or(0)).filter_map(|i| a.GetElement(i).ok()).collect()).unwrap_or_default()
        }
    }

    /// `under`: the label of the control this is inside, so its own text isn't repeated.
    #[allow(non_upper_case_globals)]
    fn walk(&mut self, e: &IUIAutomationElement, whole: bool, under: &str, row: bool, depth: usize) {
        if self.visited >= self.limit || depth > 60 { return }
        self.visited += 1;
        let kind = unsafe { e.CachedControlType() }.unwrap_or_default();
        if [UIA_ScrollBarControlTypeId, UIA_TitleBarControlTypeId, UIA_ThumbControlTypeId, UIA_SeparatorControlTypeId, UIA_ToolTipControlTypeId].contains(&kind) { return }
        // A Store app's minimise, maximise and close buttons.
        if str(unsafe { e.CachedClassName() }) == "ApplicationFrameTitleBarWindow" { return }
        let id = runtime_id(e);
        // A dialog is listed both by itself and inside the window it belongs to.
        if !self.seen.insert(id.clone()) { return }
        // What can't be asked is treated as secret.
        let secure = unsafe { e.CachedIsPassword() }.map(|b| b.as_bool()).unwrap_or(true);
        let has = |p| yes(e, p);
        let (invoke, toggle, select, expand) = (has(UIA_IsInvokePatternAvailablePropertyId), has(UIA_IsTogglePatternAvailablePropertyId),
            has(UIA_IsSelectionItemPatternAvailablePropertyId), has(UIA_IsExpandCollapsePatternAvailablePropertyId));
        let writable = has(UIA_IsValuePatternAvailablePropertyId) && !has(UIA_ValueIsReadOnlyPropertyId);
        let hwnd = unsafe { e.CachedNativeWindowHandle() }.map(|h| h.0 as isize).unwrap_or(0);
        let class = str(unsafe { e.CachedClassName() });
        let mut label = str(unsafe { e.CachedName() });
        let mut value = String::new();
        if !secure && has(UIA_IsValuePatternAvailablePropertyId) { value = text(e, UIA_ValueValuePropertyId) }
        let on = |p| if int(e, p) == 1 { "1" } else { "0" }.to_string();
        let mut actionable = true;
        let role = match kind {
            UIA_ButtonControlTypeId => "button",
            UIA_SplitButtonControlTypeId => "menubutton",
            UIA_CheckBoxControlTypeId => { value = on(UIA_ToggleToggleStatePropertyId); "checkbox" }
            UIA_RadioButtonControlTypeId => { value = if has(UIA_SelectionItemIsSelectedPropertyId) { "1" } else { "0" }.into(); "radiobutton" }
            // Classic pop-ups call themselves writable, so go by whether there is a field inside.
            UIA_ComboBoxControlTypeId => if writable && (!expand || Self::kids(e, whole).iter().any(|k| unsafe { k.CachedControlType() } == Ok(UIA_EditControlTypeId))) { "combobox" } else { "popupbutton" },
            UIA_EditControlTypeId if row && !writable => { actionable = false; "text" }
            UIA_EditControlTypeId => {
                let many = value.contains(['\n', '\r']) || class.eq_ignore_ascii_case("edit") && unsafe { GetWindowLongW(crate::sys::hwnd(hwnd), GWL_STYLE) } & ES_MULTILINE != 0;
                if many { "textarea" } else { "textfield" }
            }
            UIA_DocumentControlTypeId if writable || has(UIA_IsTextPatternAvailablePropertyId) && !has(UIA_IsValuePatternAvailablePropertyId) => {
                if !secure && value.is_empty() { value = document(e) }
                "textarea"
            }
            UIA_DocumentControlTypeId => { actionable = false; "webarea" }
            UIA_HyperlinkControlTypeId => "link",
            UIA_ListItemControlTypeId | UIA_TreeItemControlTypeId | UIA_DataItemControlTypeId => "row",
            UIA_TabItemControlTypeId => "tab",
            UIA_MenuItemControlTypeId => "menuitem",
            UIA_SliderControlTypeId => { value = number(e); "slider" }
            UIA_SpinnerControlTypeId => { if value.is_empty() { value = number(e) } "incrementor" }
            UIA_ProgressBarControlTypeId => { value = number(e); actionable = false; "progressindicator" }
            UIA_TextControlTypeId => { actionable = false; if value.is_empty() { value = std::mem::take(&mut label) } "text" }
            UIA_ImageControlTypeId => { actionable = invoke; "image" }
            UIA_WindowControlTypeId => { actionable = false; "window" }
            UIA_MenuControlTypeId | UIA_MenuBarControlTypeId => { actionable = false; "menu" }
            UIA_HeaderItemControlTypeId => { actionable = invoke; "header" }
            _ => { actionable = invoke || toggle; "group" }
        };
        if label.is_empty() && role != "text" { label = str(unsafe { e.CachedHelpText() }) }
        if kind == UIA_TextControlTypeId && !under.is_empty() && under.contains(value.as_str()) { return }
        // Rows scrolled out of sight.
        if role == "row" && has(UIA_IsOffscreenPropertyId) { return }
        let state = int(e, UIA_LegacyIAccessibleStatePropertyId);
        let node = Node {
            el: El(e.clone()), id: (id, kind.0), role, label: label.clone(), value: value.clone(), enabled: unsafe { e.CachedIsEnabled() }.is_ok_and(|b| b.as_bool()),
            selected: role != "radiobutton" && (select && has(UIA_SelectionItemIsSelectedPropertyId) || role == "button" && toggle && int(e, UIA_ToggleToggleStatePropertyId) == 1),
            secure, focused: unsafe { e.CachedHasKeyboardFocus() }.is_ok_and(|b| b.as_bool()), depth, hwnd, key: str(unsafe { e.CachedAccessKey() }), shortcut: str(unsafe { e.CachedAcceleratorKey() }),
            actionable, default: role == "button" && state & 0x100 != 0, dialog: role == "window" && (class == "#32770" || has(UIA_WindowIsModalPropertyId)),
            open: expand && int(e, UIA_ExpandCollapseExpandCollapseStatePropertyId) == 1,
        };
        let open = node.open;
        let shown = actionable || !label.is_empty() || role == "text" && !value.is_empty();
        let at = self.out.len();
        if shown { self.out.push(node) }
        // Nothing inside a password field, a field, or a closed pop-up is read.
        if secure || is_text(role) || role == "popupbutton" && !open { return }
        for k in Self::kids(e, whole) {
            self.walk(&k, whole, if actionable && !label.is_empty() { &label } else { under }, row || role == "row", if shown { depth + 1 } else { depth });
        }
        // A row has no name of its own: use the text inside it.
        if shown && actionable && label.is_empty() && value.is_empty() {
            let inner: Vec<&str> = self.out[at + 1..].iter().map(|n| if n.label.is_empty() { n.value.as_str() } else { n.label.as_str() }).filter(|t| !t.is_empty()).take(4).collect();
            let l = inner.join(" · ");
            self.out[at].label = l;
        }
    }
}

fn number(e: &IUIAutomationElement) -> String {
    let v = f64::try_from(&unsafe { prop(e, UIA_RangeValueValuePropertyId) }).unwrap_or(0.0);
    ((v * 100.0).round() / 100.0).to_string()
}
fn document(e: &IUIAutomationElement) -> String {
    unsafe { str(e.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId).and_then(|p| p.DocumentRange()).and_then(|r| r.GetText(100_000))) }
}
pub fn value_of(e: &IUIAutomationElement) -> Option<String> {
    unsafe { e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).and_then(|p| p.CurrentValue()).ok().map(|b| b.to_string()) }
}
