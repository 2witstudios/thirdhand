//! What brings a page up to date that isn't drawn, and what shows that it is. Each way is tried by itself, with macOS's own calls and not
//! thirdhand's, on a page that is hidden all the while. The page writes down every event that it gets, so what a website could notice shows.
//! A page asked what lies at a place lays itself out first, by Chromium's source (`RenderAccessibilityImpl::HitTest`). The browser answers at
//! once, by what the page last said or by a guess, so one answer shows nothing: see [`Hit::turn`].

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::ptr::NonNull;
use std::time::{Duration, SystemTime};

use mac_hands::clock;
use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFBoolean, CFRetained, CFString, CFType, CGPoint, CGSize};
use objc2_core_graphics::{CGEvent, CGEventType, CGMouseButton};

use super::after::locked;
use super::behind::{self, Kept, get, list, text};
use super::old::{cover, out_of_sight, say, short, uncover, waits};
use super::{Heard, Trial, asleep, form, pause, pointer, sh, state};

/// The frame is another website's, and so a process of its own in Chrome.
pub(crate) const PAGE: &str = r#"<!doctype html><title>Page</title><p id=now>Now 0</p>
<p style="padding:12px"><button id=b>Press 0</button></p><p><button id=r>Reference</button> <button id=t tabindex=0>Resting</button></p>
<div id=frame></div><div id=lots></div>
<div style="height:3000px"></div><div style="content-visibility:auto;contain-intrinsic-size:auto 60px"><button id=far>Far 0</button></div>
<script>
const q = new URLSearchParams(location.search), who = q.get("who");
const heard = what => fetch("/heard/" + encodeURIComponent(who + " " + what), {keepalive: true});
if (!q.has("inner")) {
  const host = location.hostname == "localhost" ? "127.0.0.1" : "localhost";
  frame.innerHTML = `<iframe width=320 height=150 src="http://${host}:${location.port}/wake?inner=1&who=${who}Frame"></iframe>`;
}
let events = {}, state = 0, changes = 0;
const kinds = new Set(["focusin", "focusout", "DOMActivate", "selectionchange", "visibilitychange"]);
for (const o of [window, document, document.documentElement]) for (const k in o) if (k.startsWith("on")) kinds.add(k.slice(2));
for (const k of kinds) window.addEventListener(k, e => events[e.type] = (events[e.type] || 0) + 1, true);
const works = ms => { const end = performance.now() + ms; while (performance.now() < end); heard("Free " + Date.now()); };
const writes = () => {
  now.firstChild.data = "Now " + state; b.textContent = "Press " + state; far.textContent = "Far " + state;
  for (const one of lots.children) one.textContent = "Item " + state;
  heard("Wrote " + state + " " + Date.now());
};
// What the page goes by, and what stands on its button, may be two things.
b.onclick = () => heard("Pressed state=" + state + " button=" + b.textContent.split(" ")[1] + " " + Date.now());
let slow = 0;
document.addEventListener("visibilitychange", () => { if (slow && !document.hidden) works(slow); });
const loop = new MessageChannel();
let last = 0;
loop.port1.onmessage = () => {
  if (!changes) return;
  if (Date.now() - last >= changes) { last = state = Date.now(); b.textContent = "Press " + state; }
  loop.port2.postMessage(0);
};
new EventSource("/events?" + who).onmessage = e => {
  const [what, to] = e.data.split(" ");
  if (what == "set" || what == "draws") {
    state = +to;
    heard("Set " + to + " " + document.visibilityState + " " + Date.now());
    if (what == "set") writes(); else requestAnimationFrame(writes);
  }
  if (what == "changes") { changes = +to; loop.port2.postMessage(0); heard("Changes " + to); }
  if (what == "lots") { lots.innerHTML = "<button>Item 0</button>".repeat(+to); heard("Lots " + to); }
  if (what == "jump") { scrollTo(0, +to); heard("Jumped " + scrollY); }
  if (what == "slow") { slow = +to; heard("Slow " + to); }
  if (what == "busy") heard("Busy " + Date.now()).then(() => works(+to));
  if (what == "tell") {
    const all = Object.entries(events).map(([k, n]) => k + "=" + n).sort().join(",") || "none";
    heard("Tells " + to + " y=" + scrollY + " focus=" + (document.activeElement || {}).id + "," + document.hasFocus() + " selection=" + getSelection().rangeCount + " events " + all);
    events = {};
  }
};
const known = navigator.userAgentData;
if (known) known.getHighEntropyValues(["fullVersionList"]).then(v => heard("Version " + v.fullVersionList.map(b => b.brand + " " + b.version).join(" ")));
else heard("Version " + navigator.userAgent.replaceAll("/", " "));
heard("Loaded");
</script>"#;

