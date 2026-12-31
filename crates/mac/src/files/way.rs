//! The way down to a file in the window for files: one step at each call, by the address that the window gives each entry.
//! Only selecting and unfolding, so nothing is opened and no name is written to.

use std::path::{Path, PathBuf};
use std::time::Duration;

use engine::hands::{Answer, Moment};
use objc2_core_foundation::{CFArray, CFBoolean};

use super::disk::called;
use super::{Open, SELECTED, chosen, entry, inside, lists};
use crate::act::{No, give};
use crate::ax::El;
use crate::{clock, ears};

/// How long a folder that was selected has to show what is in it, and the window to show anything.
const OPENS: Duration = Duration::from_millis(700);
const COMES: Duration = Duration::from_millis(2_100);
/// How often one is selected. A slow disk can be late once.
const TIMES: usize = 2;
/// How long an entry takes to be selected.
const SHOWS: Duration = Duration::from_millis(300);
const NO_ROWS: &str =
    "nothing can be selected in this view of the window for files. Ask the person to choose the file there";
const NO_WAY: &str = "the window for files shows no way to that file: nothing in its sidebar leads there, a folder on the way is hidden or \
    is a link, or it shows its files as icons. Ask the person to choose the file there";

/// A folder that was selected, whether in the sidebar, and when.
pub(super) type Tried = (PathBuf, bool, Moment);

impl Open {
    pub(super) fn show(&mut self, file: &Path, until: Moment) -> Result<Answer, No> {
        let near = nearest(&self.panel, file, until);
        if let Some((_, el)) = near.as_ref().filter(|(at, _)| at == file) {
            let there = || chosen(&self.panel, until).is_some_and(|all| all.iter().map(Path::new).eq([file]));
            if !there() {
                choose(el, false, until)?;
            }
            let done = ears::wait(until.min(clock::now() + OPENS), || there().then_some(()));
            return Ok(done.map_or(Answer::Shown, |()| Answer::Told));
        }
        let (tried, now) = (&self.tried, clock::now());
        let times = |at: &Path, aside| tried.iter().filter(|(was, by, _)| was == at && *by == aside).count();
        // It can still be loading what was selected last, or be too young to have a sidebar.
        let long = |at: &Path| at.components().count();
        let deeper = |was: &Path| near.as_ref().is_some_and(|(at, _)| long(at) > long(was));
        let waits = tried.last().is_some_and(|(was, aside, at)| {
            !deeper(was) && now.since(*at) < if *aside { COMES } else { OPENS }
        });
        if waits {
            return Ok(Answer::Shown);
        }
        let next = match near.filter(|(at, _)| times(at, false) < TIMES) {
            Some((at, el)) => {
                choose(&el, true, until)?;
                (at, false, now)
            }
            // The nearest of its places. Two can have one name, so the next time it is the other one.
            None => {
                let mut up = file.ancestors().skip(1);
                let place =
                    up.find_map(|at| Some((at, place(&self.panel, &called(at)?, times(at, true), until)?)));
                let Some((at, row)) = place else {
                    if now.since(self.since) < COMES {
                        return Ok(Answer::Shown);
                    }
                    self.tried.clear();
                    return Err(No::Cannot(NO_WAY));
                };
                let _ = row.set("AXSelected", CFBoolean::new(true), until);
                (at.to_owned(), true, now)
            }
        };
        self.tried.push(next);
        Ok(Answer::Shown)
    }
}

/// Selects this entry alone, and has a list show what is in a folder.
pub(super) fn choose(el: &El, folder: bool, until: Moment) -> Result<Answer, No> {
    if el.get("AXRole", until)?.text() == "AXRow" {
        // In columns it shows by itself.
        if folder && el.takes("AXDisclosing", until)? {
            let _ = el.set("AXDisclosing", CFBoolean::new(true), until);
        }
        return give(el, "AXSelected", CFBoolean::new(true), "this row can't be selected from behind", until);
    }
    let (mut list, mut around) = (el.clone(), Vec::new());
    while around.len() < 6 && !list.takes("AXSelectedChildren", until)? {
        around.insert(0, list.clone());
        list = list.get("AXParent", until)?.element().ok_or(No::Cannot(NO_ROWS))?;
    }
    // Which of those around the name is the entry differs from view to view.
    let so = |it: &El| inside(&list, SELECTED[1], until).is_ok_and(|on| on == [it.clone()]).then_some(());
    let takes = |it: &El| {
        let one = CFArray::from_retained_objects(std::slice::from_ref(&it.0));
        let _ = list.set("AXSelectedChildren", &one, until);
        ears::wait(until.min(clock::now() + SHOWS), || so(it)).is_some()
    };
    Ok(if around.iter().any(takes) { Answer::Shown } else { Answer::Silent })
}

/// What the window shows that is the furthest on the way to this file.
fn nearest(panel: &El, file: &Path, until: Moment) -> Option<(PathBuf, El)> {
    // The last column is the furthest.
    lists(panel, until)?.into_iter().find_map(|list| {
        let rows = inside(&list, "AXRows", until).ok()?;
        let in_rows = !rows.is_empty();
        let all = if in_rows { rows } else { inside(&list, "AXChildren", until).ok()? };
        // The sidebar's rows are no files, and neither is what comes after one.
        let entries = all.iter().map_while(|one| {
            let (el, path) = entry(one, until).ok()??;
            Some((path, if in_rows { one.clone() } else { el }))
        });
        entries.filter(|(path, _)| file.starts_with(path)).max_by_key(|(path, _)| path.components().count())
    })
}

/// The row of the sidebar with this name, or one of the next that have it too.
fn place(panel: &El, name: &str, nth: usize, until: Moment) -> Option<El> {
    let rows = |list: El| inside(&list, "AXRows", until).unwrap_or_default();
    let says = |row: &El| {
        let within = |el: El| inside(&el, "AXChildren", until).unwrap_or_default();
        let is = |el: &El, what, text: &str| el.get(what, until).is_ok_and(|said| said.text() == text);
        let mut parts = within(row.clone()).into_iter().flat_map(within);
        // One that has an address is a file or a folder of that name, and not a place.
        entry(row, until).is_ok_and(|e| e.is_none())
            && parts.any(|part| is(&part, "AXRole", "AXStaticText") && is(&part, "AXValue", name))
    };
    lists(panel, until)?.into_iter().flat_map(rows).filter(says).nth(nth)
}
