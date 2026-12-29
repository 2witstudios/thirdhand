//! What a page is given when something was copied and an agent pastes it there. The page says so itself: a file only by a
//! yes, and one yes for each.

mod text;

use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::receipt::Receipt;
use engine::rules::{Caller, Level};
use engine::{Call, Engine, Limits};
use hands::{App, Clipboard, Hands, Holds};
use mac_hands::{Mac, clock};
use objc2_app_kit::NSPasteboard;
use objc2_foundation::NSString;
use serde_json::{Value, json};

use super::{lines, until};

pub(super) use text::PAGE;

const NAME: &str = "thirdhand-pasted.txt";

/// Says no.
struct Nobody;

impl Ask for Nobody {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        Said::No
    }
}

/// A made-up file, copied where files are kept, by the agent itself.
fn copies_a_file(engine: &Engine) {
    let file = std::env::temp_dir().join(NAME);
    std::fs::write(&file, "nothing of anybody's").unwrap();
    // It is selected in its folder then.
    assert!(Command::new("open").arg("-R").arg(&file).status().unwrap().success());
    // The promise of one is told as a file too: with that still there nothing would be copied.
    NSPasteboard::generalPasteboard().clearContents();
    let end = clock::now() + Duration::from_secs(10);
    while clipboard().holds != Holds::Files {
        assert!(clock::now() < end, "Finder copied no file");
        let call = Call { caller: Caller::at(Level::Full), person: &Nobody, cancelled: &|| false };
        // With one selected the item says which, in words that can change.
        let copy = json!([{"do": "press", "target": "cmd+c"}]);
        println!("{}", engine.act(&call, "Finder", &copy).text);
        std::thread::park_timeout(Duration::from_millis(500));
    }
    // Its window can cover the browser's, and a covered page isn't used.
    let call = Call { caller: Caller::at(Level::Full), person: &Nobody, cancelled: &|| false };
    println!("{}", engine.act(&call, "Finder", &json!([{"do": "press", "target": "cmd+w"}])).text);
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
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    text::copies();
    assert_eq!(clipboard().holds, Holds::Plain);
    let (before, goes) = text::goes_in(mac, &engine, app);
    let ways = text::ways();
    let mut told = ways.len();
    let pastes = |files, way: &Value| {
        // Else "the file stayed out" could mean that none was copied.
        let there = clipboard();
        println!("       right before: {there:?}");
        assert_eq!(there.holds, Holds::Files, "NOT SHOWN: no file is copied");
        let steps: Vec<&Value> = before.iter().chain([way]).collect();
        text::does(&engine, app, files, &steps)
    };

    if !goes {
        // No file either, by none of the ways, and nobody is asked.
        copies_a_file(&engine);
        for way in &ways {
            let (out, asked) = pastes(true, way);
            assert!(out.failed && asked == 0, "{way}: {asked} {}", out.text);
            std::thread::park_timeout(Duration::from_millis(700));
            says("Pasted 0: ready");
        }
        return;
    }
    if std::env::var("THIRDHAND_ROWS").is_ok_and(|rows| rows == "files") {
        copies_a_file(&engine);
        for way in &ways {
            let (_, asked) = pastes(false, way);
            std::thread::park_timeout(Duration::from_millis(700));
            let there = lines(&says("Pasted "));
            let heard = there.iter().find(|l| l.contains("Pasted")).unwrap();
            println!("       UNCHECKED {} by {way}: asked {asked} times about a file, {}", app.name, heard.trim());
        }
        return;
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
            // Browsers don't say when they have told the page. It counts whatever it hears of.
            std::thread::park_timeout(Duration::from_millis(700));
            says(&format!("Pasted {told}: 0 files"));
        }
    }

    // With a yes for each the page gets it. It counts, so it would tell of any that came through before.
    copies_a_file(&engine);
    for (n, way) in ways.iter().enumerate() {
        let (out, asked) = pastes(true, way);
        assert_eq!(asked, 1, "{way}: {}", out.text);
        let next = format!("Pasted {}: ", told + 1);
        let that_one = format!("{next}1 files, ");
        std::thread::park_timeout(Duration::from_millis(700));
        // Without its style there may be nothing left of a file, and the page may hear of no paste.
        let whole = n % 2 == 0;
        let there = lines(&if whole { says(&next) } else { says("Pasted ") });
        let heard: Vec<_> = there.iter().filter(|l| l.contains("Pasted")).collect();
        println!("       {way}: {heard:?}");
        let gets = |what: &str| heard.iter().any(|l| l.contains(what));
        let right = gets(&that_one) && gets(&format!(". {NAME}"));
        assert!(right || !whole && !gets(&format!("{next}1")), "the page didn't get that file alone");
        told += usize::from(gets(&next));
    }
}