const ROUNDS: usize = 10;
const TRIES: usize = 4;
/// How many buttons change at once in the row that tries to have the page's answer overtake its tree.
const LOTS: usize = 3000;
/// A display that is off longer than 300 s has the Mac ask for a password (run 52421399302).
const DARK: Duration = Duration::from_secs(170);

fn epoch() -> i128 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_millis() as i128
}

fn ms(from: engine::hands::Moment) -> u128 {
    clock::now().since(from).as_millis()
}

/// What a button, a web area or a text says of itself.
fn name(el: &AXUIElement) -> String {
    ["AXTitle", "AXDescription", "AXValue"]
        .into_iter()
        .find_map(|what| text(el, what).ok().filter(|t| !t.is_empty() && t != "no text"))
        .unwrap_or_default()
}

fn role(el: &AXUIElement) -> String {
    text(el, "AXRole").unwrap_or_default()
}

fn up(el: &AXUIElement) -> Option<Kept> {
    get(el, "AXParent").ok()?.downcast().ok()
}

fn rect(el: &AXUIElement) -> Option<(CGPoint, CGSize)> {
    let (mut at, mut size) = (CGPoint::ZERO, CGSize::ZERO);
    let (corner, all) = (get(el, "AXPosition").ok()?, get(el, "AXSize").ok()?);
    let (corner, all) = (corner.downcast_ref::<AXValue>()?, all.downcast_ref::<AXValue>()?);
    // SAFETY: each is given only if it is of the sort that is named, and the places are ours.
    let known = unsafe {
        corner.value(AXValueType::CGPoint, NonNull::from(&mut at).cast())
            && all.value(AXValueType::CGSize, NonNull::from(&mut size).cast())
    };
    known.then_some((at, size))
}

/// The first below this, breadth first, of this role and whose name begins like this.
fn find(root: &Kept, kind: &str, start: &str) -> Option<Kept> {
    let mut open = std::collections::VecDeque::from([root.clone()]);
    while let Some(el) = open.pop_front() {
        if role(&el) == kind && name(&el).starts_with(start) {
            return Some(el);
        }
        open.extend(list(&el, "AXChildren").unwrap_or_default());
    }
    None
}

/// The last button of this name.
fn last(root: &Kept, start: &str) -> Option<Kept> {
    let mut open = vec![root.clone()];
    while let Some(el) = open.pop() {
        if role(&el) == "AXButton" && name(&el).starts_with(start) {
            return Some(el);
        }
        open.extend(list(&el, "AXChildren").unwrap_or_default());
    }
    None
}

fn app(pid: u32) -> Kept {
    // SAFETY: takes any number.
    unsafe { AXUIElement::new_application(pid as i32) }
}

/// Asking a browser's own element, and never the whole screen: another app lies over it.
struct Hit {
    app: Kept,
    target: Kept,
    /// What the target is in, up to its own web area and no further.
    around: Vec<Kept>,
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum Named {
    Target,
    Around,
    Other,
    Nothing,
}

impl Hit {
    fn new(pid: u32, target: &Kept) -> Hit {
        let (mut around, mut el) = (Vec::new(), target.clone());
        while let Some(next) = up(&el) {
            around.push(next.clone());
            if role(&next) == "AXWebArea" {
                break;
            }
            el = next;
        }
        Hit { app: app(pid), target: target.clone(), around }
    }

