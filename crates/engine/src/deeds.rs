//! What a name does, wherever it stands: on a button, a link, a tab, in a menu or behind a key. Every word that a button is
//! known by counts, wherever it is in the name. Only a name that says nothing of it is treated by where it stands: on a
//! tab, or on a link to its own website, using it is looking. The few names that do something on a button and are let
//! off on a link or a tab are in the lists here, and in [`place`].

use crate::again::once;
use crate::letters::{disguised, humps, readable, spaced, unmasked};
use crate::lexicon::{Hit, NAMES as RISKY};
use crate::list::{List, distinct};
use crate::money::amounts;
use crate::names::{agrees, answers, one, place, worded};
use crate::phrases::{LOSES, LOSES_UNSPACED, THINGS_UNSPACED};
use crate::risk::Risk;

/// Verbs that do something and speak of no risk by themselves: what they come to isn't known. Only as the first word.
static DEEDS: List = List::new(
    "\
    confirm, accept, agree, approve, consent, join, resign, quit, leave, cancel, reject, decline, withdraw, get, claim, move, \
    finalise, finalize, \
    submit, enroll, enrol, register, vote, apply, activate, deactivate, enable, disable, allow, permit, grant, deny, \
    donate, hire, assign, kick, ban, take offline, take down, sign up, opt in, opt out, \
    bestätigen, bestätige, annehmen, zustimmen, ablehnen, beitreten, austreten, verlassen, abbrechen, erlauben, holen, \
    confirmer, accepter, rejoindre, quitter, refuser, annuler, autoriser, obtenir, confirmar, aceptar, unirse, abandonar, \
    rechazar, cancelar, permitir, obtener, aceitar, participar, recusar, obter, conferma, accetta, unisciti, abbandona, \
    rifiuta, annulla, consenti, ottieni, bevestig, bevestigen, accepteer, accepteren, deelnemen, verlaten, weigeren, \
    annuleer, annuleren, toestaan, bekräfta, acceptera, gå med, lämna, avböj, avbryt, bekræft, accepter, deltag, forlad, \
    afvis, annuller, bekreft, godta, bli med, forlat, avslå, avbryt, potwierdź, akceptuj, dołącz, opuść, odrzuć, anuluj, \
    onayla, kabul et, katıl, ayrıl, reddet, iptal et, подтвердить, принять, присоединиться, покинуть, отклонить, отменить, \
    получить, تأكيد, قبول, انضمام, مغادرة, رفض, إلغاء",
);
/// The same in languages without spaces, wherever it stands.
static DEEDS_UNSPACED: List = List::new(
    "\
    确认, 確認, 接受, 同意, 加入, 退出, 拒绝, 拒絕, 取消, 領取, 领取, 承諾, 参加, 退会, 辞退, 拒否, 확인하기, 수락, 참여하기, 탈퇴, 거절, ยืนยัน, ยอมรับ, เข้าร่วม",
);
/// What stands before a deed and says nothing of its own: "Permanently delete", "Yes, delete everything".
static BEFORE: List = List::new(
    "\
    yes, ok, okay, sure, please, now, just, simply, quickly, instantly, securely, safely, permanently, immediately, \
    i, we, i want to, i'd like to, let's, click to, tap to, press to, click here to, tap here to, here to, go ahead and, \
    proceed to, continue to, proceed and, continue and, one click, 1 click, ja, jetzt, sofort, endgültig, oui, maintenant, \
    définitivement, sí, ahora, sim, agora, sì, ora, adesso, nu, tak, teraz, evet, hemen, şimdi, да, сейчас",
);
/// Whoever is made one of these, or given it, gets in: "Make Ana owner".
const GIVES: [(&str, &str); 14] = [
    ("make", "owner"),
    ("make", "admin"),
    ("make", "administrator"),
    ("make", "editor"),
    ("make", "moderator"),
    ("make", "member"),
    ("give", "access"),
    ("give", "permission"),
    ("give", "control"),
    ("add", "owner"),
    ("add", "admin"),
    ("add", "administrator"),
    ("set", "owner"),
    ("set", "admin"),
];
/// What is erased by formatting it, as is whatever has a drive's letter. Cells and text only look different after it.
static DRIVES: List = List::new(
    "drive, drives, disk, disks, volume, partition, usb, stick, card, sd, microsd, ssd, hdd, storage",
);
/// A name that begins with one of these and says one thing is a title: "How to pay", "How do I delete my account?", "The
/// history of trade". Nothing that a control does is called so. "Come" and "comment" would be Italian and French for "how",
/// and are deeds in English: "Come buy now".
static TITLED: List = List::new(
    "the, how, where, when, what, why, who, which, can i, wie, wo, wann, was, warum, où, quand, pourquoi, cómo, dónde, \
    cuándo, por qué, como, onde, quando, por que, dove, perché, hoe, waar, wanneer, waarom",
);
/// Verbs that a link has in titles far more often than as what it does.
static TITLES: List = List::new("kill, lose");
/// The same beside a sum, where they are goods: "Felt tip pens, £4.99".
static GOODS: List = List::new("book, books, tip, tips");
/// Beside a sum these are words for paying, wherever they stand.
static PAYS: List = List::new(
    "donate, upgrade, subscribe, bid, renew, top up, checkout, check out, buy, order now, place order, spenden, upgraden, \
    abonnieren, verlängern, aufladen, bieten, faire un don, s'abonner, renouveler, recharger, donar, suscribirse, renovar, \
    recargar, doar, assinar, dona, abbonati, rinnova, ricarica, doneren, abonneren, verlengen, opwaarderen",
);
/// What leads from one page of a form to the next.
static TURNS: List = List::new(
    "\
    next, weiter, suivant, siguiente, seguinte, avanti, volgende, nästa, næste, neste, dalej, ileri, далее, 下一步, \
    次へ, 다음, التالي",
);
static GOES_ON: List = List::new(
    "continue, continuer, continuar, avançar, continua, doorgaan, fortsätt, fortsæt, fortsett, kontynuuj, devam, продолжить, 继续, \
    繼續, 続行, 続ける, 계속",
);
static CLOSES: List = List::new(
    "\
    close, schließen, fermer, cerrar, fechar, chiudi, sluiten, stäng, luk, lukk, zamknij, kapat, закрыть, 关闭, 關閉, \
    閉じる, 닫기, إغلاق",
);

