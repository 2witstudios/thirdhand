//! Whether the person can have brought a window for files, so that nobody knows which page it is for.

use engine::hands::Moment;

use crate::ax::{El, Lost};
use crate::{clock, front, quirks, theirs, touch};

/// Whether the person can have brought such a window, by the one that it hangs on. Both ways to that named the page's own, in
/// Safari and Chrome on 15 and 26 (run 52403349427).
pub(super) fn theirs(key: usize, app: i32, on: Option<El>, until: Moment) -> impl Fn(&El) -> bool {
    // Whether they used any window of this app in the time that a page has to ask for files.
    let lately = |at| clock::now().since(at) < quirks::FILES;
    let any = front::has(app) || u64::try_from(app).ok().and_then(front::lost_by).is_some_and(lately);
    let any = any && touch::idle() < quirks::FILES;
    move |panel| {
        let ways = ["AXParent", "AXWindow"].map(|way| panel.get(way, until).map(|w| w.element()));
        let came = theirs::may_have_brought(key, panel, quirks::FILES);
        brought(ways, came, on.as_ref(), any, |window| theirs::may_have_used(key, window, quirks::FILES))
    }
}

/// `ways` say which window it hangs on. Where one can't, `any` use of the app counts, and also where nobody listened for so
/// long. If they don't name the same one, or that isn't the window with the page that was pressed, nobody knows whose it is. Nor if it
/// `came` as they did something: an app can be late to say which of its windows they clicked in.
pub(super) fn brought<W: PartialEq>(
    ways: [Result<Option<W>, Lost>; 2],
    came: bool,
    on: Option<&W>,
    any: bool,
    used: impl Fn(&W) -> Option<bool>,
) -> bool {
    let said = |way| if way == Err(Lost::Nothing) { Ok(None) } else { way };
    let [Ok(parent), Ok(window)] = ways.map(said) else { return any };
    let Some(window) = window.filter(|w| parent.as_ref() == Some(w)) else { return true };
    on.map_or(any, |on| window != *on || came || used(&window).unwrap_or(any))
}
