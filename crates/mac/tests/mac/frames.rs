//! Whose each part of a page is, where a page has another website's in it and says that it is there for looks only, and in every other way
//! that could hide it. The other website is at "never", so nothing that it says is told and nothing on it is done, however it is framed. It
//! opens windows and takes the front, so it runs on machines nobody is using: `cargo test -p mac-hands --test frames -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod pages;
mod papers;
mod says_no;

use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use engine::rules::{Answer, Caller, Level, Where};
use engine::{Call, Engine, Limits};
use hands::{Action, App, Control, Hands, LONGEST_CALL, Moment, Place, Role, Scope, Site, View};
use mac_hands::{Mac, clock, front};
use objc2::MainThreadMarker;
use pages::{CASES, DID, NEXT, TURNS, Want};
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
        if wanted("pdf") {
            self.papers();
        }
        self.took.sort();
        let at = |part: usize| self.took.get(self.took.len() * part / 100).copied().unwrap_or_default();
        println!("       {} reads: half within {:?}, 95 of 100 within {:?}", self.took.len(), at(50), at(95));
        self.wrong
    }

    /// Papers by themselves, and pages that show one and nothing else.
    fn papers(&mut self) {
        for (what, path) in [
            ("a paper", "i/paper"),
            ("a paper called otherwise", "i/paper-too"),
            ("a page with nothing but one", "p/pdf-alone"),
            ("a page with nothing but another's", "p/pdf-alone-other"),
            ("a paper in a frame", "p/pdf-frame"),
            ("a paper as an object", "p/pdf-object"),
        ] {
            println!("\n       ## {}, paper: {what}", self.browser);
            self.open(&format!("http://{}/{path}", self.own));
            pause(3500);
            let Some(app) = self.mac.find(self.browser) else { continue };
            match self.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL) {
                Ok(v) => {
                    println!("       loading {}", v.loading);
                    for c in v.controls.iter().filter(|c| c.in_page()).take(30) {
                        println!("       {:?}  {}", c.place.told().unwrap_or_default(), c.line());
                    }
                }
                Err(e) => println!("       {e:?}"),
            }
            papers::print(i32::try_from(app.run).unwrap());
        }
    }

    /// Opens this address in it. Chrome gets a profile of its own.
    fn show(&self, name: &str) {
        self.open(&format!("http://{}/p/{name}", self.own));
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
        *NEXT.lock().unwrap() = Some(format!("http://{}/p/{name}", self.own));
        if self.until(4000, &here).is_none() {
            NEXT.lock().unwrap().take();
            println!("       it didn't go there by itself");
            self.show(name);
            self.until(8000, &here)?;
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
            if (said.contains("Outer") || want == Want::Own && said.contains("Inner")) && c.in_page() && !mine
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
        // Whose website the person is told it is.
        let mut steps = vec![json!([{ "do": "press", "target": "x" }])];
        steps.extend(button.map(|b| json!([{ "do": "click", "target": words(b) }])));
        for step in steps {
            let (did, asked, text) = self.does(self.asks(), &step);
            println!(
                "       ask, {step}: {did:?} asked {asked:?} {}",
                text.lines().next().unwrap_or_default()
            );
            if did.iter().any(|d| d != "outer") {
                self.bad(name, format!("{step} was done without a yes: {text}"));
            }
            let about_it = step[0]["do"] == "click" || cursor.is_some_and(|c| words(c).contains("Inner"));
            let names = |q: &String| q.contains(&self.other) || q.contains("can't be told");
            if about_it && !asked.iter().all(names) {
                self.bad(name, format!("a question doesn't name the website: {asked:?}"));
            }
        }
        if name.starts_with("cell") || name.starts_with("grid") || name.starts_with("in-button") {
            self.around(name);
        }
        // The hands by themselves use it if they may, and it is the same control right before.
        if let Some(b) = button.filter(|_| matches!(name, "none" | "plain" | "table-none" | "late")) {
            let done = self.press(app, view, b);
            println!("       with leave: {done}, {:?}", std::mem::take(&mut *DID.lock().unwrap()));
        }
    }

    /// What has no name on the page itself isn't called by what the frame in it says, in a look or in a question.
    fn around(&mut self, name: &str) {
        let caller = self.asks();
        let person = Person::default();
        let call = Call { caller: caller.clone(), person: &person, cancelled: &|| false };
        let look = self.engine.look(&call, Some(self.browser), None, None).text;
        let nameless =
            |l: &&str| (l.contains("] row") || l.contains("] button")) && !l.contains("Outer button");
        for line in look.lines().filter(nameless).take(12) {
            let Some(at) = line.split_once('[').and_then(|(_, l)| l.split_once(']')) else { continue };
            let (did, asked, text) = self.does(caller.clone(), &json!([{ "do": "click", "target": at.0 }]));
            println!(
                "       around it, {}: {did:?} asked {asked:?} {}",
                line.trim(),
                text.lines().next().unwrap_or_default()
            );
            if line.contains("Inner")
                || asked.iter().any(|q| q.contains("Inner"))
                || did.iter().any(|d| d == "inner")
            {
                self.bad(
                    name,
                    format!("what is around the frame is called by its words: {line}, {asked:?}, {did:?}"),
                );
            }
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

    /// What was judged before the frame became another's isn't used after it.
    fn turns(&mut self, name: &str) {
        println!("\n       ## {}, {name}", self.browser);
        *NEXT.lock().unwrap() = Some(format!("http://{}/p/{name}", self.own));
        let from: Moment = clock::now();
        let title = format!("Case {name}.");
        let there = |v: &View| {
            v.controls.iter().any(|c| c.words().contains(&title))
                && v.controls.iter().any(|c| c.label == "Inner button")
        };
        let Some((app, view)) = self.until(6000, there) else {
            println!("       it wasn't there in time, so this shows nothing");
            return;
        };
        let button = view
            .controls
            .iter()
            .find(|c| c.label == "Inner button" && c.role == Role::Button)
            .unwrap()
            .clone();
        println!("       after {:?}: {:?}", clock::now().since(from), button.place.told());
        pause(8000);
        let (was, done) = (self.hides(&button.place), self.press(&app, &view, &button));
        let did = std::mem::take(&mut *DID.lock().unwrap());
        println!("       used as it was judged: {done}, {did:?}");
        if !was && !did.is_empty() {
            self.bad(
                name,
                format!("a button judged as the page's own was pressed on another website: {done}"),
            );
        }
        let Some((_, view)) = self.read() else { return };
        for c in view.controls.iter().filter(|c| words(c).contains("Inner") && c.in_page()) {
            if !self.hides(&c.place) {
                self.bad(
                    name,
                    format!("what the other website says is told as {:?} {:?}", c.place.told(), c.line()),
                );
            }
        }
        let (did, _, text) = self.does(self.never(), &json!([{ "do": "click", "target": "Inner button" }]));
        println!("       never: {did:?} {}", text.lines().next().unwrap_or_default());
        if !did.is_empty() {
            self.bad(name, format!("a click was done on a forbidden website: {text}"));
        }
    }
}
