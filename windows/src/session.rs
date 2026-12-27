//! What thirdhand knows about one running app. All use goes through its lock: one agent per app at a time.
use crate::mcp::{Fail, Res, fail};
use crate::sys::{self, App, Chord, hwnd};
use crate::uia::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BSTR;

pub struct Session {
    pub app: App,
    refs: HashMap<Key, u32>,
    next: u32,
    pub lines: Vec<String>,
    pub nodes: Vec<Node>,
    pub truncated: bool,
    rows: Rows,
    /// When the window was last read, until something is done to it.
    fresh: Option<Instant>,
    /// The field last clicked or typed in. Really focusing it would bring the app to the front, so that waits until a key needs it.
    aimed: Option<Key>,
    /// No key has been pressed in it since.
    placed: bool,
    /// It has once been waited for a page.
    waited: bool,
    /// What the window showed when its page was last waited for in vain.
    without: Option<Vec<String>>,
    /// Keeps the app from coming forward while it is worked on.
    pub quiet: Option<sys::Quiet>,
    /// What the pop-up just clicked offers.
    pub offered: Option<String>,
    /// Files this app was asked to open.
    pub files: Vec<PathBuf>,
    /// When each open document was last written, as of just before the last step.
    pub written: BTreeMap<String, SystemTime>,
}

/// Where a key would land.
#[derive(Default)]
pub struct Focus { pub button: bool, pub text: bool, pub multiline: bool, pub page: bool, pub name: String, pub value: String }

