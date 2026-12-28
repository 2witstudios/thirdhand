//! Whether a key of the person's may have gone to an app while that had their keyboard by our doing. Only when a key was pressed is
//! ever known here, never which. macOS counts some of them late, so a key goes by its own time and not by when it was learned of.

use std::sync::Mutex;

use engine::hands::Moment;
use engine::record::{Front, Who};

use crate::{clock, ears, lock, quirks, touch};

/// A time in which an app has the person's keyboard.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Typed {
    pid: i32,
    from: Moment,
    /// How many keys they had pressed before it.
    had: u32,
}

impl Typed {
    /// It has it since then, or will have it in a moment.
    pub(crate) fn since(pid: i32, from: Moment) -> Typed {
        let already = touch::last_key() >= from;
        Typed { pid, from, had: touch::keys().wrapping_sub(already.into()) }
    }

    /// It hasn't any more. Goes on looking for a while, and nobody waits for that.
    pub(crate) fn over(mut self) {
        let to = clock::now();
        std::thread::spawn(move || {
            while clock::now().since(to) < quirks::KEY_COUNTS {
                let now = touch::keys();
                if let Some(at) = went(self.from, to, now.wrapping_sub(self.had), touch::last_key()) {
                    clock::trace("a key of the person's may have gone to the app");
                    return ears::key_went(self.pid, at);
                }
                self.had = now;
                ears::next(clock::now() + quirks::WINDOW_SERVER);
            }
        });
    }
}

/// An app came forward, asked for at `asked` if it was. Until the person's app is back, or this one is theirs, it has their keys.
pub(crate) fn by_front(front: Front, asked: Moment) {
    static LENT: Mutex<Option<Typed>> = Mutex::new(None);
    let Some(pid) = front.app.and_then(|run| i32::try_from(run).ok()) else { return };
    let mut lent = lock(&LENT);
    if front.app == front.theirs {
        // In an app that is theirs now their keys are where they belong.
        lent.take().filter(|t| t.pid != pid).into_iter().for_each(Typed::over);
    } else if matches!(front.by, Who::Us(_)) {
        lent.get_or_insert_with(|| Typed::since(pid, asked));
    }
}

/// When a key came between these two, if `new` were counted since the last look and the last of all came at `last`. Of several only
/// that one's time is known, so an earlier one may have come then.
fn went(from: Moment, to: Moment, new: u32, last: Moment) -> Option<Moment> {
    match new {
        0 => None,
        1 if last > to => None,
        _ => Some(if last > to { from } else { last.max(from) }),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_key_goes_by_its_own_time() {
        let at = |ms| Moment(Duration::from_millis(ms));
        let went = |new, last| went(at(100), at(200), new, at(last));
        assert_eq!([went(0, 150), went(1, 150), went(1, 201)], [None, Some(at(150)), None]);
        // Two at once, of which the second was after it.
        assert_eq!(went(2, 300), Some(at(100)));
    }
}
