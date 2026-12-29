//! What a page is given when something was copied and an agent pastes it there. The page says so itself: nothing of a file,
//! unless the agent may do everything.

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::Arc;

use engine::guard::{Ask, Question, Said};
use engine::receipt::Receipt;
use engine::rules::{Caller, Level};
use engine::{Call, Engine, Limits};
use hands::{App, Hands, Holds};
use mac_hands::Mac;
use objc2_app_kit::NSPasteboard;
use objc2_foundation::NSString;
use serde_json::json;

use super::{lines, until};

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

fn copies_a_file() {
    let file = std::env::temp_dir().join("thirdhand-pasted.txt");
    std::fs::write(&file, "nothing of anybody's").unwrap();
    let script = format!("set the clipboard to (POSIX file \"{}\")", file.display());
    assert!(Command::new("osascript").args(["-e", &script]).status().unwrap().success());
}

fn copies_a_promise() {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    let kind = NSString::from_str("com.apple.pasteboard.promised-file-url");
    assert!(board.setString_forType(&NSString::from_str("file:///nowhere"), &kind));
}

pub(super) fn tries(mac: &Mac, app: &App) {
    let says = |text: &str| {
        until(mac, app, text, |v| !v.loading && lines(v).iter().any(|l| l.contains(text)));
        println!("       the page says: {text}");
    };
    says("Pasted 0: ready");
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let pastes = |level, step| {
        let call = Call { caller: Caller::at(level), person: &Yes, cancelled: &|| false };
        let out = engine.act(&call, &app.run.to_string(), &json!([{"do": "click", "target": "Here"}, step]));
        println!("{}", out.text);
        out
    };
    let key = || json!({"do": "press", "target": "cmd+v"});
    let item = || json!({"do": "menu", "target": "Edit > Paste"});

    copies_text();
    assert_eq!(mac.clipboard().holds, Holds::Plain);
    let before = mac.clipboard().count;
    assert!(!pastes(Level::Ask, key()).failed);
    says("Pasted 1: 0 files, 4 letters");

    for (copies, what) in [(copies_a_file as fn(), "a file"), (copies_a_promise, "the promise of one")] {
        copies();
        let there = mac.clipboard();
        println!("       {what} is copied: {there:?}");
        assert!(there.holds == Holds::Files && there.count != before, "{what}: {there:?}");
        for step in [key(), item()] {
            let out = pastes(Level::Ask, step);
            assert!(matches!(out.receipts.last(), Some(Receipt::Refused(_))), "{what}: {}", out.text);
        }
    }
    // The page counts, so it would tell of any that came through before this one.
    copies_a_file();
    assert!(!pastes(Level::Full, key()).failed);
    says("Pasted 2: 1 files");
}
