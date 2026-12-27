//! The short-lived ones: each asks the process that stays for one thing.

use std::io::BufReader;

use mac_app::socket;
use server::link::{self, Want};

type Said = Result<String, String>;

/// Does what was asked for on the command line. Nothing if there is no such thing.
pub(crate) fn ask(want: &str) -> Option<Said> {
    Want::named(want).map(wants)
}

fn wants(want: Want) -> Said {
    let there = if want == Want::Quit { socket::connect()? } else { Some(socket::join()?) };
    let Some(mut to) = there else { return Ok("it wasn't running".to_owned()) };
    let from = to.try_clone().map_err(|e| e.to_string())?;
    if want == Want::Mcp {
        return link::relay((std::io::stdin(), std::io::stdout()), (from, to)).map(|()| String::new());
    }
    link::ask(want, &mut BufReader::new(from), &mut to)
}
