//! The background process: serves MCP on the pipe and carries out plans. The Windows side of Sources/Host.swift.
use crate::mcp::{Call, Fail, Res, Step, fail};
use crate::session::{Item, Session, describe};
use crate::uia::Key;
use crate::{ask, guard, sys};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, TryLockError};
use std::time::{Duration, Instant, SystemTime};

pub struct Host {
    sessions: Mutex<HashMap<u32, Arc<Mutex<Session>>>>,
    /// For tests with nobody at the screen: every question is answered no. There is no way to answer yes.
    pub refuse_all: bool,
    pub stop_key: OnceLock<&'static str>,
}

pub fn home() -> PathBuf { PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join(".thirdhand") }
/// A file, so restarting doesn't undo a stop.
fn stop_file() -> PathBuf { home().join("stopped") }
pub fn stop() { let _ = std::fs::write(stop_file(), ""); }
fn stopped() -> bool { stop_file().exists() }
fn halt(call: &Call) -> Res<()> {
    if stopped() { return fail("stopped by the person; don't retry until they resume") }
    if call.cancelled() { return fail("cancelled") }
    Ok(())
}
fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }

/// A step with its control found and the person asked.
struct Aim { node: Option<crate::uia::Node>, chord: Option<sys::Chord>, allowed: Option<String> }

/// Whose window is in front, and giving it back. An agent has the front only while a step needs it, one agent at a time.
struct Front { one: Option<MutexGuard<'static, ()>>, theirs: isize, pid: u32, checked: u64 }
static ONE_FRONT: Mutex<()> = Mutex::new(());
impl Front {
    fn new(pid: u32) -> Front { Front { one: None, theirs: sys::front_window(), pid, checked: sys::now() } }
    /// Wait for a turn, and for a pause in the person's typing: keys typed now would land in the app that comes forward.
    fn claim(&mut self, call: &Call, patience: f64) -> Res<()> {
        let end = Instant::now() + Duration::from_secs(15);
        while self.one.is_none() {
            match ONE_FRONT.try_lock() {
                Ok(g) => self.one = Some(g),
                Err(TryLockError::Poisoned(p)) => self.one = Some(p.into_inner()),
                Err(_) if Instant::now() > end => return fail("another app is being worked in front. Try again in a few seconds"),
                Err(_) => { halt(call)?; nap(20) }
            }
        }
        let end = Instant::now() + Duration::from_secs_f64(patience);
        while sys::typing() {
            if Instant::now() > end { return fail("it needs the app in front, and the person is typing. Try again in a few seconds") }
            halt(call)?;
            nap(20);
        }
        self.theirs = sys::front_window();
        self.checked = sys::now();
        Ok(())
    }
    fn bring(&mut self, s: &mut Session, call: &Call) -> Res<()> {
        if self.one.is_some() && s.app.in_front() { return Ok(()) }
        self.claim(call, 10.0)?;
        s.quiet = None;
        s.app.windows = s.app.windows_now();
        let Some(w) = s.app.windows.first() else { return fail("the app has no window") };
        if !sys::to_front(w.hwnd, Duration::from_millis(1000)) && !s.app.in_front() { return fail("Windows didn't bring the app forward") }
        nap(60);
        Ok(())
    }
    /// If the app is in front and the person didn't put it there, put their window back. A click or an Alt+Tab since the
    /// last look may have been them choosing it: then it is theirs.
    fn give_back(&mut self) {
        let (now, since) = (sys::front_window(), std::mem::replace(&mut self.checked, sys::now()));
        if now == 0 { return }
        if sys::app_of(now) != self.pid || sys::switched_since(since) { self.theirs = now }
        else if self.theirs != 0 && sys::app_of(self.theirs) != self.pid { sys::to_front(self.theirs, Duration::from_millis(300)); }
    }
    /// The same, and let another agent have its turn.
    fn keep(&mut self) { self.give_back(); self.one = None }
}
impl Drop for Front { fn drop(&mut self) { self.give_back() } }

impl Host {
    pub fn new(refuse_all: bool) -> Arc<Host> { Arc::new(Host { sessions: Default::default(), refuse_all, stop_key: OnceLock::new() }) }

    // MARK: for the person

