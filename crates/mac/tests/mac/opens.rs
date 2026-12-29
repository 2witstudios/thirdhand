//! What opens the file that is chosen in the list, or could: nothing goes there but by the button, for one who may do everything too.

use super::{FILE, PAUSE, Try, by_hands, no_leave, panel};
use engine::chord::Chord;
use hands::Action;

pub(super) fn from_the_list(t: &mut Try, key: &str) {
    t.opens(false);
    panel::click(t.run, FILE, 1, false);
    std::thread::park_timeout(PAUSE);
    let there = panel::on_a_list(t.run);
    let mut view = t.read().unwrap();
    let at = view.focus.and_then(|id| view.get(id)).cloned();
    let chord = || Action::Keys(Chord::parse(key).unwrap(), at.clone());
    let first = t.act(&view, chord());
    view.withheld.clear();
    let hands = t.act(&view, chord());
    std::thread::park_timeout(PAUSE);
    let open = t.read().is_ok_and(|v| !v.withheld.is_empty());
    let right = there && open && (by_hands(&first) || no_leave(&first)) && by_hands(&hands) && t.same();
    t.check(&format!("{key} on the file that is chosen"), right, &(there, open, &first, &hands));
    t.cancels();
}
