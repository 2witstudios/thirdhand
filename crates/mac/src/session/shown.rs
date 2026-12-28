//! What an agent was shown of the window in use, so that a first step goes only to that one, as it was then. Which look counts the engine says, by when it began.

use std::collections::VecDeque;

use engine::hands::Moment;
use engine::view::{Control, Role};

use super::Session;
use super::ours::number;
use crate::ax::El;

/// So many reads are kept. An agent whose look is older has to look again.
const MOST: usize = 64;

/// One window at one time.
#[derive(Clone, PartialEq, Debug)]
struct Look {
    window: u64,
    title: String,
    /// The tab that was up, if it has tabs.
    tab: Option<El>,
}

#[derive(Default)]
pub(super) struct Shown(VecDeque<(Moment, Look)>);

impl Shown {
    fn keep(&mut self, at: Moment, look: Look) {
        if self.0.len() >= MOST {
            self.0.pop_front();
        }
        self.0.push_back((at, look));
    }

    fn at(&self, at: Moment) -> Option<&Look> {
        self.0.iter().rfind(|(began, _)| *began == at).map(|(_, look)| look)
    }
}

impl Session {
    /// A read that began then showed this window as the one in use.
    pub(super) fn shows(&mut self, at: Moment, window: Option<&El>, controls: &[Control], until: Moment) {
        let Some(window) = window else { return };
        let (Ok(number), Ok(title)) = (number(window.clone(), until), window.get("AXTitle", until)) else {
            return;
        };
        let up = controls.iter().find(|c| c.role == Role::Tab && !c.place.is_page() && c.selected);
        let tab = match up.map(|c| self.kept.el(c.id)) {
            // It has one up that nobody could find again.
            Some(None) => return,
            up => up.flatten(),
        };
        self.shown.keep(at, Look { window: number, title: title.text(), tab });
    }

    /// Whether this window is still as the read showed it that began then. Not if it can't be told.
    pub(super) fn is_as_shown(&self, at: Moment, window: &El, until: Moment) -> bool {
        let Some(look) = self.shown.at(at) else { return false };
        let says = |el: &El, name| el.get(name, until).map(|v| v.text());
        number(window.clone(), until) == Ok(look.window)
            && says(window, "AXTitle").as_ref() == Ok(&look.title)
            && look.tab.as_ref().is_none_or(|tab| says(tab, "AXValue").is_ok_and(|v| v == "1"))
    }
}