    pub fn control(&self, what: &str) -> Res<String> {
        match what {
            "status" => Ok(format!("accessibility: granted (Windows needs no permission)\nstopped: {}\nstop key: {}",
                if stopped() { "yes (`thirdhand resume` asks you)" } else { "no" }, self.stop_key.get().unwrap_or(&"none; use `thirdhand stop`"))),
            "setup" => Ok("nothing to set up: Windows needs no permission for this".into()),
            "stop" => { stop(); Ok("stopped".into()) }
            "resume" => {
                if !stopped() { return Ok("not stopped".into()) }
                if self.refuse_all || !ask::confirm("Let agents use your apps again?", "You stopped thirdhand.", &|| false) { return fail("the person kept it stopped") }
                std::fs::remove_file(stop_file()).map_err(|e| Fail(e.to_string()))?;
                Ok("resumed".into())
            }
            "quit" => { std::thread::spawn(|| { nap(100); sys::end() }); Ok("bye".into()) }
            _ => fail("unknown command"),
        }
    }

    // MARK: tools

    pub fn tool(&self, name: &str, args: &Value, call: &Call) -> (String, bool) {
        let began = Instant::now();
        let app = args["app"].as_str().unwrap_or("");
        let go = || -> Res<String> {
            halt(call)?;
            if name == "act" {
                let steps = args["steps"].as_array().filter(|s| !s.is_empty() && !app.is_empty()).ok_or(Fail("`act` needs `app` and `steps`".into()))?;
                let plan = steps.iter().map(Step::new).collect::<Res<Vec<_>>>()?; // a typo fails before anything is clicked
                let s = self.session(app)?;
                let mut s = Self::with(&s, call)?;
                self.act(&mut s, &plan, call)
            } else if app.is_empty() { Ok(Self::apps()) } else { self.look(app, args["file"].as_str(), args["filter"].as_str(), call) }
        };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(go)).unwrap_or_else(|_| fail("thirdhand itself failed at this; look again before going on"));
        let failed = r.is_err();
        log(name, args, failed, began);
        (r.unwrap_or_else(|f| f.0), failed)
    }

    fn apps() -> String {
        let all = sys::apps();
        let twin = |a: &sys::App| all.iter().any(|b| b.pid != a.pid && b.name == a.name);
        let mut rows: Vec<String> = all.iter().map(|a| format!("{}\t{}{}{}{}", a.name, if a.id.package.is_empty() { &a.id.exe } else { &a.id.package },
            if twin(a) { format!("\tone of several: use {} as the app", a.pid) } else { String::new() },
            if guard::blocks(&a.id) || Self::console(a) { "\toff limits" } else { "" }, if a.in_front() { "\tin front" } else { "" })).collect();
        rows.sort();
        rows.dedup();
        rows.join("\n")
    }
    /// A console window is reported as belonging to the program running in it.
    fn console(a: &sys::App) -> bool { a.windows.iter().any(|w| ["ConsoleWindowClass", "CASCADIA_HOSTING_WINDOW_CLASS", "PseudoConsoleWindow"].contains(&w.class.as_str())) }

    fn session(&self, name: &str) -> Res<Arc<Mutex<Session>>> {
        let Some(app) = sys::find(name) else {
            // Say so now rather than after the agent asks for it to be opened.
            if let Ok(l) = sys::resolve(name) && l.identities().iter().any(guard::blocks) { return fail(format!("{name} is off limits to agents")) }
            return fail(format!("\"{name}\" isn't running; `look` opens it"));
        };
        if guard::blocks(&app.id) || Self::console(&app) { return fail(format!("{name} is off limits to agents")) }
        let mut all = self.sessions.lock().unwrap();
        if let Some(s) = all.get(&app.pid) && s.try_lock().map(|s| s.app.id.path == app.id.path).unwrap_or(true) { return Ok(s.clone()) }
        all.retain(|pid, _| sys::image(*pid).is_some());
        let s = Arc::new(Mutex::new(Session::new(app.clone())));
        all.insert(app.pid, s.clone());
        Ok(s)
    }

