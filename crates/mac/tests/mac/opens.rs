//! What opens the file that is chosen in the list, or could: nothing goes there but by the button, for one who may do everything too.

use std::process::Command;

use super::held::by_the_look;
use super::{FILE, PAUSE, Try, no_leave, panel};
use engine::chord::Chord;
use hands::{Action, Answer, Hands, Kind, Trouble};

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

/// An agent doesn't get at the program in which macOS runs the windows for files, while one is open: thirdhand doesn't find it, or it is
/// off limits. macOS 15 has such a program and doesn't list it as an app, and on 26 the browser alone answers for the window (run
/// 52485152516), so there only the name of its bundle is tested.
fn whose_window(t: &mut Try) {
    const ITS: &str = "com.apple.appkit.xpc.openAndSavePanelService";
    let system = Command::new("sw_vers").arg("-productVersion").output().unwrap().stdout;
    let system = String::from_utf8_lossy(&system).trim().to_owned();
    t.opens(false);
    let mut others = panel::programs(t.run);
    others.retain(|(pid, _)| *pid != t.run);
    // Nothing is a good answer below, so it has to be seen that this finds what is there.
    let finds = |name: &str| t.mac.find(name).is_some_and(|app| i32::try_from(app.run) == Ok(t.run));
    let sound = finds(t.browser) && finds(&t.run.to_string());
    let there = others.iter().any(|(_, path)| path.contains(ITS));
    let mut names = vec![ITS.to_owned()];
    for (pid, path) in &others {
        let file = path.rsplit('/').next().unwrap_or_default().to_owned();
        names.extend([pid.to_string(), file, path.clone()]);
    }
    let found: Vec<_> = names.into_iter().map(|name| (t.mac.find(&name), name)).collect();
    println!("       on macOS {system} its programs are {others:?}, found: {found:?}");
    let only = if there { "by its bundle, number and file" } else { "by its bundle alone" };
    let kept = found.iter().all(|(app, _)| app.as_ref().is_none_or(|app| app.kind == Kind::OffLimits));
    let right = sound && kept && (there || !system.starts_with("15."));
    t.check(&format!("an agent doesn't get at its program, tested {only}"), right, &(sound, there, &found));
    t.cancels();
}
