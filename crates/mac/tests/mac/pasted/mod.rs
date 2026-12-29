//! What a page is given when something was copied and an agent pastes it there. The page says so itself: nothing of a file,
//! unless the agent may do everything.

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::receipt::Receipt;
use engine::rules::{Caller, Level};
use engine::{Call, Engine, Limits};
use hands::{Action, App, Hands, Holds, MenuItem};
use mac_hands::{Mac, clock};
use objc2_app_kit::NSPasteboard;
use objc2_foundation::NSString;
use serde_json::{Value, json};

use super::{act, lines, named, until};

pub(super) const PAGE: &str = r#"<!doctype html><title>Pasted 0: ready</title><textarea aria-label=Here></textarea>
<script>
let n = 0;
document.addEventListener("paste", e => {
  const d = e.clipboardData;
  document.title = `Pasted ${++n}: ${d.files.length} files, ${d.getData("text/plain").length} letters`;
});
</script>"#;

/// Says yes to all it is asked, and to nothing for good.
struct Yes;

impl Ask for Yes {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        println!("       asked: {}", question.what);
        Said::Once
    }
}

fn copies_text() {
    let mut copy = Command::new("pbcopy").stdin(Stdio::piped()).spawn().unwrap();
    copy.stdin.take().unwrap().write_all(b"four").unwrap();
    assert!(copy.wait().unwrap().success());
}

/// A made-up file, copied where files are kept, by the agent itself.
fn copies_a_file(engine: &Engine) {
    let file = std::env::temp_dir().join("thirdhand-pasted.txt");
    std::fs::write(&file, "nothing of anybody's").unwrap();
    // It is selected in its folder then.
    assert!(Command::new("open").arg("-R").arg(&file).status().unwrap().success());
    let end = clock::now() + Duration::from_secs(10);
    while Mac::default().clipboard().holds != Holds::Files {
        assert!(clock::now() < end, "Finder copied no file");
        let call = Call { caller: Caller::at(Level::Full), person: &Yes, cancelled: &|| false };
        println!("{}", engine.act(&call, "Finder", &json!([{"do": "menu", "target": "Edit > Copy"}])).text);
        std::thread::park_timeout(Duration::from_millis(500));
    }
}

fn copies_a_promise() {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    let kind = NSString::from_str("com.apple.pasteboard.promised-file-url");
    assert!(board.setString_forType(&NSString::from_str("file:///nowhere"), &kind));
}

pub(super) fn tries(mac: &Mac, app: &App) {
    let says =
        |text: &str| until(mac, app, text, |v| !v.loading && lines(v).iter().any(|l| l.contains(text)));
    says("Pasted 0: ready");
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let pastes = |level, step: &Value| {
        let call = Call { caller: Caller::at(level), person: &Yes, cancelled: &|| false };
        let out = engine.act(&call, &app.run.to_string(), &json!([{"do": "click", "target": "Here"}, step]));
        println!("{}", out.text);
        out
    };
    let ways = [
        json!({"do": "press", "target": "cmd+v"}),
        json!({"do": "press", "target": "cmd+alt+shift+v"}),
        json!({"do": "menu", "target": "Edit > Paste"}),
        json!({"do": "menu", "target": "Edit > Paste and Match Style"}),
    ];

    // Text goes in as ever, by each of them.
    copies_text();
    assert_eq!(mac.clipboard().holds, Holds::Plain);
    let mut told = 0;
    for way in &ways {
        assert!(!pastes(Level::Ask, way).failed, "{way}");
        told += 1;
        says(&format!("Pasted {told}: 0 files, 4 letters"));
    }

    for (file, what) in [(true, "a file"), (false, "the promise of one")] {
        if file {
            copies_a_file(&engine)
        } else {
            copies_a_promise()
        }
        println!("       {what} is copied: {:?}", mac.clipboard());
        assert_eq!(mac.clipboard().holds, Holds::Files, "{what}");
        for way in &ways {
            let out = pastes(Level::Ask, way);
            assert!(
                matches!(out.receipts.last(), Some(Receipt::Refused(_))),
                "{what} by {way}: {}",
                out.text
            );
        }
    }

    // The hands alone, without the look before it. The page counts, so it would tell of any that came through before.
    copies_a_file(&engine);
    for item in ["Paste", "Paste and Match Style"] {
        let view = says("Pasted");
        act(mac, app, &view, Action::Focus(named(&view, "Here").unwrap())).unwrap();
        let view = says("Pasted");
        let path = vec!["Edit".to_owned(), item.to_owned()];
        let done = act(mac, app, &view, Action::Menu(MenuItem { path, leads: false }));
        println!("       {item}, without the look: {done:?}");
        told += 1;
        let there = says(&format!("Pasted {told}: "));
        println!("       {:?}", lines(&there).iter().find(|l| l.contains("Pasted")));
        if item == "Paste" {
            assert!(lines(&there).iter().any(|l| l.contains(": 1 files")), "the page got no file");
        }
    }
}
