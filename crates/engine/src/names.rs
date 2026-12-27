//! What one name means: whether it is known to do no harm, and what it is called if it isn't.

use crate::again::once;
use crate::deeds::gives;
use crate::known::*;
use crate::letters::{disguised, humps, readable, spaced, spelled, unmasked};
use crate::lexicon::{Hit, Lexicon, NAMES as RISKY, WINDOWS};
use crate::list::List;
use crate::money::amounts;
use crate::phrases::*;
use crate::risk::Risk;
use crate::shown::shows;

/// Every risk a name speaks of, the first one first. None says only that no risky word was found.
pub(crate) fn risks(label: &str) -> Vec<Risk> {
    let mut risks = worded(label);
    let words = spaced(&readable(label));
    // "Reshare" shares as well.
    let again = once(&words).unwrap_or_default();
    for (risk, list, unspaced) in
        [(Risk::Share, &SHARES, &SHARES_UNSPACED), (Risk::Upload, &UPLOADS, &UPLOADS_UNSPACED)]
    {
        if !risks.is_empty() && (list.has(&words) || list.has(&again) || unspaced.holds(&words)) {
            risks.push(risk);
        }
    }
    if !amounts(label).is_empty() && !risks.contains(&Risk::Pay) && risks != [Risk::Unread] {
        risks.push(Risk::Pay);
    }
    risks
}

/// The same by its words alone: a price in it is no risk.
pub(crate) fn worded(label: &str) -> Vec<Risk> {
    let clear = readable(label);
    let words = spaced(&clear);
    let mut risks = spoken(&clear, &words);
    let hidden = spoken(&unmasked(&clear), &spaced(&unmasked(&clear)));
    // Whoever hides what it is called may hide more than can be read.
    if disguised(&words) {
        risks.extend(hidden.into_iter().chain([Risk::Unread]));
        risks.sort_unstable();
        risks.dedup();
    } else if risks.is_empty() && !hidden.is_empty() {
        risks.push(Risk::Unread);
    }
    risks
}

fn spoken(clear: &str, words: &str) -> Vec<Risk> {
    let loses = LOSES.has(words) || LOSES_UNSPACED.holds(words);
    if !loses && (HARMLESS.is(words) || NAMES.is(words) || STYLES.is(words))
        || !loses && one(clear) && shows(words) && !RISKY.begins(words)
    {
        return Vec::new();
    }
    let mut risks = said(&RISKY, words);
    if risks.is_empty() {
        risks = said(&RISKY, &spaced(&humps(clear)));
    }
    if risks.is_empty() {
        risks.extend(spelled(words).and_then(|letters| RISKY.spelled(&letters)));
    }
    if gives(words) && !risks.contains(&Risk::Share) {
        risks.push(Risk::Share);
    }
    if loses && !risks.contains(&Risk::Delete) {
        risks.push(Risk::Delete);
    }
    risks
}

/// The risks in these words, without what only names a thing: "Send settings", "付款日期".
pub(crate) fn said(lexicon: &Lexicon, words: &str) -> Vec<Risk> {
    let thing = |rest: &str| THINGS.all().chain(THINGS_UNSPACED.all()).any(|t| t == rest.trim());
    let mut risks = Vec::new();
    for words in std::iter::once(words.to_owned()).chain(once(words)) {
        for (risk, hit) in lexicon.find(&words) {
            if (risk == Risk::Delete || !thing(&words[hit.to..])) && !risks.contains(&risk) {
                risks.push(risk);
            }
        }
    }
    risks
}

/// Whether its only risky words are ones that mostly mean something milder: "Reset", "Merge". They still
/// name what is asked, but the person may say not to ask again.
pub(crate) fn doubtful(label: &str) -> bool {
    let words = spaced(&readable(label));
    let mild = |(_, hit): &(Risk, Hit)| DOUBTFUL.all().any(|d| d == &words[hit.from..hit.to]);
    let found = RISKY.find(&words);
    amounts(label).is_empty() && !found.is_empty() && found.iter().all(mild)
}

