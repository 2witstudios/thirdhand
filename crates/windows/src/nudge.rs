//! Only for the trial. Asks each page of a browser what lies at its middle. To answer, the page has to bring its layout up to date, and then it tells
//! the browser what has changed. Does a page that isn't drawn get a true look by it?
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{AccessibleObjectFromWindow, IAccessible};
use windows::Win32::UI::WindowsAndMessaging::{EnumChildWindows, EnumWindows, OBJID_CLIENT};
use windows::core::{BOOL, Interface};

unsafe extern "system" fn note(h: HWND, into: LPARAM) -> BOOL {
    // SAFETY: the list outlives the call that brings its address here.
    unsafe { (*(into.0 as *mut Vec<HWND>)).push(h) };
    true.into()
}

pub(crate) fn all(pid: u32) {
    let Some(times) = std::env::var("TRIAL_HIT").ok().and_then(|t| t.parse::<u32>().ok()) else { return };
    let began = std::time::Instant::now();
    let (mut tops, mut inner) = (Vec::<HWND>::new(), Vec::<HWND>::new());
    // SAFETY: the lists live until these calls are over.
    unsafe {
        let _ = EnumWindows(Some(note), LPARAM(&raw mut tops as isize));
        for top in tops.into_iter().filter(|t| crate::desk::owner(t.0 as isize) == pid) {
            let _ = EnumChildWindows(Some(top), Some(note), LPARAM(&raw mut inner as isize));
        }
    }
    inner.retain(|h| crate::desk::class(h.0 as isize) == "Chrome_RenderWidgetHostHWND");
    let mut said = Vec::new();
    for _ in 0..times {
        for h in &inner {
            let mut found = std::ptr::null_mut();
            let (mut x, mut y, mut w, mut t) = (0, 0, 0, 0);
            // SAFETY: ordinary calls on an object of our own; what is written into lives here.
            unsafe {
                let got = AccessibleObjectFromWindow(*h, OBJID_CLIENT.0 as u32, &IAccessible::IID, &mut found);
                if got.is_err() || found.is_null() {
                    said.push(format!("no page: {got:?}"));
                    continue;
                }
                let page = IAccessible::from_raw(found);
                let place = page.accLocation(&mut x, &mut y, &mut w, &mut t, &VARIANT::from(0i32));
                let hit = page.accHitTest(x + w / 2, y + t / 2);
                said.push(format!("{x},{y} {w}x{t} {} {}", place.is_ok(), hit.is_ok()));
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
    if let Some(file) = std::env::var_os("TRIAL_HIT_LOG") {
        let line = format!("{} inner windows, {} ms, {said:?}\n", inner.len(), began.elapsed().as_millis());
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(file).map(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
    }
}
