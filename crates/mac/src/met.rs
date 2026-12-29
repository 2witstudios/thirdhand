//! What an app's windows say they are right before the rows out of view are read, as those can take all the time there is, and the view
//! is told only if it is known of each window whether it is one for files.

use std::cell::RefCell;
use std::collections::HashMap;

use engine::hands::Moment;

use crate::ax::{El, Lost};
use crate::panels::{about, ordinary};
use crate::{clock, front};

/// Its role, its kind and its name, each nothing where it couldn't say.
type Said = [Option<String>; 3];

/// The answers of one read, never kept for the next.
#[derive(Default)]
pub(crate) struct Met {
    said: RefCell<HashMap<El, Said>>,
    /// Whether the app has the front for us: then nothing is asked that can be done without.
    lent: bool,
}

impl Met {
    pub(crate) fn of(pid: i32) -> Met {
        let front = front::now();
        Met { lent: front::has(pid) && front.app != front.theirs, ..Met::default() }
    }

    pub(crate) fn ask(&self, window: &El, until: Moment) -> Result<(), Lost> {
        if self.lent {
            return Ok(());
        }
        let from = clock::now();
        let told = about(Some(window.clone()), until)?;
        self.said.borrow_mut().insert(window.clone(), told);
        clock::trace(&format!(
            "a window said what it is before the far rows, in {:?}",
            clock::now().since(from)
        ));
        Ok(())
    }

    /// What this says it is.
    pub(crate) fn about(&self, el: Option<El>, until: Moment) -> Result<Said, Lost> {
        let said = self.said.borrow();
        let earlier = el.as_ref().and_then(|el| said.get(el));
        or_earlier(about(el, until), earlier)
    }
}

/// What it said before counts only where it has no time left to say it now. One without a name counts only if it is an app's ordinary
/// window: any other may be one for files that is still coming up.
pub(crate) fn or_earlier(now: Result<Said, Lost>, earlier: Option<&Said>) -> Result<Said, Lost> {
    let counts = |said: &&Said| match said {
        [Some(role), Some(subrole), Some(id)] => !id.is_empty() || ordinary(role, subrole),
        _ => false,
    };
    match now {
        Err(Lost::Late) => earlier.filter(counts).cloned().ok_or(Lost::Late),
        now => now,
    }
}

#[cfg(test)]
#[path = "../tests/unit/met.rs"]
mod tests;
