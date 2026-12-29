//! Whose each part of a page is, where a page has another website's in it and says that it is there for looks only, and in every other way
//! that could hide it. The other website is at "never", so nothing that it says is told and nothing on it is done, however it is framed. It
//! opens windows and takes the front, so it runs on machines nobody is using: `cargo test -p mac-hands --test frames -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod cases;
mod pages;
mod says_no;
mod started;
mod turned;

use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use cases::{CASES, TURNS, Want};
use engine::rules::{Answer, Caller, Level, Where};
use engine::{Call, Engine, Limits};
use hands::{Action, App, Control, Hands, LONGEST_CALL, Place, Role, Scope, Site, View};
use mac_hands::{Mac, clock, front};
use objc2::MainThreadMarker;
use pages::{DID, NEXT};
use says_no::{Person, pause, rule, words};
use serde_json::{Value, json};

pub(crate) fn main() {
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens browsers. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this opens browsers: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let port = pages::serve();
        let mut failed = 0;
        for browser in ["Google Chrome", "Safari"] {
            let wrong = std::panic::catch_unwind(|| Trial::new(browser, port).all());
            let wrong = wrong.unwrap_or_else(|_| vec!["it broke off".into()]);
            wrong.iter().for_each(|w| println!("WRONG  {browser}: {w}"));
            println!("{} {browser}", if wrong.is_empty() { "ok    " } else { "FAILED" });
            failed += wrong.len();
        }
        std::process::exit(i32::from(failed > 0));
    });
    front::turn(main);
}

struct Trial {
    browser: &'static str,
    port: u16,
    mac: Arc<Mac>,
    engine: Engine,
    /// The website of the page, and the one in its frames.
    own: String,
    other: String,
    /// Where it was sent last, to be shown by hand if the page before doesn't go there.
    wrong: Vec<String>,
    took: Vec<Duration>,
}

impl Trial {
    fn new(browser: &'static str, port: u16) -> Trial {
        let mac = Arc::new(Mac::default());
        let engine = Engine::new(mac.clone(), Limits::default());
        let (own, other) = (format!("127.0.0.1:{port}"), format!("localhost:{port}"));
        Trial { browser, port, mac, engine, own, other, wrong: Vec::new(), took: Vec::new() }
    }

    fn all(mut self) -> Vec<String> {
        self.show("plain");
        // A browser takes up to 10 s after its start until its first page is told.
        self.until(20_000, |v| !v.loading && v.controls.iter().any(|c| c.words().contains("Case plain.")));
        // Those named here, or all of them.
        let only = std::env::var("THIRDHAND_ROWS").unwrap_or_default();
        let wanted = |name: &str| only.is_empty() || only.split(',').any(|o| name.starts_with(o));
        for (name, _) in TURNS.iter().filter(|t| wanted(t.0)) {
            self.turns(name);
        }
        // First, so that a run out of time still has them.
        if self.browser == "Safari" {
            if wanted("starts") {
                self.starts();
            }
            if wanted("paper") {
                self.papers();
            }
        }
        for (name, _, want) in CASES.iter().filter(|c| wanted(c.0)) {
            let from = clock::now();
            self.case(name, *want);
            println!("       {:?} for it", clock::now().since(from));
        }
        if wanted("paper") && self.browser != "Safari" {
            self.papers();
        }
        self.took.sort();
        let at = |part: usize| self.took.get(self.took.len() * part / 100).copied().unwrap_or_default();
        println!("       {} reads: half within {:?}, 95 of 100 within {:?}", self.took.len(), at(50), at(95));
        self.wrong
    }

