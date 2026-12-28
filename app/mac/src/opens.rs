//! The person opened Third Hand in Applications. The process that stays then shows what macOS doesn't let it do yet, or
//! says that nothing is missing.
//!
//! If one stays already, macOS may tell that one by itself. Else it starts this program without a word, and that one has
//! the other started and leaves it a file.

use mac_app::{place, socket};
use mac_hands::{front, question};
use objc2::MainThreadMarker;

/// Whether this process was started by macOS because somebody opened the app, and not from a Terminal or by another program.
pub(crate) fn is_opened() -> bool {
    std::os::unix::process::parent_id() == 1
}

/// Has the process that stays show it.
pub(crate) fn opened() -> Result<String, String> {
    let main = MainThreadMarker::new().ok_or("this has to be the main thread")?;
    front::watch(main);
    std::thread::spawn(|| {
        if let Err(why) = hand_on() {
            // Whoever opened it reads no Terminal.
            question::tell("Third Hand can't start", &why, None, None, "OK", false, &|| false);
        }
        std::process::exit(0)
    });
    front::turn(main)
}

fn hand_on() -> Result<(), String> {
    // Kept until the file is there, so that it doesn't look before.
    let _there = socket::join()?;
    let file = place::opened(&place::folder()?, &place::id()?);
    place::write(&file).map_err(|e| format!("{}: {e}", file.display()))
}
