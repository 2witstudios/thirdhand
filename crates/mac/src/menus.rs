//! The menu bar, read and used without opening it.

use engine::chord::Chord;
use engine::hands::{Answer, Menu, MenuItem, Moment};

use crate::act::{self, No};
use crate::ax::{El, Lost, Names, Value};
use crate::session::Session;
use crate::{clock, ears, front, keys, quirks};

/// Asked of every item, in the order of [`Item`].
const FACTS: [&str; 7] = [
    "AXRole",
    "AXTitle",
    "AXEnabled",
    "AXMenuItemCmdChar",
    "AXMenuItemCmdVirtualKey",
    "AXMenuItemCmdModifiers",
    "AXChildren",
];
/// Menus in menus deeper than this aren't looked through for a shortcut.
const DEEPEST: usize = 6;

/// How accessibility counts what is held with a key. Command is taken for granted.
const SHIFT: i64 = 1;
const OPTION: i64 = 2;
const CONTROL: i64 = 4;
const NO_COMMAND: i64 = 8;

/// What an item says of itself.
struct Item {
    el: El,
    title: String,
    enabled: bool,
    letter: String,
    key: Option<i64>,
    held: i64,
    /// The menu it leads to.
    menu: Option<El>,
}

/// Reads menus, until then.
struct Reader {
    facts: Names,
    until: Moment,
}

impl Reader {
    fn new(until: Moment) -> Reader {
        Reader { facts: Names::new(&FACTS), until }
    }

    /// What stands in the bar. The first is Apple's own, which is for the computer and not for the app.
    fn bar(&self, app: &El) -> Result<Vec<Item>, Lost> {
        let Some(bar) = app.get("AXMenuBar", self.until)?.element() else { return Ok(Vec::new()) };
        let mut items = self.inside(&bar)?;
        if items.first().is_some_and(|i| i.title == "Apple") {
            items.remove(0);
        }
        Ok(items)
    }

    fn inside(&self, menu: &El) -> Result<Vec<Item>, Lost> {
        let mut items = Vec::new();
        for el in menu.get("AXChildren", self.until)?.elements() {
            match el.ask(&self.facts, self.until) {
                Err(lost @ (Lost::Late | Lost::Refused)) => return Err(lost),
                Err(_) => {}
                Ok(all) => items.extend(self.item(el, &all)?.filter(|i| !i.title.is_empty())),
            }
        }
        Ok(items)
    }

    fn item(&self, el: El, all: &[Value]) -> Result<Option<Item>, Lost> {
        let [role, title, enabled, letter, key, held, children] = all else { return Ok(None) };
        if !matches!(role.text().as_str(), "AXMenuItem" | "AXMenuBarItem") {
            return Ok(None);
        }
        let whole = |v: &Value| v.number().map(|n| n as i64);
        Ok(Some(Item {
            el,
            title: title.text(),
            enabled: enabled.flag() != Some(false),
            letter: letter.text().to_lowercase(),
            key: whole(key),
            held: whole(held).unwrap_or_default(),
            // All that an item has inside is its menu.
            menu: children.elements().into_iter().next(),
        }))
    }

    /// What stands under this path. Nothing if there is no such menu.
    fn under(&self, app: &El, path: &[String]) -> Result<Vec<Item>, Lost> {
        let mut items = self.bar(app)?;
        for name in path {
            let menu = items.into_iter().find(|i| i.title == *name).and_then(|i| i.menu);
            let Some(menu) = menu else { return Ok(Vec::new()) };
            items = self.inside(&menu)?;
        }
        Ok(items)
    }

    /// The path of the item that these keys stand for.
    fn keys(
        &self,
        items: Vec<Item>,
        meant: &impl Fn(&Item) -> bool,
        path: &mut Vec<String>,
    ) -> Result<bool, Lost> {
        for item in items {
            path.push(item.title.clone());
            if item.menu.is_none() && meant(&item) {
                return Ok(true);
            }
            if let Some(menu) = item.menu.filter(|_| path.len() < DEEPEST)
                && self.keys(self.inside(&menu)?, meant, path)?
            {
                return Ok(true);
            }
            path.pop();
        }
        Ok(false)
    }
}

/// Whether an item with this shortcut is the one a chord stands for.
fn stands_for(chord: &Chord, letter: &str, key: Option<i64>, held: i64) -> bool {
    let bit = |on: bool, bit: i64| if on { bit } else { 0 };
    let want = bit(chord.shift, SHIFT)
        | bit(chord.alt, OPTION)
        | bit(chord.ctrl, CONTROL)
        | bit(!chord.cmd, NO_COMMAND);
    let named = || keys::named(&chord.key).is_some_and(|code| key == Some(code.into()));
    held == want && (letter == chord.key || named())
}

/// Which items were asked for.
#[derive(PartialEq)]
enum Asked {
    Under(Vec<String>),
    Keys(Chord),
}

/// What is known of an app's menus.
#[derive(Default)]
pub(crate) struct Known {
    told: Vec<(Asked, Vec<MenuItem>)>,
    /// An item needs the front, and until then the menus aren't asked again: that would only make macOS keep, for
    /// longer than the front is lent, that it is disabled.
    hold: Option<Moment>,
}

