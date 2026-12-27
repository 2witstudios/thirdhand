//! The short-lived ones: each asks the process that stays for one thing.

use std::io::BufReader;

use mac_app::socket;
use server::link::{self, Want};

type Said = Result<String, String>;

/// Does what was asked for on the command line. Nothing if there is no such thing.
pub(crate) fn ask(args: &[&str]) -> Option<Said> {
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
    let there = if want == Want::Quit { socket::connect()? } else { Some(socket::join()?) };
    let Some(mut to) = there else { return Ok("it wasn't running".to_owned()) };
    let from = to.try_clone().map_err(|e| e.to_string())?;
    link::ask(want, &mut BufReader::new(from), &mut to)
}
