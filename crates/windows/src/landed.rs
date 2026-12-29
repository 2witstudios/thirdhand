//! Trial: where a key in a page landed, by what the page itself then shows.

use std::time::{Duration, Instant};

use engine::chord::Chord;
use windows::Win32::UI::Accessibility::*;

use crate::read::Node;
use crate::{clock, uia};

/// What a field holds, and what of it is selected, in characters.
pub(crate) struct Was {
    text: String,
    from: usize,
    to: usize,
}

/// What a field holds after this key. Nothing if that can't be said, or if it would be the same as before.
pub(crate) fn gives(was: &Was, key: &Chord) -> Option<String> {
    if key.ctrl || key.alt || key.cmd {
        return None;
    }
    let all: Vec<char> = was.text.chars().collect();
    let (mut from, mut to, mut put) = (was.from, was.to, None);
    let one = key.key.chars().next().filter(|_| key.key.chars().count() == 1);
    match (&*key.key, one) {
        ("space", _) => put = Some(' '),
        ("backspace", _) if from == to => from = from.checked_sub(1)?,
        ("delete", _) if from == to => to += 1,
        ("backspace" | "delete", _) => {}
        (_, Some(c)) if key.shift && c.is_alphabetic() => put = c.to_uppercase().next(),
        (_, Some(c)) if !key.shift => put = Some(c),
        _ => return None,
    }
    let new: String =
        all.get(..from)?.iter().copied().chain(put).chain(all.get(to..)?.iter().copied()).collect();
    (new != was.text).then_some(new)
}

fn value(node: &uia::Element) -> Option<String> {
    let v = node.can::<IUIAutomationValuePattern>(UIA_ValuePatternId)?;
    // SAFETY: an ordinary call.
    unsafe { v.CurrentValue() }.ok().map(|v| v.to_string())
}

fn was(node: &Node) -> Result<Was, &'static str> {
    let text = value(&node.element).ok_or("no value")?;
    // An empty field has one place for the cursor. Its text can be another than its value: a hint, or a line's end.
    if text.is_empty() {
        return Ok(Was { text, from: 0, to: 0 });
    }
    let api = node.element.can::<IUIAutomationTextPattern>(UIA_TextPatternId).ok_or("no text pattern")?;
    // SAFETY: ordinary calls on ranges of our own.
    let (all, before, picked) = unsafe {
        let read = || -> windows::core::Result<_> {
            let all = api.DocumentRange()?;
            let picked = api.GetSelection()?.GetElement(0)?;
            let before = all.Clone()?;
            before.MoveEndpointByRange(
                TextPatternRangeEndpoint_End,
                &picked,
                TextPatternRangeEndpoint_Start,
            )?;
            Ok((
                all.GetText(-1)?.to_string(),
                before.GetText(-1)?.to_string(),
                picked.GetText(-1)?.to_string(),
            ))
        };
        read().map_err(|_| "no selection")?
    };
    if all != text || !text.starts_with(&format!("{before}{picked}")) {
        return Err("its text and its value differ");
    }
    let from = before.chars().count();
    Ok(Was { text, from, to: from + picked.chars().count() })
}

/// The password fields of this window. Nothing if that can't be told.
fn secrets(window: isize) -> Option<Vec<uia::Element>> {
    let top = uia::window(window, true).ok()?;
    let api = &uia::uia().ok()?.api;
    // SAFETY: ordinary calls.
    unsafe {
        let hides = api.CreatePropertyCondition(UIA_IsPasswordPropertyId, &true.into()).ok()?;
        let all = top.ask(|e| e.FindAll(TreeScope_Subtree, &hides)).ok()?;
        Some((0..all.Length().ok()?).filter_map(|i| all.GetElement(i).ok()).map(uia::Element::from).collect())
    }
}

/// Only how long it is, never what it holds.
fn length(secret: &uia::Element) -> Option<usize> {
    value(secret).map(|v| v.chars().count())
}

