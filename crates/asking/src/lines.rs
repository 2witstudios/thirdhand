//! One message is one line of JSON.

use std::collections::HashSet;
use std::io::{self, BufRead, Read, Write};

use serde_json::Value;

/// The longest line taken from anyone.
const LONGEST: u64 = 4_000_000;

/// Reads one line without its end. Nothing when there are no more, or it is too long to be one of ours.
pub fn line(from: &mut impl BufRead) -> Option<Vec<u8>> {
    let mut line = Vec::new();
    from.take(LONGEST).read_until(b'\n', &mut line).ok()?;
    // Cut off in the middle, it isn't what was sent.
    (line.pop() == Some(b'\n')).then_some(line)
}

/// Writes one line, at once.
pub fn say(to: &mut impl Write, message: &Value) -> io::Result<()> {
    let mut line = message.to_string().into_bytes();
    line.push(b'\n');
    to.write_all(&line)?;
    to.flush()
}

/// Whether an object in it has the same key twice. Of two only the last would be read, and the other one could have been
/// the rule that says no. `json` has to be JSON.
pub(crate) fn same_key_twice(json: &[u8]) -> bool {
    // The keys of each object that is open. A list has none.
    let mut open: Vec<HashSet<String>> = Vec::new();
    let mut at = 0;
    while let Some(byte) = json.get(at) {
        at += 1;
        match byte {
            b'{' | b'[' => open.push(HashSet::new()),
            b'}' | b']' => drop(open.pop()),
            b'"' => {
                let from = at - 1;
                while json.get(at).is_some_and(|b| *b != b'"') {
                    at += if json[at] == b'\\' { 2 } else { 1 };
                }
                at += 1;
                // Only a key has a colon after it. It can be written in many ways.
                let rest = json.get(at..).unwrap_or_default().trim_ascii_start();
                let key = json.get(from..at).filter(|_| rest.starts_with(b":"));
                let key = key.and_then(|k| serde_json::from_slice::<String>(k).ok());
                if let (Some(key), Some(keys)) = (key, open.last_mut())
                    && !keys.insert(key)
                {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_key() {
        for twice in [
            r#"{"a":1,"a":1}"#,
            r#"{"a":1,"b":{"a":2},"a":[]}"#,
            r#"[{"x":[{"never":1 , "n\u0065ver" : 2}]}]"#,
            r#"{"\"":1,"b":"\\","\"":2}"#,
        ] {
            assert!(same_key_twice(twice.as_bytes()), "{twice}");
        }
        for once in [r#"{"a":{"a":["a","a",{"a":"a"},{"a":"\"a\":"}]}}"#, r#"["a","a"]"#, "7", r#""a""#] {
            assert!(!same_key_twice(once.as_bytes()), "{once}");
        }
    }
}
