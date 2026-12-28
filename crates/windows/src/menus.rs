//! The menu bar of classic windows, read and used without opening it.

use engine::chord::Chord;
use engine::hands::{Answer, Menu, MenuItem, Moment};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::No;
use crate::desk::{self, Win};
use crate::session::Session;

struct Entry {
    name: String,
    keys: String,
    place: u32,
    /// The menu it leads to.
    under: Option<HMENU>,
}

struct Bar {
    window: isize,
    menu: HMENU,
}

fn bar(windows: &[Win]) -> Option<Bar> {
    windows.iter().find_map(|w| {
        // SAFETY: takes a handle; a window without a menu gives none.
        let menu = unsafe { GetMenu(desk::at(w.handle)) };
        (count(menu) > 0).then_some(Bar { window: w.handle, menu })
    })
}

/// Whether one of the windows has a menu bar of the system's.
pub(crate) fn has_bar(windows: &[Win]) -> bool {
    bar(windows).is_some()
}

fn count(menu: HMENU) -> u32 {
    if menu.is_invalid() {
        return 0;
    }
    // SAFETY: takes a handle; -1 for one that is gone.
    unsafe { GetMenuItemCount(Some(menu)) }.max(0) as u32
}

/// A name as it is on the screen: one & marks the letter for the keyboard, two are one.
pub(crate) fn shown(name: &str) -> String {
    name.replace("&&", "\u{1}").replace('&', "").replace('\u{1}', "&")
}

fn entries(menu: HMENU) -> Vec<Entry> {
    let one = |place| {
        let mut b = [0u16; 512];
        // SAFETY: the buffer is passed with its length.
        let (n, under) = unsafe {
            (GetMenuStringW(menu, place, Some(&mut b), MF_BYPOSITION), GetSubMenu(menu, place as i32))
        };
        let text = String::from_utf16_lossy(&b[..n.max(0) as usize]);
        let text = shown(&text);
        let (name, keys) = text.split_once('\t').unwrap_or((&text, ""));
        let under = (!under.is_invalid()).then_some(under);
        Entry { name: name.to_owned(), keys: keys.to_owned(), place, under }
    };
    // Lines between items have no name.
    (0..count(menu)).map(one).filter(|e| !e.name.is_empty()).collect()
}

/// Apps bring their items up to date as a menu opens.
fn refresh(bar: &Bar, menu: HMENU, place: u32, until: Moment) {
    let _ = desk::ask(bar.window, WM_INITMENUPOPUP, menu.0 as usize, place as isize, until);
}

/// The menu under this path, up to date.
fn under(bar: &Bar, path: &[String], until: Moment) -> Option<HMENU> {
    let mut menu = bar.menu;
    for name in path {
        let entry = entries(menu).into_iter().find(|e| e.name == *name)?;
        menu = entry.under?;
        refresh(bar, menu, entry.place, until);
    }
    Some(menu)
}

pub(crate) fn list(windows: &[Win], which: Menu<'_>, until: Moment) -> Result<Vec<MenuItem>, No> {
    let Some(bar) = bar(windows) else { return Ok(Vec::new()) };
    match which {
        Menu::Under(path) => {
            let menu = under(&bar, path, until).ok_or(No::Gone)?;
            let item = |e: Entry| {
                let path = path.iter().cloned().chain([e.name]).collect();
                MenuItem { path, leads: e.under.is_some() }
            };
            Ok(entries(menu).into_iter().map(item).collect())
        }
        Menu::Keys(chord) => {
            let mut found = Vec::new();
            search(bar.menu, &mut Vec::new(), chord, &mut found);
            Ok(found)
        }
    }
}

fn search(menu: HMENU, path: &mut Vec<String>, chord: &Chord, found: &mut Vec<MenuItem>) {
    if path.len() > 5 {
        return;
    }
    for e in entries(menu) {
        path.push(e.name);
        if let Some(menu) = e.under {
            search(menu, path, chord, found);
        } else if stands_for(&e.keys, chord) {
            found.push(MenuItem { path: path.clone(), leads: false });
        }
        path.pop();
    }
}

/// Whether the keys an item shows are these. Command is Control here.
pub(crate) fn stands_for(shown: &str, chord: &Chord) -> bool {
    let shown = shown.to_lowercase().replace("strg", "ctrl").replace("umschalt", "shift");
    let held = |c: &Chord| (c.cmd || c.ctrl, c.alt, c.shift);
    !shown.is_empty() && Chord::parse(&shown).is_ok_and(|c| held(&c) == held(chord) && c.key == chord.key)
}

/// Whether an item that shows these keys closes a window or a tab.
pub(crate) fn closes(shown: &str) -> bool {
    ["ctrl+w", "ctrl+f4"].iter().any(|k| Chord::parse(k).is_ok_and(|c| stands_for(shown, &c)))
}

/// Chooses an item as the menu itself would tell its window.
pub(crate) fn choose(s: &mut Session, windows: &[Win], item: &MenuItem, until: Moment) -> Result<Answer, No> {
    let bar = bar(windows).ok_or(No::Gone)?;
    let (last, path) = item.path.split_last().ok_or(No::Gone)?;
    let menu = under(&bar, path, until).ok_or(No::Gone)?;
    let entry = entries(menu).into_iter().find(|e| e.name == *last).ok_or(No::Gone)?;
    if entry.under.is_some() {
        return Err(No::Cannot("it is a menu, not an item"));
    }
    // SAFETY: takes a handle and numbers.
    let (state, id) =
        unsafe { (GetMenuState(menu, entry.place, MF_BYPOSITION), GetMenuItemID(menu, entry.place as i32)) };
    if state & (MF_GRAYED | MF_DISABLED).0 != 0 {
        // Some are on only while their window is in front.
        return Err(if s.in_front() { No::Disabled } else { No::Front });
    }
    s.sure_of_item(bar.window)?;
    s.sent(bar.window, closes(&entry.keys), None, true);
    if !desk::post(bar.window, WM_COMMAND, id as usize, 0) {
        return Err(No::Gone);
    }
    Ok(Answer::Told)
}
