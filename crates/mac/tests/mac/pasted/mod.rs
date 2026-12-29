//! What a page is given when something was copied and an agent pastes it there. The page says so itself: a file only by a
//! yes, and one yes for each.

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::receipt::Receipt;
use engine::risk::Risk;
use engine::rules::{Caller, Level};
use engine::{Call, Engine, Limits};
use hands::{App, Clipboard, Hands, Holds};
use mac_hands::{Mac, clock};
use objc2_app_kit::NSPasteboard;
use objc2_foundation::NSString;
use serde_json::{Value, json};

use super::{lines, until};

pub(super) const PAGE: &str = r#"<!doctype html><title>Pasted 0: ready</title><textarea aria-label=Here></textarea>
<script>
let n = 0;
document.addEventListener("paste", e => {
  const d = e.clipboardData;
  document.title = `Pasted ${++n}: ${d.files.length} files, ${d.getData("text/plain").length} letters`;
});
</script>"#;

/// Says yes to all it is asked, and to nothing for good. To files only if they are to go. Counts how often that was.
struct Person {
    files: bool,
    asked: AtomicUsize,
}

impl Ask for Person {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        println!("       asked: {}", question.what);
        let file = question.risk == Risk::Upload;
        self.asked.fetch_add(usize::from(file), Ordering::SeqCst);
        if file && !self.files { Said::No } else { Said::Once }
    }
}

fn person(files: bool) -> Person {
    Person { files, asked: AtomicUsize::new(0) }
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
    while clipboard().holds != Holds::Files {
        assert!(clock::now() < end, "Finder copied no file");
        let person = person(false);
        let call = Call { caller: Caller::at(Level::Full), person: &person, cancelled: &|| false };
        println!("{}", engine.act(&call, "Finder", &json!([{"do": "menu", "target": "Edit > Copy"}])).text);
        std::thread::park_timeout(Duration::from_millis(500));
    }
}

fn clipboard() -> Clipboard {
    Mac::default().clipboard().unwrap()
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
    // What came of it, and how often they were asked about a file.
    let pastes = |files, step: &Value| {
        let person = person(files);
        let call = Call { caller: Caller::at(Level::Ask), person: &person, cancelled: &|| false };
        let out = engine.act(&call, &app.run.to_string(), &json!([{"do": "click", "target": "Here"}, step]));
        println!("{}", out.text);
        (out, person.asked.into_inner())
    };
    let ways = [
        json!({"do": "press", "target": "cmd+v"}),
        json!({"do": "press", "target": "cmd+alt+shift+v"}),
        json!({"do": "menu", "target": "Edit > Paste"}),
        json!({"do": "menu", "target": "Edit > Paste and Match Style"}),
    ];

    // Text goes in as ever, by each of them.
    copies_text();
    assert_eq!(clipboard().holds, Holds::Plain);
    let mut told = 0;
    for way in &ways {
        let (out, asked) = pastes(false, way);
        assert!(!out.failed && asked == 0, "{way}: {}", out.text);
        told += 1;
        says(&format!("Pasted {told}: 0 files, 4 letters"));
    }

    for (file, what) in [(true, "a file"), (false, "the promise of one")] {
        if file {
            copies_a_file(&engine)
        } else {
            copies_a_promise()
        }
        println!("       {what} is copied: {:?}", clipboard());
        assert_eq!(clipboard().holds, Holds::Files, "{what}");
        for way in &ways {
            let (out, asked) = pastes(false, way);
            let refused = matches!(out.receipts.last(), Some(Receipt::Refused(_)));
            assert!(refused && asked == 1, "{what} by {way}: {asked} {}", out.text);
        }
    }

    // With a yes for each the page gets it. It counts, so it would tell of any that came through before.
    copies_a_file(&engine);
    for (n, way) in ways.iter().enumerate() {
        let (out, asked) = pastes(true, way);
        assert_eq!(asked, 1, "{way}: {}", out.text);
        told += 1;
        let there = says(&format!("Pasted {told}: "));
        println!("       {way}: {:?}", lines(&there).iter().find(|l| l.contains("Pasted")));
        // Without its style there may be nothing left of a file.
        let whole = n % 2 == 0;
        assert!(!whole || lines(&there).iter().any(|l| l.contains(": 1 files")), "the page got no file");
    }
}
