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

fn epoch() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |t| t.as_secs_f64())
}

/// The things in one of a page's, as the browser knows them now.
fn inside(one: &IAccessible) -> Vec<IAccessible> {
    let mut some: [VARIANT; 12] = std::array::from_fn(|_| VARIANT::default());
    let mut n = 0;
    // SAFETY: the list and the number live here, and the list is as long as is said.
    if unsafe { AccessibleChildren(one, 0, &mut some, &mut n) }.is_err() {
        return Vec::new();
    }
    let kid = |v: &VARIANT| {
        // SAFETY: the kind is looked at before the object is taken.
        unsafe {
            let v = &v.Anonymous.Anonymous;
            (v.vt.0 == 9).then(|| v.Anonymous.pdispVal.as_ref()?.cast::<IAccessible>().ok()).flatten()
        }
    };
    some[..n as usize].iter().filter_map(kid).collect()
}

fn document(one: &IAccessible) -> bool {
    // SAFETY: an ordinary call; the number is only read if it is one.
    unsafe {
        one.get_accRole(&VARIANT::from(0i32)).is_ok_and(|v| {
            let v = &v.Anonymous.Anonymous;
            v.vt.0 == 3 && v.Anonymous.lVal == 15
        })
    }
}

/// The points in a few small things of a page, and the pages in frames of it.
fn small(page: &IAccessible, whole: Place) -> (Vec<(i32, i32)>, Vec<IAccessible>) {
    let (mut found, mut frames, mut asked) = (Vec::new(), Vec::new(), 0);
    let mut next = std::collections::VecDeque::from(inside(page));
    while let Some(one) = next.pop_front() {
        asked += 1;
        if asked > 80 {
            break;
        }
        if document(&one) {
            frames.push(one);
            continue;
        }
        if let Some((x, y, w, t)) = place(&one) {
            let within =
                x >= whole.0 && y >= whole.1 && x + w <= whole.0 + whole.2 && y + t <= whole.1 + whole.3;
            if found.len() < 4 && within && w > 4 && t > 4 && t * 4 < whole.3 {
                found.push((x + (w / 2).min(12), y + t / 2));
            }
        }
        next.extend(inside(&one));
    }
    (found, frames)
}

/// Set when a look gave up: some of what it asked can still be answered.
static LEFT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Proof that a page, or one in a frame of it, has answered since this began. First a place where nothing is, until the browser holds the whole page for
/// what was hit last: then it says 'S' of every place. Then a small thing in the one asked about: 'S' goes on until that one itself has answered.
/// `again` gives the small things as they are known by then: one can have moved or gone.
fn sure(
    page: &IAccessible,
    whole: Place,
    first: (i32, i32),
    again: &dyn Fn() -> Vec<(i32, i32)>,
) -> (bool, String) {
    let began = std::time::Instant::now();
    let ms = || began.elapsed().as_millis();
    let gives_up = std::env::var("TRIAL_GIVES_UP").ok().and_then(|t| t.parse().ok()).unwrap_or(6000);
    let mut kids = again();
    if kids.is_empty() {
        return (false, "NOTHING SMALL".into());
    }
    if std::env::var_os("TRIAL_NOARM").is_some() {
        let mut asked = 0;
        while at(page, kids[asked % kids.len()]) == 'S' && ms() < gives_up {
            asked += 1;
        }
        return (true, format!("PROVEN without its first half, {} ms, at={:.4}", ms(), epoch()));
    }
    let (x, y, w, t) = whole;
    let bare =
        [(x + 2, first.1), (x + w - 24, first.1), (x + w / 2, y + t - 3), (x + 2, y + t - 3), (x + 2, y + 2)];
    let (mut turns, mut said, mut anew, mut seen) = (0, String::new(), 0, 0);
    let needs = if LEFT.load(std::sync::atomic::Ordering::SeqCst) { 2 } else { 1 };
    let (mut armed, mut looked) = (None, 0);
    while ms() < gives_up {
        if ms() > looked + 400 {
            // What the page told meanwhile, or the same again.
            looked = ms();
            let now = again();
            anew += u32::from(now != kids && !now.is_empty());
            kids = if now.is_empty() { kids } else { now };
        }
        let kid = kids[turns % kids.len()];
        turns += 1;
        if armed.is_none() {
            let blank = at(page, bare[turns % bare.len()]);
            std::thread::sleep(std::time::Duration::from_millis(4));
            let small = at(page, kid);
            if said.len() < 24 {
                said.extend([blank, small]);
            }
            armed = (small == 'S').then(ms);
        } else if at(page, kid) != 'S' {
            seen += 1;
            armed = None;
            if seen == needs {
                LEFT.store(false, std::sync::atomic::Ordering::SeqCst);
                let at = epoch();
                return (
                    true,
                    format!(
                        "PROVEN took {} ms, turns {turns}, switches {seen}, small things anew {anew}, at={at:.4} {said}",
                        ms()
                    ),
                );
            }
        } else {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    LEFT.store(true, std::sync::atomic::Ordering::SeqCst);
    let what = if armed.is_some() { "NEVER ANSWERED" } else { "NEVER ARMED" };
    (false, format!("{what} turns {turns}, switches {seen}, small things anew {anew}, {} ms, {said}", ms()))
}

/// What isn't proven: the page itself, or one in a frame.
#[derive(Clone, Copy, Default)]
pub(crate) struct Unproven {
    pub(crate) page: bool,
    pub(crate) frame: bool,
}

fn proof(page: &IAccessible, bad: &mut Unproven) -> String {
    let Some(whole) = place(page) else {
        bad.page = true;
        return "NO PLACE".into();
    };
    let (kids, frames) = small(page, whole);
    let first = kids.first().copied().unwrap_or((whole.0 + 4, whole.1 + 4));
    let (fine, mut said) = sure(page, whole, first, &|| small(page, whole).0);
    bad.page |= !fine;
    for frame in frames {
        let area = place(&frame);
        let (fine, line) = area
            .map_or((false, "NO PLACE".into()), |area| sure(page, whole, first, &|| small(&frame, area).0));
        bad.frame |= !fine;
        said += &format!(" / FRAME {area:?} {line}");
    }
    format!("{whole:?} {said}")
}

pub(crate) fn all(pid: u32) -> Unproven {
    let (mut bad, from) = (Unproven::default(), epoch());
    let Some(times) = std::env::var("TRIAL_HIT").ok().and_then(|t| t.parse::<u32>().ok()) else { return bad };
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
    if std::env::var_os("TRIAL_IN_SIGHT").is_some() {
        // SAFETY: only asks whether a window is shown.
        inner.retain(|h| unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(*h) }.as_bool());
    }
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
                    said.push(proof(&page, &mut bad));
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
        let line = format!(
            "from={from:.4} {} inner windows, {} ms, {said:?}\n",
            inner.len(),
            began.elapsed().as_millis()
        );
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
            .map(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
    }
    bad
}
