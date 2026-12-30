//! Which website each control is on, in real browsers and with frames of every sort. It opens windows, so it
//! runs on machines nobody is using: `cargo test -p mac-hands --test web -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod clicks;
mod heap;
mod older;
mod opened;
mod pasted;
// Only a little of it is used here.
#[allow(dead_code)]
mod raw;
mod slow;
mod unopened;
mod whose;

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::sync::LazyLock;
use std::time::Duration;

use engine::guard::{Case, Guard, Verdict};
use engine::rules::{Caller, Level};
use engine::table::Table;
use hands::{
    Action, Answer, App, Chord, Control, Hands, LONGEST_CALL, Menu, Place, Role, Scope, Site, Trouble, View,
};
use mac_hands::{Mac, clock, front};
use objc2::MainThreadMarker;

/// The same server under another name is another website.
const PAGE: &str = r#"<!doctype html><title>Shop</title><button>Buy</button>
<iframe title=other src="http://localhost:PORT/frame"></iframe>
<iframe title=written srcdoc="<button>Written</button>"></iframe>
<iframe title=data src="data:text/html,<button>Data</button>"></iframe>
<iframe title=empty id=empty></iframe>
<div role=listbox aria-label=Region><div style="height:40px">
<div role=option onclick="document.title='North it is'">North</div></div></div>
<div role=listbox aria-label=Town><div role=group aria-label=Coast><div role=option>Harbour</div></div></div>
<a href="/b">Inside</a><a href="https://pay.example.net/x">Outside</a><a href='#top'>Top</a><a role=link tabindex=0>Bare</a>
<ul><li>Plain</li></ul><div role=list>Loose</div>
<input type=file aria-label=Photo>
<div role=dialog aria-label=Ask><button>Later</button></div><div role=alertdialog><button>Stop</button></div>
<script>
const d = document.getElementById("empty").contentDocument, b = d.createElement("button");
b.textContent = "Empty"; d.body.append(b);
document.title = "Shop, ready";
</script>"#;
/// It claims to be another one, in every way a page can.
const FRAME: &str = r#"<!doctype html><title>bank.example.com</title><base href="https://bank.example.com/">
<button aria-label="Pay">x</button><a href="https://bank.example.com/">Bank</a>"#;

pub(crate) fn main() {
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens browsers. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this opens browsers: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    let _ = heap::STEP.set(22);
    LazyLock::force(&heap::END);
    front::watch(main);
    std::thread::spawn(|| {
        let port = serve();
        let failed = ["Google Chrome", "Safari"].into_iter().filter(|browser| {
            let ok = std::panic::catch_unwind(|| sites(browser, port)).is_ok();
            println!("{} {browser}", if ok { "ok    " } else { "FAILED" });
            !ok
        });
        let failed = failed.count();
        heap::say_what_was_too_slow();
        std::process::exit(i32::from(failed > 0));
    });
    front::turn(main);
}

fn answer(mut to: TcpStream, port: u16) {
    let mut asked = String::new();
    let _ = BufReader::new(&to).read_line(&mut asked);
    let text = match () {
        () if asked.contains("/frame") => FRAME,
        () if asked.contains("/clicks") => clicks::PAGE,
        () if asked.contains("/pasted") => pasted::PAGE,
        () if asked.contains("/opened") => opened::PAGE,
        () if asked.contains("/older") => older::PAGE,
        () if asked.contains("/newer") => older::NEWER,
        () if asked.contains("/lists") => unopened::PAGE,
        () => PAGE,
    }
    .replace("PORT", &port.to_string());
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close";
    let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{text}", text.len());
}

fn serve() -> u16 {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = at.local_addr().unwrap().port();
    std::thread::spawn(move || {
        // Each by itself: Chrome opens connections ahead of time, and asks nothing on them.
        at.incoming().flatten().for_each(|to| drop(std::thread::spawn(move || answer(to, port))));
    });
    port
}

/// Opens this address in it. Chrome gets a profile of its own, and once it is running, another tab.
fn show(browser: &str, port: u16, address: &str) {
    let mut open = Command::new("open");
    open.args(["-a", browser]);
    if browser == "Safari" {
        open.arg(address);
    } else {
        let home = std::env::temp_dir().join(format!("thirdhand-web-{port}"));
        open.args(["-n", "--args", "--no-first-run", "--no-default-browser-check"]);
        open.arg(format!("--user-data-dir={}", home.display())).arg(address);
    }
    assert!(open.status().unwrap().success());
}

