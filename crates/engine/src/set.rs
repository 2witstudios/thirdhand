//! What is set in a window: ticked, chosen or filled in. Whoever presses the button that commits it does all of that.

use crate::draft::says_whom;
use crate::hands::{App, Kind};
use crate::letters::{readable, spaced};
use crate::list::List;
use crate::names::{self, agrees, risks, searches};
use crate::own::file_name;
use crate::price::Prices;
use crate::risk::{Risk, blank};
use crate::says;
use crate::view::{Control, Role, Tick, View};

/// Said of a deed, these say that it isn't done.
static NOTHING: List = List::new(
    "\
    never, no, none, off, disabled, nothing, do nothing, don't delete, never delete, do not delete, nie, niemals, nein, \
    keine, keiner, aus, deaktiviert, jamais, non, aucun, aucune, désactivé, nunca, ninguno, ninguna, desactivado, não, \
    nenhum, nenhuma, desativado, mai, nessuno, nessuna, disattivato, nooit, nee, geen, uit, uitgeschakeld, aldrig, nej, \
    ingen, inget, av, fra, aldri, nei, nigdy, brak, wyłączone, asla, hayır, yok, kapalı, никогда, нет, выключено, أبدا, لا, \
    إيقاف, אף פעם, לא, कभी नहीं, नहीं, 从不, 從不, 永不, 否, 无, 無, 关闭, 關閉, しない, いいえ, なし, オフ, 안 함, 아니요, 없음, 끔",
);

/// And these say that it is.
static YES: List = List::new(
    "\
    always, on, enabled, immer, ein, an, aktiviert, toujours, activé, siempre, activado, sempre, ativado, attivato, altijd, aan, \
    alltid, på, altid, til, zawsze, włączone, her zaman, açık, всегда, включено, دائما, תמיד, हमेशा, 始终, 始終, 总是, 總是, \
    开启, 開啟, 常に, オン, 항상, 켬",
);

/// Fields that hold a text in whatever words, though they may have a list of what was written there before.
static TEXTS: List = List::new(
    "\
    name, title, subject, summary, caption, comment, comments, message, question, label, tag, tags, keywords, archive, \
    archive name, document name, folder name, betreff, titel, kommentar, nachricht, stichwörter, ordnername, archivname, \
    nom, titre, objet, commentaire, nombre, título, asunto, comentario, nome, assunto, titolo, oggetto, commento, naam, \
    onderwerp, namn, ämne, navn, emne, nazwa, tytuł, temat, ad, başlık, konu, имя, название, тема, الاسم, العنوان, שם, \
    כותרת, नाम, 名称, 名稱, 标题, 標題, 名前, 件名, 이름, 제목",
);

fn yes(text: &str) -> bool {
    YES.is(&spaced(&readable(text))) || agrees(text)
}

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

/// Whether it is only text that is written there. One with a list holds a text where it is called by one, "File name", or
/// where the list is open and has nothing like it. With the list closed it may have been chosen.
pub(crate) fn writes_only(c: &Control, view: &View) -> bool {
    let holds = |l: &str| {
        let kinds = [says_whom, searches, file_name, names::paper];
        kinds.iter().any(|is| is(l)) || TEXTS.is(&spaced(&readable(l)))
    };
    let other = || view.options(c.id).next().is_some() && option(c, &c.value, view).is_none();
    matches!(c.role, Role::Field | Role::Area) || c.role == Role::Combo && (holds(&c.label) || other())
}

/// The option of its open list that this text is, all of it.
fn option<'v>(c: &Control, text: &str, view: &'v View) -> Option<&'v Control> {
    let same = |t: &str| spaced(&readable(t));
    view.options(c.id).find(|o| same(o.words()) == same(text))
}

/// Whether it is set so that nothing is done: a box that isn't ticked, and “Delete original” with “Never”.
pub(crate) fn idle(c: &Control, view: &View) -> bool {
    c.tick == Some(Tick::Off)
        || !writes_only(c, view) && (nothing(&c.value) || c.tick.is_some() && nothing(&c.label))
}

/// What the one that stands there is about, if its own name doesn't say it all: one without a name, one that only says
/// "Yes" or "On", and one of several to choose from. It is the text before it, or before the first of them.
pub(crate) fn about(all: &[Control], at: usize) -> Option<&str> {
    let c = &all[at];
    if !(c.role == Role::Radio || blank(&c.label) || yes(&c.label)) {
        return None;
    }
    let beside = |o: &&Control| !(o.role == c.role || o.role == Role::Group && blank(o.words()));
    let before = all[..at].iter().rev().find(beside).filter(|o| !o.role.acts() && !o.secure);
    before.map(Control::words)
}

/// What the name of a list speaks of with this chosen in it. "Format" is a thing there and no deed, unless "Yes" is.
pub(crate) fn listed<'a>(name: &'a str, chosen: &str) -> &'a str {
    if names::thing(name) && !yes(chosen) { "" } else { name }
}

/// What it comes to that this is set, under a text that says what it is about. Nobody agrees to what is off.
pub(crate) fn does(set: &Control, about: Option<&str>, prices: &Prices<'_>, view: &View) -> Vec<Risk> {
    if idle(set, view) {
        return Vec::new();
    }
    let label = if set.role.writes() && names::detail(&set.label) { "" } else { &set.label };
    let lists = matches!(set.role, Role::Popup | Role::Combo);
    let label = if lists { listed(label, &set.value) } else { label };
    let about = about.map_or("", |t| listed(t, if set.tick.is_some() { &set.label } else { &set.value }));
    let mut found = Vec::new();
    for text in [label, &set.value, about] {
        found.extend(says::risks(text));
        found.extend(prices.cost(text).then_some(Risk::Pay));
        // A choice also does what making it would. What is written in a field is only text.
        found.extend(names::risks(text).into_iter().filter(|_| !writes_only(set, view)));
    }
    found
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

/// The option that writing this into a field with a list chooses, if it speaks of a deed. Any other text is only a text,
/// and what comes of it is up to the button. A browser's own field takes an address.
pub(crate) fn chosen_by(app: &App, c: &Control, text: &str, view: &View) -> Option<Control> {
    let c = Control { value: text.to_owned(), ..c.clone() };
    let lists = c.role == Role::Combo && !writes_only(&c, view) && (app.kind != Kind::Browser || c.in_page());
    option(&c, text, view).filter(|o| lists && !risks(o.words()).is_empty()).cloned()
}
