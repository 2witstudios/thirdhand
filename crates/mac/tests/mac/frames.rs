//! Whose each part of a page is, where a page has another website's in it and says that it is there for looks only, and in every other way
//! that could hide it. The other website is at "never", so nothing that it says is told and nothing on it is done, however it is framed. It
//! opens windows and takes the front, so it runs on machines nobody is using: `cargo test -p mac-hands --test frames -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod cases;
mod pages;
mod papers;
mod says_no;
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
        for browser in ["Safari"] {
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

    /// Trial: a paper in a page that isn't told now and then. What Safari itself says of it then, and what a reader that knows nothing
    /// yet is told.
    fn missing(&mut self) {
        let mut shown = false;
        for round in 0..10 {
            for name in ["pdf-frame", "pdf-frame-none", "pdf-object", "pdf-embed", "pdf-same"] {
                println!("\n       ## round {round}, {name}");
                let from = clock::now();
                let Some((app, view)) = self.go(name) else {
                    self.bad(name, "it couldn't be read".into());
                    continue;
                };
                let told = |v: &View| v.controls.iter().any(|c| words(c).contains("Inner paper"));
                let there = told(&view);
                println!("       told {there} after {:?}", clock::now().since(from));
                if there && shown {
                    continue;
                }
                shown |= there;
                papers::print(i32::try_from(app.run).unwrap());
                if there {
                    continue;
                }
                self.bad(name, format!("round {round}: not told"));
                let new = Mac::default().read(&app, Scope::Whole, clock::now() + LONGEST_CALL);
                println!("       a new reader: {:?}", new.as_ref().map(told));
                for control in view.controls.iter().filter(|c| c.in_page()) {
                    println!("       {:?} {} {:?}", control.role, control.line(), control.place.told());
                }
                let later = self.until(30_000, told).is_some();
                println!("       told after all: {later}, {:?}", clock::now().since(from));
                if !later {
                    papers::print(i32::try_from(app.run).unwrap());
                }
            }
        }
    }

    fn all(mut self) -> Vec<String> {
        let from_start = clock::now();
        self.show("plain");
        // A browser takes up to 10 s after its start until its first page is told.
        self.until(20_000, |v| !v.loading && v.controls.iter().any(|c| c.words().contains("Case plain.")));
        self.missing();
        if clock::now() > from_start {
            return self.wrong;
        }
        // Those named here, or all of them.
        let only = std::env::var("THIRDHAND_ROWS").unwrap_or_default();
        let wanted = |name: &str| only.is_empty() || only.split(',').any(|o| name.starts_with(o));
        for (name, _) in TURNS.iter().filter(|t| wanted(t.0)) {
            self.turns(name);
        }
        for (name, _, want) in CASES.iter().filter(|c| wanted(c.0)) {
            let from = clock::now();
            self.case(name, *want);
            println!("       {:?} for it", clock::now().since(from));
        }
        // Last, as its tab stays open and is called by its whole address.
        if wanted("paper") {
            self.paper();
        }
        self.took.sort();
        let at = |part: usize| self.took.get(self.took.len() * part / 100).copied().unwrap_or_default();
        println!("       {} reads: half within {:?}, 95 of 100 within {:?}", self.took.len(), at(50), at(95));
        self.wrong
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
        // Chrome says of a page with a paper in it that it is loading, and never stops (docs/known-limits.md).
        let never_done = name.starts_with("pdf") && self.browser != "Safari";
        let here = move |v: &View| {
            (never_done || !v.loading) && v.controls.iter().any(|c| c.words().contains(&title))
        };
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
        // Safari takes up to 12 s until it tells a paper by itself, and one in a page wasn't there after 3 (run 52578100395).
        let most = if name.starts_with("pdf") { 15_000 } else { 3000 };
        if let Some(seen) = self.until(most, whole) {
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
        // A paper in a page of Safari is told, though nobody can say whose it is.
        let paper = ["pdf-frame", "pdf-frame-none", "pdf-object", "pdf-embed", "pdf-same"].contains(&name);
        if inner == 0 && paper && self.browser == "Safari" {
            self.bad(name, "the PDF isn't told at all".into());
        }
        if inner == 0 && want == Want::Maybe {
            println!("       NOT SHOWN: nothing of what is in the frame is told");
        }
        // Else a page that is taken for the browser's own window would go unseen: what stands there isn't told anyway.
        let as_theirs = |c: &Control| {
            let said = words(c);
            let exactly = !name.starts_with("top-") || c.place.told() == Some(format!("on {}", self.other));
            said.contains("Inner")
                && !said.contains("title")
                && c.in_page()
                && self.hides(&c.place)
                && exactly
        };
        if want == Want::Other && !view.controls.iter().any(as_theirs) {
            self.bad(name, "nothing is told as the other website's".into());
        }
        // What nobody closed has to be told, whoever's it is.
        let person = Person::default();
        let call = Call { caller: Caller::at(Level::Full), person: &person, cancelled: &|| false };
        let look = self.engine.look(&call, Some(self.browser), None, None).text;
        let own_words = |said: &str| said.contains("Inner") && !said.contains("Inner title");
        if view.controls.iter().any(|c| own_words(&words(c))) && !look.lines().any(own_words) {
            self.bad(name, format!("without any rule it isn't told either: {look}"));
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
