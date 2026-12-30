//! The same program for `app/windows/suite/vouch.py`: whom it believes is decided by the shipped code, but it trusts
//! PurePoint from 0.23.0 on as long as `SINCE` names none, and what the person presses stands in a file. Nobody else is asked, and the
//! answer is no. Only with a file called `window` there are its questions shown. It isn't shipped, and works only on a hosted test machine.

#[cfg(windows)]
#[allow(dead_code)]
#[path = "../src/callers.rs"]
mod callers;
#[cfg(windows)]
#[path = "../src/settings.rs"]
mod settings;
#[cfg(windows)]
#[path = "../src/stays.rs"]
mod stays;

/// Writes down that the person is asked, and waits for "yes" or "no" in that folder.
#[cfg(windows)]
fn asks(folder: &std::path::Path, over: &dyn Fn() -> bool) -> windows_hands::question::Pressed {
    use std::io::Write;
    use windows_hands::question::Pressed;
    let book = std::fs::File::options().create(true).append(true).open(folder.join("asked"));
    let _ = book.and_then(|mut book| writeln!(book, "{}", callers::HEADING));
    while !over() {
        match std::fs::read_to_string(folder.join("says")).as_deref() {
            Ok("yes") => return Pressed::Allow,
            Ok("no") => return Pressed::Dont,
            _ => std::thread::park_timeout(std::time::Duration::from_millis(20)),
        }
    }
    Pressed::Nothing
}

#[cfg(windows)]
fn serve(folder: std::path::PathBuf) -> Result<String, String> {
    use callers::{Callers, Wanted};
    let said = folder.clone();
    let wanted = Wanted::here().map(|here| Wanted { since: here.since.or(Some([0, 23, 0])), ..here });
    let callers = Callers::new(wanted, "test-vouching", Box::new(move |over| asks(&said, over)));
    let host = stays::host(!folder.join("window").exists(), Box::new(callers.clone()))?;
    if folder.join("never").exists() {
        host.never_ask(true)?;
    }
    let (theirs, its) = (callers.clone(), std::sync::Arc::clone(&host));
    // In the settings the person says yes once the first of these files is there, and takes it back with the second. Each goes
    // when that is done.
    std::thread::spawn(move || {
        loop {
            let [give, back] = ["give", "take-back"].map(|name| folder.join(name));
            if give.exists() {
                theirs.give();
                let _ = std::fs::remove_file(give);
            }
            if back.exists() {
                let _ = theirs.take_back(&its);
                let _ = std::fs::remove_file(back);
            }
            std::thread::park_timeout(std::time::Duration::from_millis(5));
        }
    });
    stays::serve(host, Some(callers))
}

fn main() {
    #[cfg(windows)]
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        let mut args = std::env::args().skip(1);
        let done = match (args.next().as_deref(), args.next()) {
            (Some("serve"), Some(folder)) => serve(folder.into()),
            (Some(want), _) => stays::ask(want).unwrap_or_else(|| Err("no such thing".to_owned())),
            _ => Err("no such thing".to_owned()),
        };
        match done {
            Ok(text) => print!("{text}"),
            Err(why) => {
                eprintln!("{why}");
                std::process::exit(1);
            }
        }
    }
}
