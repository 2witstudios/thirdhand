//! What is around a frame, lists that are opened, what the person is asked, and frames that become another's after the look.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

use engine::Call;
use engine::rules::{Answer, Caller, Level, Where};
use hands::{Control, Moment, Role, Site, View};
use mac_hands::clock;
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_graphics::{
    CGWindowLevelForKey, CGWindowLevelKey, CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowLayer,
    kCGWindowNumber, kCGWindowOwnerPID,
};
use serde_json::json;

use super::Trial;
use super::pages::{DID, NEXT};
use super::says_no::{Person, Willing, pause, rule, words};

/// The menus and lists that are on the screen now: the number of each and whose it is.
fn lists() -> Vec<(i64, i64)> {
    let all = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0).unwrap();
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(all) };
    // SAFETY: names that the system defines and never changes.
    let (layer, id, owner) = unsafe { (kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerPID) };
    let level = i64::from(CGWindowLevelForKey(CGWindowLevelKey::PopUpMenuWindowLevelKey));
    let of = |w: &CFDictionary<CFString, CFType>| {
        let number = |key| w.get(key)?.downcast_ref::<CFNumber>()?.as_i64();
        (number(layer)? == level).then_some((number(id)?, number(owner)?))
    };
    all.iter().filter_map(|w| of(&w)).collect()
}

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

    /// Does this, and says what lists came up meanwhile and within 1.5 s after it: whose, and when each was seen first and last.
    fn watched(&self, step: &serde_json::Value) -> (String, BTreeMap<(i64, i64), (Duration, Duration)>) {
        let (before, over, from) = (lists(), AtomicBool::new(false), clock::now());
        std::thread::scope(|s| {
            let watch = s.spawn(|| {
                // When each was seen first and last.
                let mut came = BTreeMap::new();
                while !over.load(SeqCst) {
                    let now = clock::now().since(from);
                    for w in lists().into_iter().filter(|w| !before.contains(w)) {
                        came.entry(w).or_insert((now, now)).1 = now;
                    }
                    pause(5);
                }
                came
            });
            let (_, _, text) = self.does(Caller::at(Level::Full), step);
            // One that was asked for can come up later than the answer.
            pause(1500);
            over.store(true, SeqCst);
            (text, watch.join().unwrap())
        })
    }

    /// Trial: which keys open the browser's own list when the cursor is on it, with the browser in front and behind another app.
    pub(super) fn keys_on_a_list(&mut self) {
        for behind in [false, true] {
            for key in ["space", "down", "up", "return", "c", "alt+down"] {
                self.show("keyed");
                pause(2500);
                if behind {
                    let finder = std::process::Command::new("open").args(["-a", "Finder"]).status();
                    assert!(finder.unwrap().success());
                    pause(1500);
                }
                let cursor = self.read().map(|(_, v)| {
                    let at = v.focus.and_then(|f| v.controls.iter().find(|c| c.id == f).map(Control::line));
                    let list = v.controls.iter().find(|c| c.label == "Outer keyed").map(Control::line);
                    (at, list)
                });
                let (text, came) = self.watched(&json!([{ "do": "press", "target": key }]));
                let after = self.read().and_then(|(_, v)| {
                    v.controls.iter().find(|c| c.label == "Outer keyed").map(Control::line)
                });
                println!(
                    "       KEYED {} behind {behind}, {key}: lists {came:?} | cursor and list {cursor:?} | list after {after:?} | {}",
                    self.browser,
                    text.replace('\n', " | ")
                );
                self.does(Caller::at(Level::Full), &json!([{ "do": "press", "target": "escape" }]));
                pause(700);
            }
        }
    }

    /// Its list would open over the person's work and take their keys, so neither step on it is done, and no list comes up, not even
    /// for a moment.
    pub(super) fn opens_no_list(&mut self, name: &str) {
        let steps = [
            json!([{ "do": "click", "target": "Outer plan" }]),
            json!([{ "do": "choose", "target": "Outer plan", "text": "Team" }]),
        ];
        for step in steps {
            let (text, came) = self.watched(&step);
            println!("       the list, {step}: {came:?} {}", text.replace('\n', " | "));
            let refused = ["without opening it over the person's work", "it opens a menu"];
            if !refused.iter().any(|r| text.contains(r)) {
                self.bad(name, format!("a step on a list isn't refused, {step}: {text}"));
            }
            if !came.is_empty() {
                self.bad(name, format!("a list came up over the person's work, {step}: {came:?}"));
                self.does(Caller::at(Level::Full), &json!([{ "do": "press", "target": "escape" }]));
                pause(1000);
            }
        }
        println!("       NOT SHOWN: what is told while a list is open that the person opened");
    }

    /// A list that the page draws itself takes nobody's keys, so it is clicked, and then what is wanted in it.
    pub(super) fn uses_the_pages_list(&mut self, name: &str) {
        let (_, _, opened) =
            self.does(Caller::at(Level::Full), &json!([{ "do": "click", "target": "Outer kinds" }]));
        let (did, _, text) =
            self.does(Caller::at(Level::Full), &json!([{ "do": "click", "target": "Outer cedar" }]));
        println!(
            "       a list of the page's own: {} | then {did:?} {}",
            opened.replace('\n', " | "),
            text.replace('\n', " | ")
        );
        if did != ["outer"] {
            self.bad(
                name,
                format!("an option in a list that the page draws wasn't clicked: {opened} {text}"),
            );
        }
    }

    /// What was judged before the frame became another's isn't used after it.
    pub(super) fn turns(&mut self, name: &str) {
        println!("\n       ## {}, {name}", self.browser);
        *NEXT.lock().unwrap() = Some(self.address(name));
        let mut from: Moment = clock::now();
        let title = format!("Case {name}.");
        let there = |v: &View| {
            v.controls.iter().any(|c| c.words().contains(&title))
                && v.controls.iter().any(|c| c.label == "Inner button")
        };
        let mut seen = self.until(6000, there);
        if seen.is_none() {
            // As in `go`: a page that the browser takes for hidden doesn't go on by itself.
            NEXT.lock().unwrap().take();
            println!("       it didn't go there by itself");
            from = clock::now();
            self.show(name);
            // Less than the 7 s after which the frame is another's.
            seen = self.until(6000, there);
        }
        let Some((app, view)) = seen else {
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
        // A page that can't be told and shows nothing itself, with this one in it, is left out by the engine, so nobody is asked about it.
        let shows = |c: &Control| !matches!(c.role, Role::Page | Role::Group);
        let untold =
            view.controls.iter().any(|c| shows(c) && c.place.sites().first() == Some(&&Site::Untold));
        let named = |s: &&Site| **s != own && (untold || **s != Site::Untold);
        let theirs = |c: &Control| c.place.sites().into_iter().rfind(named).cloned();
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
        let willing = Willing::default();
        let call = Call { caller: self.asks(), person: &willing, cancelled: &|| false };
        let yes = self.engine.look(&call, Some(self.browser), None, None).text;
        let agreed = willing.0.into_inner().unwrap();
        let (after, _) = look(self.asks(), None);
        println!("       a yes: {agreed:?} {}", yes.replace('\n', " | "));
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
        // In Chrome it is in a page of the browser's, so only a look with its name asks, and that one tells no more than the name.
        if self.browser == "Safari" && (agreed.len() != 1 || !yes.contains("Inner paper")) {
            self.bad("paper", format!("it isn't told after one yes: {agreed:?} {yes}"));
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
