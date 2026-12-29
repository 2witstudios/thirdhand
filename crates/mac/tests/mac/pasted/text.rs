//! Plain text pasted into a page: it goes in as ever, by each of the ways, and nobody is asked about a file. A browser may
//! say where its cursor is only while it is in front. Then the agent has to begin with that.

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use engine::guard::{Ask, Question, Said};
use engine::receipt::Receipt;
use engine::risk::Risk;
use engine::rules::{Caller, Level};
use engine::{Call, Engine, Outcome};
use hands::App;
use mac_hands::Mac;
use serde_json::{Value, json};

use super::super::{lines, until};

const UNTOLD: &str = "It can't be told what the cursor is in";
const LATE: &str = "There wasn't enough time in front; nothing was done.";

pub(crate) const PAGE: &str = r#"<!doctype html><title>Pasted 0: ready</title><textarea aria-label=Here></textarea>
<script>
let n = 0;
document.addEventListener("paste", e => {
  const d = e.clipboardData;
  const names = [...d.files].map(f => f.name).join(" and ");
  document.title = `Pasted ${++n}: ${d.files.length} files, ${d.getData("text/plain").length} letters. ${names}`;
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
        assert!(!file || question.what.contains("paste "), "it is the paste that they are asked about");
        self.asked.fetch_add(usize::from(file), Ordering::SeqCst);
        if file && !self.files { Said::No } else { Said::Once }
    }
}

/// Does these steps in the page at Ask. What came of it, and how often they were asked about a file. Where there wasn't enough time
/// in front, nothing was done and nothing is shown. The agent is told to try again, and so it does, twice at most.
pub(super) fn does(engine: &Engine, app: &App, files: bool, steps: &[&Value]) -> (Outcome, usize) {
    for _ in 0..2 {
        let (out, asked) = once(engine, app, files, steps);
        // After a question it isn't tried again: one yes is for one paste.
        if !out.text.contains(LATE) || asked > 0 {
            return (out, asked);
        }
        println!("       {}: NOT SHOWN, once more", app.name);
    }
    once(engine, app, files, steps)
}

fn once(engine: &Engine, app: &App, files: bool, steps: &[&Value]) -> (Outcome, usize) {
    let person = Person { files, asked: AtomicUsize::new(0) };
    let call = Call { caller: Caller::at(Level::Ask), person: &person, cancelled: &|| false };
    let out = engine.act(&call, &app.run.to_string(), &json!(steps));
    println!("{}", out.text);
    (out, person.asked.into_inner())
}

pub(super) fn ways() -> [Value; 4] {
    [
        json!({"do": "press", "target": "cmd+v"}),
        json!({"do": "press", "target": "cmd+alt+shift+v"}),
        json!({"do": "menu", "target": "Edit > Paste"}),
        json!({"do": "menu", "target": "Edit > Paste and Match Style"}),
    ]
}

pub(super) fn copies() {
    let mut copy = Command::new("pbcopy").stdin(Stdio::piped()).spawn().unwrap();
    copy.stdin.take().unwrap().write_all(b"four").unwrap();
    assert!(copy.wait().unwrap().success());
}

/// Whether it was refused because it can't be told where the cursor is, and not for a page that is covered.
pub(super) fn untold(out: &Outcome) -> bool {
    matches!(out.receipts.last(), Some(Receipt::Refused(_))) && out.text.contains(UNTOLD)
}

/// Pastes text by each way, one after the other. The steps that have to come before one here, and whether text goes in at all:
/// where it can never be told what the cursor is in, none does.
pub(super) fn goes_in(mac: &Mac, engine: &Engine, app: &App) -> (Vec<Value>, bool) {
    let says =
        |text: &str| until(mac, app, text, |v| !v.loading && lines(v).iter().any(|l| l.contains(text)));
    says("Pasted 0: ready");
    copies();
    let click = json!({"do": "click", "target": "Here"});
    let (mut before, mut goes) = (vec![click.clone()], true);
    for (n, way) in ways().iter().enumerate() {
        let steps = |before: &[Value]| {
            let all: Vec<&Value> = before.iter().chain([way]).collect();
            does(engine, app, false, &all)
        };
        let (mut out, mut asked) = steps(&before);
        if n == 0 && out.failed {
            println!("       {}: a click alone doesn't do here", app.name);
            before.insert(0, json!({"do": "front"}));
            (out, asked) = steps(&before);
        }
        if (n == 0 || !goes) && untold(&out) && asked == 0 {
            // Any other way out would leave the rows for files undone, and the step green.
            assert_eq!(app.name, "Safari", "only there it may be unknown where the cursor is");
            says("Pasted 0: ready");
            goes = false;
            continue;
        }
        assert!(!out.failed && asked == 0, "{way}: {}", out.text);
        says(&format!("Pasted {}: 0 files, 4 letters", n + 1));
    }
    if !goes {
        println!("       {}: NOTHING IS PASTED, as it can never be told where its cursor is", app.name);
    }
    (before, goes)
}
