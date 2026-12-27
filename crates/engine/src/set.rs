//! What is set in a window: ticked, chosen or filled in. Whoever presses the button that commits it does all of that.

use crate::hands::{App, Kind};
use crate::letters::{readable, spaced};
use crate::list::List;
use crate::names::{agrees, risks, searches};
use crate::risk::blank;
use crate::view::{Control, Role, Tick};

/// Said of a deed, these say that it isn't done.
static NOTHING: List = List::new(
    "\
    never, no, none, off, disabled, nothing, do nothing, don't delete, never delete, do not delete, nie, niemals, nein, \
    keine, keiner, aus, deaktiviert, jamais, non, aucun, aucune, désactivé, nunca, ninguno, ninguna, desactivado, não, \
    nenhum, nenhuma, desativado, mai, nessuno, nessuna, disattivato, nooit, nee, geen, uit, uitgeschakeld, aldrig, nej, \
    ingen, inget, av, fra, aldri, nei, nigdy, brak, wyłączone, asla, hayır, yok, kapalı, никогда, нет, выключено, أبدا, لا, \
    إيقاف, אף פעם, לא, कभी नहीं, नहीं, 从不, 從不, 永不, 否, 无, 無, 关闭, 關閉, しない, いいえ, なし, オフ, 안 함, 아니요, 없음, 끔",
);

fn nothing(text: &str) -> bool {
    NOTHING.is(&spaced(&readable(text)))
}

/// Whether something is filled in, chosen or selected in it, or could have been. A section that is unfolded only shows
/// more.
pub(crate) fn sets(c: &Control) -> bool {
    let holds = c.role.writes() || c.role.counts() || c.role == Role::Popup;
    let shows = matches!(c.role, Role::Tab | Role::Option | Role::Disclosure);
    let chosen = !shows && (c.selected || c.tick.is_some());
    c.of.is_none() && (chosen || c.secure || holds && !c.value.trim().is_empty())
}

/// Whether it is only text that is written there.
pub(crate) fn writes_only(c: &Control) -> bool {
    matches!(c.role, Role::Field | Role::Area)
}

/// Whether it is set so that nothing is done: a box that isn't ticked, and “Delete original” with “Never”.
pub(crate) fn idle(c: &Control) -> bool {
    c.tick == Some(Tick::Off)
        || !writes_only(c) && (nothing(&c.value) || c.tick.is_some() && nothing(&c.label))
}

/// What the one that stands there is about, if its own name doesn't say it all: one without a name, one that only says
/// "Yes", and one of several to choose from. It is the text before it, or before the first of them.
pub(crate) fn about(all: &[Control], at: usize) -> Option<&str> {
    let c = &all[at];
    if !(c.role == Role::Radio || blank(&c.label) || agrees(&c.label)) {
        return None;
    }
    let beside = |o: &&Control| !(o.role == c.role || o.role == Role::Group && blank(o.words()));
    let before = all[..at].iter().rev().find(beside).filter(|o| !o.role.acts() && !o.secure);
    before.map(Control::words)
}

/// All that is in a dialog there, each with its place.
pub(crate) fn in_dialogs(all: &[Control]) -> impl Iterator<Item = (usize, &Control)> {
    let mut dialog = None;
    all.iter().enumerate().filter(move |(_, c)| {
        let inside = dialog.is_some_and(|depth| c.depth > depth);
        if !inside {
            dialog = (c.role == Role::Dialog).then_some(c.depth);
        }
        inside
    })
}

/// The option that writing this into a field with a list chooses, if it speaks of a deed. A browser's own field takes an
/// address, and one that looks for something only looks.
pub(crate) fn chosen_by(app: &App, c: &Control, text: &str) -> Option<Control> {
    let lists = c.role == Role::Combo && !searches(&c.label) && (app.kind != Kind::Browser || c.in_page());
    let label = Some(text.to_owned()).filter(|t| lists && !risks(t).is_empty())?;
    Some(Control { role: Role::Option, label, place: c.place.clone(), of: Some(c.id), ..Control::default() })
}
