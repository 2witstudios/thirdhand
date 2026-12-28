//! What an app opens: files, through the system's own window for them, and pages.

use std::time::Duration;

use super::FakeApp;
use crate::{FileWindow, Id, Place};

/// Its window for opening files.
#[derive(Clone, Debug, Default)]
pub struct Opens {
    /// The number of its field, and of its button.
    pub by: (u64, u64),
    /// What is on the disk: each path with the one that it leads to.
    pub disk: Vec<(String, String)>,
    /// The page that asked for a file, if the platform can tell.
    pub page: Option<Place>,
    /// Whether it has no field that takes a path.
    pub bare: bool,
    /// What only selects in it, and what is a plain folder.
    pub rows: Vec<u64>,
    #[allow(missing_docs)]
    pub folders: Vec<u64>,
    /// What gives nothing in it, and why.
    pub withheld: Vec<(u64, &'static str)>,
    /// So many milliseconds after its app was first asked to come in front its button works, wherever the app is then.
    pub sees: Option<u64>,
}

impl FakeApp {
    /// That window as a platform tells it, while it shows.
    pub(super) fn file_windows(&self) -> Vec<FileWindow> {
        let shown = |n| self.controls().into_iter().find(|c| c.id == self.id(n));
        let told =
            self.opens.as_ref().and_then(|Opens { by, disk, page, bare, rows, folders, withheld, sees }| {
                let (field, open) = (shown(by.0)?, shown(by.1)?.id);
                let names: Vec<&str> = match field.value.contains('"') {
                    true => field.value.split('"').skip(1).step_by(2).collect(),
                    false => vec![&field.value],
                };
                let whole = |name: &&str| Some(disk.iter().find(|(path, _)| path == name)?.1.clone());
                let files = names.iter().map(whole).collect();
                let [rows, folders] = [rows, folders].map(|all| all.iter().map(|n| self.id(*n)).collect());
                Some(FileWindow {
                    field: (!bare).then_some(field.id),
                    open,
                    asleep: sees.is_some(),
                    files,
                    page: page.clone(),
                    rows,
                    folders,
                    withheld: withheld.iter().map(|(n, why)| (self.id(*n), *why)).collect(),
                })
            });
        told.into_iter().collect()
    }

    /// Whether this is its button and hasn't seen yet what is chosen, so long after its app was asked to come in front.
    pub(super) fn blind(&self, id: Id, since: Option<Duration>) -> bool {
        let sees = self.opens.as_ref().filter(|opens| self.id(opens.by.1) == id).and_then(|opens| opens.sees);
        sees.is_some_and(|sees| since.is_none_or(|since| since < Duration::from_millis(sees)))
    }

    /// The person chooses another file in that window.
    pub(super) fn choose(&mut self, path: &str) {
        let field = self.opens.as_ref().map(|opens| opens.by.0);
        if let Some(field) = field.and_then(|field| self.nth(field)) {
            path.clone_into(&mut field.control.value);
        }
    }

    /// Takes the page a control is on to another address.
    pub(super) fn lead(&mut self, id: Id, address: &str) {
        let Some(from) = self.find(id).map(|w| w.control.place.clone()) else { return };
        for w in self.widgets.iter_mut().filter(|w| w.control.place == from) {
            w.control.place = Place::page(address, None);
        }
    }
}