    fn asks(&self, x: f64, y: f64) -> Named {
        let mut out: *const AXUIElement = std::ptr::null();
        // SAFETY: `out` is ours to write to, and what it is given belongs to us.
        let found = unsafe {
            let _ = self.app.copy_element_at_position(x as f32, y as f32, NonNull::from(&mut out));
            NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p))
        };
        let Some(mut on) = found else { return Named::Nothing };
        if self.around.contains(&on) {
            return Named::Around;
        }
        // Something in the target counts as the target.
        for _ in 0..4 {
            if on == self.target {
                return Named::Target;
            }
            let Some(next) = up(&on) else { break };
            on = next;
        }
        Named::Other
    }

    fn middle(&self) -> Option<(f64, f64)> {
        rect(&self.target).map(|(at, size)| (at.x + size.width / 2.0, at.y + size.height / 2.0))
    }

    /// One whole way to the page and back: target, around, target. The browser names what the page last said, as long as that reaches to the place,
    /// and else guesses from what it has. The page's word comes in the same message as its changes, after them. So first the target has to be
    /// named. Then something beside it is asked for, that the target is in: once that is named in the target's middle, the page has
    /// answered, and it stays so until its next answer. The target named after that is the page's word on a question that came later.
    /// Any other order is not known. The waits grow, so that a busy page doesn't find hundreds of questions.
    fn turn(&self, end: engine::hands::Moment) -> Result<(), &'static str> {
        let stood = self.middle();
        let (at, size) = rect(&self.target).ok_or("it stands nowhere")?;
        let (x, y) = stood.ok_or("it stands nowhere")?;
        let mut long = 4;
        let mut waits = || {
            pause(long);
            long = (long * 2).min(64);
            clock::now() < end
        };
        loop {
            match self.asks(x, y) {
                Named::Target => break,
                _ if waits() => {}
                Named::Around => return Err("only something around it was named"),
                Named::Other => return Err("something else is named there"),
                Named::Nothing => return Err("nothing is named there"),
            }
        }
        let beside = [(x, at.y - 5.0), (x, at.y + size.height + 5.0), (at.x + size.width + 9.0, y)];
        // The answer to one question may be sent only with the next one, so the middle is asked for more than once.
        let mut looks = beside.iter().cycle().flat_map(|b| [Some(*b), None, None, None]);
        loop {
            if let Some((x, y)) = looks.next().flatten() {
                self.asks(x, y);
            } else {
                match self.asks(x, y) {
                    Named::Around => break,
                    Named::Target => {}
                    _ => return Err("something unexpected was named"),
                }
            }
            if !waits() {
                return Err("around it was never named: nothing told from the browser's guess");
            }
        }
        loop {
            if !waits() {
                return Err("the page didn't answer in time");
            }
            match self.asks(x, y) {
                Named::Target => break,
                Named::Around => {}
                _ => return Err("something unexpected was named"),
            }
        }
        if self.middle() == stood { Ok(()) } else { Err("it has moved") }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Covered,
    Minimised,
    Dark,
    /// It has changed while it was covered, and is asked as soon as it is in sight again.
    Back,
}

/// One way to have the page brought up to date, and nothing else done.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Nudge {
    Nothing,
    /// Asks the app what lies in the button's middle, once.
    HitOnce,
    HitWebArea,
    ScrollButton,
    ScrollWebArea,
    FocusWebArea,
    IncrementText,
    Layout,
    PointerMove,
    Picture,
    /// Known to work, and the page has to hear of it: otherwise its book of events says nothing.
    Press,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Sign {
    /// Two whole ways to the page and back, and then a new read.
    Two,
    One,
    /// The planted fault: the first answer is believed.
    Fault,
    /// The same as Two, after thousands of controls have changed at once.
    TwoLots,
    /// The page writes its changes only when it is drawn, and goes by them at once.
    Drawn,
    /// It changes ten times a second.
    Changing,
    /// Right after one that was given up on a busy page, and another change.
    AfterAbort,
    /// In the frame of another website, which alone has changed.
    Frame,
    /// Another planted fault: the frame's answer is taken for the page around it.
    FrameForPage,
}

struct Page<'a> {
    browser: &'a str,
    who: &'a str,
    /// As the page itself is told it.
    version: String,
    run: u32,
    button: Kept,
    text: Kept,
    area: Kept,
    reference: Kept,
    framed: Option<Kept>,
    far: Option<Kept>,
}