fn sites(browser: &str, port: u16) {
    let address = format!("http://127.0.0.1:{port}/?key=secret");
    show(browser, port, &address);

    let own = format!("127.0.0.1:{port}");
    let untold = format!("on a website that can't be told, in {own}");
    let want = [
        ("Buy", format!("on {own}")),
        ("Pay", format!("on localhost:{port}, in {own}")),
        ("Written", format!("on {own}")),
        ("Data", untold.clone()),
        ("Empty", untold),
    ];
    let has = |v: &View| want.iter().all(|(name, _)| v.controls.iter().any(|c| c.label == *name));
    let mac = Mac::default();
    let end = clock::now() + Duration::from_secs(20);
    let view = loop {
        let now = clock::now();
        let view =
            mac.find(browser).map(|app| mac.read(&app, Scope::Whole, now + Duration::from_millis(1500)));
        match view {
            Some(Ok(view)) if !view.loading && has(&view) => break view,
            _ if now < end => std::thread::park_timeout(Duration::from_millis(100)),
            Some(Ok(view)) => panic!("not all there: {:#?}", lines(&view)),
            other => panic!("not read: {:?}", other.map(|v| v.err())),
        }
    };
    println!("{}", lines(&view).join("\n"));
    // Asked one by one, and then all in one question.
    let app = mac.find(browser).unwrap();
    let again = mac.read(&app, Scope::Whole, clock::now() + Duration::from_millis(1500)).unwrap();
    for view in [&view, &again] {
        for (name, site) in &want {
            let all: Vec<_> = view.controls.iter().filter(|c| c.label == *name).collect();
            assert!(
                all.iter().all(|c| c.place.told().as_ref() == Some(site)),
                "{name}: {:?}, not {site}",
                all[0].place.told()
            );
        }
        assert!(!lines(view).iter().any(|l| l.starts_with("page") && l.contains("secret")));
        let outside = view.controls.iter().filter(|c| !c.place.is_page()).count();
        assert!(outside > 0, "the browser's own controls are on no website");
    }
    for view in [&view, &again] {
        let leads = |name: &str| named(view, name).unwrap_or_else(|| panic!("no {name}")).leads;
        let host = |h: &str| Some(Site::Host(h.into()));
        assert_eq!([leads("Inside"), leads("Outside")], [host(&own), host("pay.example.net")]);
        assert_eq!([leads("Top"), leads("Bare")], [None, None]);
        for name in ["Later", "Stop"] {
            let at = view.controls.iter().position(|c| c.label == name).unwrap();
            let (dialog, button) = (&view.controls[at - 1], &view.controls[at]);
            assert!(
                dialog.role == Role::Dialog && dialog.depth < button.depth,
                "{name} is in a dialog: {dialog:?}"
            );
        }
        // The frame says so itself, and it is where that link leads.
        assert_eq!(leads("Bank"), host("bank.example.com"));
        assert!(
            !view.controls.iter().any(|c| c.role == Role::Text && c.words().is_empty()),
            "all could be read"
        );
    }
    let reads = |what: &str, times| {
        // One read of thousands had no answer in 1.5 s; why isn't known (Safari on macOS 26, run 52160882220). Up to three are let
        // pass. The read after each has to succeed, so this many reads were done, and no two in a row had no answer.
        let (from, mut hung) = (clock::now(), 0);
        let read = || mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL);
        heap::stays_flat(what, times, || {
            let began = clock::now();
            let mut view = read();
            if matches!(view, Err(Trouble::Hung)) {
                hung += 1;
                println!(
                    "       {what}: no answer in {:?}, {:?} from the start",
                    clock::now().since(began),
                    began.since(from)
                );
                view = read();
            }
            drop(view.unwrap());
        });
        assert!(hung <= 3, "{hung} reads had no answer in time");
    };
    reads("reads of the page at first", 640);
    slow::loads(&mac, &app, |address| show(browser, port, address));
    show(browser, port, &format!("http://127.0.0.1:{port}/clicks"));
    clicks::tries(browser, &mac, &app);
    // Each tells for itself what is wrong: hosted Macs are few.
    let page = |path: &str| show(browser, port, &format!("http://127.0.0.1:{port}/{path}"));
    let wrong = |what: &str, tries: &dyn Fn()| {
        let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(tries)).is_ok();
        println!("{} {what} in {browser}", if ok { "ok    " } else { "FAILED" });
        !ok
    };
    let pasted = wrong("what is pasted", &|| {
        page("pasted");
        // Whatever ran before this, and in whatever order.
        until(&mac, &app, "the page to paste in", |v| {
            !v.loading && lines(v).iter().any(|l| l.contains("Pasted 0: ready"))
        });
        let run = i32::try_from(app.run).unwrap();
        raw::alone(run, "Pasted 0");
        until(&mac, &app, "that window alone", |v| {
            v.controls.iter().filter(|c| c.role == Role::Window && c.depth == 0).count() == 1
        });
        pasted::tries(&mac, &app);
    });
    let opened = wrong("an opened list", &|| opened::asks(browser, &mac, &app, page));
    let shut = wrong("a list that is shut", &|| {
        page("lists");
        unopened::tries(browser, &mac, &app);
    });
    // Back to the first page.
    show(browser, port, &address);
    // WebKit makes some of a page's things anew just after it is loaded (run 52108948710), so two reads have to agree.
    let last = std::cell::RefCell::new(View::default());
    let calm = |v: &View| v.same(&last.replace(v.clone()));
    let again = until(&mac, &app, "the page again", |v| calm(v) && !v.loading && has(v));
    chooses(&mac, &app, &again);
    until(&mac, &app, "without a file window", |v| named(v, "Cancel").is_none());
    reads("reads of the page", 1200);
    // Last, as it leaves a second window open.
    let two = wrong("two windows", &|| older::names(browser, &mac, &app, port));
    assert!(!pasted && !opened && !shut && !two, "told above");
}