    /// One agent per app at a time.
    fn with<'a>(s: &'a Mutex<Session>, call: &Call) -> Res<MutexGuard<'a, Session>> {
        let end = Instant::now() + Duration::from_secs(60);
        loop {
            match s.try_lock() {
                Ok(g) => return Ok(g),
                Err(TryLockError::Poisoned(p)) => return Ok(p.into_inner()),
                Err(_) => {}
            }
            halt(call)?;
            if Instant::now() > end { return fail("another agent is using this app") }
            nap(20);
        }
    }

    /// Open an app, or a file in it. Everything is checked before anything starts.
    fn launch(&self, name: &str, file: Option<&str>, call: &Call, front: &mut Front) -> Res<()> {
        let running = sys::find(name);
        let what = match &running {
            Some(a) if guard::blocks(&a.id) || Self::console(a) => return fail(format!("{name} is off limits to agents")),
            Some(a) if a.id.package.is_empty() => sys::Launch::Program(a.id.path.clone().unwrap_or_default()),
            Some(a) => sys::resolve(&a.id.package)?,
            None => sys::resolve(name)?,
        };
        let ids = what.identities();
        if ids.iter().any(guard::blocks) { return fail(format!("{name} is off limits to agents")) }
        if running.is_none() && let sys::Launch::Program(p) = &what && !guard::installed(p) { return fail(format!("{name} isn't where apps are installed, so it won't be opened")) }
        let file = match file {
            None => None,
            Some(f) => {
                let b = f.as_bytes();
                // A plain local path: no shares, devices or streams.
                let local = b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/') && !f[2..].contains([':', '"']);
                let p = PathBuf::from(f.replace('/', "\\"));
                if !local || std::fs::metadata(&p).is_err() { return fail(format!("no readable file at {f}; give its absolute path")) }
                Some(p)
            }
        };
        if ids.iter().any(|i| i.exe == "explorer.exe") {
            match &file {
                None => return fail("give Explorer a folder to show, as `file`"),
                // Explorer runs what it opens.
                Some(f) if !f.is_dir() => self.ask("File Explorer", "", &format!("open “{}”", f.display()), call)?,
                _ => {}
            }
        }
        // Some apps come forward as they open: not into the person's typing.
        front.claim(call, 5.0)?;
        sys::launch(&what, file.as_deref())
    }

    fn look(&self, name: &str, file: Option<&str>, filter: Option<&str>, call: &Call) -> Res<String> {
        let opened = file.is_some() || sys::find(name).is_none();
        if opened {
            let mut front = Front::new(0);
            self.launch(name, file, call, &mut front)?;
            let stem = file.map(|f| f.replace('/', "\\").rsplit('\\').next().unwrap_or("").to_lowercase());
            let mut end = Instant::now() + Duration::from_secs(8);
            let mut there = false;
            loop {
                halt(call)?;
                if let Some(a) = sys::find(name) {
                    front.pid = a.pid;
                    if a.in_front() { front.give_back() }
                    if stem.as_ref().is_none_or(|n| a.windows.iter().any(|w| sys::title(w.hwnd).to_lowercase().contains(n))) {
                        // It may still come forward just after its window shows.
                        if !there { there = true; end = Instant::now() + Duration::from_millis(400) }
                    }
                }
                if there && Instant::now() > end { break }
                // Not every app says which file a window shows.
                if Instant::now() > end { if file.is_some() && sys::find(name).is_some() { break } return Ok("open, with no window yet".into()) }
                nap(15);
            }
        }
        let s = self.session(name)?;
        let mut s = Self::with(&s, call)?;
        if let Some(f) = file {
            let p = PathBuf::from(f.replace('/', "\\"));
            if !s.files.contains(&p) { s.files.push(p) }
        }
        s.app.windows = s.app.windows_now();
        s.wake();
        if opened { s.settle(1.0, None); s.read(false) }
        if s.lines.is_empty() { return Ok("(no window, or the app shows nothing to accessibility)".into()) }
        let mut shown = s.lines.clone();
        if let Some(q) = filter.map(str::to_lowercase).filter(|q| !q.is_empty()) {
            shown.retain(|l| l.to_lowercase().contains(&q));
            if shown.is_empty() { return Ok(format!("nothing matches \"{q}\" ({} lines in all){}", s.lines.len(), s.unready())) }
        }
        Ok(fence(&s, &shown, "look with a `filter`") + if s.truncated { "\n(cut short: the window is very large; use `filter`)" } else { "" })
    }

    fn act(&self, s: &mut Session, plan: &[Step], call: &Call) -> Res<String> {
        s.app.windows = s.app.windows_now();
        s.wake();
        let (before, count) = (s.lines.iter().cloned().collect::<HashSet<_>>(), s.lines.len());
        let mut old = s.lines.clone();
        let files = s.documents();
        s.written = files.clone();
        let last = plan.iter().rposition(|p| p.verb != "wait" && p.verb != "front");
        let mut front = Front::new(s.app.pid);
        let mut held = false;
        // What the app said after each step, since a message can be gone again by the end.
        let mut heard: Vec<(usize, String)> = vec![];
        // The controls steps changed, as each left them: by the end they may be out of view, on another tab.
        let mut set: Vec<(usize, Key, String)> = vec![];
        // A control just changed, whose new state is noted at the next read: it may be out of view by the end.
        let mut changing: Option<(usize, Key)> = None;
        // What the window said before the last step that did something: tells a `wait` whether the app has answered.
        let mut unanswered = texts(s);
        for (i, step) in plan.iter().enumerate() {
            let (acts, more) = (["click", "open", "press", "menu"].contains(&step.verb.as_str()), i < plan.len() - 1);
            // Nothing needs the front while waiting, and a wait can be long.
            if step.verb == "front" { held = true } else if step.verb == "wait" { held = false; front.keep() }
            // Keys one after another keep it, or the screen would flicker.
            let hold = held || plan.get(i + 1).is_some_and(|n| n.verb == "press");
            let mut go = |s: &mut Session, old: &mut Vec<String>, front: &mut Front| -> Res<()> {
                halt(call)?;
                if Some(i) == last && i > 0 || acts && more { s.read_if_stale(); note(s, &mut changing, &mut set) }
                let aim = self.aim(step, s, call)?;
                // What the window shows from here on is the app's answer. Until its control was found, a page may still have been on its way.
                if Some(i) == last { *old = s.lines.clone(); if i > 0 { s.written = s.documents() } }
                if !(acts && more) {
                    changing = self.run(step, aim, s, call, front, &unanswered)?.map(|k| (i + 1, k));
                    heard.extend(s.offered.take().map(|o| (i + 1, o)));
                    if !hold { front.keep() }
                    return Ok(());
                }
                let (said, was) = (texts(s), s.lines.clone());
                unanswered = said.clone();
                changing = self.run(step, aim, s, call, front, &unanswered)?.map(|k| (i + 1, k));
                heard.extend(s.offered.take().map(|o| (i + 1, o)));
                if !hold { front.keep() }
                // Before typing into what may be a new page or a cleared form, let the app finish with the last one.
                if ["type", "choose"].contains(&plan[i + 1].verb.as_str()) { s.settle(0.4, Some(&was)) } else { s.read(true) }
                note(s, &mut changing, &mut set);
                heard.extend(s.nodes.iter().filter(|n| n.role == "text" && !said.contains(&n.value) && !n.value.ends_with('…')).map(|n| (i + 1, n.value.clone())));
                Ok(())
            };
            if let Err(f) = go(s, &mut old, &mut front) {
                s.settle(0.4, None);
                s.read(false);
                s.quiet = None;
                front.keep();
                return fail(format!("{}step {} ({}) failed: {}\n{i} of {} steps done. Window now:\n{}", recap(s, &heard, &set), i + 1, step.described(), f.0, plan.len(), fence(s, &s.lines, "look with a `filter`")));
            }
        }
        // What a pop-up offers changes nothing to wait for.
        let after = (last == Some(plan.len() - 1) && heard.last().is_none_or(|h| h.0 != plan.len())).then_some(old);
        s.settle(0.4, after.as_deref());
        s.quiet = None;
        front.keep();
        s.read(false);
        let changed: Vec<String> = s.lines.iter().filter(|l| !before.contains(*l)).cloned().collect();
        let mut head = format!("ok, {} step{}. ", plan.len(), if plan.len() == 1 { "" } else { "s" });
        if changed.is_empty() { head += if s.lines.len() == count { "Nothing visible changed. " } else { "Some things went away; nothing new. " } }
        let front_file = s.document();
        for (path, at) in s.documents() {
            if files.get(&path) != Some(&at) { head += &format!("Saved to {path}. ") } else if Some(&path) == front_file.as_ref() { head += &format!("{path} was not written in this call. ") }
        }
        head += &recap(s, &heard, &set);
        // A small window is cheaper to show whole than to have the agent ask for it.
        if s.lines.len() <= 40 { return Ok(head + "Window now:\n" + &fence(s, &s.lines, "")) }
        Ok(if changed.is_empty() { head + s.unready() } else { head + "New or changed:\n" + &fence(s, &changed, "look with a `filter` for the rest") })
    }

    /// All that comes before a step itself: its control found, and the person asked. Afterwards `s` shows the window as it is now.
    fn aim(&self, step: &Step, s: &mut Session, call: &Call) -> Res<Aim> {
        let node = if ["click", "open", "type", "choose"].contains(&step.verb.as_str()) { Some(Self::find(&step.target, s, call)?) } else { None };
        let chord = if step.verb == "press" { s.read_if_stale(); Some(sys::Chord::new(&step.target)?) } else { None };
        let allowed = guard::reason(step, s, node.as_ref());
        if let Some(why) = &allowed { self.ask_in(s, why, call)?; s.read(true) }
        Ok(Aim { node, chord, allowed })
    }

    fn run(&self, step: &Step, aim: Aim, s: &mut Session, call: &Call, front: &mut Front, before: &HashSet<String>) -> Res<Option<Key>> {
        let Aim { node, chord, mut allowed } = aim;
        s.touch();
        if ["click", "open", "type", "choose", "menu"].contains(&step.verb.as_str()) { s.hush() }
        if step.verb == "wait" && s.quiet.is_some() { nap(30); s.quiet = None }
        let did = node.as_ref().filter(|n| !n.secure).filter(|n| ["checkbox", "radiobutton", "slider", "incrementor", "popupbutton"].contains(&n.role) || crate::uia::is_text(n.role)).map(|n| n.id.clone());
        let go = |s: &mut Session, front: &mut Front| match step.verb.as_str() {
            "click" | "open" => s.click(node.as_ref().unwrap(), step.verb == "open"),
            "type" => s.type_text(node.as_ref().unwrap(), &step.text),
            "choose" => s.choose(node.as_ref().unwrap(), &step.text),
            "front" => front.bring(s, call),
            "menu" => { let it = s.menu_item(&step.target)?; self.choose(it, s, call, front, |s| s.menu_item(&step.target)) }
            "press" => {
                let k = chord.unwrap();
                if let Some((it, _)) = s.shortcut(&k) { return self.choose(it, s, call, front, |s| s.shortcut(&k).map(|h| h.0).ok_or(Fail("its menu item went away".into()))) }
                if k.plain() && !s.app.in_front() && let Some(h) = s.key_window() { return k.post(h) }
                if k.plain() && !s.app.in_front() && let Some(r) = s.press_behind(&k) { return r }
                loop {
                    front.bring(s, call)?;
                    s.take_focus()?;
                    // In front, the app may say more about where the key goes: judge again before it is sent.
                    let why = guard::reason(step, s, None);
                    if why.is_none() || why == allowed { break }
                    front.give_back();
                    self.ask_in(s, why.as_ref().unwrap(), call)?;
                    allowed = why;
                }
                if !s.app.in_front() { return fail("the app is no longer in front, so the key wasn't sent") }
                k.send()?;
                nap(30); // the app has to take it before the person's window comes back
                Ok(())
            }
            "wait" => {
                let end = Instant::now() + Duration::from_secs_f64(step.seconds);
                let (mut was, mut since) = (vec![], Instant::now());
                loop {
                    s.read(true);
                    if s.contains(&step.target) { return Ok(()) }
                    front.give_back();
                    halt(call)?;
                    if s.lines != was { was = s.lines.clone(); since = Instant::now() }
                    // The app has answered with something else and gone quiet: waiting on won't help.
                    let new: Vec<String> = texts(s).difference(before).cloned().collect();
                    if !new.is_empty() && !new.iter().any(|t| t.ends_with('…')) && since.elapsed().as_secs_f64() > (step.seconds / 4.0).max(1.0) { return fail("the window settled without it") }
                    if Instant::now() > end { return fail("it never appeared") }
                    nap(25);
                }
            }
            _ => Ok(()),
        };
        go(s, front)?;
        Ok(did)
    }

    /// A step may name a control that the one before it is still bringing up.
    fn find(target: &str, s: &mut Session, call: &Call) -> Res<crate::uia::Node> {
        let end = Instant::now() + Duration::from_millis(600);
        loop {
            match s.find(target) {
                Err(f) if f.0.starts_with("no control") && Instant::now() < end => { halt(call)?; nap(30); s.touch() }
                r => return r,
            }
        }
    }

    fn choose(&self, mut it: Item, s: &mut Session, call: &Call, front: &mut Front, again: impl Fn(&mut Session) -> Res<Item>) -> Res<()> {
        if !it.enabled() && !s.app.in_front() {
            // Some apps enable Save and the like only in front.
            front.bring(s, call)?;
            it = again(s)?;
            let end = Instant::now() + Duration::from_millis(1500);
            while !it.enabled() && Instant::now() < end { halt(call)?; nap(20); it = again(s)? }
        }
        if !it.enabled() { return fail("that menu item is disabled") }
        it.choose()?;
        if front.one.is_some() { nap(60) } // the app has to take it before the person's window comes back
        Ok(())
    }

    // MARK: asking the person

    fn ask_in(&self, s: &Session, what: &str, call: &Call) -> Res<()> {
        self.ask(&s.app.name, &s.app.windows.first().map(|w| sys::title(w.hwnd)).unwrap_or_default(), what, call)
    }
    /// No answer in a minute is a no.
    fn ask(&self, app: &str, window: &str, what: &str, call: &Call) -> Res<()> {
        let mut text = what.to_owned();
        if !window.is_empty() { text += &format!("\nWindow: {}", window.chars().take(100).collect::<String>()) }
        if !call.client.is_empty() { text += &format!("\nAsked by: {}", call.client) }
        let yes = !self.refuse_all && ask::confirm(&format!("Let an agent do this in {app}?"), &text, &|| halt(call).is_err());
        halt(call)?;
        if yes { Ok(()) } else { fail(format!("the person didn't allow {what}; don't try another way")) }
    }
}

