//! Which website each control is on, in real browsers and with frames of every sort. It opens windows, so it
//! runs on machines nobody is using: `cargo test -p mac-hands --test web -- --ignored`.
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::process::Command;
use std::time::Duration;

use hands::{Control, Hands, Place, Scope, View};
use mac_hands::{Mac, clock, front};
use objc2::MainThreadMarker;

/// The same server under another name is another website.
const PAGE: &str = r#"<!doctype html><title>Shop</title><button>Buy</button>
<iframe title=other src="http://localhost:PORT/frame"></iframe>
<iframe title=written srcdoc="<button>Written</button>"></iframe>
<iframe title=data src="data:text/html,<button>Data</button>"></iframe>
<iframe title=empty id=empty></iframe>
<script>
const d = document.getElementById("empty").contentDocument, b = d.createElement("button");
b.textContent = "Empty"; d.body.append(b);
document.title = "Shop, ready";
</script>"#;
/// It claims to be another one, in every way a page can.
const FRAME: &str = r#"<!doctype html><title>bank.example.com</title><base href="https://bank.example.com/">
<button aria-label="Pay">x</button><a href="https://bank.example.com/">Bank</a>"#;

fn main() {
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens browsers. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this opens browsers: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let port = serve();
        let failed = ["Google Chrome", "Safari"].into_iter().filter(|browser| {
            let ok = std::panic::catch_unwind(|| sites(browser, port)).is_ok();
            println!("{} {browser}", if ok { "ok    " } else { "FAILED" });
            !ok
        });
        std::process::exit(i32::from(failed.count() > 0));
    });
    front::turn(main);
}

fn serve() -> u16 {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = at.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut to in at.incoming().flatten() {
            let mut asked = String::new();
            let _ = BufReader::new(&to).read_line(&mut asked);
            let text = if asked.contains("/frame") { FRAME } else { PAGE }.replace("PORT", &port.to_string());
            let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close";
            let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{text}", text.len());
        }
    });
    port
}

fn sites(browser: &str, port: u16) {
    let address = format!("http://127.0.0.1:{port}/?key=secret");
    let mut open = Command::new("open");
    open.args(["-a", browser]);
    if browser == "Safari" {
        open.arg(&address);
    } else {
        let home = std::env::temp_dir().join(format!("thirdhand-web-{port}"));
        open.args(["-n", "--args", "--no-first-run", "--no-default-browser-check"]);
        // Until the hands wake it up themselves.
        open.arg("--force-renderer-accessibility");
        open.arg(format!("--user-data-dir={}", home.display())).arg(&address);
    }
    assert!(open.status().unwrap().success());

    let own = format!("127.0.0.1:{port}");
    let untold = format!("on a website that can't be told, in {own}");
    let want = [
        ("Buy", format!("on {own}")),
        ("Pay", format!("on localhost:{port}, in {own}")),
        ("Written", format!("on {own}")),
        ("Data", untold.clone()),
        ("Empty", untold),
    ];
    let mac = Mac::default();
    let end = clock::now() + Duration::from_secs(20);
    let view = loop {
        let now = clock::now();
        let view =
            mac.find(browser).map(|app| mac.read(&app, Scope::Whole, now + Duration::from_millis(1500)));
        let has = |v: &View| want.iter().all(|(name, _)| v.controls.iter().any(|c| c.label == *name));
        match view {
            Some(Ok(view)) if has(&view) => break view,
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
