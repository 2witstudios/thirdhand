//! Only for the trial. Asks each page of a browser what lies at its middle. To answer, the page has to bring its layout up to date, and then it tells
//! the browser what has changed. Does a page that isn't drawn get a true look by it?
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{AccessibleChildren, AccessibleObjectFromWindow, IAccessible};
use windows::Win32::UI::WindowsAndMessaging::{EnumChildWindows, EnumWindows, OBJID_CLIENT};
use windows::core::{BOOL, Interface};

unsafe extern "system" fn note(h: HWND, into: LPARAM) -> BOOL {
    // SAFETY: the list outlives the call that brings its address here.
    unsafe { (*(into.0 as *mut Vec<HWND>)).push(h) };
    true.into()
}

/// What a page says lies at a point: itself, something in it, or nothing.
fn at(page: &IAccessible, p: (i32, i32)) -> char {
    // SAFETY: an ordinary call on an object of our own; only the kind of the answer is read.
    unsafe {
        match page.accHitTest(p.0, p.1).map(|v| v.Anonymous.Anonymous.vt.0) {
            Ok(3) => 'S',
            Ok(9) => 'c',
            Ok(_) => '0',
            Err(_) => 'x',
        }
    }
}

type Place = (i32, i32, i32, i32);
fn place(of: &IAccessible) -> Option<Place> {
    let (mut x, mut y, mut w, mut t) = (0, 0, 0, 0);
    // SAFETY: what is written into lives here.
    unsafe { of.accLocation(&mut x, &mut y, &mut w, &mut t, &VARIANT::from(0i32)).ok()? };
    Some((x, y, w, t))
}

/// The middles of a few small things in a page, as the browser knows them now, perhaps old.
fn small(page: &IAccessible, whole: Place) -> Vec<(i32, i32)> {
    let (mut found, mut next, mut asked) = (Vec::new(), std::collections::VecDeque::from([page.clone()]), 0);
    while let Some(one) = next.pop_front() {
        asked += 1;
        if asked > 80 || found.len() > 3 {
            break;
        }
        let mut some: [VARIANT; 12] = std::array::from_fn(|_| VARIANT::default());
        let mut n = 0;
        // SAFETY: the list and the number live here, and the list is as long as is said.
        if unsafe { AccessibleChildren(&one, 0, &mut some, &mut n) }.is_err() {
            continue;
        }
        for v in &some[..n as usize] {
            // SAFETY: the kind is looked at before the object is taken.
            let kid = unsafe {
                if v.Anonymous.Anonymous.vt.0 != 9 {
                    continue;
                }
                v.Anonymous.Anonymous.Anonymous.pdispVal.as_ref().and_then(|d| d.cast::<IAccessible>().ok())
            };
            let Some(kid) = kid else { continue };
            if let Some((x, y, w, t)) = place(&kid) {
                let inside =
                    x >= whole.0 && y >= whole.1 && x + w <= whole.0 + whole.2 && y + t <= whole.1 + whole.3;
                if inside && w > 4 && t > 4 && t * 4 < whole.3 {
                    found.push((x + (w / 2).min(12), y + t / 2));
                }
            }
            next.push_back(kid);
        }
    }
    found
}

/// Proof that a page has answered since this began. First a place where nothing is, until the browser holds the whole page for what was hit
/// last: then it says 'S' of every place. Then a small thing: 'S' goes on until the page itself has answered, and with its answer came all it had to tell.
fn sure(page: &IAccessible) -> String {
    let began = std::time::Instant::now();
    let ms = || began.elapsed().as_millis();
    let Some(whole) = place(page) else { return "no place".into() };
    let kids = small(page, whole);
    let Some(first) = kids.first().copied() else { return format!("nothing small in it, {} ms", ms()) };
    let (x, y, w, t) = whole;
    let bare =
        [(x + 2, first.1), (x + w - 24, first.1), (x + w / 2, y + t - 3), (x + 2, y + t - 3), (x + 2, y + 2)];
    let (found, mut turns, mut said) = (ms(), 0, String::new());
    while ms() < 4000 {
        let blank = at(page, bare[turns % bare.len()]);
        std::thread::sleep(std::time::Duration::from_millis(4));
        let kid = at(page, first);
        turns += 1;
        if said.len() < 40 {
            said.extend([blank, kid]);
        }
        if kid != 'S' {
            continue;
        }
        let armed = ms();
        let mut asked = 0;
        while ms() < 8000 {
            asked += 1;
            if at(page, kids[asked % kids.len()]) != 'S' {
                return format!(
                    "PROVEN {whole:?} found {found}, armed {armed} at turn {turns}, answered {} after {asked}, {said}",
                    ms()
                );
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        return format!("NEVER ANSWERED {whole:?} armed {armed} at turn {turns}, {} ms, {said}", ms());
    }
    format!("NEVER ARMED {whole:?} found {found}, small {kids:?}, turns {turns}, {} ms, {said}", ms())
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
                let got =
                    AccessibleObjectFromWindow(*h, OBJID_CLIENT.0 as u32, &IAccessible::IID, &mut found);
                if got.is_err() || found.is_null() {
                    said.push(format!("no page: {got:?}"));
                    continue;
                }
                let page = IAccessible::from_raw(found);
                if std::env::var_os("TRIAL_SURE").is_some() {
                    said.push(sure(&page));
                    continue;
                }
                let place = page.accLocation(&mut x, &mut y, &mut w, &mut t, &VARIANT::from(0i32));
                let hit = page.accHitTest(x + w / 2, y + t / 2);
                said.push(format!("{x},{y} {w}x{t} {} {}", place.is_ok(), hit.is_ok()));
            }
        }
        if std::env::var_os("TRIAL_SURE").is_none() {
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
    }
    if let Some(file) = std::env::var_os("TRIAL_HIT_LOG") {
        let line = format!("{} inner windows, {} ms, {said:?}\n", inner.len(), began.elapsed().as_millis());
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
            .map(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
    }
}
