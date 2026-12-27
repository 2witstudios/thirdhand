//! `asc <name> <log file> [port] [milliseconds everything comes late]` serves the practice copy on this computer.

use std::fs::File;
use std::time::Duration;

use asc::api::Fake;
use asc::server::{listen, serve};
use asc::site::Site;

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |at: usize, usual: u16| args.get(at).map_or(Ok(usual), |n| n.parse());
    let (Some(name), Some(log), Ok(port), Ok(late)) =
        (args.first(), args.get(1), number(2, 0), number(3, 700))
    else {
        eprintln!("asc <name> <log file> [port, or 0 for any] [milliseconds everything comes late]");
        std::process::exit(2);
    };
    let listener = listen(port)?;
    println!("ready http://{}/apps", listener.local_addr()?);
    let site = Site::new(Fake::new(), Some(File::create(log)?)).named(name);
    serve(&site, listener, Duration::from_millis(late.into()));
    Ok(())
}