/// Does it, with leave to do anything.
fn act(mac: &Mac, app: &App, view: &View, action: Action) -> Result<Answer, Trouble> {
    let table = Table::new(Caller::at(Level::Full), Vec::new());
    let case =
        Case { app: app.clone(), action, view, marked: false, stood: false, gone: &[], now: clock::now() };
    let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else { panic!("no leave") };
    mac.act(permit, clock::now() + LONGEST_CALL)
}

fn named(view: &View, name: &str) -> Option<Control> {
    view.controls.iter().find(|c| c.words() == name).cloned()
}

/// Reads until this is so.
fn until(mac: &Mac, app: &App, what: &str, so: impl Fn(&View) -> bool) -> View {
    let end = clock::now() + Duration::from_secs(10);
    loop {
        match mac.read(app, Scope::Whole, clock::now() + LONGEST_CALL) {
            Ok(view) if so(&view) => return view,
            _ if clock::now() < end => std::thread::park_timeout(Duration::from_millis(100)),
            other => panic!("not {what}: {:#?}", other.map(|v| lines(&v))),
        }
    }
}

/// Lists to choose from have options, others have text; and keys for a file window reach nothing else.
fn chooses(mac: &Mac, app: &App, view: &View) {
    for (name, option) in [("North", true), ("Harbour", true), ("Plain", false), ("Loose", false)] {
        let role = named(view, name).unwrap_or_else(|| panic!("no {name}")).role;
        assert_eq!(role == Role::Option, option, "{name} is {role:?}");
    }
    let done = act(mac, app, view, Action::Press(named(view, "North").unwrap()));
    println!("       North: {done:?}");
    let view = until(mac, app, "chosen", |v| lines(v).iter().any(|l| l.contains("North it is")));

    // Safari tells what the button shows, and not its label.
    let is = |c: &&Control| c.role.acts() && (c.label.contains("Photo") || c.label == "no file selected");
    let photo = view.controls.iter().find(is).expect("the button for a file").clone();
    println!("       {}: {:?}", photo.line(), act(mac, app, &view, Action::Press(photo.clone())));
    let view = until(mac, app, "a file window", |v| named(v, "Cancel").is_some());
    let cancel = view.controls.iter().filter(|c| c.words() == "Cancel").count();
    assert_eq!(cancel, 1, "each of its buttons is told once: {:#?}", lines(&view));
    whose::says("the file window", i32::try_from(app.run).unwrap());
    let keys = Chord::parse("cmd+shift+g").unwrap();
    let found = mac.menu(app, Menu::Keys(&keys), clock::now() + LONGEST_CALL).unwrap();
    assert!(found.is_empty(), "{found:?} is for the page and not for the file window");
    let at = view.focus.and_then(|f| view.controls.iter().find(|c| c.id == f)).cloned();
    let done = act(mac, app, &view, Action::Keys(keys, at));
    assert!(matches!(done, Err(Trouble::Cannot(_))), "{done:?}");
    println!("       in the file window: {done:?}");
    act(mac, app, &view, Action::Press(named(&view, "Cancel").unwrap())).unwrap();
}

fn lines(view: &View) -> Vec<String> {
    // Every page around it, also one that has nothing to say but that it can't be told.
    let around = |c: &Control| match &c.place {
        Place::App => 0,
        Place::Page(page) => std::iter::successors(Some(page), |p| p.within.as_ref()).count(),
    };
    let line =
        |c: &Control| format!("       {}{} [{} deep]", " ".repeat(c.depth.into()), c.line(), around(c));
    view.controls.iter().map(line).collect()
}
