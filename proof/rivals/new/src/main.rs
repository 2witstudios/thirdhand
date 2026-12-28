//! The new thirdhand as an MCP server on its standard input and output: the server, the engine and the Mac's hands of
//! this commit, and between them and the agent the same relay as in the program people get. That one has a process that
//! stays; here everything ends with the agent.
//!
//! The caller has the person's full trust, as in `app/windows/examples/at-full.rs`, so that no job waits for an answer. What
//! would be asked all the same is refused, and written to `ASKED`. It isn't shipped, and works only on a hosted machine.

#[cfg(target_os = "macos")]
mod mac {
    use std::io::Write;
    use std::os::unix::net::UnixStream;
    use std::sync::Arc;

    use engine::guard::{Question, Said};
    use engine::rules::{Answer, Caller, Level, Rule, Where};
    use engine::{Engine, Limits};
    use mac_hands::{Mac, front, helper};
    use objc2::MainThreadMarker;
    use server::{Host, Known, Peer, Who, Window};

    struct Everyone;

    impl Who for Everyone {
        fn is(&self, _: &Peer, says: &str) -> Known {
            let mut caller = Caller::at(Level::Full);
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
            caller.name = says.to_owned();
            Known { caller, speaks_for_person: false }
        }
    }

    /// Nobody is there to answer.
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
            Nobody::note(&question.what);
            Said::No
        }

        fn confirm(&self, heading: &str, _: &str, _: &dyn Fn() -> bool) -> bool {
            Nobody::note(heading);
            false
        }
    }

    pub(crate) fn main() -> Result<(), String> {
        // The same program is also what shuts an open list if this one dies.
        if helper::served() {
            return Ok(());
        }
        // Both when it was built and now, so that one built on somebody's Mac never serves.
        let hosted = Some("github-hosted");
        if option_env!("RUNNER_ENVIRONMENT") != hosted || std::env::var("RUNNER_ENVIRONMENT").ok().as_deref() != hosted {
            return Err("this asks nobody before it does something: only on a hosted machine".to_owned());
        }
        let main = MainThreadMarker::new().ok_or("this has to be the main thread")?;
        front::watch(main);
        let hands = Arc::new(Mac::default());
        let note = std::env::temp_dir().join(format!("thirdhand-new-{}", std::process::id()));
        let engine = Engine::new(Arc::clone(&hands) as _, Limits::default());
        let host = Arc::new(Host::new(engine, Box::new(Nobody), Box::new(Everyone), note));
        let join = move || {
            let pair = || -> std::io::Result<_> {
                let (ours, theirs) = UnixStream::pair()?;
                Ok((ours.try_clone()?, ours, theirs.try_clone()?, theirs))
            };
            let (from, to, asks, out) = pair().map_err(|e| e.to_string())?;
            let host = Arc::clone(&host);
            std::thread::spawn(move || host.serve(from, to, Peer::default()));
            Ok((asks, out))
        };
        std::thread::spawn(move || {
            let done = server::relay((std::io::stdin(), std::io::stdout()), join);
            front::give_back();
            hands.rest();
            if let Err(why) = &done {
                eprintln!("{why}");
            }
            std::process::exit(i32::from(done.is_err()));
        });
        front::turn(main)
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    if let Err(why) = mac::main() {
        eprintln!("{why}");
        std::process::exit(1);
    }
}
