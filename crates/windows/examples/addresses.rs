//! Writes down every page UI Automation shows in browser windows, each time something about them changes:
//! the address, and the buttons under it. Each look is one request, as the hands read a window.
#![allow(clippy::unwrap_used)]

use std::time::{Duration, Instant, SystemTime};

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoIncrementMTAUsage};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, IsWindowVisible};
use windows::core::{BSTR, Interface, w};

fn text(e: &IUIAutomationElement, id: UIA_PROPERTY_ID) -> String {
    // SAFETY: reads what was brought already.
    let value = unsafe { e.GetCachedPropertyValue(id) }.unwrap_or_default();
    BSTR::try_from(&value).map(|b| b.to_string().replace("u:p@", "(name and password)")).unwrap_or_default()
}

fn walk(e: &IUIAutomationElement, depth: usize, out: &mut Vec<String>) {
    // SAFETY: reads what was brought already.
    let sort = unsafe { e.CachedControlType() }.unwrap_or_default();
    let (name, value) = (text(e, UIA_NamePropertyId), text(e, UIA_ValueValuePropertyId));
    let shown = sort == UIA_DocumentControlTypeId || name.starts_with("in ") && sort == UIA_ButtonControlTypeId;
    if sort == UIA_DocumentControlTypeId {
        let old = text(e, UIA_LegacyIAccessibleValuePropertyId);
        let same = if old == value { String::new() } else { format!(" (legacy {old:?})") };
        out.push(format!("{}DOCUMENT {name:?} = {value:?}{same}", "  ".repeat(depth)));
    } else if shown {
        out.push(format!("{}button {name:?}", "  ".repeat(depth)));
    } else if sort == UIA_EditControlTypeId && depth == 0 {
        out.push(format!("address bar = {value:?}"));
    }
    // SAFETY: reads what was brought already.
    unsafe {
        let Ok(kids) = e.GetCachedChildren() else { return };
        for i in 0..kids.Length().unwrap_or(0) {
            if let Ok(kid) = kids.GetElement(i) {
                walk(&kid, depth + usize::from(shown), out);
            }
        }
    }
}

fn main() {
    let seconds = std::env::args().nth(1).unwrap().parse().unwrap();
    // SAFETY: ordinary calls.
    let (api, request) = unsafe {
        CoIncrementMTAUsage().unwrap();
        let api: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).unwrap();
        let request = api.CreateCacheRequest().unwrap();
        for p in [UIA_NamePropertyId, UIA_ControlTypePropertyId, UIA_ValueValuePropertyId, UIA_LegacyIAccessibleValuePropertyId] {
            request.AddProperty(p).unwrap();
        }
        request.SetTreeScope(TreeScope_Subtree).unwrap();
        (api.cast::<IUIAutomation>().unwrap(), request)
    };
    let (end, mut was, mut looks) = (Instant::now() + Duration::from_secs(seconds), Vec::new(), 0);
    while Instant::now() < end {
        let mut now = Vec::new();
        let mut window: Option<HWND> = None;
        // SAFETY: ordinary calls; the names outlive them.
        unsafe {
            while let Ok(next) = FindWindowExW(None, window, w!("Chrome_WidgetWin_1"), None) {
                window = Some(next);
                if IsWindowVisible(next).as_bool() {
                    match api.ElementFromHandleBuildCache(next, &request) {
                        Ok(e) => walk(&e, 0, &mut now),
                        Err(why) => now.push(format!("not read: {why}")),
                    }
                }
            }
        }
        looks += 1;
        if now != was {
            let at = SystemTime::UNIX_EPOCH.elapsed().unwrap().as_millis();
            println!("{at} UIA\n    {}", now.join("\n    "));
            was = now;
        }
        std::thread::park_timeout(Duration::from_millis(10));
    }
    println!("{looks} looks in {seconds} s");
}
