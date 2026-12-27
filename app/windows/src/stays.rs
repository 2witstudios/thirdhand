//! The process that stays, and how the short-lived ones find or start it.

use std::io::BufReader;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use engine::guard::{self, Question};
use engine::{Engine, Limits};
use server::link::{self, Want};
use server::{Host, Peer, Served, Who, Window};
use windows_hands::question::{Combination, Offer, Pressed, confirm};
use windows_hands::{Windows, person, pipe};

type Said = Result<String, String>;

/// The question window. With `refuse_all` nobody is asked, and the answer is no.
struct Screen {
    refuse_all: bool,
}

impl Window for Screen {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> guard::Said {
        if self.refuse_all {
            return guard::Said::No;
        }
        match confirm(
            &server::heading(question),
            &server::words(question),
            Offer::Once,
            chosen().as_ref(),
            over,
        ) {
            Pressed::Allow => guard::Said::Once,
            // Not offered: the engine has no answer for it yet.
            Pressed::UntilClosed => guard::Said::Nobody,
            Pressed::Dont => guard::Said::No,
            Pressed::Nothing => guard::Said::Nothing,
            Pressed::Unseen => guard::Said::Nobody,
        }
    }

    fn resume(&self, over: &dyn Fn() -> bool) -> bool {
        let words = "You stopped it. Allow only if it was you who asked for this just now.";
        let heading = "Let agents use this computer's apps again?";
        !self.refuse_all && confirm(heading, words, Offer::Allow, chosen().as_ref(), over) == Pressed::Allow
    }
}

/// A file of ours in the person's own folder.
pub(crate) fn kept(name: &str) -> Result<PathBuf, String> {
    let home = std::env::home_dir().ok_or("this account has no folder of its own")?;
    Ok(home.join(".thirdhand").join(name))
}

/// There while the person has stopped everything.
fn note() -> Result<PathBuf, String> {
    kept("stopped")
}

/// The keys the person chose to get to a question. Read each time, so that a new choice holds at once.
fn chosen() -> Option<Combination> {
    Combination::read(&std::fs::read_to_string(kept("question-keys").ok()?).ok()?)
}

pub(crate) fn serve(refuse_all: bool, who: Box<dyn Who>) -> Said {
    if !person::has_a_desktop() {
        return Err("this isn't the person's desktop; start `thirdhand serve` there".to_owned());
    }
    let engine = Engine::new(Arc::new(Windows::new()), Limits::default());
    let host = Host::new(engine, Box::new(Screen { refuse_all }), who, note()?);
    let host = Arc::new(host);
    let serves = Arc::clone(&host);
    std::thread::spawn(move || {
        let taken = pipe::listen(|pipe| {
            let host = Arc::clone(&serves);
            std::thread::spawn(move || {
                let peer = Peer { process: pipe.client() };
                if host.serve(pipe.clone(), pipe, peer) == Served::Quit {
                    person::end();
                }
            });
        });
        // Another one already serves, and that one will do.
        drop(taken);
        person::end();
    });
    person::stop_key(|| host.stop());
    Err("Windows ended its messages".to_owned())
}

/// Starts the process that stays, so that it outlives whoever asked for it.
fn start() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // No window, a group of its own, and out of the caller's job where that is allowed: ending the job
    // would end it too.
    let alone = 0x0800_0000 | 0x200;
    let start = |flags| {
        Command::new(&exe)
            .arg("serve")
            .current_dir(std::env::temp_dir())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(flags)
            .spawn()
    };
    start(alone | 0x0100_0000).or_else(|_| start(alone)).map(drop).map_err(|e| e.to_string())
}

fn join() -> Result<pipe::Pipe, String> {
    if let Some(pipe) = pipe::connect() {
        return Ok(pipe);
    }
    start()?;
    let (_keep, never) = std::sync::mpsc::channel::<()>();
    for _ in 0..200 {
        // Nothing says that a pipe is there.
        let _ = never.recv_timeout(Duration::from_millis(25));
        if let Some(pipe) = pipe::connect() {
            return Ok(pipe);
        }
    }
    Err("its background process didn't start".to_owned())
}

/// Does what was asked for on the command line. Nothing if there is no such thing.
pub(crate) fn ask(want: &str) -> Option<Said> {
    let want = Want::named(want)?;
    if want == Want::Quit {
        let Some(pipe) = pipe::connect() else { return Some(Ok("it wasn't running".to_owned())) };
        return Some(link::ask(want, &mut BufReader::new(pipe.clone()), &mut pipe.clone()));
    }
    let pipe = match join() {
        Ok(pipe) => pipe,
        Err(why) => return Some(Err(why)),
    };
    if want == Want::Mcp {
        let done = link::relay((std::io::stdin(), std::io::stdout()), (pipe.clone(), pipe));
        return Some(done.map(|()| String::new()));
    }
    Some(link::ask(want, &mut BufReader::new(pipe.clone()), &mut pipe.clone()))
}
