//! What is around a frame, lists that are opened, and frames that become another's after the look.

use engine::Call;
use engine::rules::{Caller, Level};
use hands::{Control, Moment, Role, View};
use mac_hands::clock;
use serde_json::json;

use super::Trial;
use super::pages::{DID, NEXT};
use super::says_no::{Person, pause, words};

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
}