/// The words without those that say nothing before a deed.
fn bare(words: &str) -> &str {
    let mut rest = words;
    loop {
        let first = |e: &str| rest[1..].strip_prefix(e).filter(|r| r.starts_with(' ') && r.len() > 1);
        let Some(next) = BEFORE.all().filter_map(first).min_by_key(|r| r.len()) else { return rest };
        rest = next;
    }
}

/// Whether somebody gets a part or a right by it: "Make Ana owner".
pub(crate) fn gives(words: &str) -> bool {
    let words = bare(words);
    GIVES.iter().any(|(verb, what)| {
        words[1..]
            .strip_prefix(verb)
            .is_some_and(|rest| rest.starts_with(' ') && rest.contains(&format!(" {what} ")))
    })
}

/// Whether something is gone after it: "Don't save", "Format USB Drive (E:)". Only what stands before a colon is a drive's
/// letter, which these words no longer have.
pub(crate) fn loses(text: &str, words: &str) -> bool {
    let words_of_it = bare(words);
    let what = [" format ", " quick format "].iter().find_map(|formats| words_of_it.strip_prefix(formats));
    let drive = what.is_some_and(|what| DRIVES.has(&format!(" {what}")));
    drive || formats(words) && letter(&readable(text)) || LOSES.has(words) || LOSES_UNSPACED.holds(words)
}

