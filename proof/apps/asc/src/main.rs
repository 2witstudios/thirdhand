//! `asc <port> <log file> [milliseconds everything comes late]` serves the practice copy on this computer.

use std::fs::File;
use std::time::Duration;

use asc::api::Fake;
use asc::server::{listen, serve};
use asc::site::Site;

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(Ok(port)), Some(log)) = (args.first().map(|p| p.parse()), args.get(1)) else {
        eprintln!("asc <port> <log file> [milliseconds everything comes late]");
        std::process::exit(2);
    };
    let late = args.get(2).and_then(|l| l.parse().ok()).unwrap_or(700);
    let listener = listen(port)?;
    println!("ready http://{}/apps", listener.local_addr()?);
    serve(&Site::new(Fake::new(), Some(File::create(log)?)), listener, Duration::from_millis(late));
    Ok(())
}
