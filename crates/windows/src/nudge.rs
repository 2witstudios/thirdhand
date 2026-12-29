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

/// What a page says lies at a point.
enum Hit {
    Itself,
    One(IAccessible),
    Nothing,
    Failed,
}

fn hit(page: &IAccessible, p: (i32, i32)) -> Hit {
    // SAFETY: an ordinary call on an object of our own; the kind is looked at before the object is taken.
    unsafe {
        let Ok(v) = page.accHitTest(p.0, p.1) else { return Hit::Failed };
        let v = &v.Anonymous.Anonymous;
        match v.vt.0 {
            3 => Hit::Itself,
            9 => match v.Anonymous.pdispVal.as_ref().and_then(|d| d.cast().ok()) {
                Some(one) => Hit::One(one),
                None => Hit::Failed,
            },
            _ => Hit::Nothing,
        }
    }
}

/// Whether it is that thing, or lies in it. Two of the same are one object, as COM has it.
fn within(one: &IAccessible, thing: &IAccessible) -> bool {
    let same = |a: &IAccessible| {
        a.cast::<windows::core::IUnknown>()
            .ok()
            .is_some_and(|a| thing.cast().is_ok_and(|b: windows::core::IUnknown| a == b))
    };
    // SAFETY: an ordinary call on an object of our own.
    let up = |a: &IAccessible| unsafe { a.accParent() }.ok().and_then(|p| p.cast::<IAccessible>().ok());
    std::iter::successors(Some(one.clone()), up).take(10).any(|a| same(&a))
}

/// Whether it is something in it and not that itself.
fn below(one: &IAccessible, of: &IAccessible) -> bool {
    one.cast::<windows::core::IUnknown>().ok() != of.cast::<windows::core::IUnknown>().ok()
}