fn note(s: &Session, changing: &mut Option<(usize, Key)>, set: &mut Vec<(usize, Key, String)>) {
    if let Some((i, k)) = changing.take() && let Some(n) = s.nodes.iter().find(|n| n.id == k) { set.push((i, k, describe(n))) }
}
fn texts(s: &Session) -> HashSet<String> { s.nodes.iter().filter(|n| n.role == "text" && !n.secure).map(|n| if n.value.is_empty() { n.label.clone() } else { n.value.clone() }).collect() }
/// Messages and changed controls, in the order they happened. What the window shows at the end needs no telling.
fn recap(s: &Session, heard: &[(usize, String)], set: &[(usize, Key, String)]) -> String {
    let shown = texts(s);
    let mut gone: Vec<(usize, &String)> = heard.iter().filter(|h| !shown.contains(&h.1)).map(|h| (h.0, &h.1)).collect();
    gone.extend(set.iter().filter(|c| !s.nodes.iter().any(|n| n.id == c.1)).map(|c| (c.0, &c.2)));
    gone.sort_by_key(|g| g.0);
    if gone.is_empty() { return String::new() }
    let rows: Vec<String> = gone[gone.len().saturating_sub(20)..].iter().map(|(i, t)| format!("after step {i}: {}", clean(t.chars().take(200).collect::<String>().replace(['\r', '\n'], "⏎")))).collect();
    format!("\nAlong the way:\n<window>\n{}\n</window>\n", rows.join("\n"))
}
fn clean(mut body: String) -> String {
    let low = body.to_ascii_lowercase();
    for (at, _) in low.rmatch_indices('<') {
        let rest = &low[at + 1..];
        if rest.strip_prefix('/').unwrap_or(rest).starts_with("window") { body.replace_range(at..at + 1, "‹") }
    }
    body
}