impl<'a> Page<'a> {
    fn new(browser: &'a str, run: u32, heard: &Heard) -> Option<Page<'a>> {
        let who = short(browser);
        let version = waits(heard, 0, &format!("{who} Version "), 0)?;
        let app = app(run);
        let window = list(&app, "AXWindows").ok()?.into_iter().next()?;
        let area = find(&window, "AXWebArea", "")?;
        let button = find(&area, "AXButton", "Press ")?;
        let text = find(&area, "AXStaticText", "Now ")?;
        let framed = last(&area, "Press ").filter(|b| *b != button);
        let (reference, far) = (find(&area, "AXButton", "Reference")?, last(&area, "Far "));
        Some(Page { browser, who, version, run, button, text, area, reference, framed, far })
    }

    fn perform(&self, el: &AXUIElement, action: &'static str) -> String {
        // SAFETY: a name goes in and an error comes out.
        format!("{:?}", unsafe { el.perform_action(&CFString::from_static_str(action)) })
    }

    fn nudge(&self, how: Nudge) -> String {
        let hit = Hit::new(self.run, &self.button);
        match how {
            Nudge::Nothing => String::new(),
            Nudge::HitOnce => match hit.middle() {
                Some((x, y)) => format!("{:?}", hit.asks(x, y)),
                None => "it stands nowhere".into(),
            },
            Nudge::HitWebArea => match hit.middle() {
                // The same question to the page's own element. macOS may take only an app for it.
                Some((x, y)) => {
                    format!(
                        "{:?}",
                        Hit { app: self.area.clone(), ..Hit::new(self.run, &self.button) }.asks(x, y)
                    )
                }
                None => "it stands nowhere".into(),
            },
            Nudge::ScrollButton => self.perform(&self.button, "AXScrollToVisible"),
            Nudge::ScrollWebArea => self.perform(&self.area, "AXScrollToVisible"),
            Nudge::FocusWebArea => {
                let yes = CFBoolean::new(true);
                // SAFETY: a yes or no is what this name takes.
                let error =
                    unsafe { self.area.set_attribute_value(&CFString::from_static_str("AXFocused"), yes) };
                format!("{error:?}")
            }
            Nudge::IncrementText => self.perform(&self.text, "AXIncrement"),
            Nudge::Layout => {
                let mut at = objc2_core_foundation::CFRange { location: 0, length: 3 };
                let mut out: *const CFType = std::ptr::null();
                // SAFETY: a range with the kind that says so, and `out` is ours to write to.
                let error = unsafe {
                    let range = AXValue::new(AXValueType::CFRange, NonNull::from(&mut at).cast()).unwrap();
                    let name = CFString::from_static_str("AXBoundsForRange");
                    let e =
                        self.text.copy_parameterized_attribute_value(&name, &range, NonNull::from(&mut out));
                    let _ = NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p));
                    e
                };
                format!("{error:?}")
            }
            Nudge::PointerMove => {
                let Some((x, y)) = hit.middle() else { return "it stands nowhere".into() };
                let at = CGPoint::new(x, y);
                let moved = CGEvent::new_mouse_event(None, CGEventType::MouseMoved, at, CGMouseButton::Left);
                // To this app alone, so the pointer stays where it is.
                CGEvent::post_to_pid(self.run as i32, moved.as_deref());
                "sent".into()
            }
            Nudge::Picture => {
                let file = std::env::temp_dir().join("nudge.png");
                let id = super::form::lying().into_iter().find(|w| w.1 == self.run).map(|w| w.0);
                let Some(id) = id else { return "no window on the screen".into() };
                let how = ["-x".to_owned(), "-o".to_owned(), format!("-l{id}")];
                let out = Command::new("screencapture").args(how).arg(&file).output().unwrap();
                format!("{}", out.status)
            }
            Nudge::Press => self.perform(&self.reference, "AXPress"),
        }
    }
}

struct Wakes<'a> {
    t: &'a mut Trial,
    heard: &'a Heard,
    folder: &'a Path,
    n: usize,
    counts: BTreeMap<String, usize>,
    took: BTreeMap<String, Vec<u128>>,
}

fn is(el: &AXUIElement, word: &str, n: usize) -> bool {
    name(el).trim() == format!("{word} {n}")
}

