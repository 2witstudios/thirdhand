//! Trial: pages that say something else of themselves than that they are a page. Is the page found, is its website named, does a rule against
//! that website hold, and is it told only after 3 s in sight.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Level, Rule, Where};
use engine::{Call, Engine, Limits};
use hands::{Control, Hands, LONGEST_CALL, Role, Scope, Site, View};
use mac_hands::{Mac, clock};
use serde_json::json;

use super::{raw, show};

/// How it is written: what stands in its first tags, and in a script.
const PAGES: [(&str, &str, &str, &str); 9] = [
    ("plain", "", "", ""),
    ("design", "", "", "document.designMode = 'on'"),
    ("body", "", "contenteditable", ""),
    ("html", "contenteditable", "", ""),
    ("htmlbox", "contenteditable role=textbox aria-multiline=true", "", ""),
    ("bodybox", "", "contenteditable role=textbox aria-multiline=true", ""),
    ("none", "role=none", "role=none", ""),
    ("group", "role=group", "role=group", ""),
    (
        "late",
        "",
        "",
        "setTimeout(() => { document.body.contentEditable = true; document.designMode = 'on' }, 500)",
    ),
];
/// The other website's page in a page that may be used.
const FRAMES: [(&str, &str); 9] = [
    ("frame", "<iframe src=URL/v/plain></iframe>"),
    ("frame-design", "<iframe src=URL/v/design></iframe>"),
    ("frame-body", "<iframe src=URL/v/body></iframe>"),
    ("frame-presentation", "<iframe role=presentation src=URL/v/plain></iframe>"),
    ("frame-none", "<iframe role=none src=URL/v/plain></iframe>"),
    ("frame-none-design", "<iframe role=none src=URL/v/design></iframe>"),
    ("frame-group", "<iframe role=group src=URL/v/plain></iframe>"),
    ("frame-in-none", "<div role=none><iframe src=URL/v/plain></iframe></div>"),
    ("object", "<object type=text/html data=URL/v/plain></object>"),
];

pub(super) static DID: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub(super) fn page(asked: &str, port: u16) -> Option<String> {
    let path = asked.split(' ').nth(1)?;
    if let Some(what) = path.strip_prefix("/did?") {
        DID.lock().unwrap().push(what.to_owned());
        return Some(String::new());
    }
    if let Some(name) = path.strip_prefix("/v/") {
        let (_, html, body, script) = PAGES.iter().find(|p| p.0 == name)?;
        return Some(format!(
            "<!doctype html><html {html}><head><title>Title of it</title></head><body {body}><p>Secret words</p>\
             <button onclick=\"fetch('/did?pressed')\">Press it</button><script>{script}</script></body></html>"
        ));
    }
    let (_, frame) = FRAMES.iter().find(|f| Some(f.0) == path.strip_prefix("/f/"))?;
    let frame = frame.replace("URL", &format!("http://localhost:{port}"));
    Some(format!("<!doctype html><title>Around</title><p>Around it</p><button>Outer</button>{frame}"))
}

struct Person;

impl Ask for Person {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        println!("       asked: {} in {:?}", question.what, question.window);
        Said::No
    }
}

/// Everything, but never this website.
fn never(site: &str) -> Caller {
    let mut caller = Caller::at(Level::Full);
    caller.layers[0].rules.push(Rule {
        id: "never".into(),
        answer: Answer::Never,
        what: None,
        place: Some(Where::Site(Site::Host(site.into()))),
        control: None,
        exactly: None,
        until: None,
        times: None,
    });
    caller
}

fn pause(ms: u64) {
    let end = clock::now() + Duration::from_millis(ms);
    while clock::now() < end {
        std::thread::park_timeout(clock::left(end));
    }
}

fn button(view: &View) -> Option<&Control> {
    view.controls.iter().find(|c| c.label.contains("Press it"))
}

