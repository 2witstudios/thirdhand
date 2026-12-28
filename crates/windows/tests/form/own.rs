//! A button that speaks UI Automation itself, as those of newer toolkits do. When it is invoked, its app
//! does what it is there for, and only then is the call answered: by then the button is gone. The one called
//! "Hollow" is a menu, which stays, and never shows anything.

use windows::Win32::Foundation::{E_NOTIMPL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BSTR, Error, HRESULT, IUnknown, IUnknownImpl, Interface, PCWSTR, implement, w};

pub(crate) const CLASS: PCWSTR = w!("Own button");

pub(crate) fn register() {
    let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: CLASS, ..Default::default() };
    // SAFETY: the class and its name live as long as the program.
    unsafe { RegisterClassW(&class) };
}

unsafe extern "system" fn proc(h: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_GETOBJECT && l.0 as i32 == UiaRootObjectId {
        let button: IRawElementProviderSimple = Button(h).into();
        // SAFETY: the message's own numbers, and an object that counts who holds it.
        return unsafe { UiaReturnRawElementProvider(h, w, l, &button) };
    }
    // SAFETY: passed on as it came.
    unsafe { DefWindowProcW(h, message, w, l) }
}

#[implement(IRawElementProviderSimple, IInvokeProvider)]
struct Button(HWND);

impl Button {
    fn name(&self) -> BSTR {
        let mut name = [0; 40];
        // SAFETY: the buffer is passed with its length.
        let n = unsafe { GetWindowTextW(self.0, &mut name) }.max(0) as usize;
        BSTR::from_wide(&name[..n])
    }
    fn is_menu(&self) -> bool {
        self.name() == "Hollow"
    }
}

impl IRawElementProviderSimple_Impl for Button_Impl {
    fn ProviderOptions(&self) -> windows::core::Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading)
    }
    fn GetPatternProvider(&self, pattern: UIA_PATTERN_ID) -> windows::core::Result<IUnknown> {
        if pattern == UIA_InvokePatternId { self.to_interface::<IInvokeProvider>().cast() } else { none() }
    }
    fn GetPropertyValue(&self, what: UIA_PROPERTY_ID) -> windows::core::Result<VARIANT> {
        Ok(if what == UIA_ControlTypePropertyId {
            VARIANT::from(if self.is_menu() { UIA_MenuItemControlTypeId } else { UIA_ButtonControlTypeId }.0)
        } else if what == UIA_NamePropertyId {
            VARIANT::from(self.name())
        } else if [UIA_IsControlElementPropertyId, UIA_IsContentElementPropertyId].contains(&what) {
            VARIANT::from(true)
        } else {
            VARIANT::default()
        })
    }
    fn HostRawElementProvider(&self) -> windows::core::Result<IRawElementProviderSimple> {
        // SAFETY: takes a handle.
        unsafe { UiaHostProviderFromHwnd(self.0) }
    }
}

impl IInvokeProvider_Impl for Button_Impl {
    fn Invoke(&self) -> windows::core::Result<()> {
        // SAFETY: handles of ours and numbers.
        unsafe {
            let window = GetParent(self.0).map_err(|_| Error::from(E_NOTIMPL))?;
            SendMessageW(window, WM_COMMAND, Some(WPARAM(GetDlgCtrlID(self.0) as usize)), None);
        }
        if self.is_menu() {
            return Ok(());
        }
        Err(Error::from(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32)))
    }
}

/// No object, and no error either.
fn none<T>() -> windows::core::Result<T> {
    Err(Error::empty())
}