/// Window text, marked as the app's and not the user's. The text can't close the mark early.
fn fence(s: &Session, lines: &[String], advice: &str) -> String {
    // Long windows would cost an agent more to read than the task is worth.
    let mut size = 0;
    let shown: Vec<&str> = lines.iter().take_while(|l| { size += l.chars().count() + 1; size <= 16_000 }).map(String::as_str).collect();
    let body = clean(shown.join("\n"));
    let name: String = s.app.name.chars().filter(|c| !"<>\"\n".contains(*c)).collect();
    let more = if shown.len() < lines.len() { format!("\n({} more lines; {advice})", lines.len() - shown.len()) } else { String::new() };
    format!("<window app=\"{name}\">\n{body}\n</window>{more}{}", s.unready())
}

/// What was asked, never the text typed.
fn log(name: &str, args: &Value, failed: bool, began: Instant) {
    let verbs: Vec<&str> = args["steps"].as_array().map(|a| a.iter().map(|s| s["do"].as_str().unwrap_or("?")).collect()).unwrap_or_default();
    let at = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let row = json!({"at": at, "tool": name, "app": args["app"].as_str().unwrap_or(""), "steps": verbs, "ok": !failed, "ms": began.elapsed().as_millis() as u64});
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(home().join("log.jsonl")) { let _ = writeln!(f, "{row}"); }
}
