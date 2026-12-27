//! A click on a folder in a list that is there to look into: Inbox, Trash. Under "Move to" the same click moves something
//! there, so it runs only where the list shows itself as a place to look and nothing speaks against that.

use crate::close;
use crate::deeds::acts;
use crate::hands::{Action, App};
use crate::letters::{disguised, readable, spaced};
use crate::list::List;
use crate::names::{self, one};
use crate::own::everyday;
use crate::reach::{Thing, reach};
use crate::says::{question, risks, scope};
use crate::view::{Control, Role, View};

/// Words of a list that is there to choose from, or that something goes to.
static CHOOSES: List = List::new(
    "\
    choose, select, pick, destination, to, into, move, label, labels, assign, wählen, auswählen, ziel, verschieben, bewegen, \
    choisir, choisissez, sélectionner, sélectionnez, déplacer, vers, elegir, elige, seleccionar, selecciona, destino, mover, \
    escolher, escolha, selecionar, scegli, seleziona, sposta, kies, selecteer, verplaatsen, verplaats, välj, flytta, vælg, flyt, \
    velg, flytt, wybierz, przenieś, seç, taşı, выберите, переместить, اختر, نقل, 选择, 選択, 선택",
);
/// The same in languages without spaces.
static CHOOSES_UNSPACED: List = List::new("选择, 選擇, 選択, 移动, 移動, 移到, 선택, 이동, ย้าย, เลือก");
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
fn folder(label: &str) -> bool {
    let clear = readable(label);
    let bare =
        clear.trim_end_matches(|c: char| c.is_numeric() || c.is_whitespace() || matches!(c, '(' | ')'));
    one(bare) && !disguised(&spaced(bare)) && FOLDERS.is(&spaced(bare))
}

/// Whether it says that something is chosen, or goes somewhere.
fn chooses(text: &str) -> bool {
    let words = spaced(&readable(text));
    CHOOSES.has(&words) || CHOOSES_UNSPACED.holds(&words)
}

/// Whether this step is a click on a folder that only shows what is in it. The list says which of its rows is chosen, as
/// one to look into does. `stood`: it was there before anything was done in the app for an agent, so it didn't come up to
/// ask where something goes. Nobody writes just now, no other row does anything, and nothing before the list speaks of
/// choosing or moving.
pub(crate) fn looks_into(app: &App, action: &Action, view: &View, stood: bool) -> bool {
    let [Thing::Chosen(c)] = &reach(app, action, view)[..] else { return false };
    let list = view.list(c.id);
    let Some(first) = list.first() else { return false };
    let around = scope(app, view, Some(c));
    let before = around.iter().take_while(|o| o.id != first.id);
    let writes = view.focus.is_some_and(|f| view.get(f).is_none_or(|f| f.role.writes()));
    let count = c.value.trim().chars().all(char::is_numeric);
    stood
        && c.role == Role::Row
        && folder(&c.label)
        && count
        && list.iter().any(|r| r.role == Role::Row && r.selected)
        && !writes
        && !view.loading
        && view.dialog(c.id).is_none()
        && !close::unread(view, around, first)
        && !close::unread(view, around, c)
        && list.iter().all(|r| [&r.label, &r.value].iter().all(|t| folder(t) || !does(t)))
        && !before.flat_map(|o| [(o, &o.label), (o, &o.value)]).any(|(o, t)| speaks(o, t))
}

/// Whether what stands in a list says that it is there to do something: Reply, Forward, Move to.
fn does(text: &str) -> bool {
    acts(text) || !risks(text).is_empty() || !names::risks(text).is_empty() || everyday(text) || asks(text)
}

fn asks(text: &str) -> bool {
    question(text) || text.trim_end().ends_with(':') || chooses(text)
}

/// Whether what stands before a list can say that something goes there. A button of its own is only what it is called.
fn speaks(o: &Control, text: &str) -> bool {
    asks(text) || !o.role.acts() && (acts(text) || !risks(text).is_empty())
}
