//! Doing something again is doing it: "Resubmit", "Send once more", "erneut veröffentlichen". What a name says without
//! the "again" is what it does, by one rule for every word that a button is known by.

use crate::deeds::verb;
use crate::lexicon::NAMES;
use crate::list::List;

/// What stands before a word that is done again. The longer ones first.
const BEFORE: [&str; 10] = ["wieder", "пере", "gjen", "åter", "gen", "her", "ré", "re", "ri", "r"];
/// Words that say so by themselves.
static AGAIN: List = List::new(
    "\
    again, once more, one more time, once again, anew, erneut, nochmals, nochmal, noch einmal, wieder, à nouveau, de nouveau, \
    encore une fois, encore, de nuevo, otra vez, nuevamente, una vez más, novamente, de novo, outra vez, mais uma vez, \
    di nuovo, ancora una volta, ancora, nuovamente, opnieuw, nogmaals, nog een keer, igen, på nytt, en gång till, en gang til, \
    ponownie, jeszcze raz, znowu, tekrar, yeniden, bir daha, снова, повторно, ещё раз, еще раз, заново, مرة أخرى, مجددا, שוב, \
    lại, lagi",
);

/// The words without what says that it is done again. Nothing if nothing does. A word with an entry of its own, as
/// "release" has, says itself what it does.
pub(crate) fn once(words: &str) -> Option<String> {
    // "Re-enable" is two words here.
    let bare = words.strip_prefix(" re ").map_or(words, |_| &words[3..]);
    let mut all: String = bare.split_whitespace().fold(" ".to_owned(), |all, word| all + first(word) + " ");
    if AGAIN.has(&all) {
        for again in AGAIN.all() {
            all = all.replace(&format!(" {again} "), " ");
        }
    }
    (all != words && !all.trim().is_empty()).then_some(all)
}

/// The word that this one does again: "submit" for "resubmit", "join" for "rejoin".
fn first(word: &str) -> &str {
    // A place to go back to, and not "turn in".
    let known = |word: &str| NAMES.knows(word) || verb(word);
    if NAMES.knows(word) || word == "return" {
        return word;
    }
    let rest = |before: &&str| {
        let rest = word.strip_prefix(*before)?;
        // French leaves out the vowel: "racheter".
        let fits = *before != "r" || rest.starts_with(['a', 'e', 'i', 'o', 'u', 'é', 'h']);
        (fits && known(rest)).then_some(rest)
    };
    BEFORE.iter().find_map(rest).unwrap_or(word)
}
