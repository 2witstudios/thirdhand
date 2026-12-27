//! The same program for a caller who has the person's full trust, for the test suites: they are about
//! what the hands do, and not about what the guard asks. With `--asks` the caller may use every app and
//! website, and is asked about the rest: that shows whether a step is asked about, and not only the app it is
//! in. It isn't shipped, and works only on a hosted test machine.

#[cfg(windows)]
use engine::rules::{Answer, Caller, Level, Rule, Where};

#[cfg(windows)]
#[path = "../src/stays.rs"]
mod stays;

#[cfg(windows)]
struct Everyone {
    asks: bool,
}

#[cfg(windows)]
impl server::Who for Everyone {
    fn is(&self, _: &server::Peer, says: &str) -> server::Known {
        let mut caller = Caller::at(if self.asks { Level::Ask } else { Level::Full });
        let all = |place| Rule {
            id: "tests".to_owned(),
            answer: Answer::Allow,
            what: None,
            place: Some(place),
            control: None,
            exactly: None,
            until: None,
            times: None,
        };
        caller.layers[0].rules = vec![all(Where::AnyApp), all(Where::AnySite)];
        caller.name = says.to_owned();
        server::Known { caller, speaks_for_person: false }
    }
}

fn main() {
    #[cfg(windows)]
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        let want = std::env::args().nth(1).unwrap_or_default();
        let done = match want.as_str() {
            "serve" => {
                let said = |what: &str| std::env::args().skip(2).any(|a| a == what);
                // One test wants made-up clicks treated as they are for everybody.
                if !said("--made-up-is-made-up") {
                    windows_hands::person::made_up_clicks_are_theirs();
                }
                let book = std::env::args().skip_while(|a| a != "--notes").nth(1);
                if let Some(book) = book {
                    windows_hands::person::clicks_are_noted(book.as_ref(), said("--loses-releases"));
                }
                stays::serve(true, Box::new(Everyone { asks: said("--asks") }))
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
