//! The person leaves the cursor somewhere in the browser's window with something half typed, and goes to their own app. An agent does one step in that window. They
//! come back and type on: their next letter has to stand where they left the cursor, and nothing of theirs may be gone. What that is comes from the same round
//! without a step. It opens windows and takes the front: `cargo test -p mac-hands --test next -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

// Other tests use more of these.
#[allow(dead_code)]
mod desk;
#[allow(dead_code)]
mod form;
mod items;
#[allow(dead_code)]
mod placed;
mod who;

use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use desk::*;
use engine::{Engine, Limits};
use mac_hands::{Mac, clock, front, helper};
use objc2::MainThreadMarker;
use objc2_application_services::AXUIElement;
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::CGEventFlags;
use serde_json::{Value, json};

/// Leaving a field is told, since a page can save or check by it. Name moves the cursor by its label, Later a while after it was used, and Asks opens a dialog that
/// takes it.
const PAGE: &str = r#"<!doctype html><title>Page</title><form onsubmit="tell('sent '+City.value);return false"><input id=City aria-label=City></form>
<button onclick="tell('did Buy')">Buy</button><button onclick="tell('did Later');setTimeout(()=>Other.focus(),200)">Later</button>
<button onclick="tell('did Asks');Box.showModal()">Asks</button><label><input type=checkbox aria-label=News onclick="tell('did News')">News</label>
<input id=Other aria-label=Other><a href="/next">Onward</a><dialog id=Box><input aria-label=Inside autofocus></dialog>
<div contenteditable role=textbox aria-label=Rich style="position:fixed;left:0;top:90px;width:95%;height:60px;border:1px solid"></div>
<textarea aria-label=Mine style="position:fixed;left:0;top:170px;width:95%;height:120px"></textarea>
<script>let n=0;function tell(s){new Image().src='/told?'+encodeURIComponent(s)+'&'+(++n)}
addEventListener('input',e=>tell(e.target.ariaLabel+' holds '+(e.target.value??e.target.innerText)),true);tell('up');</script>"#;

const A: u16 = 0;
const K: u16 = 40;
const LEFT: u16 = 123;
const DELETE: u16 = 51;
const ESCAPE: u16 = 53;

/// Where they leave the cursor.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Place {
    Bar,
    /// With the last letter chosen, which the next one takes the place of.
    BarChosen,
    Find,
    /// In the bar, with a word of theirs in the field that finds as well.
    BarOverFind,
    Mine,
    MineChosen,
    Rich,
}

/// How they come back.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Back {
    Later,
    AtOnce,
    /// While the browser hangs for 0.4 s.
    WhileItHangs,
}

type Field = CFRetained<AXUIElement>;

struct Tab<'a> {
    name: &'static str,
    pid: u32,
    theirs: &'a form::Form,
    engine: Engine,
    wrong: usize,
}

impl Tab<'_> {
    fn check(&mut self, what: &str, ok: bool) {
        println!("{} {}: {what}", if ok { "ok    " } else { "WRONG " }, self.name);
        self.wrong += usize::from(!ok);
    }

    fn look(&self) -> String {
        self.engine.look(&call(), Some(self.name), None, None).text
    }

    fn act(&self, steps: &Value) -> String {
        let out = self.engine.act(&call(), self.name, steps);
        println!("       {steps}: lent {} times, {:?}", out.borrowed.len(), out.receipts);
        out.text
    }

    /// They click into this field of the page and empty it.
    fn into(&self, label: &str) {
        click(middle(&labelled(self.pid, label)));
        pause(150);
        key(A, CGEventFlags::MaskCommand);
        key(DELETE, CGEventFlags::empty());
        pause(100);
    }

    /// They write "qqq" there, with nothing of theirs elsewhere, and go to their own app. Gives what has the cursor.
    fn leaves(&self, place: Place) -> Field {
        bring(self.pid);
        pause(200);
        (0..2).for_each(|_| key(ESCAPE, CGEventFlags::empty()));
        for label in ["City", "Rich", "Mine"] {
            self.into(label);
        }
        match place {
            Place::Bar | Place::BarChosen => key(L, CGEventFlags::MaskCommand),
            Place::Find => key(F, CGEventFlags::MaskCommand),
            Place::BarOverFind => {
                key(F, CGEventFlags::MaskCommand);
                pause(400);
                key(Q, CGEventFlags::empty());
                pause(200);
                key(L, CGEventFlags::MaskCommand);
            }
            Place::Mine | Place::MineChosen => self.into("Mine"),
            Place::Rich => self.into("Rich"),
        }
        pause(400);
        (0..3).for_each(|_| key(Q, CGEventFlags::empty()));
        let field = form::wait("their letters where the cursor is", || {
            has_cursor(self.pid).filter(|el| text(el).starts_with("qqq"))
        });
        match place {
            Place::Bar | Place::Find | Place::BarOverFind => {}
            Place::Mine | Place::Rich => key(LEFT, CGEventFlags::empty()),
            Place::BarChosen | Place::MineChosen => key(LEFT, CGEventFlags::MaskShift),
        }
        bring(self.theirs.theirs);
        // Longer than what still counts as theirs while a step begins.
        pause(2500);
        field
    }

    /// They come back and type one letter. What stands in their field then.
    fn types_on(&self, field: &AXUIElement, back: Back) -> String {
        let pid = self.pid.to_string();
        let signal = |which: &str| Command::new("kill").args([which, &pid]).status().unwrap();
        if back == Back::Later {
            pause(700);
        }
        if back == Back::WhileItHangs {
            signal("-STOP");
        }
        bring(self.pid);
        if back == Back::WhileItHangs {
            pause(400);
            signal("-CONT");
        }
        pause(if back == Back::Later { 400 } else { 60 });
        key(K, CGEventFlags::empty());
        pause(700);
        text(field)
    }

    /// What stands there if no agent does anything.
    fn alone(&self, place: Place) -> String {
        let field = self.leaves(place);
        self.types_on(&field, Back::Later)
    }

    fn round(&mut self, place: Place, wants: &str, steps: &Value, done: &str, back: Back) {
        let field = self.leaves(place);
        self.look();
        let had = told().len();
        let said = self.act(steps);
        let now = self.types_on(&field, back);
        let heard = told().split_off(had);
        let told_so = said.contains("couldn't be put back");
        self.check(
            &format!("{place:?}, {steps}, back {back:?}: their field holds {now:?}, without a step {wants:?}, the page heard {heard:?}, told as moved: {told_so}"),
            now == wants && !told_so && heard.iter().any(|t| t == done),
        );
    }
}

