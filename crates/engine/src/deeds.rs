//! What a name does, wherever it stands: on a button, a link, a tab, in a menu or behind a key. Only a name that says
//! nothing of it is treated by where it stands: on a tab, or on a link to its own website, using it is looking.

use crate::letters::{disguised, humps, readable, spaced, unmasked};
use crate::lexicon::{Hit, NAMES as RISKY};
use crate::list::List;
use crate::money::amounts;
use crate::names::{Answers, agrees, answers, place, risks};
use crate::phrases::{LOSES, LOSES_UNSPACED, NOUNS, THINGS_UNSPACED};
use crate::risk::Risk;

/// Verbs that do something and speak of no risk by themselves: what they come to isn't known. Only as the first word.
static DEEDS: List = List::new(
    "\
    confirm, accept, agree, approve, consent, join, resign, quit, leave, cancel, reject, decline, withdraw, get, claim, \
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
/// Before a verb these say that it is only spoken of: "How to pay", "Ways to donate".
static SPOKEN_OF: List = List::new(
    "to, for, a, an, the, of, you, we, they, can, how, where, when, what, why, not, wie, comment, cómo, como, come, hoe",
);
/// Verbs that a link has in titles far more often than as what it does.
static TITLES: List = List::new("kill, lose");
/// Answers that on a link only turn a page.
static TURNS: List = List::new(
    "\
    next, close, weiter, suivant, siguiente, seguinte, avanti, volgende, nästa, næste, neste, dalej, ileri, далее, 下一步, \
    次へ, 다음, التالي, schließen, fermer, cerrar, fechar, chiudi, sluiten, stäng, luk, lukk, zamknij, kapat, закрыть, 关闭, 關閉, \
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

/// Whether the first word is a verb that does something, of whatever kind.
fn begins(words: &str) -> bool {
    let words = bare(words);
    let first = |e: &str| words[1..].strip_prefix(e).is_some_and(|rest| rest.starts_with(' '));
    DEEDS.all().any(first)
        || DEEDS_UNSPACED.holds(words)
        || gives(words)
        || RISKY.find(words).iter().any(|(_, h)| {
            h.from == 1 && !TITLES.is(&words[h.from..h.to]) && !THINGS_UNSPACED.is(&words[h.to..])
        })
}

/// Whether the last word is one, as in "Jetzt kaufen", or it stands in a language without spaces.
fn ends(words: &str) -> bool {
    let end = words.trim_end().len();
    let thing = |h: &Hit| THINGS_UNSPACED.is(&words[h.to..]);
    RISKY.find(words).iter().filter(|(_, h)| !thing(h)).any(|(_, h): &(Risk, Hit)| {
        let verb = &words[h.from..h.to];
        let before = words[..h.from].split_whitespace().next_back();
        let unspaced = verb.starts_with(|c: char| c > '\u{2e80}' || ('\u{e00}'..='\u{e7f}').contains(&c));
        !NOUNS.is(verb) && (unspaced || h.to == end && !before.is_some_and(|w| SPOKEN_OF.is(w)))
    })
}

/// Whether the name says that something is done, whatever has it and wherever that leads: it begins with a deed, is an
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
    let sum = amounts(label).iter().any(|sum| spaced(sum) == words);
    // "Yes, continue" is one as much as "Yes".
    let first = clear.split([',', '.', '!', ':', ';', '–', '—']).next().unwrap_or("");
    let answer = [&clear, first, bare(&words)]
        .into_iter()
        .any(|name| (answers(name) == Some(Answers::Agrees) || agrees(name)) && !TURNS.is(&spaced(name)));
    let ways = [clear.clone(), humps(&clear), unmasked(&clear)].map(|way| spaced(&way));
    answer
        || sum
        || LOSES.has(&words)
        || LOSES_UNSPACED.holds(&words)
        || ways.iter().any(|words| begins(words) || ends(words))
}

/// The risks of a name on something that is there to be looked at: all it speaks of if it does something, and else none.
pub(crate) fn done(label: &str) -> Vec<Risk> {
    if !acts(label) {
        return Vec::new();
    }
    let risks = risks(label);
    if risks.is_empty() { vec![Risk::Unclear] } else { risks }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_name_does() {
        for name in [
            "Pay $45.00",
            "Yes, delete everything",
            "Permanently delete item",
            "Make Ana owner",
            "I quit",
            "$45.00",
            "Jetzt kaufen",
            "Konto löschen",
            "payNow",
            "Pаy now",
            "立即购买",
            "Confirm booking",
            "Get yours for $45",
            "Remove watermark tutorial",
            "I agree",
            "Checkout $45",
        ] {
            assert!(acts(name), "{name}");
        }
        for name in [
            "Red tulips, ten bulbs, $12.50",
            "How to pay",
            "Trash",
            "Sent",
            "Kill Bill: Volume 1",
            "Next",
            "Home",
            "Payment methods",
            "付款日期",
            "Ana Silva",
            "",
        ] {
            assert!(!acts(name), "{name}");
        }
    }
}
