//! What an agent asks for, read strictly: a mistake anywhere stops the list before anything is done.

use std::fmt;
use std::time::Duration;

use serde_json::Value;

use crate::chord::Chord;
use crate::text::{clip, harmless, one_line};

/// Seconds a `wait` lasts unless it says otherwise, and at most.
const WAIT: (f64, f64) = (5.0, 60.0);

/// One thing to do.
#[derive(Clone, PartialEq, Debug)]
pub struct Step {
    /// What to do.
    pub verb: Verb,
    /// A control's ref or label, a menu path, keys, or the text to wait for.
    pub target: String,
    /// The agent says a person should decide.
    pub risky: bool,
}

/// The kinds of step.
#[derive(Clone, PartialEq, Debug)]
#[allow(missing_docs)]
pub enum Verb {
    Click,
    Open,
    Type(String),
    Choose(String),
    Menu(Vec<String>),
    Press(Chord),
    Wait(Duration),
    Front,
}

const VERBS: &str = "click, open, type, choose, menu, press, wait, front";

/// Reads a list of steps.
pub fn parse(steps: &Value) -> Result<Vec<Step>, String> {
    let list = steps.as_array().filter(|l| !l.is_empty()).ok_or("`steps` needs at least one step")?;
    (1..)
        .zip(list)
        .map(|(n, step)| Step::read(step).map_err(|e| format!("step {n}: {e}. Nothing was done.")))
        .collect()
}

impl Step {
    fn read(step: &Value) -> Result<Step, String> {
        let fields = step.as_object().ok_or("not an object")?;
        for name in fields.keys() {
            if !["do", "target", "text", "seconds", "risky"].contains(&name.as_str()) {
                return Err(format!("there is no `{}`", clip(name, 40)));
            }
        }
        let text = |name: &str| match step.get(name) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.clone())),
            Some(_) => Err(format!("`{name}` has to be text")),
        };
        let verb = text("do")?.ok_or(format!("it needs `do`: one of {VERBS}"))?;
        let target = text("target")?.unwrap_or_default();
        if verb != "front" && target.trim().is_empty() {
            return Err(format!("`{}` needs `target`", clip(&verb, 40)));
        }
        let words = || text("text")?.ok_or(format!("`{verb}` needs `text`"));
        let verb = match verb.as_str() {
            "click" => Verb::Click,
            "open" => Verb::Open,
            "type" => Verb::Type(words()?),
            "choose" => Verb::Choose(words()?),
            "menu" => Verb::Menu(path(&target)?),
            "press" => Verb::Press(Chord::parse(&target)?),
            "wait" => Verb::Wait(seconds(step.get("seconds"))?),
            "front" => Verb::Front,
            _ => return Err(format!("`do` can't be \"{}\"; it is one of {VERBS}", clip(&verb, 40))),
        };
        let risky = match step.get("risky") {
            None | Some(Value::Null) => false,
            Some(Value::Bool(b)) => *b,
            Some(_) => return Err("`risky` is true or false".to_owned()),
        };
        Ok(Step { verb, target, risky })
    }

    /// Whether it puts something into a control, so the window has to be done with the step before.
    pub(crate) fn fills(&self) -> bool {
        matches!(self.verb, Verb::Type(_) | Verb::Choose(_))
    }
}

fn path(target: &str) -> Result<Vec<String>, String> {
    let parts: Vec<String> = target.split('>').map(|p| p.trim().to_owned()).collect();
    if parts.iter().any(String::is_empty) {
        return Err("a menu path looks like \"File > Save\"".to_owned());
    }
    Ok(parts)
}

fn seconds(value: Option<&Value>) -> Result<Duration, String> {
    let n = match value {
        None | Some(Value::Null) => WAIT.0,
        Some(v) => v.as_f64().ok_or("`seconds` is a number")?,
    };
    Ok(Duration::from_secs_f64(n.clamp(0.0, WAIT.1)))
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let verb = match self.verb {
            Verb::Click => "click",
            Verb::Open => "open",
            Verb::Type(_) => "type",
            Verb::Choose(_) => "choose",
            Verb::Menu(_) => "menu",
            Verb::Press(_) => "press",
            Verb::Wait(_) => "wait",
            Verb::Front => return f.write_str("front"),
        };
        // The agent's own words, but it may have copied them from a window.
        write!(f, "{verb} \"{}\"", harmless(&clip(&one_line(&self.target), 60)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_mistake_anywhere_stops_the_list() {
        let good = json!({"do": "click", "target": "Save"});
        for (bad, why) in [
            (json!({"do": "clik", "target": "Save"}), "step 2: `do` can't be \"clik\""),
            (json!({"target": "Save"}), "needs `do`"),
            (json!({"do": "click"}), "`click` needs `target`"),
            (json!({"do": "type", "target": "Name"}), "`type` needs `text`"),
            (json!({"do": "type", "target": "Name", "txt": "a"}), "there is no `txt`"),
            (json!({"do": "type", "target": "Name", "text": 5}), "`text` has to be text"),
            (json!({"do": "press", "target": "cmd+save"}), "isn't a key"),
            (json!({"do": "menu", "target": "File >"}), "File > Save"),
            (json!({"do": "click", "target": "a", "risky": "yes"}), "true or false"),
            (json!("click"), "not an object"),
        ] {
            let said = parse(&json!([good, bad])).unwrap_err();
            assert!(said.contains(why) && said.ends_with("Nothing was done."), "{said}");
        }
        assert!(parse(&json!([])).is_err() && parse(&json!(null)).is_err());
    }

    #[test]
    fn waits_have_limits() {
        let wait =
            |s: Value| parse(&json!([{"do": "wait", "target": "a", "seconds": s}])).unwrap()[0].verb.clone();
        assert_eq!(wait(json!(null)), Verb::Wait(Duration::from_secs(5)));
        assert_eq!(wait(json!(1e9)), Verb::Wait(Duration::from_secs(60)));
        assert_eq!(wait(json!(-1)), Verb::Wait(Duration::ZERO));
    }
}