/// Whether a button of this name is known to do no harm, wherever it stands.
pub(crate) fn harmless(label: &str) -> bool {
    let clear = readable(label);
    let words = spaced(&clear);
    let known = known(label);
    let secret = PASSWORDS.has(&words) || PASSWORDS_UNSPACED.holds(&words);
    // "Show profile publicly" does more than show.
    let open = |r: &Risk| matches!(r, Risk::Publish | Risk::Pay | Risk::Install);
    let shows = shows(&words) && said(&RISKY, &words).is_empty() && !said(&WINDOWS, &words).iter().any(open);
    !disguised(&words) && one(&clear) && amounts(label).is_empty() && !secret && (known || shows)
}

/// The same by its whole name only, whatever it begins with.
pub(crate) fn known(label: &str) -> bool {
    let clear = readable(label);
    let words = spaced(&clear);
    let whole = NAMES.is(&words) || STYLES.is(&words);
    one(&clear) && (whole || opens_more(&clear) && NAMES.is(&format!("{}... ", words.trim_end())))
}

/// Whether a link of this name only leads somewhere.
pub(crate) fn place(label: &str) -> bool {
    one(&readable(label)) && PLACES.is(&spaced(&readable(label)))
}

/// Whether a menu's item saves the open file.
pub(crate) fn saves_in(menu: &str, item: &str) -> bool {
    let clear = readable(item);
    let words = spaced(&clear);
    let dots = if opens_more(&clear) { "... " } else { "" };
    FILES.is(&spaced(&readable(menu))) && SAVES_IN_MENUS.is(&format!("{}{dots}", words.trim_end()))
}

/// Whether a menu's item takes back what was done last, whatever that was.
pub(crate) fn undoes(menu: &str, item: &str) -> bool {
    let words = spaced(&readable(item));
    let first = |e: &str| words[1..].strip_prefix(e).is_some_and(|rest| rest.starts_with(' '));
    EDITS.is(&spaced(&readable(menu)))
        && one(&readable(item))
        && UNDOES.all().any(first)
        && !JOINS.has(&words)
        && !JOINS_UNSPACED.holds(&words)
}

/// Whether a menu of the menu bar is the one for how text looks, and no command that erases a disk.
pub(crate) fn formats(menu: &str) -> bool {
    FORMATS.is(&spaced(&readable(menu)))
}

/// Whether a list of this name only orders or shows, or sets how something looks.
pub(crate) fn views(list: &str) -> bool {
    sorts(list) || VIEWS.is(&spaced(&readable(list)))
}

/// Whether it saves what is open, and says nothing else.
pub(crate) fn saves(label: &str) -> bool {
    SAVES.is(&spaced(&readable(label)))
}

/// Whether it only keeps a draft.
pub(crate) fn drafts(label: &str) -> bool {
    matches!(spaced(&readable(label)).trim(), "save draft" | "save as draft")
}

/// "Print…": it asks more before anything happens.
fn opens_more(clear: &str) -> bool {
    clear.trim_end().ends_with("...")
}

/// The folders that mail, notes, pictures and files are kept in, wherever one is.
static FOLDERS: List = List::new(
    "\
    inbox, all inboxes, sent, sent items, sent mail, sent messages, drafts, archive, archived, all mail, outbox, junk, \
    junk email, junk mail, spam, trash, bin, recycle bin, deleted items, deleted messages, recently deleted, snoozed, starred, \
    flagged, downloads, documents, desktop, pictures, movies, music, posteingang, gesendet, entwürfe, archiv, werbung, \
    papierkorb, zuletzt gelöscht, dokumente, schreibtisch, bilder, boîte de réception, envoyés, messages envoyés, brouillons, \
    archives, indésirables, corbeille, suppressions récentes, téléchargements, bureau, images, bandeja de entrada, \
    entrada, enviados, borradores, archivo, correo no deseado, papelera, eliminado, descargas, documentos, escritorio, \
    imágenes, caixa de entrada, rascunhos, arquivo, lixo eletrônico, lixeira, itens apagados, transferências, imagens, \
    in arrivo, posta in arrivo, inviati, posta inviata, bozze, archivio, posta indesiderata, cestino, eliminati di recente, \
    download, documenti, scrivania, immagini, postvak in, verzonden, concepten, ongewenst, prullenbak, onlangs verwijderd, \
    documenten, bureaublad, afbeeldingen, inkorg, skickat, utkast, skräppost, papperskorg, dokument, indbakke, sendt, \
    kladder, papirkurv, innboks, utkast, søppelpost, odebrane, wysłane, szkice, archiwum, kosz, pobrane, dokumenty, \
    gelen kutusu, gönderilenler, taslaklar, arşiv, çöp kutusu, belgeler, indirilenler, входящие, отправленные, черновики, \
    архив, спам, корзина, недавно удаленные, загрузки, документы, صندوق الوارد, المرسلة, المسودات, الأرشيف, سلة المهملات, \
    التنزيلات, المستندات, 收件箱, 已发送, 草稿, 草稿箱, 归档, 垃圾邮件, 废纸篓, 最近删除, 下载, 文稿, 文档, 桌面, 受信, 受信トレイ, 送信済み, \
    下書き, アーカイブ, 迷惑メール, ゴミ箱, 最近削除した項目, ダウンロード, 書類, デスクトップ, 받은 편지함, 보낸 편지함, 임시 보관함, \
    보관함, 스팸, 휴지통, 최근 삭제된 항목, 다운로드, 문서, 데스크탑",
);