/// Gives how many of these went wrong. One that can't be done is one of them, and doesn't keep the others from being tried.
fn part(name: &'static str, place: Place, port: u16, theirs: &form::Form) -> usize {
    ends(name);
    let had = told().len();
    shows(name, &format!("http://127.0.0.1:{port}/page"));
    let end = clock::now() + Duration::from_secs(45);
    while !told()[had..].iter().any(|t| t == "up") {
        assert!(clock::now() < end, "{name}: the page didn't come: {:?}", told());
        pause(50);
    }
    let pid = form::wait("the browser in front", || form::front().filter(|f| *f != theirs.theirs));
    pause(1500);
    placed::placed(pid, "Page", 40.0);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let mut it = Tab { name, pid, theirs, engine, wrong: 0 };
    // Its pages are told only once someone asks for them.
    it.look();
    if place == Place::Bar {
        // Nothing was typed yet, and a text goes into the page.
        bring(theirs.theirs);
        pause(2500);
        let had = told().len();
        it.act(&json!([{"do": "type", "target": "City", "text": "Rome"}]));
        let heard = told().split_off(had);
        it.check(
            &format!("on a page that has just come a text goes: {heard:?}"),
            heard.iter().any(|t| t == "City holds Rome"),
        );
    }
    let wants = it.alone(place);
    let whole = wants.matches('q').count() + wants.matches('k').count() == 4 || wants.contains("qqk");
    it.check(&format!("{place:?}, without a step their field holds {wants:?}"), whole);
    let writes = json!([{"do": "type", "target": "City", "text": "Oslo"}]);
    for back in [Back::Later, Back::AtOnce, Back::WhileItHangs] {
        it.round(place, &wants, &writes, "City holds Oslo", back);
    }
    let sends =
        json!([{"do": "type", "target": "City", "text": "Bern"}, {"do": "press", "target": "return"}]);
    it.round(place, &wants, &sends, "sent Bern", Back::Later);
    if matches!(place, Place::Bar | Place::Mine) {
        for (used, done) in [("Buy", "did Buy"), ("Later", "did Later"), ("News", "did News")] {
            it.round(place, &wants, &json!([{"do": "click", "target": used}]), done, Back::Later);
        }
        it.round(
            place,
            &wants,
            &json!([{"do": "type", "target": "Rich", "text": "Pisa"}]),
            "Rich holds Pisa",
            Back::Later,
        );
    }
    if place == Place::Bar {
        it.round(Place::BarOverFind, &wants, &writes, "City holds Oslo", Back::Later);
        // Safari says which of the two has the cursor, and Chrome doesn't. So there it isn't moved at all.
        let field = it.leaves(Place::BarOverFind);
        it.look();
        let said = it.act(&json!([{"do": "click", "target": "City"}]));
        let now = it.types_on(&field, Back::Later);
        let refused = said.contains("half typed in this window");
        it.check(
            &format!("two half texts, a click into City: their field holds {now:?}, refused {refused}"),
            now == wants && refused == (name != "Safari"),
        );
        it.round(place, &wants, &json!([{"do": "click", "target": "Onward"}]), "up", Back::Later);
        it.round(place, &wants, &json!([{"do": "click", "target": "Asks"}]), "did Asks", Back::Later);
    }
    it.wrong
}

pub(crate) fn main() {
    if helper::served() {
        return;
    }
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens windows and takes the front. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this opens windows: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let folder = std::env::temp_dir().join(format!("thirdhand-next-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        form::build(&folder);
        let theirs = form::open(&folder, 0);
        let port = serve(PAGE);
        let mut failed = 0;
        for name in ["Google Chrome", "Safari"] {
            for place in
                [Place::Bar, Place::BarChosen, Place::Find, Place::Mine, Place::MineChosen, Place::Rich]
            {
                let tried = std::panic::AssertUnwindSafe(|| part(name, place, port, &theirs));
                let wrong = std::panic::catch_unwind(tried).unwrap_or(1);
                println!(
                    "{} {name}, {place:?}: {wrong} went wrong",
                    if wrong == 0 { "ok    " } else { "FAILED" }
                );
                failed += wrong;
            }
            ends(name);
        }
        drop(theirs);
        let wrong = std::panic::catch_unwind(|| items::steps(&folder)).unwrap_or(1);
        println!(
            "{} what a menu's item does at the cursor: {wrong} went wrong",
            if wrong == 0 { "ok    " } else { "FAILED" }
        );
        failed += wrong;
        std::process::exit(i32::from(failed > 0));
    });
    front::turn(main);
}
