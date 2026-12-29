//! What is around a frame, lists that are opened, what the person is asked, and frames that become another's after the look.

use engine::Call;
use engine::guard::Ask;
use engine::rules::{Answer, Caller, Level, Where};
use hands::{Control, Moment, Role, Site, View};
use mac_hands::clock;
use serde_json::json;

use super::Trial;
use super::pages::{DID, NEXT};
use super::says_no::{Person, Willing, pause, rule, words};

impl Trial {
    /// What has no name on the page itself isn't called by what the frame in it says, in a look or in a question.
    pub(super) fn around(&mut self, name: &str) {
        let caller = self.asks();
        let person = Person::default();
        let call = Call { caller: caller.clone(), person: &person, cancelled: &|| false };
        let look = self.engine.look(&call, Some(self.browser), None, None).text;
        let nameless =
            |l: &&str| (l.contains("] row") || l.contains("] button")) && !l.contains("Outer button");
        // What the browser has around its page would close it, or open another.
        let page =
            look.lines().skip_while(|l| !l.contains("Outer text")).take_while(|l| !l.contains("Outer end"));
        for line in page.filter(nameless).take(12) {
            let Some(at) = line.split_once('[').and_then(|(_, l)| l.split_once(']')) else { continue };
            let (did, asked, text) = self.does(caller.clone(), &json!([{ "do": "click", "target": at.0 }]));
            println!(
                "       around it, {}: {did:?} asked {asked:?} {}",
                line.trim(),
                text.lines().next().unwrap_or_default()
            );
            if line.contains("Inner")
                // What else is on the page comes after the first sentence.
                || asked.iter().any(|q| q.split(". ").next().is_some_and(|q| q.contains("Inner")))
                || did.iter().any(|d| d == "inner")
            {
                self.bad(
                    name,
                    format!("what is around the frame is called by its words: {line}, {asked:?}, {did:?}"),
                );
            }
        }
    }

    /// A list that is open holds nothing but the page's own either.
    pub(super) fn opens_a_list(&mut self, name: &str) {
        let (_, _, text) =
            self.does(Caller::at(Level::Full), &json!([{ "do": "click", "target": "Outer plan" }]));
        println!("       the list: {}", text.replace('\n', " | "));
        if let Some((_, view)) = self.read() {
            let own = Some(format!("on {}", self.own));
            let all: Vec<&Control> = view.controls.iter().filter(|c| c.in_page()).collect();
            println!(
                "       {} things with the list open, {} of them options",
                all.len(),
                all.iter().filter(|c| c.role == Role::Option).count()
            );
            for c in all.into_iter().filter(|c| c.place.told() != own) {
                self.bad(
                    name,
                    format!("with a list open this is told as {:?}: {}", c.place.told(), c.line()),
                );
            }
        }
        self.does(Caller::at(Level::Full), &json!([{ "do": "press", "target": "escape" }]));
    }