pub(crate) struct Before {
    node: Node,
    should: Result<String, &'static str>,
    had: Option<String>,
    secrets: Option<Vec<(uia::Element, Option<usize>)>>,
    window: isize,
}

pub(crate) fn before(node: Node, window: isize, key: &Chord) -> Before {
    let began = Instant::now();
    let should =
        was(&node).and_then(|w| gives(&w, key).ok_or("this key changes nothing that can be foretold"));
    let read = began.elapsed();
    let secrets: Option<Vec<_>> = secrets(window).map(|all| {
        all.into_iter()
            .map(|s| {
                let n = length(&s);
                (s, n)
            })
            .collect()
    });
    let count = secrets.as_ref().map(|s| (s.len(), s.iter().filter(|s| s.1.is_some()).count()));
    clock::trace(&format!(
        "LANDED before: {} us for the field, {} us in all, passwords and told {count:?}",
        read.as_micros(),
        began.elapsed().as_micros()
    ));
    Before { had: value(&node.element), node, should, secrets, window }
}

pub(crate) fn after(b: &Before) {
    let began = Instant::now();
    let say = |what: &str| clock::trace(&format!("LANDED {what} | after {} us", began.elapsed().as_micros()));
    let Some(secrets_were) = &b.secrets else { return say("unknown: password fields not told") };
    while began.elapsed() < Duration::from_secs(1) {
        if secrets_were.iter().any(|(s, was)| was.is_some() && length(s) != *was) {
            return say("password");
        }
        if let Ok(should) = &b.should
            && value(&b.node.element).as_ref() == Some(should)
        {
            // What the page did to both came at once, perhaps between the two questions.
            if secrets_were.iter().any(|(s, was)| was.is_some() && length(s) != *was) {
                return say("password");
            }
            // One that came since could have it.
            let same = secrets(b.window).is_some_and(|now| now.len() == secrets_were.len());
            let told = secrets_were.iter().all(|s| s.1.is_some());
            return say(if !same {
                "unknown: other password fields"
            } else if told {
                "here"
            } else {
                "unknown: a password field tells no length"
            });
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    let why = match (&b.should, value(&b.node.element)) {
        (Err(why), _) => why,
        (_, None) => "no value any more",
        (_, now) if now == b.had => "its text is as before",
        (Ok(should), Some(now)) if now.to_lowercase() == should.to_lowercase() => {
            "the page changed its capitals"
        }
        (Ok(should), Some(now)) => {
            // Trial: only the test's own words are ever in there.
            clock::trace(&format!("ANOTHER TEXT {now:?}, foretold {should:?}, before {:?}", b.had));
            "another text than foretold"
        }
    };
    say(&format!("unknown: {why}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_gives_just_that_text() {
        let after = |text: &str, from, to, key: &str| {
            gives(&Was { text: text.into(), from, to }, &Chord::parse(key).unwrap())
        };
        assert_eq!(after("Ann", 3, 3, "z").as_deref(), Some("Annz"));
        assert_eq!(after("Ann", 1, 2, "z").as_deref(), Some("Azn"));
        assert_eq!(after("Ann", 0, 0, "space").as_deref(), Some(" Ann"));
        assert_eq!(after("Ann", 3, 3, "backspace").as_deref(), Some("An"));
        assert_eq!(after("Ann", 1, 3, "backspace").as_deref(), Some("A"));
        assert_eq!(after("Ann", 0, 0, "delete").as_deref(), Some("nn"));
        assert_eq!(after("Ann", 0, 0, "backspace"), None);
        assert_eq!(after("Ann", 3, 3, "delete"), None);
        assert_eq!(after("Ann", 1, 2, "n"), None);
        assert_eq!(after("Ann", 3, 3, "ctrl+v"), None);
        assert_eq!(after("Ann", 9, 9, "z"), None);
    }
}
