//! Tables drawn at random, sent as a call sends them, and a step done under each: against `page`, a third version of the
//! rules, from the page's text alone.

use std::collections::BTreeMap;

use engine::guard::Said;
use engine::rules::Caller;
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Kind, Role};
use serde_json::{Value, json};

use super::page::{Layer, Line, Open, Page, Says, Step, answer};
use super::{Desk, Person, act};

const STRICT: Open = Open { under_as_close: true };
const WHATS: [&str; 12] = [
    "see", "change", "send", "delete", "pay", "publish", "install", "share", "upload", "sign_in", "front",
    "unclear",
];

/// A chance that is the same on every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 11).unwrap() % n
    }

    fn of<T: Clone>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())].clone()
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
}

/// How the browser names a page, one around it, and which websites these are.
type Spot = (&'static str, &'static str, &'static [Page]);
const SHOP: Page = Page::Host("example.com", 443);
const SUB: Page = Page::Host("a.example.com", 443);
const SPOTS: [Spot; 19] = [
    ("https://example.com/", "", &[SHOP]),
    ("https://example.com:443/x?y=bank.example.org", "", &[SHOP]),
    ("https://example.com./", "", &[SHOP]),
    ("view-source:https://example.com/", "", &[SHOP]),
    ("blob:https://example.com/0b75-bbc0", "", &[SHOP]),
    ("filesystem:https://example.com/temporary/a", "", &[SHOP]),
    ("https://bank.example.org@example.com/", "", &[SHOP]),
    ("https://example.com:8443/", "", &[Page::Host("example.com", 8443)]),
    ("http://example.com/", "", &[Page::Host("example.com", 80)]),
    ("http://example.com:8443/", "", &[Page::Host("example.com", 8443)]),
    ("https://a.example.com/", "", &[SUB]),
    ("https://a.example.com:8443/", "", &[Page::Host("a.example.com", 8443)]),
    ("https://notexample.com/", "", &[Page::Host("notexample.com", 443)]),
    ("https://example.org/", "", &[Page::Host("example.org", 443)]),
    ("", "", &[Page::Untold]),
    ("https://a.example.com/", "https://example.com/", &[SUB, SHOP]),
    ("https://example.com/", "https://a.example.com:8443/", &[SHOP, Page::Host("a.example.com", 8443)]),
    ("https://example.org/", "https://example.com/", &[Page::Host("example.org", 443), SHOP]),
    ("https://example.com/", "", &[SHOP]),
];
const SITES: [&str; 9] = [
    "example.com",
    "example.com",
    "example.com:8443",
    "example.com:80",
    "*.example.com",
    "a.example.com",
    "example.org",
    "*",
    "*",
];

/// What is done: the button's name, how, and the kinds of thing it is.
type Deed = (&'static str, How, &'static [&'static str]);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    Click,
    Return,
    Menu,
    /// Beside a sum of money.
    Sum,
    Risky,
    Type,
}
const DEEDS: [Deed; 16] = [
    ("Send", How::Click, &["send"]),
    ("Send", How::Return, &["send"]),
    ("Send", How::Menu, &["send"]),
    ("Send", How::Sum, &["send", "pay"]),
    ("Send", How::Risky, &["send", "unclear"]),
    ("Delete", How::Click, &["delete"]),
    ("Delete", How::Menu, &["delete"]),
    ("Pay now", How::Click, &["pay"]),
    ("Publish", How::Click, &["publish"]),
    ("Install", How::Click, &["install"]),
    ("Share", How::Click, &["share", "send"]),
    ("Zorp", How::Click, &["unclear"]),
    ("Zorp", How::Return, &["unclear"]),
    ("Zorp", How::Sum, &["unclear", "pay"]),
    ("Zorp", How::Menu, &["unclear"]),
    ("", How::Type, &["change"]),
];

fn desk(spot: Option<Spot>, deed: Deed, caller: Caller) -> (Desk, Value) {
    let (name, how, _) = deed;
    let record = || vec![Does::Record("done".into())];
    let on = |widget: Widget| match spot {
        Some((page, "", _)) => widget.at(page),
        Some((page, around, _)) => widget.framed(page, around),
        None => widget,
    };
    let mut widgets = vec![w(Role::Window, "Window")];
    if let Some((page, around, _)) = spot {
        widgets.push(w(Role::Page, "Page").at(if around.is_empty() { page } else { around }));
    }
    let field = widgets.len() + 1;
    widgets.push(on(w(Role::Field, "Title")));
    if !matches!(how, How::Menu | How::Type) {
        widgets.push(on(w(Role::Button, name).does(record())));
    }
    if how == How::Sum {
        widgets.push(on(w(Role::Text, "Total: $45.00")));
    }
    let mut app = FakeApp::new(1, "App", widgets);
    app.app.kind = if spot.is_some() { Kind::Browser } else { Kind::Ordinary };
    app.focus = Some(app.id(field as u64));
    if how == How::Return {
        app.default = Some(app.id(field as u64 + 1));
    }
    if how == How::Menu {
        app = app.item(&format!("Things > {name}"), "", record(), false);
    }
    let step = match how {
        How::Click | How::Sum => json!([{"do": "click", "target": name}]),
        How::Risky => json!([{"do": "click", "target": name, "risky": true}]),
        How::Return => json!([{"do": "press", "target": "return"}]),
        How::Menu => json!([{"do": "menu", "target": format!("Things > {name}")}]),
        How::Type => json!([{"do": "type", "target": "Title", "text": "Soup"}]),
    };
    let mut desk = Desk::new(vec![app]);
    desk.caller = caller;
    (desk, step)
}

fn caller(layers: &[Layer], kept: &[Line]) -> Value {
    let each = |lines: &[Line], from: &str| -> Vec<Value> {
        lines.iter().enumerate().map(|(i, l)| l.json(&format!("{from}/{i}"))).collect()
    };
    let layers: Vec<Value> = layers
        .iter()
        .enumerate()
        .map(|(i, l)| {
            json!({"who": if i == 0 { "machine" } else { "role" }, "name": format!("l{i}"),
                "level": if l.full { "full" } else { "ask" }, "rules": each(&l.lines, &format!("l{i}"))})
        })
        .collect();
    json!({"layers": layers, "kept": each(kept, "kept")})
}

/// What really happens: whether it runs when the person says no, and when they say yes.
fn found(spot: Option<Spot>, deed: Deed, said: &Value) -> (Option<Says>, String) {
    let run = |says: Said| {
        let (desk, step) = desk(spot, deed, Caller::read(said).unwrap());
        let person = Person::new(says);
        let out = act(&desk, &person, &step);
        let typed = desk.fake.world().apps[0].widgets.iter().any(|w| w.control.value == "Soup");
        let ran = if deed.1 == How::Type { typed } else { !desk.record().is_empty() };
        (ran, person.asked().iter().map(|q| q.what.clone()).collect::<Vec<_>>(), out.text)
    };
    let (alone, asked, text) = run(Said::No);
    if alone {
        assert!(asked.is_empty(), "asked, was told no and did it: {asked:?}");
        return (Some(Says::Allow), text);
    }
    let (with, asked, text) = run(Said::Once);
    let says = if with { Says::Ask } else { Says::Never };
    // Of a frame that isn't open yet the agent hears nothing, so it finds no control there: it has to ask first.
    let not_told =
        text.contains("FAILED") && text.contains("Not shown, since the person hasn't allowed it yet");
    ((!not_told).then_some(says), format!("{asked:?}\n{text}"))
}

/// Each step is what it is taken for here: at Full, "never" for that and nothing else stops it.
#[test]
fn the_steps_are_what_they_are_called() {
    let mut wrong = Vec::new();
    for spot in [None, Some(SPOTS[0])] {
        for deed in DEEDS {
            for what in WHATS {
                let line = Line { what: Some(what), says: Some(Says::Never), ..Line::default() };
                let said = caller(&[Layer { full: true, lines: vec![line] }], &[]);
                let (says, text) = found(spot, deed, &said);
                let right = if what == "see" || deed.2.contains(&what) { Says::Never } else { Says::Allow };
                if says != Some(right) {
                    wrong.push(format!(
                        "{} {:?} {what}: never, page {}: {says:?}\n{text}",
                        deed.0,
                        deed.1,
                        spot.is_some()
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n---\n"));
}

fn line(dice: &mut Dice, deed: Deed, kept: bool) -> Line {
    loop {
        let mut line = Line {
            says: Some(if kept { Says::Allow } else { dice.of(&[Says::Allow, Says::Ask, Says::Never]) }),
            over: dice.one_in(12),
            once: kept && dice.one_in(3),
            ..Line::default()
        };
        if dice.one_in(2) {
            line.what = Some(if dice.one_in(3) { dice.of(&WHATS) } else { dice.of(deed.2) });
        }
        match dice.below(6) {
            0 => line.app = Some(dice.of(&["test.app", "TEST.App", "test.other", "*"])),
            1 | 2 if line.what.is_some() => {}
            _ => line.site = Some(dice.of(&SITES)),
        }
        if !kept
            && line.says != Some(Says::Allow)
            && (line.app.is_some() || line.site.is_some())
            && dice.one_in(4)
        {
            line.control = Some(dice.of(&[" send ", "Send", "ZORP", "Delete", "pay now", "Cancel"]));
        }
        // No file is allowed without its folder.
        let every = line.what == Some("upload") && line.says == Some(Says::Allow);
        if !every && (line.what.is_some() || line.app.is_some() || line.site.is_some()) {
            return line;
        }
    }
}

#[test]
fn random_tables_say_what_the_page_says() {
    let mut dice = Dice(std::env::var("SEED").map_or(0x0dd_ba11_c0de, |s| s.parse().unwrap()));
    let (mut wrong, mut seen) = (BTreeMap::<String, (usize, String, usize)>::new(), BTreeMap::new());
    for _ in 0..12_000 {
        let spot = if dice.one_in(8) { None } else { Some(dice.of(&SPOTS)) };
        let deed = dice.of(&DEEDS);
        let layers: Vec<Layer> = (0..=dice.below(3))
            .map(|_| Layer {
                full: !dice.one_in(3),
                lines: (0..dice.below(5)).map(|_| line(&mut dice, deed, false)).collect(),
            })
            .collect();
        let kept: Vec<Line> = (0..dice.below(5)).map(|_| line(&mut dice, deed, true)).collect();
        let said = caller(&layers, &kept);
        let step = Step {
            app: "test.app",
            pages: spot.map(|s| s.2.to_vec()).unwrap_or_default(),
            whats: deed.2.to_vec(),
            buttons: vec![deed.0],
        };
        let (says, text) = found(spot, deed, &said);
        // Where only being there was asked about, that is what is compared.
        let being_there = Step { whats: Vec::new(), pages: step.pages.clone(), buttons: Vec::new(), ..step };
        let right = answer(&layers, &kept, if says.is_some() { &step } else { &being_there }, STRICT);
        let says = says.unwrap_or(Says::Ask);
        *seen.entry(format!("{right:?}")).or_insert(0) += 1;
        if says != right {
            let kind =
                format!("{says:?} where the page says {right:?}, {:?}, {:?}", deed.1, spot.map(|s| s.0));
            let size = said.to_string().len();
            let case = format!("{} {said}\n{text}", deed.0);
            let all = wrong.entry(kind).or_insert((0, String::new(), usize::MAX));
            all.0 += 1;
            if size < all.2 {
                (all.1, all.2) = (case, size);
            }
        }
    }
    println!("{seen:?}");
    let total: usize = wrong.values().map(|w| w.0).sum();
    let told: Vec<String> = wrong.iter().map(|(k, (n, case, _))| format!("{n} × {k}\n{case}")).collect();
    assert!(wrong.is_empty(), "{total} wrong\n{}", told.join("\n---\n"));
}