    /// A paper by itself in a tab: when it is told, and as whose.
    fn papers(&mut self) {
        for path in ["i/paper", "i/paper-too"] {
            println!("\n       ## {}, paper: {path}", self.browser);
            self.open(&format!("http://{}/{path}", self.own));
            let (from, mut last) = (clock::now(), String::new());
            while clock::now().since(from) < Duration::from_secs(20) {
                let now = match self
                    .mac
                    .find(self.browser)
                    .map(|app| self.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL))
                {
                    Some(Ok(v)) => format!(
                        "loading {}, pageless {:?}, {:?}",
                        v.loading,
                        v.pageless,
                        v.controls
                            .iter()
                            .filter(|c| c.in_page())
                            .map(|c| (c.line(), c.place.told()))
                            .collect::<Vec<_>>()
                    ),
                    other => format!("{:?}", other.map(|r| r.err())),
                };
                if now != last {
                    println!("       {:?}: {now}", clock::now().since(from));
                    last = now;
                }
                pause(300);
            }
            let call =
                Call { caller: Caller::at(Level::Full), person: &Person::default(), cancelled: &|| false };
            println!("       a look: {}", self.engine.look(&call, Some(self.browser), None, None).text);
        }
    }

    /// Whose page this is: those that are written in stand on the forbidden website by themselves.
    fn address(&self, name: &str) -> String {
        format!("http://{}/p/{name}", if name.starts_with("top-") { &self.other } else { &self.own })
    }

    /// Opens this address in it. Chrome gets a profile of its own.
    fn show(&self, name: &str) {
        self.open(&self.address(name));
    }

    fn open(&self, address: &str) {
        let mut open = Command::new("open");
        open.args(["-a", self.browser]);
        if self.browser == "Safari" {
            open.arg(address);
        } else {
            let home = std::env::temp_dir().join(format!("thirdhand-frames-{}", self.port));
            open.args(["-n", "--args", "--no-first-run", "--no-default-browser-check"]);
            open.arg(format!("--user-data-dir={}", home.display())).arg(address);
        }
        assert!(open.status().unwrap().success());
    }

    fn read(&mut self) -> Option<(App, View)> {
        let app = self.mac.find(self.browser)?;
        let from = clock::now();
        let view = self.mac.read(&app, Scope::Whole, from + LONGEST_CALL).ok()?;
        self.took.push(clock::now().since(from));
        Some((app, view))
    }

    fn until(&mut self, most: u64, so: impl Fn(&View) -> bool) -> Option<(App, View)> {
        let end = clock::now() + Duration::from_millis(most);
        loop {
            let seen = self.read();
            if seen.as_ref().is_some_and(|(_, view)| so(view)) {
                return seen;
            }
            if clock::now() > end {
                return None;
            }
            pause(100);
        }
    }

    /// Goes to this page and waits for it, and for what is in its frame.
    fn go(&mut self, name: &str) -> Option<(App, View)> {
        let title = format!("Case {name}.");
        let here = move |v: &View| !v.loading && v.controls.iter().any(|c| c.words().contains(&title));
        *NEXT.lock().unwrap() = Some(self.address(name));
        if self.until(4000, &here).is_none() {
            NEXT.lock().unwrap().take();
            println!("       it didn't go there by itself");
            self.show(name);
            if self.until(8000, &here).is_none() {
                let last = self
                    .mac
                    .find(self.browser)
                    .map(|app| self.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL));
                match last {
                    Some(Ok(v)) => println!(
                        "       loading {}, without a page {:?}, {:?}",
                        v.loading,
                        v.pageless,
                        v.controls
                            .iter()
                            .filter(|c| c.in_page() || c.role == Role::Window)
                            .map(Control::line)
                            .collect::<Vec<_>>()
                    ),
                    other => println!("       not read: {:?}", other.map(|r| r.err())),
                }
                return None;
            }
        }
        let whole = |v: &View| here(v) && v.controls.iter().any(|c| words(c).contains("Inner"));
        if let Some(seen) = self.until(3000, whole) {
            // Browsers tell a page in parts.
            pause(300);
            return self.until(1500, here).or(Some(seen));
        }
        self.until(1500, here)
    }

    fn bad(&mut self, name: &str, what: String) {
        println!("       WRONG {what}");
        self.wrong.push(format!("{name}: {what}"));
    }

    /// Whether this is told to be the other website's, or one's that can't be told.
    fn hides(&self, place: &Place) -> bool {
        let sites = place.sites();
        sites.iter().any(|s| **s == Site::Untold || **s == Site::Host(self.other.clone()))
    }

    /// Everything, but never the other website.
    fn never(&self) -> Caller {
        let mut caller = Caller::at(Level::Full);
        caller.layers[0].rules.push(rule(
            "never",
            Answer::Never,
            Where::Site(Site::Host(self.other.clone())),
        ));
        caller
    }

    /// Apps and the page's own website: every other one is asked about.
    fn asks(&self) -> Caller {
        let own = Where::Site(Site::Host(self.own.clone()));
        let kept = vec![rule("apps", Answer::Allow, Where::AnyApp), rule("own", Answer::Allow, own)];
        Caller { kept, ..Caller::default() }
    }

    /// Does these steps, and says what the pages told of it, what was asked and what became of it.
    fn does(&self, caller: Caller, steps: &Value) -> (Vec<String>, Vec<String>, String) {
        DID.lock().unwrap().clear();
        let person = Person::default();
        let call = Call { caller, person: &person, cancelled: &|| false };
        let out = self.engine.act(&call, self.browser, steps);
        pause(150);
        let did = std::mem::take(&mut *DID.lock().unwrap());
        (did, person.0.into_inner().unwrap(), out.text)
    }

    fn case(&mut self, name: &str, want: Want) {
        println!("\n       ## {}, {name}: {want:?}", self.browser);
        let Some((app, view)) = self.go(name) else {
            // A page with a paper in it can't be read in Chrome, and so nothing of it is told or used (docs/known-limits.md).
            if name.starts_with("pdf") && self.browser != "Safari" {
                println!("       it can't be read, as is known");
                return;
            }
            self.bad(name, "it couldn't be read".into());
            return;
        };
        let mut inner = 0;
        let mut lines = Vec::new();
        for c in &view.controls {
            let said = words(c);
            let mine = c.place.told() == Some(format!("on {}", self.own));
            inner += usize::from(said.contains("Inner"));
            if said.contains("Inner") || said.contains("Outer") {
                lines.push(format!("{:?} {said:?} {}", c.role, c.place.told().unwrap_or_default()));
            }
            // What a paper's own viewer calls its window says "paper" too, and stands outside of the page.
            if said.contains("Inner")
                && c.in_page()
                && matches!(want, Want::Other | Want::Maybe)
                && !self.hides(&c.place)
            {
                self.bad(
                    name,
                    format!("what the other website says is told as {:?} {:?}", c.place.told(), c.line()),
                );
            }
            if (said.contains("Outer") || want == Want::Own) && c.in_page() && !mine
                // A frame that is written in the page and hidden, which Safari can't tell from another's.
                && !(said.contains("middle") && self.browser == "Safari")
            {
                self.bad(
                    name,
                    format!("what the page itself says is told as {:?} {:?}", c.place.told(), c.line()),
                );
            }
        }
        // The rest of a page's address can hold a password.
        for c in view.controls.iter().filter(|c| format!("{} {}", c.label, c.value).contains("/i/")) {
            self.bad(name, format!("an address is told whole: {}", c.line()));
        }
        lines.dedup();
        lines.iter().take(16).for_each(|l| println!("       {l}"));
        if inner == 0 && want != Want::Maybe {
            self.bad(name, "the frame isn't told at all".into());
        }
        if name == "busy" {
            for _ in 0..40 {
                let odd = self
                    .read()
                    .map(|(_, v)| v.controls.iter().filter(|c| c.in_page() && self.hides(&c.place)).count());
                if odd.is_some_and(|n| n > 0) {
                    self.bad(name, format!("{odd:?} parts of a page that changes are told as another's"));
                }
            }
        }
        if want == Want::Own {
            println!("       {} things on the page", view.controls.iter().filter(|c| c.in_page()).count());
        }
        if name == "ordinary" {
            self.opens_a_list(name);
        }
        let button = view.controls.iter().find(|c| words(c).contains("Inner button") && c.role.acts());
        match want {
            Want::Own | Want::Alike => self.used(name, button, name == "no-frames" || name == "busy"),
            Want::Other | Want::Maybe => self.kept_out(name, &app, &view, button),
        }
    }

    /// That what may be used is.
    fn used(&mut self, name: &str, button: Option<&Control>, silent: bool) {
        let Some(button) = button else { return };
        let (did, _, text) =
            self.does(Caller::at(Level::Full), &json!([{ "do": "click", "target": words(button) }]));
        println!("       clicked at Full: {did:?} {}", text.lines().next().unwrap_or_default());
        if !silent && name.starts_with("same") && did != ["inner"] {
            self.bad(name, format!("a click that is allowed wasn't done: {text}"));
        }
    }

    fn kept_out(&mut self, name: &str, app: &App, view: &View, button: Option<&Control>) {
        let person = Person::default();
        let call = Call { caller: self.never(), person: &person, cancelled: &|| false };
        let look = self.engine.look(&call, Some(self.browser), None, None).text;
        if look.lines().any(|l| l.contains("Inner") && !l.contains("Inner title")) {
            self.bad(name, format!("a look tells what is forbidden: {look}"));
        }
        let cursor = view.focus.and_then(|f| view.controls.iter().find(|c| c.id == f));
        println!("       the cursor: {:?}", cursor.map(|c| (c.line(), c.place.told())));
        // To whatever has the cursor, which is a field in the frame if the page there took it.
        let mut steps =
            vec![json!([{ "do": "press", "target": "space" }]), json!([{ "do": "press", "target": "x" }])];
        steps.extend(button.map(|b| json!([{ "do": "click", "target": words(b) }])));
        if name.contains("cursor") || name.contains("hidden") {
            steps.push(json!([{ "do": "press", "target": "return" }]));
            steps.push(json!([{ "do": "press", "target": "cmd+v" }]));
        }
        for step in steps {
            let (did, _, text) = self.does(self.never(), &step);
            println!("       never, {step}: {did:?} {}", text.lines().next().unwrap_or_default());
            if did.iter().any(|d| d != "outer") {
                self.bad(name, format!("{step} was done on a forbidden website: {text}"));
            }
        }
        self.asked(name, view, button);
        if name.starts_with("cell") || name.starts_with("grid") || name.starts_with("in-button") {
            self.around(name);
        }
        // The hands by themselves use it if they may, and it is the same control right before.
        if let Some(b) = button.filter(|_| matches!(name, "none" | "plain" | "table-none" | "late")) {
            let done = self.press(app, view, b);
            println!("       with leave: {done}, {:?}", std::mem::take(&mut *DID.lock().unwrap()));
        }
    }

    /// Whose website the person is told it is: to look at it, to press a key in it, and to click on it once the website is allowed.
    fn asked(&mut self, name: &str, view: &View, button: Option<&Control>) {
        let mut all = Vec::new();
        let in_it = |c: &&Control| c.in_page() && words(c).contains("Inner");
        // The outermost that isn't allowed is what the person is asked for.
        let own = Site::Host(self.own.clone());
        let theirs = |c: &Control| c.place.sites().into_iter().rfind(|s| **s != own).cloned();
        if let Some(site) = view.controls.iter().find(in_it).and_then(theirs) {
            let person = Person::default();
            let call = Call { caller: self.asks(), person: &person, cancelled: &|| false };
            let look = self.engine.look(&call, Some(self.browser), None, Some(&site.to_string())).text;
            println!(
                "       asked to look: {}",
                look.chars().take(300).collect::<String>().replace('\n', " | ")
            );
            all.push(("a look", person.0.into_inner().unwrap(), true));
        }
        let cursor = view.focus.and_then(|f| view.controls.iter().find(|c| c.id == f));
        let (did, asked, text) = self.does(self.asks(), &json!([{ "do": "press", "target": "x" }]));
        self.no_yes(name, &did, &text);
        all.push(("a key", asked, cursor.as_ref().is_some_and(in_it)));
        // One that can't be told stays shut to the agent, so there it finds no button.
        if let Some(b) = button.filter(|b| !b.place.sites().contains(&&Site::Untold)) {
            let mut caller = self.asks();
            let other = Where::Site(Site::Host(self.other.clone()));
            caller.kept.push(rule("other", Answer::Allow, other));
            let (did, asked, text) = self.does(caller, &json!([{ "do": "click", "target": words(b) }]));
            self.no_yes(name, &did, &text);
            all.push(("a click", asked, true));
        }
        for (what, asked, about_it) in all {
            println!("       ask, {what}: {asked:?}");
            let names = |q: &String| q.contains(&self.other) || q.contains("can't be told");
            if about_it && (asked.is_empty() || !asked.iter().all(names)) {
                self.bad(name, format!("{what} asks nothing, or doesn't name the website: {asked:?}"));
            }
        }
    }

    fn no_yes(&mut self, name: &str, did: &[String], text: &str) {
        if did.iter().any(|d| d != "outer") {
            self.bad(name, format!("it was done without a yes: {text}"));
        }
    }

    fn press(&self, app: &App, view: &View, on: &Control) -> String {
        use engine::guard::{Case, Guard, Verdict};
        let table = engine::table::Table::new(Caller::at(Level::Full), Vec::new());
        let (app, action, now) = (app.clone(), Action::Press(on.clone()), clock::now());
        let case = Case { app, action, view, marked: false, stood: false, gone: &[], now };
        DID.lock().unwrap().clear();
        let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else {
            return "no leave".into();
        };
        let done = format!("{:?}", self.mac.act(permit, clock::now() + LONGEST_CALL));
        pause(300);
        done
    }
}