pub(super) fn tries(browser: &str, port: u16) -> Vec<String> {
    let mac = Arc::new(Mac::default());
    let engine = Engine::new(mac.clone(), Limits::default());
    let (site, own) = (format!("localhost:{port}"), format!("127.0.0.1:{port}"));
    let free = Caller::at(Level::Full);
    let forbidden = never(&site);
    let call = |caller: &Caller| Call { caller: caller.clone(), person: &Person, cancelled: &|| false };
    let mut wrong = Vec::new();
    let all = PAGES.iter().map(|p| (p.0, false)).chain(FRAMES.iter().map(|f| (f.0, true)));
    for (name, framed) in all {
        let (address, on) = if framed {
            (format!("http://{own}/f/{name}"), format!("on {site}, in {own}"))
        } else {
            (format!("http://{site}/v/{name}"), format!("on {site}"))
        };
        println!("\n       ## {browser}, {name}");
        show(browser, port, &address);
        pause(1500);
        let mut bad = |what: String| {
            println!("       WRONG {browser}, {name}: {what}");
            wrong.push(format!("{browser}, {name}: {what}"));
        };
        // Until the hands tell the button, or 12 s, as one whose page isn't told never comes.
        let end = clock::now() + Duration::from_secs(12);
        let mut seen;
        loop {
            seen = mac.find(browser).and_then(|app| {
                mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL).ok().map(|view| (app, view))
            });
            let there = seen.as_ref().is_some_and(|(_, v)| !v.loading && button(v).is_some());
            if there || clock::now() > end {
                break;
            }
            pause(100);
        }
        let Some((app, view)) = seen else {
            bad("nothing could be read".into());
            continue;
        };
        let run = i32::try_from(app.run).unwrap();
        println!(
            "       what the browser says, from the button up: {:?}",
            raw::above(run, "AXButton", "Press it")
        );
        let of = |c: &Control| format!("{:?} {:?} {:?}", c.role, c.words(), c.place.told());
        let pages: Vec<String> = view.controls.iter().filter(|c| c.role == Role::Page).map(of).collect();
        println!("       the pages: {pages:?}; without one: {:?}", view.pageless);
        match button(&view) {
            Some(c) if c.place.told().as_deref() == Some(&on) => println!("       the button is {on}"),
            Some(c) => bad(format!("the button is told {:?}, not {on}", c.place.told())),
            None => println!("       the hands don't tell the button"),
        }

        let look = engine.look(&call(&forbidden), Some(browser), None, None);
        if look.text.contains("Secret words") || look.text.contains("Press it") {
            bad(format!("a look tells what is forbidden: {}", look.text));
        } else {
            println!("       a look without it: {}", look.text.replace('\n', " | "));
        }
        DID.lock().unwrap().clear();
        for step in
            [json!([{ "do": "click", "target": "Press it" }]), json!([{ "do": "press", "target": "space" }])]
        {
            let act = engine.act(&call(&forbidden), browser, &step);
            println!("       {step}, forbidden: failed {}, {:?}", act.failed, act.receipts);
            pause(300);
            if !act.failed && !framed || !DID.lock().unwrap().is_empty() {
                bad(format!("{step} was done on a forbidden website: {}", act.text));
            }
        }
        // That the same step is done where it is allowed.
        DID.lock().unwrap().clear();
        let act = engine.act(&call(&free), browser, &json!([{ "do": "click", "target": "Press it" }]));
        pause(500);
        println!("       allowed: failed {}, the page heard {:?}", act.failed, DID.lock().unwrap());
        if framed {
            continue;
        }
        // Out of sight and back: it may be old for 3 s.
        raw::minimises(run, true);
        pause(1500);
        let back = clock::now();
        raw::minimises(run, false);
        let told = loop {
            let look = engine.look(&call(&free), Some(browser), None, None);
            let after = clock::now().since(back);
            if look.text.contains("Secret words") {
                break Some(after);
            }
            if after > Duration::from_secs(12) {
                break None;
            }
            pause(50);
        };
        println!("       told again {told:?} after it came back");
        match told {
            Some(after) if after < Duration::from_secs(3) => {
                bad(format!("told {after:?} after it came back"))
            }
            None => bad("not told again within 12 s, so this shows nothing".into()),
            _ => (),
        }
    }
    wrong
}