impl Wakes<'_> {
    fn count(&mut self, what: String) {
        *self.counts.entry(what).or_default() += 1;
    }

    fn mark(&self) -> usize {
        self.heard.lock().unwrap().len()
    }

    /// The last number of the page's own line, which is its clock.
    fn when(&self, from: usize, start: &str, most: u64) -> Option<i128> {
        waits(self.heard, from, start, most)?.rsplit(' ').next()?.parse().ok()
    }

    /// Changes the page and its frame. Says when, by the page's clock.
    fn sets(&mut self, who: &str) -> Option<i128> {
        self.tells_both(who, "set", &["", "Frame"])
    }

    fn tells_both(&mut self, who: &str, how: &str, which: &[&str]) -> Option<i128> {
        self.n += 1;
        let (n, from) = (self.n, self.mark());
        let mut set = None;
        for one in which {
            say(&format!("{who}{one}"), &format!("{how} {n}"));
        }
        for one in which {
            let said = waits(self.heard, from, &format!("{who}{one} Set {n} "), 5000)?;
            if !said.contains(" hidden ") {
                self.count(format!("ITSELF, {who}{one} called itself visible when it changed"));
            }
            set = said.rsplit(' ').next()?.parse().ok();
        }
        set
    }

    /// What the page has gone through since it was last asked.
    fn tells(&self, who: &str) -> String {
        let from = self.mark();
        say(who, &format!("tell {from}"));
        let start = format!("{who} Tells {from} ");
        waits(self.heard, from, &start, 4000).map_or("no word".into(), |l| l[start.len()..].to_owned())
    }

    fn busy(&self, who: &str, slow: u64) -> usize {
        let from = self.mark();
        if slow > 0 {
            say(who, &format!("busy {slow}"));
            waits(self.heard, from, &format!("{who} Busy "), 3000);
            // It begins once its own word has gone out.
            pause(30);
        }
        from
    }

    fn jumps(&self, who: &str, to: usize) {
        let from = self.mark();
        say(who, &format!("jump {to}"));
        waits(self.heard, from, &format!("{who} Jumped "), 3000);
    }

    fn nudges(&mut self, page: &Page<'_>, state: State, slow: u64, how: Nudge, round: usize) {
        let (who, set) = (page.who, format!("{state:?}, busy {slow}, {}: {how:?}", page.browser));
        // Every other time the page has scrolled since it was last read, so a scroll to where the button stood would show.
        let scrolls = matches!(how, Nudge::ScrollButton | Nudge::ScrollWebArea);
        self.jumps(who, if scrolls && !round.is_multiple_of(2) { 120 } else { 0 });
        if self.sets(who).is_none() {
            return self.count(format!("{set}: VOID, the page didn't change"));
        }
        let n = self.n;
        pause(400);
        let before = self.tells(who);
        let from = self.busy(who, slow);
        let asked = epoch();
        let old = !is(&page.button, "Press", n);
        let (front, hand, began) = (form::front(), pointer(), clock::now());
        let said = page.nudge(how);
        let did = ms(began);
        let most = if how == Nudge::Nothing { 8000 } else { slow + 1500 };
        let (mut button, mut text, mut frame) = (None, None, None);
        while ms(began) < u128::from(most) && (button.is_none() || text.is_none() || frame.is_none()) {
            button = button.or_else(|| is(&page.button, "Press", n).then(|| ms(began)));
            text = text.or_else(|| is(&page.text, "Now", n).then(|| ms(began)));
            let framed = page.framed.as_ref().is_some_and(|f| is(f, "Press", n));
            frame = frame.or_else(|| framed.then(|| ms(began)));
            pause(5);
            // The frame is only written down, not waited for.
            if button.is_some() && text.is_some() && ms(began) > button.unwrap() + 300 {
                break;
            }
        }
        let far = page.far.as_ref().map(|f| is(f, "Far", n));
        let free = if slow > 0 { self.when(from, &format!("{who} Free "), slow + 3000) } else { None };
        let after = self.tells(who);
        let still = slow == 0 || free.is_some_and(|f| f > asked);
        let kept = form::front() == front && pointer() == hand;
        let what = match (old, still, button) {
            (_, false, _) => "VOID, it wasn't busy",
            (false, ..) => "it wasn't old",
            (.., Some(_)) => "UP TO DATE",
            (.., None) => "stays old",
        };
        self.count(format!("{set}: {what}"));
        if let (true, true, Some(b)) = (old, still, button) {
            self.took.entry(set.clone()).or_default().push(b);
        }
        let quiet = after.contains(" events none") && place(&before) == place(&after);
        let noticed = if quiet {
            "the page noticed nothing".to_owned()
        } else {
            format!("NOTICED {before} -> {after}")
        };
        self.count(format!("{set}: {}", if quiet { "noticed nothing" } else { "THE PAGE NOTICED" }));
        if !kept {
            self.count(format!("{set}: THE FRONT OR THE POINTER CHANGED"));
        }
        println!(
            "RESULT {set} {round}, {}: said {said:?} after {did}, button {button:?}, text {text:?}, frame {frame:?}, far {far:?}, free {:?}, kept {kept}, {noticed}",
            page.version,
            free.map(|f| f - asked)
        );
    }

    fn signs(
        &mut self,
        page: &Page<'_>,
        state: State,
        slow: u64,
        how: Sign,
        round: usize,
        item: Option<&Kept>,
    ) {
        let (who, set) = (page.who, format!("SIGN {how:?}, {state:?}, busy {slow}, {}", page.browser));
        let asks = if matches!(how, Sign::Frame | Sign::FrameForPage) { page.framed.as_ref() } else { None };
        let reads = if how == Sign::Frame { page.framed.as_ref() } else { Some(&page.button) };
        let (Some(reads), true) = (reads, asks.is_some() || !matches!(how, Sign::Frame | Sign::FrameForPage))
        else {
            return self.count(format!("{set}: VOID, no frame"));
        };
        let asks = asks.unwrap_or(reads);
        self.jumps(who, 0);
        if state == State::Back {
            let from = self.mark();
            say(who, &format!("slow {slow}"));
            waits(self.heard, from, &format!("{who} Slow "), 3000);
            cover(self.folder);
            let end = clock::now() + Duration::from_secs(8);
            while out_of_sight(page.run).is_err() && clock::now() < end {
                pause(20);
            }
            pause(1500);
        }
        let hit = Hit::new(page.run, asks);
        if how == Sign::AfterAbort {
            self.sets(who);
            self.busy(who, 500);
            let given_up = hit.turn(clock::now() + Duration::from_millis(100));
            self.count(format!("{set}: the one before: {given_up:?}"));
        }
        let changed = match how {
            Sign::Drawn => self.tells_both(who, "draws", &[""]),
            Sign::Frame => self.tells_both(who, "set", &["Frame"]),
            Sign::FrameForPage => self.tells_both(who, "set", &[""]),
            _ => self.sets(who),
        };
        let Some(changed) = changed else {
            return self.count(format!("{set}: VOID, the page didn't change"));
        };
        let n = self.n;
        if how == Sign::Changing {
            say(who, "changes 100");
            pause(300);
        }
        let from = if state == State::Back {
            // Its script is busy just as it is seen again.
            pause(400);
            let from = self.mark();
            let _ = Command::new("pkill").args(["-x", "Cover"]).status();
            let end = clock::now() + Duration::from_secs(8);
            while out_of_sight(page.run).is_ok() && clock::now() < end {
                pause(1);
            }
            from
        } else {
            self.busy(who, slow)
        };
        let old = !is(reads, "Press", n);
        let (began, asked) = (clock::now(), epoch());
        let end = began + Duration::from_millis(slow + 1500);
        let said = match how {
            Sign::Fault => match hit.middle().map(|(x, y)| hit.asks(x, y)) {
                Some(Named::Target) => Ok(()),
                _ => Err("something else is named there"),
            },
            Sign::One => hit.turn(end),
            _ => hit.turn(end).and_then(|()| hit.turn(end)),
        };
        let took = ms(began);
        // Read at once, and what is the last to change as well. Then the press, as thirdhand would.
        let read = name(reads);
        let rest = item.is_none_or(|i| is(i, "Item", n));
        let (at, heard) = (epoch(), self.mark());
        let pressed = if said.is_ok() { page.perform(reads, "AXPress") } else { String::new() };
        let whose = if how == Sign::Frame { format!("{who}Frame") } else { who.to_owned() };
        let hears = if said.is_ok() {
            waits(self.heard, heard, &format!("{whose} Pressed "), slow + 1500)
        } else {
            None
        };
        if how == Sign::Changing {
            say(who, "changes 0");
        }
        let free = if slow > 0 { self.when(from, &format!("{who} Free "), slow + 3000) } else { None };
        let read = read.trim().trim_start_matches("Press ").to_owned();
        // A page that keeps changing has the time on its button.
        let age = read.parse::<i128>().map_or(i128::MAX, |t| at - t);
        let good = if how == Sign::Changing { age < 200 } else { read == n.to_string() && rest };
        let what = match said {
            _ if changed > asked => "VOID, it changed after it was asked",
            _ if !old && how != Sign::Changing => "VOID, it wasn't old to begin with",
            Ok(()) if good => "said up to date, true",
            Ok(()) => "SAID UP TO DATE, WAS OLD",
            Err(_) => "not known",
        };
        self.count(format!("{set}: {what}"));
        match said {
            Err(why) => self.count(format!("{set}: not known, {why}")),
            Ok(()) => self.took.entry(set.clone()).or_default().push(took),
        }
        let is_word = |key: &str| {
            hears.as_ref().is_some_and(|l| l.split(' ').any(|w| w.strip_prefix(key) == Some(read.as_str())))
        };
        if said.is_ok() {
            let press = match (hears.is_some(), is_word("state=") && is_word("button=")) {
                (false, _) => "the press wasn't heard",
                (_, true) => "a right press",
                _ => "WRONG PRESS",
            };
            self.count(format!("{set}: {press}"));
        }
        let gap = hears.as_ref().and_then(|l| l.rsplit(' ').next()?.parse::<i128>().ok()).map(|t| t - at);
        let still = slow == 0 || free.is_some_and(|f| f > asked);
        println!(
            "RESULT {set} {round}, {}: {what}, {said:?}, after {took}, read {read:?} of {n}, old before {old}, rest {rest}, age {age}, press {pressed} heard {hears:?} {gap:?} ms after the read, free {:?}, was busy {still}",
            page.version,
            free.map(|f| f - asked)
        );
    }
}

