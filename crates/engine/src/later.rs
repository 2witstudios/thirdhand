//! A choice in a page's dialog, where a button still has to commit it, isn't asked about by itself. The question for that
//! button takes it along, with all that the choice would have been asked for.

use crate::choosing::at_once;
use crate::deeds::{begins, turns};
use crate::found::Found;
use crate::hands::{Action, App};
use crate::known::{CREATES, SAVES};
use crate::letters::{readable, spaced};
use crate::list::List;
use crate::money::amounts;
use crate::names::{Answers, answers, commits};
use crate::risk::Risk;
use crate::says::{risks, said_around, scope, sentence};
use crate::view::{Control, Role, View};

/// What a page says that keeps by itself what is chosen there, or has just done it.
static KEPT: List = List::new(
    "\
    changes saved, saved just now, saved at, last saved, draft saved, saves automatically, autosave, autosaved, \
    changes are saved, änderungen gespeichert, automatisch gespeichert, zuletzt gespeichert, modifications enregistrées, \
    enregistré automatiquement, cambios guardados, guardado automáticamente, alterações salvas, salvo automaticamente, \
    modifiche salvate, salvato automaticamente, wijzigingen opgeslagen, изменения сохранены, 已保存, 已儲存, 保存しました, \
    保存済み, 저장됨, 저장되었습니다",
);
/// The same where it is all that a text says.
static SAVED: List = List::new(
    "\
    saved, gespeichert, enregistré, guardado, salvo, salvato, opgeslagen, sparat, gemt, lagret, zapisano, kaydedildi, \
    сохранено, تم الحفظ",
);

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
    let commits: Vec<&str> = names.into_iter().filter(|l| settles(l)).collect();
    (refuses && !commits.is_empty()).then_some((dialog, commits))
}

/// Whether what this chooses is asked about with the button that commits it. Not what is itself called by a deed, what
/// costs something or couldn't be read, nor where the page warns of anything.
pub(crate) fn later(app: &App, action: &Action, view: &View, found: &Found) -> bool {
    let (c, name) = match action {
        Action::Press(c) if matches!(c.role, Role::Checkbox | Role::Radio) => (c, &c.label),
        Action::Pick { of, option } if of.role == Role::Popup => (of, &option.label),
        _ => return false,
    };
    let moves = |r: &Risk| *r == Risk::Unclear || *r < Risk::Upload && *r != Risk::Pay;
    let texts = said_around(app, scope(app, view, Some(c)), c, true);
    let warns = |t: &&str| !amounts(t).is_empty() || sentence(t) && !risks(t).is_empty();
    found.risks.iter().all(moves)
        && !begins(&spaced(&readable(name)))
        && !at_once(&texts)
        && !texts.iter().any(warns)
        && form(c, view).is_some()
}
