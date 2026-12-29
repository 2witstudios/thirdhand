//! A choice in a page's dialog, where a button still has to commit it, isn't asked about by itself. The question for that
//! button takes it along, with all that the choice would have been asked for.

use crate::choosing::at_once;
use crate::close;
use crate::deeds::{begins, turns};
use crate::found::Found;
use crate::hands::{Action, App};
use crate::instructs::{answering, warns};
use crate::known::{CREATES, DETAILS, SAVES};
use crate::letters::{readable, spaced};
use crate::list::List;
use crate::money::amounts;
use crate::names::{Answers, answers, commits};
use crate::risk::Risk;
use crate::says::{said_around, scope};
use crate::view::{Control, Role, View};

/// What a page says that keeps by itself what is chosen there, or has just done it.
static KEPT: List = List::new(
    "\
    changes saved, saved just now, saved at, last saved, draft saved, saves automatically, autosave, autosaved, \
    changes are saved, änderungen gespeichert, automatisch gespeichert, zuletzt gespeichert, modifications enregistrées, \
    enregistré automatiquement, cambios guardados, guardado automáticamente, alterações salvas, salvo automaticamente, \
    modifiche salvate, salvato automaticamente, wijzigingen opgeslagen, изменения сохранены, 已保存, 已儲存, 保存しました, \
    保存済み, 저장됨, 저장되었습니다, ändringar sparade, ändringarna sparades, ändringarna har sparats, sparas automatiskt, \
    ændringer gemt, ændringerne er gemt, gemmes automatisk, endringer lagret, endringene er lagret, lagres automatisk, \
    zmiany zapisane, zapisano zmiany, zmiany zostały zapisane, zapisywane automatycznie, değişiklikler kaydedildi, \
    otomatik kaydedildi, otomatik olarak kaydedilir, تم حفظ التغييرات, حفظت التغييرات, يتم الحفظ تلقائيا",
);
/// The same where it is all that a text says.
static SAVED: List = List::new(
    "\
    saved, saving, updated, autosaving, saving changes, gespeichert, wird gespeichert, speichern, aktualisiert, enregistré, \
    enregistrement, enregistrement en cours, mis à jour, guardado, guardando, actualizado, salvo, salvando, atualizado, \
    salvato, salvataggio, salvataggio in corso, aggiornato, opgeslagen, opslaan, bijgewerkt, sparat, sparar, uppdaterat, \
    gemt, gemmer, opdateret, lagret, lagrer, oppdatert, zapisano, zapisywanie, zaktualizowano, kaydedildi, kaydediliyor, \
    güncellendi, сохранено, сохранение, обновлено, تم الحفظ, جار الحفظ, 保存中, 正在保存, 正在儲存, 已更新, 更新しました, \
    저장 중, 업데이트됨",
);
/// Names that let somebody in, and commit what is chosen for them if it is the only one there.
static INVITES: List = List::new(
    "\
    invite, einladen, inviter, invitar, convidar, invita, uitnodigen, bjud in, zaproś, davet et, пригласить, دعوة, 邀请, \
    邀請, 招待, 초대",
);

/// It is asked about with what commits it.
pub(crate) const LATER: &str = "always/later";

/// Whether a button of this name commits what is chosen beside it. "Remove access" does something of its own.
pub(crate) fn settles(label: &str) -> bool {
    commits(label) || turns(label) || SAVES.names(label) || CREATES.names(label)
}

/// Whether the page says that it keeps what is chosen there without being told to.
pub(crate) fn keeps(c: &Control) -> bool {
    let says = |t: &str| SAVED.names(t) || KEPT.has(&spaced(&readable(t)));
    !c.role.acts() && (says(&c.label) || says(&c.value))
}

/// The dialog of a page that this is in, and the names of its own buttons that commit something, if one there refuses.
pub(crate) fn form<'v>(c: &Control, view: &'v View) -> Option<(&'v Control, Vec<&'v str>)> {
    let dialog = view.dialog(c.id)?.first().filter(|_| c.in_page())?;
    let own = view.own(c.id).into_iter().filter(|b| b.role == Role::Button && b.place == c.place);
    let names: Vec<&str> = own.map(|b| b.label.as_str()).collect();
    let refuses = names.iter().any(|l| answers(l) == Some(Answers::Refuses));
    // A list of people can have one in each row.
    let one = |l: &str| INVITES.names(l) && names.iter().filter(|other| INVITES.names(other)).count() == 1;
    let commits: Vec<&str> = names.iter().copied().filter(|l| settles(l) || one(l)).collect();
    (refuses && !commits.is_empty()).then_some((dialog, commits))
}

/// Whether what this chooses is asked about with the button that commits it. Not what is itself called by a deed, what
/// costs something or couldn't be read, nor where its dialog warns of anything or the page says that it counts at once.
pub(crate) fn later(app: &App, action: &Action, view: &View, found: &Found) -> bool {
    let (c, name) = match action {
        Action::Press(c) if matches!(c.role, Role::Checkbox | Role::Radio) => (c, &c.label),
        Action::Press(c) if matches!(c.role, Role::Row | Role::Option) && c.of.is_none() => (c, &c.label),
        Action::Pick { of, option } if of.role == Role::Popup => (of, &option.label),
        _ => return false,
    };
    let moves = |r: &Risk| *r == Risk::Unclear || *r < Risk::Upload && *r != Risk::Pay;
    // "Email Address" is somebody's own here, and no deed. A row's price is told of no other way.
    let deed = || begins(&spaced(&readable(name))) && !DETAILS.names(name) || !amounts(name).is_empty();
    !deed() && found.risks.iter().all(moves) && waits(app, c, view)
}

/// Whether the dialog that this is in only takes what is chosen, until a button there commits it. A list can have the
/// answers to a question, which does more.
pub(crate) fn waits(app: &App, c: &Control, view: &View) -> bool {
    let said = |around| said_around(app, around, c, true);
    let dialog = view.dialog(c.id).unwrap_or_default();
    let warned =
        at_once(&said(scope(app, view, Some(c)))) || warns(&said(dialog)) || close::unread(view, dialog, c);
    let row = matches!(c.role, Role::Row | Role::Option);
    !(row && answering(c, view) || warned) && form(c, view).is_some()
}
