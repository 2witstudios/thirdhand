//! The same program for a caller who has the person's full trust, for the test suites: they are about
//! what the hands do, and not about what the guard asks. It isn't shipped, and works only on a hosted
//! test machine.

#[cfg(windows)]
#[path = "../src/stays.rs"]
mod stays;

#[cfg(windows)]
struct Everyone;

#[cfg(windows)]
impl server::Who for Everyone {
    fn is(&self, _: &server::Peer, says: &str) -> server::Known {
        let full = engine::rules::Caller::at(engine::rules::Level::Full);
        let caller = engine::rules::Caller { name: says.to_owned(), ..full };
        server::Known { caller, speaks_for_person: false }
    }
}

fn main() {
    #[cfg(windows)]
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        let want = std::env::args().nth(1).unwrap_or_default();
        let done = match want.as_str() {
            "serve" => {
                // One test wants made-up clicks treated as they are for everybody.
                if std::env::args().nth(2).as_deref() != Some("--made-up-is-made-up") {
                    windows_hands::person::made_up_clicks_are_theirs();
                }
                stays::serve(true, Box::new(Everyone))
            }
            want => stays::ask(want).unwrap_or_else(|| Err("no such thing".to_owned())),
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
