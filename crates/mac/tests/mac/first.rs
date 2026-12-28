//! What may go to a window in which the agent used nothing yet, as Cmd+S: only to the one that it was shown last, as it was then, and only if the person hasn't used
//! that since. They have half a text in it, with the cursor there. With ctrl the same letters do something to that text.

use std::time::Instant;

use engine::claims::{BEFORE, ELSEWHERE, FIRST};

use super::*;

/// Gives how many of these went wrong.
pub(crate) fn steps() -> usize {
    let folder = std::env::temp_dir().join(format!("thirdhand-first-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build(&folder);
    let mut wrong = 0;
    let mut check = |what: &str, ok: bool| {
        println!("{} {what}", if ok { "ok    " } else { "WRONG " });
        wrong += usize::from(!ok);
    };
    for (n, since) in [
        "nothing",
        "they write there",
        "another window",
        "another title",
        "a look in the middle of their word",
    ]
    .into_iter()
    .enumerate()
    {
        let form = form::open(&folder, n);
        let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
        let look = || engine.look(&call(), Some("Contract"), None, None).text;
        let named =
            |text: &str| text.lines().find(|l| l.contains("\"Name\"")).unwrap_or("no field").to_owned();
        let goes = || {
            assert!(mac_hands::quirks::bring_without_windows(form.theirs.into()));
            form::wait("theirs in front", || (form::front() == Some(form.theirs)).then_some(()));
            // Longer than what still counts as theirs while a step begins.
            pause(2500);
        };
        // They write "eee" in the first field and stay in it.
        let writes = || {
            click(placed(form.run, "Contract", 0.0));
            pause(300);
            (0..3).for_each(|_| key(14, CGEventFlags::empty()));
            form::wait("their letters", || form.told().iter().any(|t| t.starts_with("Name=")).then_some(()));
            pause(300);
        };
        let press = |keys: &str| {
            let had = form.told().len();
            let out = engine.act(&call(), "Contract", &json!([{"do": "press", "target": keys}]));
            pause(400);
            let told: Vec<_> =
                form.told().split_off(had).into_iter().filter(|t| !t.starts_with("keys to ")).collect();
            println!(
                "       {keys}: lent {} times, {:?}, the form was told {told:?}",
                out.borrowed.len(),
                out.receipts
            );
            (format!("{:?}", out.receipts), out.borrowed.len(), told)
        };
        writes();
        let wrote = Instant::now();
        let amid = since == "a look in the middle of their word";
        if !amid {
            goes();
        }
        let text = named(&look());
        if amid {
            // Only then does this tell anything: later than that the look alone is reason enough to let it go.
            let after = wrote.elapsed();
            check(&format!("the look came {after:?} after their last letter"), after < BEFORE);
            goes();
        }
        let holds = text.contains("eee");
        check(&format!("their half text is there: {text}"), holds);
        match since {
            "they write there" => {
                writes();
                goes();
            }
            "another window" => {
                assert!(
                    Command::new("kill").args(["-USR1", &form.run.to_string()]).status().unwrap().success()
                );
                form::wait("two windows", || form.told().iter().any(|t| t == "two windows").then_some(()));
                pause(300);
                placed::in_use(form.run, "Second");
                pause(1000);
            }
            "another title" => {
                assert!(
                    Command::new("kill").args(["-WINCH", &form.run.to_string()]).status().unwrap().success()
                );
                form::wait("another title", || {
                    form.told().iter().any(|t| t == "another title").then_some(())
                });
                pause(300);
            }
            _ => {
                for keys in ["ctrl+s", "ctrl+o", "ctrl+f", "ctrl+n", "ctrl+p"] {
                    let (said, lent, told) = press(keys);
                    let still = named(&look()) == text;
                    check(
                        &format!("{keys} is refused, and their text stays: {said}"),
                        lent == 0
                            && told.is_empty()
                            && still
                            && !said.contains("Sent")
                            && !said.contains("Confirmed"),
                    );
                }
            }
        }
        let (said, _, told) = press("cmd+s");
        let saved = told.iter().any(|t| t == "Save");
        if since == "nothing" {
            check(&format!("cmd+s goes, though their cursor is in a text: {said}"), saved);
            for keys in ["cmd+f", "cmd+o"] {
                let (said, _, told) = press(keys);
                check(
                    &format!("{keys} goes: {said}"),
                    told.is_empty() && !said.contains("Refused") && !said.contains("Failed"),
                );
            }
            let (said, lent, _) = press("delete");
            let still = named(&look()) == text;
            check(
                &format!("that was no use of the window: {said}"),
                still && lent == 0 && said.contains(ELSEWHERE),
            );
        } else {
            check(&format!("cmd+s is refused after {since}: {said}"), !saved && said.contains(FIRST));
        }
    }
    let _ = std::fs::remove_dir_all(&folder);
    println!("{} {wrong} went wrong", if wrong == 0 { "ok    " } else { "FAILED" });
    wrong
}
