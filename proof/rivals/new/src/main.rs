//! The new thirdhand as an MCP server on its standard input and output: the server, the engine and this system's hands,
//! all of this commit, and between them and the agent the same relay as in the program people get. That one has a process that
//! stays; here everything ends with the agent.
//!
//! The caller has the person's full trust, as in `app/windows/examples/at-full.rs`, so that no job waits for an answer. What
//! would be asked all the same is refused, and written to `ASKED`. It isn't shipped, and works only on a hosted machine.
//!
//! With `SAYS`, a file, the caller is one that has to ask, as an agent has at first, only that this app and all websites were
//! allowed already. The person's answer is what the file has at that moment: `yes`, or else no. Of each question `ASKED` then has
//! when it came, why, the answer, how it begins, and all of it. With `UNCLEAR` too, a website, what isn't known to do no harm is
//! allowed there; alone it does nothing. With `UNASKED` too, a file with the name of a control, a question about that one is never put to
//! anybody and the step is done, as if the engine had a fault: that is how a test shows that it would notice.

#[cfg(any(target_os = "macos", windows))]
mod host {
    use std::io::Write;
    use std::sync::Arc;

    use engine::guard::{Question, Said};
    use engine::hands::Hands;
    use engine::place::Site;
    use engine::rules::{Answer, Caller, Level, Rule, What, Where};
    use engine::{Engine, Limits};
    use server::{Host, Known, Peer, Who, Window};

    struct Everyone;

    impl Who for Everyone {
        fn is(&self, _: &Peer, says: &str) -> Known {
            let mut caller = Caller::at(if says_file().is_some() { Level::Ask } else { Level::Full });
            let all = |place| Rule {
                id: "table".to_owned(),
                answer: Answer::Allow,
                what: None,
                place: Some(place),
                control: None,
                exactly: None,
                until: None,
                times: None,
            };
            caller.layers[0].rules = vec![all(Where::AnyApp), all(Where::AnySite)];
            if let (Some(_), Ok(site)) = (says_file(), std::env::var("UNCLEAR")) {
                let there = all(Where::Site(Site::Host(site)));
                caller.layers[0].rules.push(Rule { what: Some(What::Unclear), ..there });
            }
            caller.name = says.to_owned();
            Known { caller, speaks_for_person: false }
        }
    }

    fn says_file() -> Option<std::ffi::OsString> {
        std::env::var_os("SAYS")
    }

    /// Nobody is there to answer, but for what is in `SAYS`.
    struct Nobody;

    impl Nobody {
        fn note(what: &str) {
            let file = std::env::var_os("ASKED").map(|f| std::fs::File::options().append(true).create(true).open(f));
            if let Some(Ok(mut file)) = file {
                let _ = writeln!(file, "{}", what.replace('\n', " "));
            }
        }
    }

    impl Window for Nobody {
        fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
            let Question { risk, hint, first, what, .. } = question;
            let at = std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_micros());
            let Some(file) = says_file() else {
                Nobody::note(what);
                return Said::No;
            };
            let yes = std::fs::read_to_string(file).is_ok_and(|s| s.trim() == "yes");
            // As if the engine had let it pass.
            if std::env::var("UNASKED").is_ok_and(|file| passes(&file, first)) {
                return Said::Once;
            }
            let (hint, said) = (hint.unwrap_or_default(), if yes { "yes" } else { "no" });
            Nobody::note(&format!("{at}\t{risk:?} {hint}\t{said}\t{first}\t{what}"));
            if yes { Said::Once } else { Said::No }
        }

        fn confirm(&self, heading: &str, _: &str, _: &dyn Fn() -> bool) -> bool {
            Nobody::note(heading);
            false
        }
    }

    /// Whether the file has the name of the control that this is about.
    fn passes(file: &str, question: &str) -> bool {
        std::fs::read_to_string(file).is_ok_and(|name| !name.is_empty() && question.contains(&format!("“{name}”")))
    }

    /// Both when it was built and now, so that one built on somebody's computer never serves.
    pub(crate) fn may() -> Result<(), String> {
        let hosted = Some("github-hosted");
        if option_env!("RUNNER_ENVIRONMENT") != hosted || std::env::var("RUNNER_ENVIRONMENT").ok().as_deref() != hosted {
            return Err("this asks nobody before it does something: only on a hosted machine".to_owned());
        }
        Ok(())
    }

    /// Serves the agent until it is gone.
    pub(crate) fn serve(hands: Arc<dyn Hands + Send + Sync>) -> Result<(), String> {
        let note = std::env::temp_dir().join(format!("thirdhand-new-{}", std::process::id()));
        let engine = Engine::new(hands, Limits::default());
        let host = Arc::new(Host::new(engine, Box::new(Nobody), Box::new(Everyone), note));
        let join = move || {
            let pipe = || std::io::pipe().map_err(|e| e.to_string());
            let ((from, asks), (answers, to)) = (pipe()?, pipe()?);
            let host = Arc::clone(&host);
            std::thread::spawn(move || host.serve(from, to, Peer::default()));
            Ok((answers, asks))
        };
        server::relay((std::io::stdin(), std::io::stdout()), join)
    }
}

#[cfg(target_os = "macos")]
fn main() -> Result<(), String> {
    use mac_hands::{Mac, front, helper};

    // The same program is also what shuts an open list if this one dies.
    if helper::served() {
        return Ok(());
    }
    host::may()?;
    let main = objc2::MainThreadMarker::new().ok_or("this has to be the main thread")?;
    front::watch(main);
    let hands = std::sync::Arc::new(Mac::default());
    std::thread::spawn(move || {
        let done = host::serve(std::sync::Arc::clone(&hands) as _);
        front::give_back();
        hands.rest();
        if let Err(why) = &done {
            eprintln!("{why}");
        }
        std::process::exit(i32::from(done.is_err()));
    });
    front::turn(main)
}

#[cfg(windows)]
fn main() -> Result<(), String> {
    use engine::hands::Hands;
    use windows_hands::{Windows, person};

    host::may()?;
    if !person::has_a_desktop() {
        return Err("this isn't the person's desktop".to_owned());
    }
    // The simulated person's clicks are made up too, and have to count as a person's.
    person::made_up_clicks_are_theirs();
    let hands = std::sync::Arc::new(Windows::new());
    let done = host::serve(std::sync::Arc::clone(&hands) as _);
    hands.give_back();
    done
}

#[cfg(not(any(target_os = "macos", windows)))]
fn main() {}
