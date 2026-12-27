//! One message is one line of JSON.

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