/// A menu item: a command of a classic menu, or an element.
pub enum Item { Command { window: isize, menu: isize, at: u32, id: u32 }, Element(El) }
impl Item {
    pub fn enabled(&self) -> bool {
        match self {
            Item::Command { menu, at, .. } => (unsafe { GetMenuState(HMENU(*menu as _), *at, MF_BYPOSITION) } & (MF_GRAYED | MF_DISABLED).0) == 0,
            Item::Element(e) => unsafe { e.0.CurrentIsEnabled() }.is_ok_and(|b| b.as_bool()),
        }
    }
    pub fn choose(&self) -> Res<()> {
        match self {
            Item::Command { window, id, .. } => unsafe { PostMessageW(Some(hwnd(*window)), WM_COMMAND, WPARAM(*id as usize), LPARAM(0)) }.map_err(|e| Fail(e.message())),
            Item::Element(e) => press(e, &[Way::Invoke, Way::Toggle, Way::Select, Way::Default]).map(|_| ()).map_err(|_| Fail("that menu item can't be chosen in the background".into())),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Way { Invoke, Toggle, Select, Expand, Default }

/// Act by the first pattern the control has. A button that opens a modal may answer only when that closes: don't wait for it.
fn press(e: &El, ways: &[Way]) -> Result<Way, Option<String>> {
    for way in ways.iter().copied() {
        let (tx, rx) = std::sync::mpsc::channel();
        let e = e.clone();
        std::thread::spawn(move || {
            let e = e;
            macro_rules! with { ($t:ty, $id:expr, $p:ident => $do:expr) => { match unsafe { e.0.GetCurrentPatternAs::<$t>($id) } { Ok($p) => Some(unsafe { $do }), Err(_) => None } } }
            let r = match way {
                Way::Invoke => with!(IUIAutomationInvokePattern, UIA_InvokePatternId, p => p.Invoke()),
                Way::Toggle => with!(IUIAutomationTogglePattern, UIA_TogglePatternId, p => p.Toggle()),
                Way::Select => with!(IUIAutomationSelectionItemPattern, UIA_SelectionItemPatternId, p => p.Select()),
                Way::Expand => with!(IUIAutomationExpandCollapsePattern, UIA_ExpandCollapsePatternId, p =>
                    if p.CurrentExpandCollapseState() == Ok(ExpandCollapseState_Expanded) { p.Collapse() } else { p.Expand() }),
                Way::Default => with!(IUIAutomationLegacyIAccessiblePattern, UIA_LegacyIAccessiblePatternId, p =>
                    if p.CurrentDefaultAction().is_ok_and(|a| !a.is_empty()) { p.DoDefaultAction() } else { Err(E_NOTIMPL.into()) }),
            };
            let _ = tx.send(r.map(|r| r.map_err(|e| (e.code(), e.message()))));
        });
        match rx.recv_timeout(Duration::from_millis(1500)) {
            Ok(None) => continue,
            Ok(Some(Err((c, _)))) if way == Way::Default && c == E_NOTIMPL => continue,
            // Timed out inside: the same late answer.
            Ok(Some(Err((c, _)))) if c.0 as u32 == UIA_E_TIMEOUT => return Ok(way),
            Ok(Some(Err((c, m)))) => return Err(Some(format!("{way:?} failed ({:#x} {m})", c.0))),
            Ok(Some(Ok(()))) | Err(_) => return Ok(way),
        }
    }
    Err(None)
}

pub fn describe(n: &Node) -> String {
    let clip = |s: &str| {
        let one = s.replace("\r\n", "⏎").replace(['\n', '\r'], "⏎");
        if one.chars().count() > 160 { one.chars().take(160).collect::<String>() + "…" } else { one }
    };
    let mut s = n.role.to_string();
    if !n.label.is_empty() { s += &format!(" \"{}\"", clip(&n.label)) }
    if n.secure { s += " (password)" } else if ["checkbox", "radiobutton"].contains(&n.role) { s += match n.value.as_str() { "1" => " on", "0" => " off", _ => " mixed" } }
    else if !n.value.is_empty() && n.value != n.label { s += &format!(" = \"{}\"", clip(&n.value)) }
    if !n.enabled { s += " disabled" }
    if n.selected { s += " selected" }
    s
}

/// A classic slider moved this way never tells its app.
fn tell_scroll(h: isize, at: i32) {
    unsafe {
        let Ok(up) = GetParent(hwnd(h)) else { return };
        // TBS_VERT is 2; 4 and 8: moved to a place, and done.
        let msg = if GetWindowLongW(hwnd(h), GWL_STYLE) & 2 != 0 { WM_VSCROLL } else { WM_HSCROLL };
        for (code, pos) in [(4, at), (8, 0)] { SendMessageTimeoutW(up, msg, WPARAM((pos as usize & 0xffff) << 16 | code), LPARAM(h), SMTO_ABORTIFHUNG, 1000, None); }
    }
}
/// Pages keep a space at the end as one that doesn't break.
fn newlines(s: &str) -> String { s.replace("\r\n", "\n").replace('\r', "\n").replace('\u{a0}', " ") }
fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }

/// Windows whose app draws everything itself: a key posted to them from outside is mostly ignored.
fn modern(class: &str) -> bool {
    ["ApplicationFrameWindow", "Windows.UI", "Microsoft.UI", "WinUI", "Notepad", "Chrome_", "Mozilla", "HwndWrapper", "RichEditD2DPT"].iter().any(|c| class.starts_with(c))
}

impl Session {
    pub fn new(app: App) -> Session {
        let files = sys::argument_files(app.pid);
        Session { app, refs: HashMap::new(), next: 1, lines: vec![], nodes: vec![], truncated: false, rows: Rows::new(), fresh: None, aimed: None, placed: false, waited: false, without: None, quiet: None, offered: None, files, written: BTreeMap::new() }
    }

    /// Chrome and the apps built on it.
    fn web(&self) -> Option<&sys::Win> { self.app.windows.iter().find(|w| w.class.starts_with("Chrome_WidgetWin")) }

    /// Reads the window. Chrome leaves a page out until something reads its window, and draws none in a window that is
    /// covered: then it is asked again until the page is there.
    pub fn wake(&mut self) {
        let Some(w) = self.web().map(|w| w.hwnd) else { return self.read(false) };
        // A minimised window takes what is done to it and shows none of it.
        let _quiet = (!self.app.in_front()).then(|| sys::Quiet::new(&self.app.windows));
        let folded = sys::unfold(w);
        let new = sys::uncover(self.app.pid);
        if folded { sys::uncover_again(self.app.pid); nap(200) }
        self.read(false);
        if !folded && !new && !self.pageless() { return }
        // Just started on a slow machine, a page takes more than three seconds. One that didn't come in ten may be empty: while the window shows the same, later calls hardly wait.
        let limit = if !self.waited { 10_000 } else if self.without.as_ref() == Some(&self.lines) { 800 } else { 3000 };
        self.waited = true;
        let (end, mut size) = (Instant::now() + Duration::from_millis(limit), 0);
        let mut again = Instant::now() + Duration::from_millis(700);
        while Instant::now() < end {
            let now = if self.pageless() { 0 } else { self.nodes.len() };
            if now > 0 && now == size { return }
            // Nothing in it at all: an empty page, or one that wasn't told.
            if now == 0 && Instant::now() > again { sys::uncover_again(self.app.pid); again += Duration::from_secs(1) }
            size = now;
            nap(50);
            self.read(false);
        }
        if self.pageless() { self.without = Some(self.lines.clone()) }
    }
    fn pageless(&self) -> bool { self.web().is_some() && !self.nodes.iter().any(|n| n.page && n.role != "webarea") }
    /// Goes with every window shown, or a browser without its page would look complete.
    pub fn unready(&self) -> &'static str {
        if self.pageless() && !self.lines.is_empty() { "\n(The page isn't readable yet: this is only the browser's own window. Look again. If it stays so, the page may be empty.)" } else { "" }
    }

    /// Something is about to change the window.
    pub fn touch(&mut self) { self.fresh = None }
    /// Read again unless that was done a moment ago and nothing has happened since.
    pub fn read_if_stale(&mut self) { if self.fresh.is_none_or(|t| t.elapsed() > Duration::from_millis(100)) { self.read(true) } }

    /// `light`: in a window with a long table, rows out of view are taken as they were.
    pub fn read(&mut self, light: bool) {
        let light = light && self.rows.values().any(|r| r.len() > 25);
        let mut w = Walk::new(4000, light, std::mem::take(&mut self.rows));
        self.app.windows = self.app.windows_now();
        for x in &self.app.windows { w.window(x.hwnd) }
        self.truncated = w.visited >= w.limit;
        let mut keep = HashMap::new();
        self.lines = w.out.iter().map(|n| {
            let mut line = " ".repeat(n.depth.min(12));
            if n.actionable {
                let r = *keep.entry(n.id.clone()).or_insert_with(|| self.refs.get(&n.id).copied().unwrap_or_else(|| { self.next += 1; self.next - 1 }));
                line += &format!("[e{r}] ");
            }
            line + &describe(n)
        }).collect();
        // What a light read left out keeps its ref.
        if light { for (k, r) in &self.refs { keep.entry(k.clone()).or_insert(*r); } }
        self.refs = keep;
        self.nodes = w.out;
        self.rows = w.rows;
        self.fresh = Some(Instant::now());
    }

    fn show(&self, n: &Node) -> String { format!("e{} {}", self.refs.get(&n.id).unwrap_or(&0), describe(n)) }

    /// A target is a ref (`e12`) or a control's exact label (`"Save"`). Never from an old read, so what is judged is what is clicked.
    pub fn find(&mut self, target: &str) -> Res<Node> {
        self.read_if_stale();
        self.find_now(target).or_else(|_| { self.read(false); self.find_now(target) })
    }
    fn find_now(&self, target: &str) -> Res<Node> {
        if let Some(r) = target.strip_prefix('e').and_then(|t| t.parse::<u32>().ok()) {
            return self.nodes.iter().find(|n| n.actionable && self.refs.get(&n.id) == Some(&r)).cloned().ok_or(Fail(format!("{target} isn't on screen; read again")));
        }
        let plain = |s: &str| s.to_lowercase().replace('…', "").replace("...", "").trim_matches(|c: char| c.is_whitespace() || c == ':').to_owned();
        let want = plain(target);
        let hits: Vec<&Node> = self.nodes.iter().filter(|n| n.actionable && plain(&n.label) == want).collect();
        match hits.len() {
            1 => Ok(hits[0].clone()),
            0 => {
                let near: Vec<String> = self.nodes.iter().filter(|n| n.actionable && n.label.to_lowercase().contains(&want)).take(5).map(|n| self.show(n)).collect();
                fail(format!("no control labelled \"{target}\"{}", if near.is_empty() { String::new() } else { format!(". Close: {}", near.join("; ")) }))
            }
            n => fail(format!("{n} controls labelled \"{target}\": {}. Use a ref", hits.iter().take(6).map(|n| self.show(n)).collect::<Vec<_>>().join("; "))),
        }
    }

    pub fn contains(&self, text: &str) -> bool {
        let t = text.to_lowercase();
        self.nodes.iter().any(|n| !n.secure && (n.label.to_lowercase().contains(&t) || n.value.to_lowercase().contains(&t)))
    }

    /// Re-read until two reads agree, so the answer isn't a half-drawn window. Given what the window showed before the last
    /// step, first wait for that step to show: another look costs an agent a second or more.
    pub fn settle(&mut self, seconds: f64, after: Option<&[String]>) {
        self.read(true);
        let patience = Instant::now() + Duration::from_millis(800);
        if let Some(old) = after {
            while self.lines == old && self.documents() == self.written && Instant::now() < patience { nap(25); self.read(true) }
        }
        // "Loading…", "Checking…": the app says it isn't done.
        let seen: HashSet<String> = after.unwrap_or(&self.lines).iter().cloned().collect();
        let busy = Instant::now() + Duration::from_secs(3);
        while Instant::now() < busy && self.lines.iter().zip(&self.nodes).any(|(l, n)| n.role == "text" && (n.value.ends_with('…') || n.value.ends_with("...")) && !seen.contains(l)) { nap(40); self.read(true) }
        let end = Instant::now() + Duration::from_secs_f64(seconds);
        while Instant::now() < end {
            let before = std::mem::take(&mut self.lines);
            nap(25);
            self.read(true);
            if self.lines == before { return }
        }
    }

    pub fn click(&mut self, n: &Node, open: bool) -> Res<()> {
        if !n.enabled { return fail(format!("{} is disabled", describe(n))) }
        if !open && is_text(n.role) {
            self.aimed = Some(n.id.clone());
            self.placed = true;
            if self.app.in_front() { let _ = unsafe { n.el.0.SetFocus() }; }
            return Ok(());
        }
        if !open && !n.page && n.role == "popupbutton" {
            let Some(names) = self.options(n) else { return fail(format!("{} can't be clicked in the background", describe(n))) };
            if !names.is_empty() { self.offered = Some(format!("{} offers: {}. Pick one with `choose`", describe(n), names.join(", "))) }
            return Ok(());
        }
        // Selecting these through UI Automation changes what they show without telling their app; a click in the background does both.
        if ["tab", "row"].contains(&n.role) && ["systabcontrol32", "listbox"].iter().any(|c| sys::class(hwnd(n.host)).to_lowercase().contains(c)) && self.poke(n) { return Ok(()) }
        let ways: &[Way] = match n.role {
            _ if open => &[Way::Invoke, Way::Default],
            "row" | "tab" | "radiobutton" => &[Way::Select, Way::Invoke, Way::Toggle, Way::Default],
            "popupbutton" => &[Way::Expand],
            _ => &[Way::Invoke, Way::Toggle, Way::Expand, Way::Select, Way::Default],
        };
        press(&n.el, ways).map(|_| ()).map_err(|why| Fail(match why {
            Some(w) => format!("{w} on {}", describe(n)),
            None => format!("{} can't be clicked in the background", describe(n)),
        }))
    }

    /// A click sent to the control's own window, where the control is drawn. The pointer stays where it is. False if it is out of view.
    fn poke(&self, n: &Node) -> bool {
        unsafe {
            let Ok(r) = n.el.0.CurrentBoundingRectangle() else { return false };
            let (h, mut p, mut c) = (hwnd(n.host), POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 }, RECT::default());
            if !windows::Win32::Graphics::Gdi::ScreenToClient(h, &mut p).as_bool() || GetClientRect(h, &mut c).is_err() || p.x < 0 || p.y < 0 || p.x >= c.right || p.y >= c.bottom { return false }
            let at = LPARAM((p.y << 16 | p.x & 0xffff) as isize);
            PostMessageW(Some(h), WM_LBUTTONDOWN, WPARAM(1), at).and_then(|_| PostMessageW(Some(h), WM_LBUTTONUP, WPARAM(0), at)).is_ok()
        }
    }

