//! The short-lived ones: each asks the process that stays for one thing.

use std::io::BufReader;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use mac_app::{agent, place, socket};
use server::link::{self, GONE, Want};
use server::{LONGEST, PATIENCE};

type Said = Result<String, String>;

/// Does what was asked for on the command line. Nothing if there is no such thing.
pub(crate) fn command(args: &[&str]) -> Option<Said> {
    let [want] = args else { return None };
    Want::named(want).map(wants)
}

fn wants(want: Want) -> Said {
    if want == Want::Mcp {
        let join = || {
            let to = socket::join()?;
            to.try_clone().map(|from| (from, to)).map_err(|e| e.to_string())
        };
        return server::relay((std::io::stdin(), std::io::stdout()), join).map(|()| String::new());
    }
    match want {
        Want::Stop => stop(),
        Want::Quit => quit(),
        Want::Status => {
            let said = ask(want, &socket::join()?).unwrap_or_else(|| Err(GONE.to_owned()))?;
            Ok(format!("{said}\nThird Hand is {}", place::app().display()))
        }
        _ => ask(want, &socket::join()?).unwrap_or_else(|| Err(GONE.to_owned())),
    }
}

/// Asks the process that stays. Nothing if it doesn't answer: then it hangs, or has just ended.
pub(crate) fn ask(want: Want, socket: &UnixStream) -> Option<Said> {
    let limit = Duration::from_secs(match want {
        // The longest question to the person, up to 20 s for a moment without calls, and some room.
        Want::Back | Want::Resume => (PATIENCE * LONGEST).as_secs() + 60,
        Want::Leave => 40,
        _ => 5,
    });
    socket.set_read_timeout(Some(limit)).ok()?;
    let mut to = socket;
    let said = link::ask(want, &mut BufReader::new(socket), &mut to);
    Some(said).filter(|said| !said.as_ref().is_err_and(|why| why == GONE))
}

/// Stops all copies: by their notes, which a running one hears of, and by asking this one's process. Needs neither the socket
/// nor a turn. A process that can't be asked or doesn't answer is ended, and the next one finds the note.
fn stop() -> Said {
    let (note, others) = place::notes(&place::folder()?, &place::id()?);
    // Each of them, also after one that couldn't be told.
    let told = others.iter().filter(|note| place::write(note).is_err()).count() == 0;
    let noted = place::write(&note);
    if let Some(said) = socket::connect()?.and_then(|socket| ask(Want::Stop, &socket)) {
        return said;
    }
    if socket::serves() {
        agent::end()?;
    }
    noted.map_err(|e| {
        format!("nothing runs any more, but the next start won't know that you stopped it: {e}")
    })?;
    let told = told.then(|| "stopped".to_owned());
    told.ok_or_else(|| "stopped, but another copy of thirdhand on this computer couldn't be told".to_owned())
}

fn quit() -> Said {
    if let Some(said) = socket::connect()?.and_then(|socket| ask(Want::Quit, &socket)) {
        // It says so before it has. Until then it takes connections, and answers none.
        return said.and_then(|said| agent::ended(7).map(|()| said));
    }
    if !socket::serves() {
        return Ok("it wasn't running".to_owned());
    }
    agent::end().map(|()| "ended".to_owned())
}
