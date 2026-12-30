//! The same program for a caller who has the person's full trust, for the test suites: they are about
//! what the hands do, and not about what the guard asks. With `--asks` the caller may use every app and
//! website, and is asked about the rest: that shows whether a step is asked about, and not only the app it is
//! in. With `--chat` the caller is one that speaks for the person, as PurePoint does: it says itself which rules hold
//! and answers the questions. What is too long for its chat is asked at the computer, and refused there; with `--answers` and a
//! file, a "yes" in that file is the answer to the next one. It isn't shipped, and works only on a hosted test machine.

#[cfg(windows)]
use engine::rules::{Answer, Caller, Level, Rule, Where};

#[cfg(windows)]
#[path = "../src/settings.rs"]
mod settings;
#[cfg(windows)]
#[path = "../src/stays.rs"]
mod stays;

#[cfg(windows)]
struct Everyone {
    asks: bool,
    chat: bool,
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
        // Nothing is allowed beforehand, as with a caller nobody knows yet.
        if std::env::var_os("TRIAL_ASK").is_some() {
            caller.layers[0].rules.clear();
        }
        if let Ok(host) = std::env::var("TRIAL_NEVER") {
            let site = Where::Site(engine::place::Site::Host(host));
            caller.layers[0].rules.push(Rule { answer: Answer::Never, id: "never".to_owned(), ..all(site) });
        }
        caller.name = says.to_owned();
        server::Known { caller, speaks_for_person: self.chat }
    }
}

/// In place of the question window, which only a real hand can press. The file holds the answer to the next question, and
/// after it what was asked, so that one yes is for one question.
#[cfg(windows)]
struct Paper(std::path::PathBuf);

#[cfg(windows)]
impl server::Window for Paper {
    fn ask(&self, question: &engine::guard::Question, _: &dyn Fn() -> bool) -> engine::guard::Said {
        let yes = std::fs::read_to_string(&self.0).is_ok_and(|answer| answer == "yes");
        let asked = format!("{}\n{}", server::heading(question), server::words(question, false));
        // A person who says yes to everything: `once`, or `closes` for as long as it can be. To a page in another it is always a yes for
        // once, or a no with `TRIAL_PART=no`. What they were asked is added to the paper.
        if let Ok(how) = std::env::var("TRIAL_ASK") {
            use std::io::Write;
            let book = std::fs::OpenOptions::new().create(true).append(true).open(&self.0);
            let line = format!("{}\n", asked.replace('\n', " / "));
            if !book.is_ok_and(|mut book| book.write_all(line.as_bytes()).is_ok()) {
                return engine::guard::Said::No;
            }
            let part = asked.contains("Open and use every part of ")
                || asked.lines().any(|l| l.starts_with("Open and use ") && l.contains(" in "));
            return match std::env::var("TRIAL_PART") {
                Ok(no) if part && no == "no" => engine::guard::Said::No,
                _ if how == "closes" && !part && question.for_job.is_some() => engine::guard::Said::Job,
                _ => engine::guard::Said::Once,
            };
        }
        // Nobody could tell later what a yes was given to.
        if std::fs::write(&self.0, asked).is_ok() && yes {
            engine::guard::Said::Once
        } else {
            engine::guard::Said::No
        }
    }

    fn confirm(&self, _: &str, _: &str, _: &dyn Fn() -> bool) -> bool {
        false
    }
}

/// `stays::serve`, with that paper.
#[cfg(windows)]
fn serve(paper: Paper, who: Everyone) -> Result<String, String> {
    use std::sync::Arc;
    use windows_hands::{Windows, person, pipe};
    let engine = engine::Engine::new(Arc::new(Windows::new()), engine::Limits::default());
    let note = std::env::temp_dir().join("thirdhand-stopped-in-tests");
    let host = Arc::new(server::Host::new(engine, Box::new(paper), Box::new(who), note));
    let serves = Arc::clone(&host);
    std::thread::spawn(move || {
        let taken = pipe::listen(|pipe| {
            let host = Arc::clone(&serves);
            std::thread::spawn(move || {
                let peer = server::Peer { process: pipe.client(), token: None };
                if host.serve(pipe.clone(), pipe, peer) == server::Served::Quit {
                    person::end();
                }
            });
        });
        drop(taken);
        person::end();
    });
    person::stop_key(|| {
        let _ = host.stop();
    });
    Err("Windows ended its messages".to_owned())
}

/// Writes down when the front begins to be held and when that ends, in milliseconds since 1970.
#[cfg(windows)]
fn holds(book: &str) {
    use std::io::Write;
    let Ok(mut file) = std::fs::File::create(book) else { return };
    let mut held = false;
    loop {
        if windows_hands::person::the_front_is_held() != held {
            held = !held;
            let at = std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_millis());
            // In one piece: the suite may read it at any moment.
            let line = format!("{at} {}\n", if held { "held" } else { "free" });
            let _ = file.write_all(line.as_bytes());
        }
        std::thread::park_timeout(std::time::Duration::from_millis(1));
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
                if let Some(book) = std::env::args().skip_while(|a| a != "--held").nth(1) {
                    std::thread::spawn(move || holds(&book));
                }
                let who = Everyone { asks: said("--asks"), chat: said("--chat") };
                match std::env::args().skip_while(|a| a != "--answers").nth(1) {
                    Some(file) => serve(Paper(file.into()), who),
                    None => stays::serve(true, Box::new(who)),
                }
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
