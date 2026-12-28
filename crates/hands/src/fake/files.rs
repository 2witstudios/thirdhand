//! What an app opens: files, through the system's own window for them, and pages.

use super::FakeApp;
use crate::{FileWindow, Id, Place};

impl FakeApp {
    /// Its window for opening files, while that shows.
    pub(super) fn file_windows(&self) -> Vec<FileWindow> {
        let shown = |n| self.controls().into_iter().find(|c| c.id == self.id(n));
        let told = self.opens.and_then(|(field, open)| {
            let (field, open) = (shown(field)?, shown(open)?.id);
            let names: Vec<&str> = match field.value.contains('"') {
                true => field.value.split('"').skip(1).step_by(2).collect(),
                false => vec![&field.value],
            };
            let whole = |name: &&str| Some(self.disk.iter().find(|(path, _)| path == name)?.1.clone());
            Some(FileWindow { field: Some(field.id), open, files: names.iter().map(whole).collect() })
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
