//! What opens the file that is chosen in the list, or could: nothing goes there but by the button, for one who may do everything too.

use super::held::by_the_look;
use super::{FILE, PAUSE, Try, no_leave, panel};
use engine::chord::Chord;
use hands::{Action, Answer, Control, Hands, Kind, LONGEST_CALL, Scope, Trouble};
use mac_hands::clock;

pub(super) fn by_no_key(t: &mut Try) {
    ["return", "cmd+o", "cmd+down"].iter().for_each(|key| from_the_list(t, key));
    whose_window(t);
}

fn from_the_list(t: &mut Try, key: &str) {
    t.opens(false);
    panel::click(t.run, FILE, false);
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
    // With cmd it is refused before that look, as in every dialog.
    let dialog = |done: &Result<Answer, Trouble>| {
        let no = "a file window or a dialog is open";
        key.starts_with("cmd+") && matches!(done, Err(Trouble::Cannot(why)) if why.starts_with(no))
    };
    let held = |done| by_the_look(done) || dialog(done);
    let right = there && open && (held(&first) || no_leave(&first)) && held(&hands) && t.same();
    t.check(&format!("{key} on the file that is chosen"), right, &(there, open, &first, &hands));
    t.cancels();
}

/// What thirdhand makes of the program in which macOS runs the windows for files of some apps, while one is open. One that isn't found
/// shows nothing of the lock on it, and is red.
fn whose_window(t: &mut Try) {
    t.opens(false);
    let app = t.mac.find("com.apple.appkit.xpc.openAndSavePanelService");
    let read = app.as_ref().map(|app| t.mac.read(app, Scope::Whole, clock::now() + LONGEST_CALL));
    let read = read.map(|read| read.map(|v| v.controls.iter().map(Control::line).collect::<Vec<_>>()));
    panel::programs(t.run);
    println!("       its program: {app:?}, and a read of it: {read:?}");
    let locked = app.as_ref().is_some_and(|app| app.kind == Kind::OffLimits);
    t.check("its program is found and off limits", locked, &app.map(|app| app.kind));
    t.cancels();
}