    pub fn type_text(&mut self, n: &Node, text: &str) -> Res<()> {
        if n.secure { return fail("thirdhand doesn't type passwords; ask the person") }
        if ["slider", "incrementor"].contains(&n.role) { return self.set_number(n, text) }
        if !is_text(n.role) { return fail(format!("{} isn't a text field", describe(n))) }
        if !n.enabled { return fail(format!("{} is disabled", describe(n))) }
        self.aimed = Some(n.id.clone());
        self.placed = true;
        if n.page && has_kids(&n.el.0) { return self.type_by_keys(n, text) }
        unsafe {
            if let Ok(p) = n.el.0.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
                p.SetValue(&BSTR::from(text)).map_err(|e| Fail(format!("couldn't type into {} ({})", describe(n), e.message())))?;
                let end = Instant::now() + Duration::from_millis(if n.page { 1000 } else { 500 });
                loop {
                    let now = value_of(&n.el.0).unwrap_or_default();
                    if newlines(&now) == newlines(text) {
                        // Only a rich text box has its text as parts, and it hasn't told its page of it.
                        if n.page && !text.is_empty() && has_kids(&n.el.0) { return self.type_by_keys(n, text) }
                        return Ok(());
                    }
                    if Instant::now() > end { return fail(format!("typed, but the field now holds \"{}\"", now.chars().take(80).collect::<String>())) }
                    nap(15);
                }
            }
        }
        fail(format!("{} takes no text in the background", describe(n)))
    }

    /// Puts the focus inside the page. Chrome then takes keys sent to its window while it stays behind.
    fn active(&self, n: &Node) -> Res<sys::Typist> {
        let w = self.web().ok_or(Fail("the app has no window".into()))?;
        let end = Instant::now() + Duration::from_secs(10);
        // It is the window the person is typing in.
        while self.app.in_front() && sys::typing() { if Instant::now() > end { return fail("the person is typing in this app. Try again in a few seconds") } nap(20) }
        let end = Instant::now() + Duration::from_millis(1000);
        // 1 is "take focus". UI Automation's own SetFocus brings Chrome to the front; this older way moves the focus in the page only.
        unsafe { n.el.0.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId).and_then(|p| p.Select(1)) }
            .map_err(|e| Fail(format!("couldn't focus {} ({})", describe(n), e.message())))?;
        while !unsafe { n.el.0.CurrentHasKeyboardFocus() }.is_ok_and(|b| b.as_bool()) { if Instant::now() > end { return fail(format!("couldn't focus {}", describe(n))) } nap(5) }
        Ok(sys::Typist(w.hwnd))
    }

    /// A rich text box shows a value it is given without telling its page, which would then save nothing. Typing does tell it.
    fn type_by_keys(&mut self, n: &Node, text: &str) -> Res<()> {
        let held = || newlines(&value_of(&n.el.0).unwrap_or_default());
        let a = self.active(n)?;
        if !held().is_empty() && let Some(all) = whole(&n.el.0) {
            // What is typed replaces what is selected.
            unsafe { all.Select() }.map_err(|e| Fail(format!("couldn't select what {} holds ({})", describe(n), e.message())))?;
            let end = Instant::now() + Duration::from_millis(500);
            while picked(&n.el.0).is_empty() { if Instant::now() > end { return fail(format!("couldn't select what {} holds", describe(n))) } nap(5) }
            if text.is_empty() { a.erase() }
        }
        a.write(text);
        let end = Instant::now() + Duration::from_millis(2000 + text.len() as u64 * 2);
        loop {
            let now = held();
            if now == newlines(text) || now.trim_end() == newlines(text).trim_end() { return Ok(()) }
            if Instant::now() > end { return fail(format!("typed, but the field now holds \"{}\"", now.chars().take(80).collect::<String>())) }
            nap(10);
        }
    }

    /// A plain key to the page's field last clicked or typed in, in the background. None if there is no such field.
    pub fn press_behind(&mut self, k: &Chord) -> Option<Res<()>> {
        self.read_if_stale();
        let n = self.aim().filter(|n| n.page)?.clone();
        self.hush();
        let w = self.web()?.hwnd;
        let placed = std::mem::take(&mut self.placed);
        Some(self.active(&n).and_then(|_a| {
            // Typing or focusing this way leaves all the text selected, and the key would replace it: it goes at the end.
            if placed && let Some(all) = whole(&n.el.0) && !picked(&n.el.0).is_empty() {
                let _ = unsafe { all.MoveEndpointByRange(TextPatternRangeEndpoint_Start, &all, TextPatternRangeEndpoint_End).and_then(|_| all.Select()) };
                let end = Instant::now() + Duration::from_millis(300);
                while !picked(&n.el.0).is_empty() && Instant::now() < end { nap(5) }
            }
            k.post(w)?; nap(60); Ok(()) }))
    }

    /// Sliders and steppers: set outright.
    fn set_number(&mut self, n: &Node, text: &str) -> Res<()> {
        let Ok(want) = text.trim().parse::<f64>() else { return fail(format!("{} takes a number", describe(n))) };
        if !n.enabled { return fail(format!("{} is disabled", describe(n))) }
        unsafe {
            let p = n.el.0.GetCurrentPatternAs::<IUIAutomationRangeValuePattern>(UIA_RangeValuePatternId).map_err(|_| Fail(format!("{} can't be set in the background", describe(n))))?;
            if let (Ok(lo), Ok(hi)) = (p.CurrentMinimum(), p.CurrentMaximum()) && lo < hi && !(lo..=hi).contains(&want) { return fail(format!("it goes from {lo} to {hi}")) }
            p.SetValue(want).map_err(|e| Fail(format!("couldn't set {} ({})", describe(n), e.message())))?;
            if n.hwnd != 0 && sys::class(hwnd(n.hwnd)).to_lowercase().contains("trackbar") { tell_scroll(n.hwnd, want as i32) }
            let end = Instant::now() + Duration::from_millis(300);
            loop {
                let now = p.CurrentValue().unwrap_or(f64::NAN);
                if (now - want).abs() < 1e-6 { return Ok(()) }
                if Instant::now() > end { return fail(format!("{} stopped at {now}", describe(n))) }
                nap(10);
            }
        }
    }

    /// The one option with these whole words in it: "42" for "Build 42". Only the words asked for were judged, so never one that needs asking about.
    fn partly(asked: &str, options: &[&str]) -> Option<usize> {
        let words = |s: &str| format!(" {} ", s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "));
        let want = words(asked);
        let hits: Vec<usize> = (0..options.len()).filter(|i| words(options[*i]).contains(&want)).collect();
        (want != "  " && hits.len() == 1 && !crate::guard::risky(options[hits[0]]) && !crate::guard::commits(options[hits[0]]) && !crate::guard::vague(options[hits[0]])).then(|| hits[0])
    }

    fn items(root: &IUIAutomationElement) -> Vec<(String, El)> {
        unsafe {
            uia().api.CreatePropertyCondition(UIA_ControlTypePropertyId, &UIA_ListItemControlTypeId.0.into()).and_then(|c| root.FindAll(TreeScope_Descendants, &c))
                .map(|a| (0..a.Length().unwrap_or(0)).filter_map(|i| a.GetElement(i).ok()).map(|e| (e.CurrentName().map(|b| b.to_string()).unwrap_or_default(), El(e))).collect()).unwrap_or_default()
        }
    }
    /// Some apps show the options outside the control.
    fn items_elsewhere(&self) -> Vec<(String, El)> { self.app.windows_now().iter().filter_map(|w| unsafe { uia().api.ElementFromHandle(hwnd(w.hwnd)) }.ok()).flat_map(|e| Self::items(&e)).collect() }

    /// What a pop-up offers. Its list is closed again: left open, it would lie over the person's window until someone closed it.
    fn options(&self, n: &Node) -> Option<Vec<String>> {
        let expand = unsafe { n.el.0.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId) }.ok()?;
        let others: HashSet<Vec<i32>> = self.items_elsewhere().iter().map(|i| runtime_id(&i.1.0)).collect();
        let _ = unsafe { expand.Expand() };
        let (mut names, end) = (vec![], Instant::now() + Duration::from_secs(1));
        while names.is_empty() && Instant::now() < end {
            let mut found = Self::items(&n.el.0);
            if found.is_empty() { found = self.items_elsewhere(); found.retain(|i| !others.contains(&runtime_id(&i.1.0))) }
            names = found.into_iter().map(|i| i.0).filter(|t| !t.is_empty()).collect();
            if names.is_empty() { nap(20) }
        }
        // Nothing to choose from: it opened something else, which the click was for.
        if names.is_empty() { return Some(names) }
        let _ = unsafe { expand.Collapse() };
        let end = Instant::now() + Duration::from_secs(1);
        while unsafe { expand.CurrentExpandCollapseState() } == Ok(ExpandCollapseState_Expanded) && Instant::now() < end { nap(10) }
        Some(names)
    }

    pub fn choose(&mut self, n: &Node, option: &str) -> Res<()> {
        if !n.enabled { return fail(format!("{} is disabled", describe(n))) }
        let u = &uia().api;
        let list = Self::items;
        let id = |e: &El| runtime_id(&e.0);
        let elsewhere = || self.items_elsewhere();
        let expand = unsafe { n.el.0.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId) }.map_err(|_| Fail(format!("{} opened no menu", describe(n))))?;
        let state = || unsafe { expand.CurrentExpandCollapseState() }.unwrap_or(ExpandCollapseState_Collapsed);
        let shows = || value_of(&n.el.0).unwrap_or_default();
        let held = shows();
        let was_open = state() == ExpandCollapseState_Expanded;
        // Rows that were there before are another list's.
        let others: HashSet<Vec<i32>> = if was_open { HashSet::new() } else { elsewhere().iter().map(|i| id(&i.1)).collect() };
        // A page's list closes again at once if the page hasn't got the focus.
        if n.page && !was_open { let _ = self.active(n); }
        if !was_open { let _ = unsafe { expand.Expand() }; }
        // A list that is still closing could swallow the next choice.
        let close = |chosen: bool| {
            // A list the page draws is closed by the page, a moment later; closing it then would open it again.
            let end = Instant::now() + Duration::from_millis(if chosen { 400 } else { 0 });
            while state() == ExpandCollapseState_Expanded && Instant::now() < end { nap(10) }
            if state() != ExpandCollapseState_Collapsed { let _ = unsafe { expand.Collapse() }; }
            let end = Instant::now() + Duration::from_secs(1);
            while state() == ExpandCollapseState_Expanded && Instant::now() < end { nap(10) }
        };
        let end = Instant::now() + Duration::from_secs(if n.page { 3 } else { 2 });
        let mut again = Instant::now() + Duration::from_millis(700);
        while Instant::now() < end {
            // A press can get lost. Not sooner: a second one while a busy Chrome is still opening its list closes it.
            if n.page && Instant::now() > again && state() == ExpandCollapseState_Collapsed {
                again = Instant::now() + Duration::from_millis(700);
                let _ = unsafe { expand.Expand() };
            }
            let mut items = list(&n.el.0);
            let mut own = !items.is_empty();
            if !own {
                items = elsewhere();
                items.retain(|i| !others.contains(&id(&i.1)));
                // A page's ordinary lists have items too, but those can't be selected.
                if n.page {
                    let up = |e: &El| unsafe { u.ControlViewWalker().and_then(|w| w.GetParentElement(&e.0)) }.ok();
                    items.retain(|i| unsafe { i.1.0.GetCurrentPattern(UIA_SelectionItemPatternId) }.is_ok());
                    let mut lists: Vec<_> = items.iter().filter_map(|i| up(&i.1)).map(|e| runtime_id(&e)).collect();
                    lists.dedup();
                    own = lists.len() == 1;
                }
            }
            let names: Vec<&str> = items.iter().map(|i| i.0.as_str()).collect();
            let exact = names.iter().position(|t| t.to_lowercase() == option.to_lowercase());
            // Part of a name isn't enough where the rows may be another list's.
            if let Some(at) = exact.or_else(|| if own || !was_open { Self::partly(option, &names) } else { None }) {
                let (name, e) = &items[at];
                let drawn = n.page && unsafe { e.0.CurrentAriaRole() }.is_ok_and(|r| r == "option");
                let r = press(e, &[Way::Select, Way::Invoke, Way::Default]);
                // Chrome calls the options of a real drop-down list items.
                close(drawn);
                // A classic pop-up changed this way shows the option but never tells its app.
                if n.hwnd != 0 && sys::class(hwnd(n.hwnd)).to_lowercase().contains("combobox") {
                    unsafe {
                        let id = GetDlgCtrlID(hwnd(n.hwnd)) as usize & 0xffff;
                        if let Ok(up) = GetParent(hwnd(n.hwnd)) {
                            for what in [CBN_SELENDOK, CBN_SELCHANGE] { SendMessageTimeoutW(up, WM_COMMAND, WPARAM((what as usize) << 16 | id), LPARAM(n.hwnd), SMTO_ABORTIFHUNG, 1000, None); }
                        }
                    }
                }
                r.map_err(|_| Fail(format!("couldn't choose \"{name}\"")))?;
                // A control that opens a list of commands shows none of them.
                if names.contains(&held.as_str()) {
                    let end = Instant::now() + Duration::from_secs(1);
                    while shows() != *name { if Instant::now() > end { return fail(format!("chose \"{name}\", but it still shows \"{}\"", shows())) } nap(10) }
                }
                return Ok(());
            }
            if !items.is_empty() {
                close(false);
                return fail(format!("no option \"{option}\"; there are: {}", names.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ")));
            }
            nap(20);
        }
        close(false);
        fail(format!("{} opened no menu", describe(n)))
    }

    /// Until `quiet` is dropped, the app stays where it is. Most windows that draw everything themselves don't need it; Chrome does.
    pub fn hush(&mut self) {
        if self.quiet.is_none() && !self.app.in_front() { self.quiet = Some(sys::Quiet::new(&self.app.windows.iter().filter(|w| !modern(&w.class) || w.class.starts_with("Chrome_WidgetWin")).cloned().collect::<Vec<_>>())) }
    }

    // MARK: menus

    fn menu_text(m: HMENU, at: u32) -> (String, String) {
        let mut b = [0u16; 512];
        let n = unsafe { GetMenuStringW(m, at, Some(&mut b), MF_BYPOSITION) };
        let t = String::from_utf16_lossy(&b[..n.max(0) as usize]).replace("&&", "\u{1}").replace('&', "").replace('\u{1}', "&");
        t.split_once('\t').map(|(a, b)| (a.to_owned(), b.to_owned())).unwrap_or((t, String::new()))
    }
    fn classic_menu(&self) -> Option<(isize, HMENU)> {
        self.app.windows.iter().filter(|w| w.class != "#32770").find_map(|w| { let m = unsafe { GetMenu(hwnd(w.hwnd)) }; (!m.is_invalid() && unsafe { GetMenuItemCount(Some(m)) } > 0).then_some((w.hwnd, m)) })
    }

    pub fn menu_item(&mut self, path: &str) -> Res<Item> {
        let parts: Vec<&str> = path.split('>').map(str::trim).collect();
        let plain = |s: &str| s.to_lowercase().replace("...", "…");
        let none = |part: &str, names: Vec<String>| fail(format!("no menu item \"{part}\"; there are: {}", names.into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(", ")));
        if let Some((window, mut m)) = self.classic_menu() {
            for (i, part) in parts.iter().enumerate() {
                let names: Vec<String> = (0..unsafe { GetMenuItemCount(Some(m)) } as u32).map(|k| Self::menu_text(m, k).0).collect();
                let Some(at) = names.iter().position(|n| plain(n) == plain(part)) else { return none(part, names) };
                let sub = unsafe { GetSubMenu(m, at as i32) };
                if i == parts.len() - 1 {
                    if !sub.is_invalid() { return fail(format!("\"{path}\" is a menu, not an item")) }
                    return Ok(Item::Command { window, menu: m.0 as isize, at: at as u32, id: unsafe { GetMenuItemID(m, at as i32) } });
                }
                if sub.is_invalid() { return fail(format!("\"{part}\" has no menu")) }
                // Apps bring their items up to date when a menu is about to open.
                unsafe { SendMessageTimeoutW(hwnd(window), WM_INITMENUPOPUP, WPARAM(sub.0 as usize), LPARAM(at as isize), SMTO_ABORTIFHUNG, 500, None) };
                m = sub;
            }
        }
        self.read(true);
        if !self.nodes.iter().any(|n| n.role == "menuitem") { return fail("the app has no menu bar") }
        let mut opened: Option<Node> = None;
        for (i, part) in parts.iter().enumerate() {
            let end = Instant::now() + Duration::from_millis(if i == 0 { 0 } else { 1500 });
            let hit = loop {
                let items: Vec<&Node> = self.nodes.iter().filter(|n| n.role == "menuitem").collect();
                if let Some(n) = items.iter().rev().find(|n| plain(&n.label) == plain(part)) { break (*n).clone() }
                if Instant::now() > end {
                    let names = items.iter().map(|n| n.label.clone()).collect();
                    if let Some(o) = &opened { let _ = press(&o.el, &[Way::Expand]); }
                    return none(part, names);
                }
                nap(25);
                self.read(true);
            };
            if i == parts.len() - 1 { return Ok(Item::Element(hit.el)) }
            if !hit.open && press(&hit.el, &[Way::Expand, Way::Invoke]).is_err() { return fail(format!("\"{part}\" didn't open")) }
            opened = Some(hit);
            self.read(true);
        }
        fail("no menu path")
    }

    /// The menu item a shortcut stands for: judged like choosing it, and it works in the background, where keys often don't.
    pub fn shortcut(&self, k: &Chord) -> Option<(Item, String)> {
        if k.plain() { return None }
        let same = |t: &str| !t.is_empty() && Chord::new(t).is_ok_and(|c| (c.ctrl, c.shift, c.alt, c.key) == (k.ctrl, k.shift, k.alt, k.key));
        fn search(window: isize, m: HMENU, same: &dyn Fn(&str) -> bool, depth: u32) -> Option<(Item, String)> {
            (0..unsafe { GetMenuItemCount(Some(m)) }.max(0) as u32).find_map(|at| {
                let (name, key) = Session::menu_text(m, at);
                if same(&key) { return Some((Item::Command { window, menu: m.0 as isize, at, id: unsafe { GetMenuItemID(m, at as i32) } }, name)) }
                let sub = unsafe { GetSubMenu(m, at as i32) };
                if sub.is_invalid() || depth > 5 { None } else { search(window, sub, same, depth + 1) }
            })
        }
        if let Some((w, m)) = self.classic_menu() && let Some(hit) = search(w, m, &same, 0) { return Some(hit) }
        self.nodes.iter().find(|n| same(&n.shortcut)).map(|n| (Item::Element(n.el.clone()), n.label.clone()))
    }

    // MARK: keys

    fn thread_focus(&self) -> Option<isize> {
        let top = self.app.windows.first()?;
        let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        unsafe { GetGUIThreadInfo(GetWindowThreadProcessId(hwnd(top.hwnd), None), &mut g).ok()? };
        (!g.hwndFocus.is_invalid()).then_some(g.hwndFocus.0 as isize)
    }
    fn aim(&self) -> Option<&Node> { self.aimed.as_ref().and_then(|a| self.nodes.iter().find(|n| n.id == *a)) }

    /// Where a plain key can be sent in the background, if the app takes keys that way.
    pub fn key_window(&self) -> Option<isize> {
        let top = self.app.windows.first()?;
        if modern(&top.class) { return None }
        if let Some(n) = self.aim() { return (n.hwnd != 0).then_some(n.hwnd) }
        match self.thread_focus() { Some(h) if modern(&sys::class(hwnd(h))) => None, Some(h) => Some(h), None => Some(top.hwnd) }
    }

    pub fn focus(&self) -> Option<Focus> {
        let u = &uia().api;
        unsafe {
            let live = || u.GetFocusedElement().ok().filter(|_| self.app.in_front());
            let e = live().or_else(|| self.aim().map(|n| n.el.0.clone())).or_else(|| self.nodes.iter().find(|n| n.focused).map(|n| n.el.0.clone()))
                .or_else(|| self.thread_focus().and_then(|h| u.ElementFromHandle(hwnd(h)).ok()))?;
            let kind = e.CurrentControlType().unwrap_or_default();
            let mut f = Focus { button: [UIA_ButtonControlTypeId, UIA_SplitButtonControlTypeId, UIA_HyperlinkControlTypeId].contains(&kind), name: e.CurrentName().map(|b| b.to_string()).unwrap_or_default(), ..Default::default() };
            let editable = value_of(&e).is_some() && e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).and_then(|p| p.CurrentIsReadOnly()).is_ok_and(|r| !r.as_bool());
            f.text = kind == UIA_EditControlTypeId || [UIA_DocumentControlTypeId, UIA_ComboBoxControlTypeId].contains(&kind) && editable;
            if f.text && !e.CurrentIsPassword().map(|b| b.as_bool()).unwrap_or(true) { f.value = value_of(&e).unwrap_or_default() }
            f.multiline = e.CurrentAriaProperties().is_ok_and(|a| a.to_string().contains("multiline=true"));
            if let Ok(w) = u.ControlViewWalker() {
                let mut at = e;
                for _ in 0..60 {
                    let Ok(up) = w.GetParentElement(&at) else { break };
                    if up.CurrentControlType() == Ok(UIA_DocumentControlTypeId) { f.page = true; break }
                    at = up;
                }
            }
            Some(f)
        }
    }

    /// The button Return would press.
    pub fn default_button(&self) -> Option<String> {
        // STATE_SYSTEM_DEFAULT. Asked only here: it would add a quarter to every read.
        let default = |n: &&Node| n.role == "button" && n.enabled && unsafe { n.el.0.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId).and_then(|p| p.CurrentState()) }.is_ok_and(|s| s & 0x100 != 0);
        self.nodes.iter().find(default).map(|n| n.label.clone())
            // A dialog that doesn't say: assume its vaguest button.
            .or_else(|| self.nodes.iter().any(|n| n.dialog).then(String::new))
    }

    /// The app is in front: put its focus where the agent aimed.
    pub fn take_focus(&mut self) -> Res<()> {
        self.read(true);
        let Some(n) = self.aim().cloned() else { return Ok(()) };
        let what = describe(&n);
        unsafe { n.el.0.SetFocus() }.map_err(|e| Fail(format!("couldn't focus {what} ({}), so the key wasn't sent", e.message())))?;
        let end = Instant::now() + Duration::from_millis(500);
        while Instant::now() < end { if unsafe { n.el.0.CurrentHasKeyboardFocus() }.is_ok_and(|b| b.as_bool()) { return Ok(()) } nap(10) }
        fail(format!("{what} didn't take the focus, so the key wasn't sent"))
    }

    // MARK: documents

    fn shows(&self, p: &std::path::Path) -> bool {
        let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        !name.is_empty() && (self.app.windows.iter().any(|w| sys::title(w.hwnd).to_lowercase().contains(&name)) || self.nodes.iter().any(|n| n.role == "tab" && n.label.to_lowercase().contains(&name)))
    }
    /// Files known to be open here, and when each was last written. Windows doesn't say which file a window shows: only those
    /// opened through thirdhand or named on the app's command line are known.
    pub fn documents(&self) -> BTreeMap<String, SystemTime> {
        self.files.iter().filter(|p| self.shows(p)).filter_map(|p| Some((p.to_string_lossy().into_owned(), p.metadata().ok()?.modified().ok()?))).collect()
    }
    /// The file open in the front window.
    pub fn document(&self) -> Option<String> {
        let t = sys::title(self.app.windows.first()?.hwnd).to_lowercase();
        self.files.iter().find(|p| p.file_name().is_some_and(|n| t.contains(&n.to_string_lossy().to_lowercase()))).map(|p| p.to_string_lossy().into_owned())
    }
}
