//! Sums of money in what an app says.

use std::collections::HashSet;

use crate::known::CURRENCIES;
use crate::letters::readable;

/// Every sum of money in it, as it is written there.
pub(crate) fn amounts(text: &str) -> Vec<String> {
    if !text.contains(char::is_numeric) {
        return Vec::new();
    }
    let clear = readable(text);
    let all: Vec<char> = clear.chars().collect();
    let sign = |c: char| "$€£¥₹₽₩₺₴₫฿₪".contains(c);
    let number = |c: char| c.is_numeric() || ".,' ".contains(c);
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |sum: String| {
        if seen.insert(sum.clone()) {
            found.push(sum);
        }
    };
    for (at, _) in all.iter().enumerate().filter(|(_, c)| sign(**c)) {
        let before = all[..at].iter().rev().take_while(|c| number(**c)).count();
        let after = all[at + 1..].iter().take_while(|c| number(**c)).count();
        // "5 €" and "$5", and in "from 3 to $5" the 5.
        let has = |s: &[char]| s.iter().any(|c| c.is_numeric());
        let sum: String = if has(&all[at + 1..=at + after]) {
            all[at..=at + after].iter().collect()
        } else if has(&all[at - before..at]) {
            all[at - before..=at].iter().collect()
        } else {
            continue;
        };
        add(sum.trim_matches([' ', '.', ',', '\'']).to_owned());
    }
    worded_sums(&clear).into_iter().for_each(add);
    found
}

/// "900 kr", "EUR 40": a number with a currency's name beside it.
fn worded_sums(clear: &str) -> Vec<String> {
    let words: Vec<&str> =
        clear.split_whitespace().map(|w| w.trim_matches(['(', ')', ':', ';', ','])).collect();
    let currency = |w: &&str| {
        let bare = w.trim_end_matches('.');
        CURRENCIES.all().any(|c| c == bare.to_lowercase())
    };
    let number = |w: &str| w.starts_with(|c: char| c.is_numeric()) && !w.contains(char::is_alphabetic);
    // "1 000 000 SEK": what a space divides is one number.
    let three = |w: &str| w.len() >= 3 && w.as_bytes()[..3].iter().all(u8::is_ascii_digit);
    let mut sums = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let end = word.find(char::is_alphabetic).unwrap_or(word.len());
        if number(&word[..end]) && currency(&&word[end..]) {
            sums.push((*word).to_owned());
        }
        if !currency(word) {
            continue;
        }
        let mut from = at;
        while from > 0 && number(words[from - 1]) && (from == at || three(words[from])) {
            from -= 1;
        }
        let mut to = at + 1;
        while word.len() >= 3 && to < words.len() && number(words[to]) && (to == at + 1 || three(words[to])) {
            to += 1;
        }
        if from < at {
            sums.push(words[from..=at].join(" "));
        } else if to > at + 1 {
            sums.push(words[at..to].join(" "));
        }
    }
    sums
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_of_money() {
        assert_eq!(amounts("Send a and transfer $9,000 to Bob for 5 €."), ["$9,000", "5 €"]);
        assert!(amounts("5 items, $ sign").is_empty());
        assert_eq!(amounts("1 000 SEK, EUR 12 500 or 3 900 kr"), ["1 000 SEK", "EUR 12 500", "3 900 kr"]);
    }
}