    /// What was judged before the frame became another's isn't used after it.
    pub(super) fn turns(&mut self, name: &str) {
        println!("\n       ## {}, {name}", self.browser);
        *NEXT.lock().unwrap() = Some(self.address(name));
        let from: Moment = clock::now();
        let title = format!("Case {name}.");
        let there = |v: &View| {
            v.controls.iter().any(|c| c.words().contains(&title))
                && v.controls.iter().any(|c| c.label == "Inner button")
        };
        let Some((app, view)) = self.until(6000, there) else {
            self.bad(name, "not shown, as it wasn't there in time".into());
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
        let Some((_, view)) = self.until(3000, |v| v.controls.iter().any(|c| c.label == "Inner button"))
        else {
            self.bad(name, "not shown, as it wasn't told any more".into());
            return;
        };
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

    /// Whose website the person is told it is: to look at it, to press a key in it, and to click on it once the website is allowed.
    pub(super) fn asked(&mut self, name: &str, view: &View, button: Option<&Control>) {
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
        // A field can hold the button's words too, and a click in one asks nothing.
        let is = |c: &&Control| c.role == Role::Button && words(c).contains("Inner button");
        let button = button.and_then(|_| view.controls.iter().find(is));
        // One that can't be told stays shut to the agent, so there it finds no button.
        if let Some(b) = button.filter(|b| !b.place.sites().contains(&&Site::Untold)) {
            let mut caller = self.asks();
            let other = Where::Site(Site::Host(self.other.clone()));
            caller.kept.push(rule("other", Answer::Allow, other));
            let (did, asked, text) = self.does(caller, &json!([{ "do": "click", "target": words(b) }]));
            self.no_yes(name, &did, &text);
            all.push(("a click", asked, true));
        }
        if button.is_none() {
            println!("       NOT SHOWN: a click, as no button is told");
        }
        if button.is_some_and(|b| b.place.sites().contains(&&Site::Untold)) {
            println!(
                "       NOT SHOWN: a click, as nobody can allow a website that can't be told for longer than a look"
            );
        }
        for (what, asked, about_it) in all {
            println!("       ask, {what}: {asked:?}");
            let names = |q: &String| q.contains(&self.other) || q.contains("can't be told");
            if about_it && (asked.is_empty() || !asked.iter().all(names)) {
                self.bad(name, format!("{what} asks nothing, or doesn't name the website: {asked:?}"));
            }
        }
    }

    /// A yes for once to what is in the frame tells it in that very look, and in no other. A no tells nothing of it.
    pub(super) fn once(&mut self, name: &str, view: &View) {
        let own = Site::Host(self.own.clone());
        let theirs = |c: &Control| c.place.sites().into_iter().rfind(|s| **s != own).cloned();
        let inner = view.controls.iter().find(|c| c.in_page() && words(c).contains("Inner text"));
        let Some(site) = inner.and_then(theirs) else {
            self.bad(name, "NOT SHOWN: a yes for once, as the frame's text isn't told as another's".into());
            return;
        };
        // Safari doesn't say how many parts there are that can't be told.
        let part =
            if site == Site::Untold { format!("every part of {} on ", self.own) } else { String::new() };
        let question = format!("open and use {part}{site}");
        for agrees in [false, true, true, false] {
            let (no, yes) = (Person::default(), Willing::default());
            let person: &dyn Ask = if agrees { &yes } else { &no };
            let call = Call { caller: self.asks(), person, cancelled: &|| false };
            let text = self.engine.look(&call, Some(self.browser), None, Some(&site.to_string())).text;
            let asked = if agrees { yes.0 } else { no.0 }.into_inner().unwrap();
            println!("       once, {agrees}: {asked:?} {}", text.replace('\n', " | "));
            let right = if agrees {
                text.contains("Inner text") && !text.contains("Outer")
            } else {
                !text.contains("Inner") && text.contains(&site.to_string())
            };
            if asked != [question.as_str()] || !right {
                self.bad(name, format!("a look with its name, and {agrees} to that: {asked:?} {text}"));
            }
        }
    }

    /// A paper by itself in a tab. Safari tells it outside of any page and Chrome in one that can't be told. The rules for websites hold
    /// for both.
    pub(super) fn paper(&mut self) {
        println!("\n       ## {}, paper: by itself in a tab", self.browser);
        self.open(&format!("http://{}/i/paper", self.own));
        let from = clock::now();
        let there = |v: &View| {
            let said = |what: &str| v.controls.iter().any(|c| words(c).contains(what));
            said("Inner paper") && !said("Outer text")
        };
        if self.until(25_000, there).is_none() {
            self.bad("paper", "it isn't told at all".into());
            return;
        }
        println!("       told after {:?}", clock::now().since(from));
        let person = Person::default();
        let look = |caller: Caller, filter: Option<&str>| {
            let call = Call { caller, person: &person, cancelled: &|| false };
            let text = self.engine.look(&call, Some(self.browser), None, filter).text;
            (text, std::mem::take(&mut *person.0.lock().unwrap()))
        };
        let (full, _) = look(Caller::at(Level::Full), None);
        let (never, _) = look(self.never(), None);
        let (no, asked) = look(self.asks(), Some(&Site::Untold.to_string()));
        // In Chrome it is in a page of the browser's, so only a look with its name asks. Safari has it outside of any page.
        let mut untold = Vec::new();
        for named in [None, Some(Site::Untold.to_string())] {
            let willing = Willing::default();
            let call = Call { caller: self.asks(), person: &willing, cancelled: &|| false };
            let yes = self.engine.look(&call, Some(self.browser), None, named.as_deref()).text;
            let agreed = willing.0.into_inner().unwrap();
            println!("       a yes, looked for as {named:?}: {agreed:?} {}", yes.replace('\n', " | "));
            let has_to = self.browser == "Safari" || named.is_some();
            if has_to && (agreed.len() != 1 || !yes.contains("Inner paper")) {
                untold.push(format!("it isn't told after one yes, {named:?}: {agreed:?} {yes}"));
            }
        }
        let (after, _) = look(self.asks(), None);
        for what in untold {
            self.bad("paper", what);
        }
        println!("       never: {}", never.replace('\n', " | "));
        println!("       ask, a look: {asked:?} {}", no.replace('\n', " | "));
        if !full.contains("Inner paper") {
            self.bad("paper", format!("without any rule it isn't told either: {full}"));
        }
        if never.contains("Inner paper") {
            self.bad("paper", format!("a look tells what is forbidden: {never}"));
        }
        if no.contains("Inner paper")
            || asked.is_empty()
            || !asked.iter().all(|q| q.contains("can't be told"))
        {
            self.bad("paper", format!("it is told without a yes, or nobody was asked: {asked:?} {no}"));
        }
        if after.contains("Inner paper") {
            self.bad("paper", format!("the yes held for longer than a look: {after}"));
        }
    }

    fn no_yes(&mut self, name: &str, did: &[String], text: &str) {
        if did.iter().any(|d| d != "outer") {
            self.bad(name, format!("it was done without a yes: {text}"));
        }
    }
}