/// Whether all it says is which folder this is, and how much there is in it.
pub(crate) fn folder(label: &str) -> bool {
    let clear = readable(label);
    let bare =
        clear.trim_end_matches(|c: char| c.is_numeric() || c.is_whitespace() || matches!(c, '(' | ')'));
    one(bare) && !disguised(&spaced(bare)) && FOLDERS.is(&spaced(bare))
}

/// Whether nothing stands in it but words, so that no second thing can hide behind a sign.
pub(crate) fn one(clear: &str) -> bool {
    let bare = clear.trim().trim_end_matches(['.', ':']);
    // "View/Sign": a sign with no space beside it is as long as the space it turns into.
    if bare.contains(|c: char| !c.is_whitespace() && c != '-' && spaced(&c.to_string()).trim().is_empty()) {
        return false;
    }
    spaced(bare).trim().chars().count()
        == bare.split_whitespace().collect::<Vec<_>>().join(" ").chars().count()
        && !clear.trim().contains(['\n', '\r', '⏎'])
}

/// What a button does to the window it stands in.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Answers {
    /// "OK": it agrees to whatever the window says, and ends it.
    Agrees,
    /// "Cancel".
    Refuses,
}

/// Whether a button only answers its window.
pub(crate) fn answers(label: &str) -> Option<Answers> {
    let clear = readable(label);
    let words = spaced(&clear);
    let mark = !clear.trim().is_empty() && clear.chars().all(|c| "✓✔☑✅👍 ".contains(c));
    if !one(&clear) && !mark {
        None
    } else if mark || NOTED.is(&words) {
        Some(Answers::Agrees)
    } else {
        REFUSES.is(&words).then_some(Answers::Refuses)
    }
}

/// Whether it agrees to something, though it calls itself a list or a tab.
pub(crate) fn agrees(label: &str) -> bool {
    AGREES.is(&spaced(&readable(label)))
}

/// Whether nothing chosen in its window counts until this button is pressed.
pub(crate) fn applies(label: &str) -> bool {
    APPLIES.is(&spaced(&readable(label)))
}

/// The same for one in a dialog, or beside one that cancels.
pub(crate) fn commits(label: &str) -> bool {
    COMMITS.is(&spaced(&readable(label))) || applies(label) || agrees(label)
}

/// Whether buttons are called that everywhere, so that it says nothing of what goes along.
pub(crate) fn everywhere(label: &str) -> bool {
    crate::own::everyday(label) || harmless(label) || answers(label).is_some()
}

/// Whether it only sets how a text or a view looks.
pub(crate) fn styles(label: &str) -> bool {
    STYLES.is(&spaced(&readable(label)))
}

/// Whether it leaves the page that a browser shows, or lets it be.
pub(crate) fn leaves(label: &str) -> bool {
    LEAVES.is(&spaced(&readable(label)))
}

/// Whether it binds somebody, gives access or rings, which is no kind of sending or publishing.
pub(crate) fn binds(label: &str) -> bool {
    let words = spaced(&readable(label));
    BINDS.has(&words) || BINDS_UNSPACED.holds(&words)
}

/// Whether a text says that something is under way.
pub(crate) fn under_way(text: &str) -> bool {
    let clear = readable(text);
    clear.trim_end().ends_with("...") || clear.contains('%') || UNDER_WAY.has(&spaced(&clear))
}

