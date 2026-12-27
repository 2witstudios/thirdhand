//! One long text, whole. A window's lines have only the beginning of it.

use crate::report::notice;
use crate::text::{BREAKS, fence, flat, long};
use crate::told::Told;
use crate::view::Control;

/// Characters of one part, with what stands before each line. With all around it, it stays under what an answer may have.
const PART: usize = 12_000;
/// Stands before each line of it, so that none can pass for a control's line.
const MARK: &str = "| ";

/// The control and the part of its text that a filter asks for: `e12`, or `e12 2` for the second part. "E12" is a cell of a sheet.
pub(crate) fn asks(filter: &str) -> Option<(u32, usize)> {
    let mut words = filter.split_whitespace();
    let number = words.next()?.strip_prefix('e')?.parse().ok()?;
    let part = words.next().map_or(Some(1), |n| n.parse().ok().filter(|n| *n > 0))?;
    words.next().is_none().then_some((number, part))
}

/// All of what a control says, with its line breaks: its value, and its name if that is a long one as well. A
/// password is no more told here than anywhere.
fn text(c: &Control) -> String {
    let value = if c.secure { "" } else { c.value.as_str() };
    match value {
        "" => c.label.clone(),
        value if value != c.label && long(&c.label) => format!("{}\n{value}", c.label),
        value => value.to_owned(),
    }
}

/// Its lines in parts, and whether the last of each goes on in the next.
fn parts(text: &str) -> Vec<(Vec<String>, bool)> {
    let mut parts = vec![(Vec::new(), false)];
    let mut room = PART;
    for line in text.replace("\r\n", "\n").split(BREAKS) {
        let line: Vec<char> = flat(line).chars().collect();
        let mut rest = &line[..];
        loop {
            let each = MARK.len() + 1;
            if room <= each {
                parts.push((Vec::new(), false));
                room = PART;
            }
            let (some, more) = rest.split_at(rest.len().min(room - each));
            if let Some((part, goes_on)) = parts.last_mut() {
                *goes_on = !more.is_empty();
                part.push(format!("{MARK}{}", some.iter().collect::<String>()));
            }
            room -= some.len() + each;
            rest = more;
            if rest.is_empty() {
                break;
            }
        }
    }
    parts
}

/// The answer to a `look` for one text. `line` is the control's line.
pub(crate) fn look(app: &str, told: &Told, c: &Control, line: &str, (number, part): (u32, usize)) -> String {
    let parts = parts(&text(c));
    let Some((lines, goes_on)) = parts.get(part - 1) else {
        let mut out = format!("e{number} has {} parts, and no part {part}.", parts.len());
        notice(&mut out, told);
        return out;
    };
    let mut out = fence(app, &[&[line.to_owned()], &lines[..]].concat());
    if parts.len() > 1 {
        out += &format!("\nPart {part} of {}.", parts.len());
        out += if *goes_on { " Its last line goes on in the next." } else { "" };
    }
    if part < parts.len() {
        out += &format!(" For the next, look with the `filter` \"e{number} {}\".", part + 1);
    }
    notice(&mut out, told);
    out
}