/// Whether formatting is what is done, and not what something has: "Format E:", but not "Date format h:mm" or "Saved in PDF
/// format at C:\Reports". The verb comes first or after a word like "to"; in German it may stand anywhere.
fn formats(words: &str) -> bool {
    let all: Vec<&str> = words.split_whitespace().collect();
    let verb = |(at, word): (usize, &&str)| {
        let before = at.checked_sub(1).map(|b| all[b]);
        word.starts_with("formatier")
            || word.starts_with("format") && before.is_none_or(|b| BEFORE_VERBS.contains(&b))
    };
    all.iter().enumerate().any(verb)
}

const BEFORE_VERBS: [&str; 6] = ["to", "will", "quick", "now", "and", "please"];

/// Whether a drive's letter is in it: one that stands alone, with a colon after it or after the marks around it, and no
/// more of a word after that, as a time has.
fn letter(text: &str) -> bool {
    text.match_indices([':', '∶', '꞉', 'ː']).any(|(at, colon)| {
        if text[at + colon.len()..].starts_with(char::is_alphanumeric) {
            return false;
        }
        let mut before =
            text[..at].chars().rev().skip_while(|c| !c.is_alphanumeric()).take_while(|c| c.is_alphanumeric());
        before.next().is_some_and(|c| c.is_ascii_alphabetic()) && before.next().is_none()
    })
}

/// Whether a button of this name is on every page of a form but the last.
pub(crate) fn turns(label: &str) -> bool {
    TURNS.names(label) || GOES_ON.names(label)
}

/// Whether this is a verb that does something by itself.
pub(crate) fn verb(word: &str) -> bool {
    DEEDS.is(word)
}

/// Whether the first word is a verb that does something, whatever follows it.
fn begins(words: &str) -> bool {
    let words = bare(words);
    let first = |e: &str| words[1..].strip_prefix(e).is_some_and(|rest| rest.starts_with(' '));
    let verb =
        |h: &Hit| h.from == 1 && !TITLES.is(&words[h.from..h.to]) && !THINGS_UNSPACED.is(&words[h.to..]);
    DEEDS.all().any(first) || DEEDS_UNSPACED.holds(words) || RISKY.find(words).iter().any(|(_, h)| verb(h))
}

/// Whether what a button of this name is known by is only spoken of on a link.
fn spoken_of(clear: &str, sum: bool) -> bool {
    let words = spaced(clear);
    let asked = |e: &str| words[1..].strip_prefix(e).is_some_and(|rest| rest.starts_with(' '));
    let title = |(_, h): &(Risk, Hit)| {
        let word = &words[h.from..h.to];
        TITLES.is(word) || sum && GOODS.is(word)
    };
    let hits = RISKY.find(&words);
    // "Republish" is found only without its "re".
    let again = once(&words).is_some_and(|words| RISKY.find(&words).len() > hits.len());
    TITLED.all().any(asked) && one(clear.trim_end().trim_end_matches(['?', '？']))
        || !hits.is_empty() && !again && hits.iter().all(title)
}

/// Whether the name says that something is done, whatever has it and wherever that leads: it speaks of a deed, is an
/// answer, or is nothing but a sum of money.
pub(crate) fn acts(label: &str) -> bool {
    let clear = readable(label);
    let words = spaced(&clear);
    if disguised(&words) {
        return true;
    }
    if place(label) {
        return false;
    }
    let sums = amounts(label);
    // "Yes, continue" is one as much as "Yes".
    let first = clear.split([',', '.', '!', ':', ';', '–', '—']).next().unwrap_or("");
    let answer = [&clear, first, bare(&words)].into_iter().any(|name| {
        (answers(name).is_some() || agrees(name))
            && ![&TURNS, &CLOSES].iter().any(|list| list.is(&spaced(name)))
    });
    let ways = distinct([clear.clone(), humps(&clear), unmasked(&clear)].map(|way| spaced(&way)));
    answer
        || sums.iter().any(|sum| spaced(sum) == words)
        || !sums.is_empty() && PAYS.has(&words)
        || ways.iter().any(|words| begins(words))
        || once(&words).is_some_and(|words| begins(&words))
        || !worded(label).is_empty() && !spoken_of(&clear, !sums.is_empty())
}

#[cfg(test)]
#[path = "../tests/unit/deeds.rs"]
mod tests;
