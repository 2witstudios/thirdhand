//! What an app opens: files, through the system's own window for them, and pages.

use super::FakeApp;
use crate::{Control, FileWindow, Id, Place, Role};

/// Its window for opening files.
#[derive(Clone, Debug, Default)]
pub struct Opens {
    /// The number of its field, and of its button.
    pub by: (u64, u64),
    /// What is on the disk: each path with the one that it leads to.
    pub disk: Vec<(String, String)>,
    /// The page that asked for a file, if the platform can tell.
    pub page: Option<Place>,
}

impl FakeApp {
    /// That window as a platform tells it, while it shows.
    pub(super) fn file_windows(&self) -> Vec<FileWindow> {
        let shown = |n| self.controls().into_iter().find(|c| c.id == self.id(n));
        let told = self.opens.as_ref().and_then(|Opens { by, disk, page }| {
            let (field, opens) = (shown(by.0)?, shown(by.1)?);
            // The one beside the one that opens: a folder can be called so too.
            let beside =
                |c: &Control| c.role == Role::Button && c.label == "Cancel" && c.depth == opens.depth;
            let cancel = self.controls().into_iter().find(beside).map(|c| c.id);
            let names: Vec<&str> = match field.value.contains('"') {
                true => field.value.split('"').skip(1).step_by(2).collect(),
                false => vec![&field.value],
            };
            let whole = |name: &&str| Some(disk.iter().find(|(path, _)| path == name)?.1.clone());
            let files = names.iter().map(whole).collect();
            Some(FileWindow { field: Some(field.id), open: opens.id, cancel, files, page: page.clone() })
        });
        told.into_iter().collect()
    }

    /// Takes the page a control is on to another address.
    pub(super) fn lead(&mut self, id: Id, address: &str) {
        let Some(from) = self.find(id).map(|w| w.control.place.clone()) else { return };
        for w in self.widgets.iter_mut().filter(|w| w.control.place == from) {
            w.control.place = Place::page(address, None);
        }
    }
}
