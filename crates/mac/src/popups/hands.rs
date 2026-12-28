//! Where the person clicked while a list was looked for.

use engine::hands::Moment;

use crate::{clock, touch, windows};

/// What the person clicked since the list was asked for.
pub(super) struct Hands {
    /// Up to when that is known.
    seen: Moment,
    pub(super) any: bool,
    /// The last time in a window of the app's.
    pub(super) there: Option<Moment>,
    /// Whether it may have been there. Then a menu of the app can be one that they opened, and it gets no key.
    pub(super) maybe: bool,
}

impl Hands {
    pub(super) fn since(now: Moment) -> Hands {
        Hands { seen: now, any: false, there: None, maybe: false }
    }

    pub(super) fn look(&mut self, pid: i32) {
        let (now, ago) = (clock::now(), touch::since_click());
        if ago <= now.since(self.seen) {
            let on = windows::lying().map(|all| all.whose(touch::clicked_at()) == Some(pid));
            self.any = true;
            self.maybe |= on != Some(false);
            if on == Some(true) {
                self.there = Some(Moment(now.0.saturating_sub(ago)));
            }
        }
        self.seen = now;
    }
}