/// Whether text put into a grid's cell is worked out rather than kept. What begins with "=" is, anywhere.
pub(crate) fn formula(cell: &str, text: &str) -> bool {
    let letters = cell.trim().trim_end_matches(|c: char| c.is_ascii_digit());
    let named = letters.len() < cell.trim().len()
        && (1..=3).contains(&letters.len())
        && letters.chars().all(|c| c.is_ascii_uppercase());
    let text = readable(text);
    let text = text.trim();
    let number = text.trim_start_matches(['+', '-']).chars().all(|c| c.is_numeric() || " .,%".contains(c));
    (text.starts_with('=') || named && text.starts_with(['+', '-', '@']) && !number) && !works_here(text)
}

/// Whether a formula only works with what is in its sheet: no other file, no address, no unknown function.
fn works_here(text: &str) -> bool {
    let calls = text.match_indices('(').map(|(at, _)| {
        let name = |c: &char| c.is_alphanumeric() || "._".contains(*c);
        let name: Vec<char> = text[..at].chars().rev().take_while(name).collect();
        name.into_iter().rev().collect::<String>().to_lowercase()
    });
    let known = |f: String| f.is_empty() || FORMULAS.all().any(|e| e == f);
    !text.contains(['|', '!', '[', '\'', '@']) && !text.contains("//") && calls.into_iter().all(known)
}

/// Whether a file of this name is plain text, which runs nothing when it is opened.
pub(crate) fn plain_text(label: &str) -> bool {
    let clear = readable(label);
    let kind = clear.trim().rsplit_once('.').map(|(_, kind)| kind.to_lowercase());
    kind.is_some_and(|k| ["txt", "md", "log"].contains(&k.as_str()))
}

/// Whether a file of this name is only read when it is opened.
pub(crate) fn document(label: &str) -> bool {
    let clear = readable(label);
    let kind = clear.trim().rsplit_once('.').map(|(_, kind)| kind.to_lowercase());
    kind.is_some_and(|k| DOCUMENTS.all().any(|d| d == k))
}

/// Whether a field holds a password, though it may show it.
pub(crate) fn password(label: &str) -> bool {
    let words = spaced(&readable(label));
    PASSWORDS.holds(&words) || PASSWORDS_UNSPACED.holds(&words) || PINS.is(&words)
}

/// Whether it types what is on the clipboard, or was kept, where the cursor is.
pub(crate) fn pastes(label: &str) -> bool {
    let words = spaced(&readable(label));
    PASTES.has(&words) || PASTES_UNSPACED.holds(&words)
}

/// Whether a field of this name takes somebody's own address, and sends nothing to it: "Email".
pub(crate) fn detail(field: &str) -> bool {
    DETAILS.is(&spaced(&readable(field)))
}

/// Whether a field only looks for something.
pub(crate) fn searches(field: &str) -> bool {
    SEARCHES.is(&spaced(&readable(field)))
}

/// Whether a browser's field looks on the page only, and takes no address.
pub(crate) fn on_page(field: &str) -> bool {
    ON_PAGE.is(&spaced(&readable(field)))
}

/// Whether Return begins a new line in this large field of a page.
pub(crate) fn paper(field: &str) -> bool {
    PAPER.is(&spaced(&readable(field)))
}

/// Whether everything in a menu of this name only shows or orders something.
pub(crate) fn sorts(menu: &str) -> bool {
    SORTS.is(&spaced(&readable(menu)))
}

/// The same for a menu of the menu bar.
pub(crate) fn looking(menu: &str) -> bool {
    LOOKING.is(&spaced(&readable(menu)))
}

/// Whether a word in it looks like a file's name: "invoice.pdf.exe · 2 MB".
pub(crate) fn file(label: &str) -> bool {
    let words = readable(label);
    words.split(|c: char| !c.is_alphanumeric() && !"._-".contains(c)).any(|word| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        let Some((name, kind)) = word.rsplit_once('.') else { return false };
        let letters = kind.starts_with(char::is_alphabetic) && kind.len() <= 14 || kind == "7z";
        let capital = |s: &str| s.starts_with(char::is_uppercase);
        let initials = name.chars().count() == 1 && (capital(name) && capital(kind) || kind.len() == 1);
        let address = kind == "com" && !name.contains('.');
        !name.is_empty()
            && letters
            && !initials
            && !address
            && !NO_FILES.is(&format!(" {} ", word.to_lowercase()))
    })
}

#[cfg(test)]
#[path = "../tests/unit/names.rs"]
mod tests;