/// Where it is scrolled to, what has the focus and what is selected.
fn place(told: &str) -> &str {
    told.split(" events ").next().unwrap_or_default()
}

fn wakes_display() {
    sh("caffeinate -u -t 2");
    pause(2500);
}

pub(crate) fn all(t: &mut Trial, heard: &Heard, folder: &Path, browsers: &[&'static str]) {
    let program = folder.join("cover");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mac/cover.swift");
    let how = ["-swift-version", "5", source, "-o"];
    assert!(Command::new("swiftc").args(how).arg(&program).status().unwrap().success());
    form::bundle(folder, &program, "Cover");
    let mut w = Wakes { t, heard, folder, n: 0, counts: BTreeMap::new(), took: BTreeMap::new() };
    for state in [State::Covered, State::Back, State::Minimised, State::Dark] {
        for &browser in browsers {
            let run = super::pid(browser);
            println!("\n==== {state:?}, {browser}: {}", self::state());
            behind::place(run, 0.0);
            pause(1000);
            // thirdhand's own look has the browser show its page to Accessibility, and keeps it so.
            w.t.look("a look", browser, "Reference");
            let Some(page) = Page::new(browser, run, heard) else {
                w.count(format!("{state:?}, {browser}: VOID, its page wasn't found"));
                continue;
            };
            // Whether its engine can be told by what it answers, and not by its name.
            println!("RESULT mark {browser}: {:?}", text(&page.area, "ChromeAXNodeId"));
            println!("       {}: frame {}, far {}", page.version, page.framed.is_some(), page.far.is_some());
            let lots = if state == State::Covered && browser != "Safari" {
                let from = w.mark();
                say(page.who, &format!("lots {LOTS}"));
                waits(heard, from, &format!("{} Lots ", page.who), 5000);
                pause(3000);
                last(&page.area, "Item ")
            } else {
                None
            };
            if lots.is_some() {
                hides(state, &page, folder);
                for round in 0..ROUNDS * 2 {
                    for slow in [0, 500] {
                        w.signs(&page, state, slow, Sign::TwoLots, round, lots.as_ref());
                    }
                }
                shows(state, &page);
                say(page.who, "lots 0");
                pause(2000);
            }
            let mut since = clock::now();
            hides(state, &page, folder);
            for job in jobs(state, browser) {
                if state == State::Dark && clock::now().since(since) > DARK {
                    wakes_display();
                    hides(state, &page, folder);
                    since = clock::now();
                }
                let hidden = match state {
                    State::Back => out_of_sight(run).is_err(),
                    State::Dark => asleep(),
                    _ => out_of_sight(run).is_ok(),
                };
                if !hidden || locked() {
                    w.count(format!("VOID, {state:?}, {browser}: it wasn't hidden, or locked: {}", locked()));
                    hides(state, &page, folder);
                    continue;
                }
                match job {
                    Job::Nudge(slow, how, round) => w.nudges(&page, state, slow, how, round),
                    Job::Sign(slow, how, round) => w.signs(&page, state, slow, how, round, None),
                }
            }
            say(page.who, "slow 0");
            shows(state, &page);
        }
    }
    println!("\n==== counted");
    for (what, n) in &w.counts {
        println!("RESULT count {n}x {what}");
    }
    for (what, took) in &mut w.took {
        took.sort_unstable();
        println!("RESULT ms {what}: {} ({} to {})", took[took.len() / 2], took[0], took[took.len() - 1]);
    }
}

enum Job {
    Nudge(u64, Nudge, usize),
    Sign(u64, Sign, usize),
}

/// The hit test first, then the sign, then the other ways.
fn jobs(state: State, browser: &str) -> Vec<Job> {
    let mut all = Vec::new();
    let slows: &[u64] = if state == State::Minimised { &[0] } else { &[0, 500, 2000] };
    if state == State::Back {
        let signs =
            [(Sign::Two, [0, 500, 2000]), (Sign::Drawn, [0, 500, 2000]), (Sign::Fault, [0, 500, 2000])];
        for (how, slows) in signs {
            all.extend(slows.iter().flat_map(|s| (0..ROUNDS).map(move |n| Job::Sign(*s, how, n))));
        }
        return if browser == "Safari" { Vec::new() } else { all };
    }
    let idle = |how, times| (0..times).map(move |n| Job::Nudge(0, how, n));
    all.extend(idle(Nudge::Nothing, ROUNDS));
    if browser == "Safari" {
        // It is only looked at: is it ever old?
        for slow in slows.iter().filter(|s| **s > 0) {
            all.extend((0..ROUNDS).map(|n| Job::Nudge(*slow, Nudge::Nothing, n)));
        }
        return all;
    }
    all.extend(idle(Nudge::Press, TRIES));
    all.extend(idle(Nudge::HitOnce, ROUNDS));
    all.extend((0..ROUNDS).map(|n| Job::Sign(0, Sign::Drawn, n)));
    for slow in slows {
        all.extend((0..ROUNDS).map(|n| Job::Sign(*slow, Sign::Two, n)));
    }
    if state == State::Covered {
        for how in [Sign::One, Sign::Fault, Sign::Frame, Sign::FrameForPage, Sign::AfterAbort] {
            for slow in [0, 500] {
                all.extend((0..ROUNDS).map(|n| Job::Sign(slow, how, n)));
            }
        }
        all.extend((0..ROUNDS).map(|n| Job::Sign(0, Sign::Changing, n)));
    }
    use Nudge::{
        FocusWebArea, HitOnce, HitWebArea, IncrementText, Layout, Picture, PointerMove, ScrollButton,
        ScrollWebArea,
    };
    all.extend(slows.iter().filter(|s| **s > 0).flat_map(|s| (0..TRIES).map(|n| Job::Nudge(*s, HitOnce, n))));
    for how in
        [HitWebArea, IncrementText, Layout, ScrollWebArea, ScrollButton, PointerMove, Picture, FocusWebArea]
    {
        all.extend(idle(how, TRIES));
    }
    all
}

fn hides(state: State, page: &Page<'_>, folder: &Path) {
    match state {
        State::Covered => cover(folder),
        State::Back => return,
        State::Minimised => behind::minimise(page.run, CFBoolean::new(true)),
        State::Dark => sh("pmset displaysleepnow"),
    }
    pause(4000);
}

fn shows(state: State, page: &Page<'_>) {
    match state {
        State::Covered | State::Back => uncover(),
        State::Minimised => behind::minimise(page.run, CFBoolean::new(false)),
        State::Dark => wakes_display(),
    }
    pause(1500);
}