/// 'S' the page itself, 'c' that thing, 'o' another one, '0' nothing, 'x' a call that failed.
fn at(page: &IAccessible, p: (i32, i32), thing: Option<&IAccessible>) -> char {
    match hit(page, p) {
        Hit::Itself => 'S',
        Hit::One(one) if thing.is_some_and(|t| within(&one, t)) => 'c',
        Hit::One(_) => 'o',
        Hit::Nothing => '0',
        Hit::Failed => 'x',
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

fn addressed(one: &IAccessible) -> bool {
    // SAFETY: an ordinary call.
    unsafe { one.get_accValue(&VARIANT::from(0i32)) }.is_ok_and(|v| !v.is_empty())
}

/// A small thing of a page: a point in it, itself, where it lies, and what it lies in up to the page.
#[derive(Clone)]
struct Small {
    p: (i32, i32),
    thing: IAccessible,
    lies: Place,
    around: Vec<IAccessible>,
}

fn holds((x, y, w, t): Place, p: (i32, i32)) -> bool {
    (x..x + w).contains(&p.0) && (y..y + t).contains(&p.1)
}

impl Small {
    /// Whether the browser, if it had to guess what lies at the point, would find this thing: it lies where it did, and all that it is in holds the
    /// point as well, or the guess wouldn't come as far. Only so "the page itself" can't be a guess.
    fn stands(&self) -> bool {
        let there = |one: &IAccessible| place(one).is_some_and(|l| holds(l, self.p));
        place(&self.thing) == Some(self.lies) && self.around.iter().all(there)
    }

    /// And that it isn't cut off there: asked itself, it says "nothing" if so. That is one more question to the page, so only after an answer.
    fn seen(&self) -> bool {
        self.stands() && matches!(hit(&self.thing, self.p), Hit::Itself | Hit::One(_))
    }

    /// What the page says of the point, if it can't be a guess, and else 'm'.
    fn says(&self, ask: impl Fn() -> char) -> char {
        if set("TRIAL_LOOSE") {
            return ask();
        }
        let before = self.stands();
        let said = ask();
        // 'M' is an answer of "the page itself" that is dropped.
        if before && self.seen() {
            said
        } else if matches!(said, 'F' | 'S') {
            'M'
        } else {
            'm'
        }
    }
}

/// What of this lies in that.
fn cut((x, y, w, t): Place, (a, b, c, d): Place) -> Place {
    let (left, top) = (x.max(a), y.max(b));
    (left, top, (x + w).min(a + c) - left, (y + t).min(b + d) - top)
}

/// A few of those, and the pages in frames of it.
fn small(page: &IAccessible, whole: Place) -> (Vec<Small>, Vec<IAccessible>) {
    let (mut found, mut frames, mut asked) = (Vec::new(), Vec::new(), 0);
    let mut next: std::collections::VecDeque<_> =
        inside(page).into_iter().map(|one| (one, Vec::new())).collect();
    while let Some((one, around)) = next.pop_front() {
        asked += 1;
        if asked > 80 {
            break;
        }
        if document(&one) {
            // The frame itself is called a document as well, and the page in it is the only thing it has. Only a page has an address.
            let mut own = inside(&one);
            let holder = !addressed(&one) && own.len() == 1 && document(&own[0]);
            frames.push(if holder { own.remove(0) } else { one });
            continue;
        }
        if let Some((x, y, w, t)) = place(&one) {
            let within =
                x >= whole.0 && y >= whole.1 && x + w <= whole.0 + whole.2 && y + t <= whole.1 + whole.3;
            if found.len() < 4 && within && w > 4 && t > 4 && t * 4 < whole.3 {
                let it = Small {
                    p: (x + (w / 2).min(12), y + t / 2),
                    thing: one.clone(),
                    lies: (x, y, w, t),
                    around: around.clone(),
                };
                it.stands().then(|| found.push(it));
            }
        }
        let mut deeper = around;
        deeper.push(one.clone());
        next.extend(inside(&one).into_iter().map(|one| (one, deeper.clone())));
    }
    (found, frames)
}

/// The pages that were ever asked something. The browser asks the page anew with each call, also with the one that brings the answer, so one is always open.
/// A page and its frames share what was hit last, so it holds for them together.
static OPEN: std::sync::Mutex<Vec<isize>> = std::sync::Mutex::new(Vec::new());

fn open<T>(f: impl FnOnce(&mut Vec<isize>) -> T) -> T {
    f(&mut OPEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

fn set(name: &str) -> bool {
    std::env::var_os(name).is_some()
}

/// How long to wait for an answer, the n-th time in a row that none came. A page that is busy answers all that was asked meanwhile once it can, and with a
/// question every few ms it never gets to the end of them: then the last thing hit is always the small one.
fn patience(n: u32) -> u64 {
    if set("TRIAL_FAST") { 4 } else { 4 << n.min(4) }
}

/// Only for a trial: the first question of a look goes out at a time that the test has written down.
fn waits() {
    let Some(file) = std::env::var_os("TRIAL_AT") else { return };
    let when = std::fs::read_to_string(&file).ok().and_then(|t| t.trim().parse::<f64>().ok());
    if let Some(when) = when.filter(|w| *w > epoch() && *w < epoch() + 5.0) {
        let _ = std::fs::remove_file(file);
        while epoch() < when {
            std::hint::spin_loop();
        }
    }
}

/// Proof that a frame's page has answered since this began. What was hit last is one for the page with all its frames, and where that doesn't lie at a
/// place the browser guesses from what it knew, which is the tightest thing there. So the other way round than for the page: first the frame's own page is
/// NOT what is said at a small thing's place, then a bare place in the frame is asked until it is. No guess says so.
fn framed(
    page: &IAccessible,
    frame: &IAccessible,
    whole: Place,
    area: Place,
    needs: u32,
    gives_up: u128,
    drawn: &dyn Fn() -> bool,
) -> (bool, String) {
    let began = std::time::Instant::now();
    let ms = || began.elapsed().as_millis();
    let pause = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
    let mut kids = small(frame, area).0;
    if kids.is_empty() {
        return (false, "NOTHING SMALL".into());
    }
    // 'F' for the frame's own page.
    let says = |k: &Small| {
        k.says(|| match hit(page, k.p) {
            Hit::One(one) if within(&one, frame) && !below(&one, frame) => 'F',
            Hit::One(_) => 'o',
            Hit::Itself => 'S',
            Hit::Nothing => '0',
            Hit::Failed => 'x',
        })
    };
    let (mut things, mut moved, mut turns, mut seen) = (0_usize, 0, 0_usize, 0);
    let (mut away, mut ever, mut said) = (false, false, String::new());
    // How often the frame's page was said and dropped, and how often the point was on a bare part of the frame: the thing isn't there and the frame is.
    let (mut dropped, mut bared) = (0, 0);
    let mut idle = 0;
    while ms() < gives_up {
        if !drawn() {
            return (false, format!("STOPPED it isn't drawn any more, {} ms", ms()));
        }
        // To ask at the small thing also brings the browser away from the frame's page again.
        let kid = kids[things % kids.len()].clone();
        let now = says(&kid);
        dropped += u32::from(now == 'M');
        bared += u32::from(
            !place(&kid.thing).is_some_and(|l| holds(l, kid.p))
                && place(frame).is_some_and(|l| holds(l, kid.p)),
        );
        if said.len() < 40 {
            said.push(now);
        }
        match now {
            'F' if away => {
                (seen, away, idle) = (seen + 1, false, 0);
                if seen == needs {
                    let (took, at) = (ms(), epoch());
                    return (
                        true,
                        format!(
                            "PROVEN took {took} ms, turns {turns}, asked {}, switches {seen} of {needs}, moved {moved}, dropped {dropped}, on a bare part {bared}, last {now}, at={at:.4} {said}",
                            turns * 3
                        ),
                    );
                }
            }
            // Only another real thing is away from the frame's page, no call that failed.
            'o' | 'S' => {
                (away, ever, turns) = (true, true, turns + 1);
                let (x, y, w, t) = place(frame).map_or(area, |a| cut(a, whole));
                let bare = [
                    (x + w - 6, kid.p.1),
                    (x + 2, kid.p.1),
                    (x + w / 2, y + t - 3),
                    (x + w - 6, y + t - 3),
                    (x + 2, y + 2),
                ];
                let _ = hit(page, bare[turns % bare.len()]);
                pause(patience(idle));
                idle += 1;
            }
            // It has moved: another begins anew.
            'm' | 'M' => {
                (things, moved, away) = (things + 1, moved + 1, false);
                let now = place(frame).map_or_else(Vec::new, |a| small(frame, cut(a, whole)).0);
                kids = if now.is_empty() { kids } else { now };
            }
            _ => {
                away = false;
                pause(2);
            }
        }
    }
    let what = if ever { "NEVER ANSWERED" } else { "NEVER AWAY" };
    (
        false,
        format!(
            "{what} turns {turns}, switches {seen} of {needs}, moved {moved}, dropped {dropped}, on a bare part {bared}, {} ms, {said}",
            ms()
        ),
    )
}

/// Proof that a page, or one in a frame of it, has answered since this began. First a place where nothing is, until the browser holds the whole page for
/// what was hit last: then it says 'S' at the place of a small thing, too. Then that same one: 'S' goes on until it has answered, and only that thing counts.
/// Each other small thing begins with the first half anew. `again` gives them as they are known by then: one can have moved or gone.
fn sure(
    page: &IAccessible,
    whole: Place,
    needs: u32,
    gives_up: u128,
    drawn: &dyn Fn() -> bool,
    again: &dyn Fn() -> Vec<Small>,
) -> (bool, String) {
    let began = std::time::Instant::now();
    let ms = || began.elapsed().as_millis();
    let pause = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
    let mut kids = again();
    let Some(first) = kids.first().map(|k| k.p) else { return (false, "NOTHING SMALL".into()) };
    let (x, y, w, t) = whole;
    let bare =
        [(x + 2, first.1), (x + w - 24, first.1), (x + w / 2, y + t - 3), (x + 2, y + t - 3), (x + 2, y + 2)];
    // How often a bare place and a small thing were asked, how often the one was seen after the other, and what came instead.
    let (mut blanks, mut asked, mut seen, mut things, mut odd) = (0, 0, 0, 0, String::new());
    let mut said = String::new();
    let mut fails = if set("TRIAL_FAILS") { 5 } else { 0 };
    let (mut ever, mut idle) = (false, 0);
    waits();
    let asks = epoch();
    while ms() < gives_up {
        if !drawn() {
            return (false, format!("STOPPED it isn't drawn any more, {} ms", ms()));
        }
        let kid = &kids[things % kids.len()];
        // The first half, at this one's place.
        let mut armed = false;
        for _ in 0..6 {
            blanks += 1;
            let blank = at(page, bare[blanks % bare.len()], None);
            pause(patience(idle));
            idle += 1;
            asked += 1;
            let small = kid.says(|| at(page, kid.p, Some(&kid.thing)));
            if said.len() < 24 {
                said.extend([blank, small]);
            }
            armed = small == 'S';
            if armed || matches!(small, 'm' | 'M') || ms() >= gives_up || !drawn() {
                break;
            }
        }
        ever |= armed;
        let (mut proven, mut still) = (false, 0);
        while armed && ms() < gives_up && drawn() {
            asked += 1;
            let mut answer = kid.says(|| at(page, kid.p, Some(&kid.thing)));
            if fails > 0 {
                (fails, answer) = (fails - 1, 'x');
            }
            if answer == 'S' {
                pause(patience(still) / 2);
                still += 1;
                continue;
            }
            if odd.len() < 40 {
                odd.push(answer);
            }
            proven = answer == 'c' || set("TRIAL_ANYTHING");
            break;
        }
        if !proven {
            things += 1;
            let now = again();
            kids = if now.is_empty() { kids } else { now };
            continue;
        }
        (seen, idle) = (seen + 1, 0);
        if seen == needs {
            let (took, at) = (ms(), epoch());
            return (
                true,
                format!(
                    "PROVEN took {took} ms, turns {blanks}, asked {asked}, switches {seen} of {needs}, things {things}, last {odd}, asks={asks:.4}, at={at:.4} {said}"
                ),
            );
        }
    }
    let what = if ever { "NEVER ANSWERED" } else { "NEVER ARMED" };
    (
        false,
        format!(
            "{what} turns {blanks}, asked {asked}, switches {seen} of {needs}, things {things}, last {odd}, {} ms, {said}",
            ms()
        ),
    )
}

/// What isn't proven: the page itself, or one in a frame.
#[derive(Clone, Copy, Default)]
pub(crate) struct Unproven {
    pub(crate) page: bool,
    pub(crate) frame: bool,
}

fn proof(page: &IAccessible, h: isize, bad: &mut Unproven) -> String {
    let Some(whole) = place(page) else {
        bad.page = true;
        return "NO PLACE".into();
    };
    let frames = small(page, whole).1;
    let left = open(|o| {
        let left = o.contains(&h);
        (!left).then(|| o.push(h));
        left
    });
    let needs = if left && !set("TRIAL_NEEDS_ONE") { 2 } else { 1 };
    // SAFETY: only asks whether a window is shown.
    let visible =
        || unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(HWND(h as *mut _)) }.as_bool();
    // Some trials ask a page that isn't drawn on purpose.
    let drawn = || !set("TRIAL_STOPS") || visible();
    // One limit for the page with all its frames.
    let began = std::time::Instant::now();
    let limit = std::env::var("TRIAL_GIVES_UP").ok().and_then(|t| t.parse().ok()).unwrap_or(6000);
    let rest = || limit - began.elapsed().as_millis().min(limit);
    let (fine, mut said) = sure(page, whole, needs, limit, &drawn, &|| small(page, whole).0);
    bad.page |= !fine;
    // Frames in frames each need their own, too. One that is out of sight isn't asked.
    let (mut open, mut next) = (Vec::new(), std::collections::VecDeque::from(frames));
    while let Some(frame) = next.pop_front() {
        let area = place(&frame).map(|a| cut(a, whole)).filter(|a| a.2 > 8 && a.3 > 8);
        if let (Some(area), true) = (area, open.len() < 60) {
            next.extend(small(&frame, area).1);
        }
        open.push((frame, area, String::from("OUT OF SIGHT"), area.is_some()));
    }
    // Each has its turn, a longer one each time, so that one that doesn't answer doesn't take the time of the others.
    let mut turn = 300;
    while rest() > 0 && open.iter().any(|o| o.3) {
        for (frame, area, line, asks) in open.iter_mut().filter(|o| o.3) {
            let (Some(area), true) = (*area, rest() > 0) else { continue };
            let (fine, now) = if set("TRIAL_FRAME_OLD") {
                sure(page, whole, needs, rest(), &drawn, &|| small(frame, area).0)
            } else {
                framed(page, frame, whole, area, needs, rest().min(turn), &drawn)
            };
            *asks = !fine && !now.starts_with("NOTHING") && !now.starts_with("STOPPED");
            *line = now;
        }
        turn *= 2;
    }
    bad.frame |= open.iter().any(|o| !o.2.starts_with("PROVEN"));
    for (_, area, line, _) in &open {
        said += &format!(" / FRAME {area:?} {line}");
    }
    said += &format!(" ALL {} ms", began.elapsed().as_millis());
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
                    said.push(proof(&page, h.0 as isize, &mut bad));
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