/// Items of the menu bar.
pub(crate) fn read(s: &mut Session, which: Menu<'_>, until: Moment) -> Result<Vec<MenuItem>, Lost> {
    if let Menu::Keys(chord) = which
        && keys::is_for_a_dialog(s, chord, until)
            .map_err(|no| if no == No::NotAllowed { Lost::Refused } else { Lost::Late })?
    {
        // No item is meant. Pressed as keys, they are refused, and why is said.
        return Ok(Vec::new());
    }
    let asked = match which {
        Menu::Under(path) => Asked::Under(path.to_vec()),
        Menu::Keys(chord) => Asked::Keys(chord.clone()),
    };
    if s.menus.hold.is_some_and(|end| clock::now() < end) {
        if let Some((_, items)) = s.menus.told.iter().find(|(a, _)| *a == asked) {
            return Ok(items.clone());
        }
    } else {
        s.menus.hold = None;
    }
    let items = look(&s.app, which, until);
    s.menus.told.retain(|(a, _)| *a != asked);
    let items = items?;
    // As many as a path is long, and then some.
    if s.menus.told.len() > DEEPEST {
        s.menus.told.remove(0);
    }
    s.menus.told.push((asked, items.clone()));
    Ok(items)
}

fn look(app: &El, which: Menu<'_>, until: Moment) -> Result<Vec<MenuItem>, Lost> {
    let reader = Reader::new(until);
    match which {
        Menu::Under(path) => {
            let items = reader.under(app, path)?.into_iter();
            Ok(items
                .map(|i| MenuItem { path: [path, &[i.title]].concat(), leads: i.menu.is_some() })
                .collect())
        }
        Menu::Keys(chord) => {
            let mut path = Vec::new();
            let meant = |i: &Item| stands_for(chord, &i.letter, i.key, i.held);
            let found = reader.keys(reader.bar(app)?, &meant, &mut path)?;
            Ok(if found { vec![MenuItem { path, leads: false }] } else { Vec::new() })
        }
    }
}

const PASSWORD: &str = "the cursor is in a password field";
const THEIR_WINDOW: &str = "the person is in this app, and its menu would act on the window that is in use there, which isn't known to be the one you work in, so it wasn't used. Use what your window shows, or wait until they are in another app";

/// Chooses an item. Its menu stays shut. A press works only if macOS was asked just before and says that the item is
/// enabled; otherwise it does nothing and still answers "done".
pub(crate) fn choose(s: &mut Session, item: &MenuItem, until: Moment) -> Result<Answer, No> {
    let Some((name, path)) = item.path.split_last() else { return Err(No::Gone) };
    if s.in_password(until)? {
        // Its commands would work on what the field holds.
        return Err(No::Cannot(PASSWORD));
    }
    let run = u64::try_from(s.pid).map_err(|_| No::Gone)?;
    let find = || {
        let items = Reader::new(until).under(&s.app, path)?;
        items.into_iter().find(|i| i.title == *name).ok_or(No::Gone)
    };
    let mut found = find()?;
    let doubtful = front::lost_by(run).map(|at| at + quirks::MENU_KEPT).filter(|end| clock::now() < *end);
    if let Some(end) = doubtful.filter(|_| found.enabled) {
        // That could be from when its app was in front.
        ears::wait(until.min(end), || None::<()>);
        found = find()?;
        // The cursor may have gone there meanwhile.
        if s.in_password(until)? {
            return Err(No::Cannot(PASSWORD));
        }
    }
    if found.menu.is_some() {
        return Err(No::Changed);
    }
    clock::trace(&format!("a menu item: enabled {}", found.enabled));
    if !found.enabled {
        // In front it is asked anew, and by then macOS has to have forgotten this answer.
        let (asked, forgotten) = (clock::now(), clock::now() + quirks::MENU_KEPT);
        s.menus.hold = (!front::has(s.pid)).then_some(asked + quirks::MENU_KNOWN);
        ears::wait(until.min(forgotten), || None::<()>);
        // Too early to ask for the front. The next try has the time for it.
        let early = forgotten > until && !front::has(s.pid);
        return Err(if early { No::Changed } else { No::Front });
    }
    s.menus.hold = None;
    // Last, since they can go to another window at any moment. With no window at all it can't act on one of theirs.
    let window = || s.app.get("AXMainWindow", until).err() != Some(Lost::Nothing);
    if s.has_the_person() && window() && !s.is_ours("AXMainWindow", until) {
        return Err(No::Cannot(THEIR_WINDOW));
    }
    act::perform(s, &found.el, &["AXPress"], until)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_stand_for_an_item_only_with_all_that_is_held() {
        let is = |keys: &str, letter: &str, key, held| {
            stands_for(&Chord::parse(keys).unwrap_or_default(), letter, key, held)
        };
        assert!(is("cmd+s", "s", Some(1), 0));
        assert!(!is("cmd+shift+s", "s", Some(1), 0) && is("cmd+shift+s", "s", Some(1), SHIFT));
        assert!(!is("s", "s", Some(1), 0) && is("ctrl+s", "s", None, CONTROL | NO_COMMAND));
        // Keys without a letter are known by their number.
        assert!(is("cmd+left", "", Some(123), 0) && !is("cmd+left", "", Some(124), 0));
        assert!(!is("cmd+left", "", None, 0));
    }
}
