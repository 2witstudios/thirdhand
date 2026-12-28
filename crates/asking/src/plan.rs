//! A whole plan on one card. What it may hold is PurePoint's contract: a card that breaks it isn't shown.

use crate::flat::flat;
use crate::question::LONGEST_QUESTION;

/// Lines on one card.
const LINES: usize = 100;
/// Characters in all of them.
const ALL: usize = 8_000;
/// Characters in a text that belongs to a line, and in all of those.
const TEXTS: (usize, usize) = (4_000, 100_000);

/// Whether one card holds these lines. Each says something, and none is longer than a question.
pub fn plan_fits(lines: &[String]) -> bool {
    let long = |line: &String| line.chars().count();
    (1..=LINES).contains(&lines.len())
        && lines.iter().all(|l| !l.trim().is_empty() && long(l) <= LONGEST_QUESTION)
        && lines.iter().map(long).sum::<usize>() <= ALL
}

/// What a card with this many lines takes of the texts that belong to them, each with the number of its line, from 1. One
/// that breaks the contract would have the whole question refused, so it is left out, and so is all that comes after there
/// is no more room. Its line has to say enough without it.
pub(crate) fn texts_that_fit(lines: usize, texts: &[(usize, String)]) -> Vec<(usize, String)> {
    let (mut last, mut room) = (0, TEXTS.1);
    let clean = texts.iter().map(|(n, text)| (*n, text.replace("\r\n", "\n").replace('\r', "\n")));
    clean
        .filter(|(n, text)| {
            let fits = *n > last && *n <= lines && text.chars().count() <= TEXTS.0;
            // What only shapes the character before it is nothing to see either.
            let seen = |c: char| !c.is_whitespace() && !matches!(c, '\u{fe00}'..='\u{fe0f}');
            let fits = fits && flat(text).contains(seen);
            last = if fits { *n } else { last };
            fits
        })
        .take_while(|(_, text)| {
            let left = room.checked_sub(text.chars().count());
            room = left.unwrap_or(0);
            left.is_some()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::texts_that_fit;

    fn fit(lines: usize, texts: &[(usize, &str)]) -> Vec<(usize, String)> {
        texts_that_fit(lines, &texts.iter().map(|(n, t)| (*n, (*t).to_owned())).collect::<Vec<_>>())
    }

    #[test]
    fn a_text_belongs_to_a_line_that_is_there_and_has_no_other() {
        let all = [(0, "a"), (2, "b"), (2, "c"), (1, "d"), (3, "e"), (4, "f")];
        assert_eq!(fit(3, &all), [(2, "b".to_owned()), (3, "e".to_owned())]);
    }

    #[test]
    fn a_text_has_something_to_see_and_ends_its_lines_as_the_card_does() {
        let nothing =
            [(1, ""), (2, " \n\u{200b}"), (3, "\u{fe0f}\u{200d}"), (4, "\u{fff0}\u{1d173}\u{e0fff}")];
        assert_eq!(fit(9, &nothing), []);
        assert_eq!(fit(9, &[(3, "a\r\nb\rc\n")]), [(3, "a\nb\nc\n".to_owned())]);
    }

    /// Too long a text would have the whole question refused. It is counted in characters, after its line ends.
    #[test]
    fn a_text_is_whole_or_not_there() {
        let (most, more) = ("ä".repeat(3_999) + "\r\n", "ä".repeat(4_001));
        let numbers = |texts: Vec<(usize, String)>| texts.iter().map(|(n, _)| *n).collect::<Vec<_>>();
        assert_eq!(numbers(fit(3, &[(1, &more), (2, &most), (3, "a")])), [2, 3]);
        let many: Vec<(usize, &str)> = (1..=26).map(|n| (n, &*most)).chain([(27, "a")]).collect();
        assert_eq!(numbers(fit(27, &many)), (1..=25).collect::<Vec<_>>());
    }
}
