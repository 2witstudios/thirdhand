//! What a screen reader is told about the question. It can read everything and answer nothing.
// The names are the system's.
#![allow(non_upper_case_globals)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use windows::Win32::Foundation::*;
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::*;
use windows::core::{BSTR, Error, HRESULT, IUnknown, IUnknownImpl, Interface, Result, implement};

/// What UI Automation says when something can't be done now.
const NOT_THIS_WAY: HRESULT = HRESULT(0x8013_1509_u32 as i32);
const NOWHERE: usize = usize::MAX;

/// The question as other programs may know it. They ask on threads of their own.
pub(super) struct Shown {
    window: isize,
    name: String,
    buttons: Vec<(RECT, &'static str)>,
    on: AtomicUsize,
}

/// Nothing, which isn't an error.
fn none<T>() -> Result<T> {
    Err(Error::empty())
}

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IRawElementProviderFragmentRoot,
    IWindowProvider
)]
struct Root(Arc<Shown>);

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IInvokeProvider)]
struct Button(Arc<Shown>, usize);

fn button(shown: &Arc<Shown>, n: usize) -> Result<IRawElementProviderFragment> {
    if n < shown.buttons.len() { Ok(Button(Arc::clone(shown), n).into()) } else { none() }
}

impl Shown {
    pub(super) fn new(window: HWND, name: &str, buttons: Vec<(RECT, &'static str)>) -> Arc<Shown> {
        let (window, name) = (window.0 as isize, name.to_owned());
        Arc::new(Shown { window, name, buttons, on: AtomicUsize::new(NOWHERE) })
    }

    fn root(self: &Arc<Self>) -> IRawElementProviderSimple {
        Root(Arc::clone(self)).into()
    }

    /// The answer to a program that wants to read this window.
    pub(super) fn give(self: &Arc<Self>, window: HWND, w: WPARAM, l: LPARAM) -> LRESULT {
        // SAFETY: the arguments of the message, as they came.
        unsafe { UiaReturnRawElementProvider(window, w, l, &self.root()) }
    }

    /// Says something wherever the focus is. Narrator reads the first; NVDA leaves that out for an app
    /// that isn't in front, and reads the window at the second.
    pub(super) fn say(self: &Arc<Self>, text: &str, new: bool) {
        let (kind, how) = (NotificationKind_Other, NotificationProcessing_ImportantAll);
        // SAFETY: the texts live until the call is over.
        unsafe {
            let _ = UiaRaiseNotificationEvent(
                &self.root(),
                kind,
                how,
                &BSTR::from(text),
                &BSTR::from("question"),
            );
            if new {
                let _ = UiaRaiseAutomationEvent(&self.root(), UIA_SystemAlertEventId);
            }
        }
    }

    /// The focus is on this button, or no longer here.
    pub(super) fn focus(self: &Arc<Self>, on: Option<usize>) {
        self.on.store(on.unwrap_or(NOWHERE), Ordering::SeqCst);
        if let Some(n) = on.filter(|n| *n < self.buttons.len()) {
            let to: IRawElementProviderSimple = Button(Arc::clone(self), n).into();
            // SAFETY: an ordinary call.
            let _ = unsafe { UiaRaiseAutomationEvent(&to, UIA_AutomationFocusChangedEventId) };
        }
    }
}

impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, pattern: UIA_PATTERN_ID) -> Result<IUnknown> {
        if pattern == UIA_WindowPatternId { self.to_interface::<IWindowProvider>().cast() } else { none() }
    }
    fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
        Ok(match property {
            UIA_ControlTypePropertyId => UIA_WindowControlTypeId.0.into(),
            UIA_NamePropertyId => BSTR::from(self.0.name.as_str()).into(),
            UIA_IsDialogPropertyId | UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => {
                true.into()
            }
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        // SAFETY: takes a handle.
        unsafe { UiaHostProviderFromHwnd(HWND(self.0.window as _)) }
    }
}

impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        match to {
            NavigateDirection_FirstChild => button(&self.0, 0),
            NavigateDirection_LastChild => button(&self.0, self.0.buttons.len().wrapping_sub(1)),
            // The system knows what is around a window.
            _ => none(),
        }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        none()
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        Ok(UiaRect::default())
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        none()
    }
    /// Only the person moves the focus: a program could put it on another answer as they press.
    fn SetFocus(&self) -> Result<()> {
        Err(NOT_THIS_WAY.into())
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(self.to_interface())
    }
}

impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let inside =
            |r: &RECT| x >= r.left.into() && x < r.right.into() && y >= r.top.into() && y < r.bottom.into();
        button(&self.0, self.0.buttons.iter().position(|(r, _)| inside(r)).unwrap_or(NOWHERE))
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        button(&self.0, self.0.on.load(Ordering::SeqCst))
    }
}

/// A window that appears by itself has to have these to be heard. None of them does anything.
impl IWindowProvider_Impl for Root_Impl {
    fn SetVisualState(&self, _: WindowVisualState) -> Result<()> {
        Err(NOT_THIS_WAY.into())
    }
    fn Close(&self) -> Result<()> {
        Err(NOT_THIS_WAY.into())
    }
    fn WaitForInputIdle(&self, _: i32) -> Result<windows::core::BOOL> {
        Ok(true.into())
    }
    fn CanMaximize(&self) -> Result<windows::core::BOOL> {
        Ok(false.into())
    }
    fn CanMinimize(&self) -> Result<windows::core::BOOL> {
        Ok(false.into())
    }
    fn IsModal(&self) -> Result<windows::core::BOOL> {
        Ok(false.into())
    }
    fn WindowVisualState(&self) -> Result<WindowVisualState> {
        Ok(WindowVisualState_Normal)
    }
    fn WindowInteractionState(&self) -> Result<WindowInteractionState> {
        Ok(WindowInteractionState_ReadyForUserInteraction)
    }
    fn IsTopmost(&self) -> Result<windows::core::BOOL> {
        Ok(true.into())
    }
}

impl IRawElementProviderSimple_Impl for Button_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, pattern: UIA_PATTERN_ID) -> Result<IUnknown> {
        if pattern == UIA_InvokePatternId { self.to_interface::<IInvokeProvider>().cast() } else { none() }
    }
    fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
        Ok(match property {
            UIA_ControlTypePropertyId => UIA_ButtonControlTypeId.0.into(),
            UIA_NamePropertyId => BSTR::from(self.0.buttons[self.1].1).into(),
            UIA_HasKeyboardFocusPropertyId => (self.0.on.load(Ordering::SeqCst) == self.1).into(),
            UIA_IsKeyboardFocusablePropertyId
            | UIA_IsEnabledPropertyId
            | UIA_IsControlElementPropertyId
            | UIA_IsContentElementPropertyId => true.into(),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        none()
    }
}

impl IRawElementProviderFragment_Impl for Button_Impl {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        match to {
            NavigateDirection_Parent => Ok(Root(Arc::clone(&self.0)).into()),
            NavigateDirection_NextSibling => button(&self.0, self.1 + 1),
            NavigateDirection_PreviousSibling => button(&self.0, self.1.wrapping_sub(1)),
            _ => none(),
        }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        // SAFETY: a new array of two numbers, filled here and given away.
        unsafe {
            let id = SafeArrayCreateVector(VT_I4, 0, 2);
            if id.is_null() {
                return Err(E_OUTOFMEMORY.into());
            }
            for (at, part) in [(0, UiaAppendRuntimeId as i32), (1, self.1 as i32 + 1)] {
                SafeArrayPutElement(id, &raw const at, (&raw const part).cast())?;
            }
            Ok(id)
        }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        let r = self.0.buttons[self.1].0;
        let (width, height) = ((r.right - r.left).into(), (r.bottom - r.top).into());
        Ok(UiaRect { left: r.left.into(), top: r.top.into(), width, height })
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        none()
    }
    /// As for the window.
    fn SetFocus(&self) -> Result<()> {
        Err(NOT_THIS_WAY.into())
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Root(Arc::clone(&self.0)).into())
    }
}

impl IInvokeProvider_Impl for Button_Impl {
    /// Nothing says which program calls this, so it can't be told from the person.
    fn Invoke(&self) -> Result<()> {
        self.0.say("Not answered. Only a key counts here: press Space.", false);
        Err(NOT_THIS_WAY.into())
    }
}
