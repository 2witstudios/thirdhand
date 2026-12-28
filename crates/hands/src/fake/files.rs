//! What an app opens: files, through the system's own window for them, and pages.

use super::FakeApp;
use crate::{Action, Answer, FileWindow, Id, Place};

/// Its window for opening files.
#[derive(Clone, Debug, Default)]
pub struct Opens {
    /// The number of its field, and of its button.
    pub by: (u64, u64),
    /// What is on the disk: each path with the one that it leads to.
    pub disk: Vec<(String, String)>,
    /// The page that asked for a file, if the platform can tell.
    pub page: Option<Place>,
    /// Where it has no field to write in: a path is written to its button, which takes it after this many goes.
    pub goes: Option<u8>,
}

impl FakeApp {
    /// That window as a platform tells it, while it shows.
    pub(super) fn file_windows(&self) -> Vec<FileWindow> {
        let shown = |n| self.controls().into_iter().find(|c| c.id == self.id(n));
        let told = self.opens.as_ref().and_then(|Opens { by, disk, page, goes }| {
            let (field, open) = (shown(by.0)?, shown(by.1)?.id);
            let names: Vec<&str> = match field.value.contains('"') {
                true => field.value.split('"').skip(1).step_by(2).collect(),
                false => vec![&field.value],
            };
            let whole = |name: &&str| Some(disk.iter().find(|(path, _)| path == name)?.1.clone());
            let files = names.iter().map(whole).collect();
            Some(FileWindow { field: goes.is_none().then_some(field.id), open, files, page: page.clone() })
        });
        told.into_iter().collect()
    }

    /// One go at having that window show this file, if it has no field to write in.
    pub(super) fn finds(&mut self, action: &Action) -> Option<Answer> {
        let open = self.id(self.opens.as_ref()?.by.1);
        let Action::Write(c, path) = action else { return None };
        let goes = self.opens.as_mut()?.goes.as_mut().filter(|_| c.id == open)?;
        if *goes > 0 {
            *goes -= 1;
            return Some(Answer::Shown);
        }
        let field = self.opens.as_ref()?.by.0;
        self.nth(field)?.control.value.clone_from(path);
        self.hear(self.id(field), path);
        Some(Answer::Told)
    }

    /// Takes the page a control is on to another address.
    pub(super) fn lead(&mut self, id: Id, address: &str) {
        let Some(from) = self.find(id).map(|w| w.control.place.clone()) else { return };
        for w in self.widgets.iter_mut().filter(|w| w.control.place == from) {
            w.control.place = Place::page(address, None);
        }
    }
}
