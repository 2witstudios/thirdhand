//! The process that stays, and how the short-lived ones find or start it.

use std::io::BufReader;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use engine::guard::{self, Question};
use engine::{Engine, Limits};
use server::link::{self, Want};
use server::{Crypto, Host, Peer, Served, Signs, Who, Window};
use windows_hands::question::{Pressed, ask as put, confirm};
use windows_hands::{Windows, icon, person, pipe, programs, signed};

use crate::callers::Callers;
use crate::settings;

type Said = Result<String, String>;

/// How long something is told, unless the person has read it before. Questions wait behind it.
const TOLD: Duration = Duration::from_secs(30);

/// The question window. With `refuse_all` nobody is asked, and the answer is no.
struct Screen {
    refuse_all: bool,
}

impl Window for Screen {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> guard::Said {
        Signs::ask(self, question, &server::words(question, false), over)
    }

    fn confirm(&self, heading: &str, words: &str, over: &dyn Fn() -> bool) -> bool {
        !self.refuse_all && confirm(heading, words, over) == Pressed::Allow
    }

    fn stop_key(&self, _at_work: bool) -> Option<&'static str> {
        person::lost_key()
    }

    fn signs(&self) -> Option<&dyn Signs> {
        // Who refuses everything asks no phone either.
        (!self.refuse_all).then_some(self)
    }
}

impl Crypto for Screen {
    fn random(&self) -> Option<[u8; 32]> {
        signed::random()
    }

    fn hash(&self, of: &[u8]) -> Option<[u8; 32]> {
        signed::hash(of)
    }

    fn is_point(&self, key: &[u8; 65]) -> bool {
        signed::is_point(key)
    }

    fn signed(&self, key: &[u8; 65], hash: &[u8; 32], signature: &[u8; 64]) -> bool {
        signed::signed(key, hash, signature)
    }
}

impl Signs for Screen {
    fn computer(&self) -> String {
        person::computer()
    }

    fn locked(&self) -> bool {
        person::is_locked()
    }

    fn ask(&self, question: &Question, words: &str, over: &dyn Fn() -> bool) -> guard::Said {
        if self.refuse_all {
            return guard::Said::No;
        }
        match confirm(&server::heading(question), words, over) {
            Pressed::Allow => guard::Said::Once,
            Pressed::Dont => guard::Said::No,
            Pressed::Unseen => guard::Said::Nobody,
            Pressed::Nothing | Pressed::Choice(_) => guard::Said::Nothing,
        }
    }

    fn pick(
        &self,
        name: &str,
        n: usize,
        three: &[String; 3],
        over: &dyn Fn() -> bool,
    ) -> Option<Option<usize>> {
        let words = format!(
            "Press what stands on your phone as group {n} of 4. It calls itself “{name}”.\nOnce it is connected, \
             it can say yes for you: agents then do what it allows on this PC."
        );
        let [a, b, c] = three.each_ref().map(String::as_str);
        let all = [(a, 0), (b, 1), (c, 2)].map(|(group, at)| (group, Pressed::Choice(at)));
        let buttons = [&all[..], &[("None of these", Pressed::Dont)]].concat();
        match put("Is this your phone’s code?", &words, &buttons, true, over) {
            Pressed::Choice(at) => Some(Some(at)),
            Pressed::Dont => Some(None),
            _ => None,
        }
    }

    fn tell(&self, words: &str) {
        let (words, end) = (words.to_owned(), Instant::now() + TOLD);
        std::thread::spawn(move || {
            let over = || Instant::now() >= end;
            put("The phone wasn’t connected", &words, &[("OK", Pressed::Dont)], false, &over)
        });
    }
}

/// There while the person has stopped everything.
fn note() -> Result<PathBuf, String> {
    let home = std::env::home_dir().ok_or("this account has no folder of its own")?;
    Ok(home.join(".thirdhand").join("stopped"))
}

/// What agents are served by. With `refuse_all` nobody is asked.
pub(crate) fn host(refuse_all: bool, who: Box<dyn Who>) -> Result<Arc<Host>, String> {
    let engine = Engine::new(Arc::new(Windows::new()), Limits::default());
    Ok(Arc::new(Host::new(engine, Box::new(Screen { refuse_all }), who, note()?)))
}

/// Serves. With `callers` those who join are known to them, and the settings show what the person said of PurePoint.
pub(crate) fn serve(host: Arc<Host>, callers: Option<Callers>) -> Said {
    if !person::has_a_desktop() {
        return Err("this isn't the person's desktop; start `thirdhand serve` there".to_owned());
    }
    let (shows, theirs) = (Arc::clone(&host), callers.clone());
    // Before anybody can join. The icon has to go on hearing while they stand there.
    icon::show(move || {
        let (host, callers) = (Arc::clone(&shows), theirs.clone());
        std::thread::spawn(move || settings::show(&host, callers.as_ref()));
    });
    let serves = Arc::clone(&host);
    // Whoever comes by the former name is a stranger: PurePoint never does.
    let each = move |pipe: pipe::Pipe, formerly: bool| {
        person::begins();
        let host = Arc::clone(&serves);
        // Before anything else, while it is surely the one that joined.
        let joined = callers.as_ref().filter(|_| !formerly).and_then(|callers| callers.joins(&pipe));
        std::thread::spawn(move || {
            let token = joined.as_ref().map(|joined| joined.token);
            let peer = Peer { process: pipe.client(), token };
            if host.serve(pipe.clone(), pipe, peer) == Served::Quit {
                person::end();
            }
        });
    };
    let each = Arc::new(each);
    let also = Arc::clone(&each);
    std::thread::spawn(move || {
        // It comes back if another one already serves, and that one will do.
        if pipe::listen(|pipe| each(pipe, false)).is_err() && pipe::is_taken() {
            eprintln!("thirdhand: {TAKEN}");
        }
        person::end();
    });
    // Two that start at once would take the key from each other, and only one stays.
    pipe::OURS.wait();
    end_former();
    std::thread::spawn(move || {
        let (_keep, never) = std::sync::mpsc::channel::<()>();
        // It comes back if an older one still has the name, since that one didn't end in time. Then both are tried again.
        loop {
            let _ = pipe::listen_formerly(|pipe| also(pipe, true));
            let _ = never.recv_timeout(ENDS);
            end_former();
        }
    });
    person::stop_key(|| {
        // It says whether every other copy could be told, and here it knows of none: docs/updating.md.
        let _ = host.stop();
    });
    Err("Windows ended its messages".to_owned())
}

/// Said where nobody can serve.
const TAKEN: &str = "something else on this PC has the name of thirdhand's pipe, maybe another account, so thirdhand can't run";

/// How long an older version has to end what it is doing. It answers once that is over.
const ENDS: Duration = Duration::from_secs(20);

/// Ends an older version, which an agent may have started again while it was exchanged for this one.
fn end_former() {
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        if let Some(pipe) = pipe::connect_formerly() {
            let _ = link::ask(Want::Quit, &mut BufReader::new(pipe.clone()), &mut pipe.clone());
            // It answers before it has ended, and its end closes this.
            let _ = std::io::copy(&mut pipe.clone(), &mut std::io::sink());
        }
        let _ = tell.send(());
    });
    let _ = told.recv_timeout(ENDS);
}

/// Starts the process that stays, so that it outlives whoever asked for it.
fn start() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // PurePoint goes by the whole path of the one that stays.
    let exe = programs::resolved(&exe).unwrap_or(exe);
    // No window, a group of its own, and out of the caller's job where that is allowed: ending the job
    // would end it too. And in the ordinary way, also for a caller that is less urgent.
    let alone = 0x0800_0000 | 0x200 | 0x20;
    // Or whoever reads what we say would wait for the end of that one.
    pipe::keeps_its_own();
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
    Err(if pipe::is_taken() { TAKEN.to_owned() } else { "its background process didn't start".to_owned() })
}

/// Does what was asked for on the command line. Nothing if there is no such thing.
pub(crate) fn ask(want: &str) -> Option<Said> {
    if want == "settings" {
        let pressed = |pipe: pipe::Pipe| {
            pipe.server().is_some_and(icon::press).then(String::new).ok_or("it has no icon".to_owned())
        };
        return Some(join().and_then(pressed));
    }
    let want = Want::named(want)?;
    if want == Want::Quit {
        let (now, former) = (pipe::connect(), pipe::connect_formerly());
        // The same process has both names. An older version has only the former one.
        let same = |pipe: &pipe::Pipe| now.as_ref().is_some_and(|now| now.server() == pipe.server());
        let former = former.filter(|pipe| !same(pipe));
        let quit = |pipe: pipe::Pipe| link::ask(want, &mut BufReader::new(pipe.clone()), &mut pipe.clone());
        // Both are told, also if the first can't end.
        let said: Vec<_> = now.into_iter().chain(former).map(quit).collect();
        let said = said.into_iter().collect::<Result<Vec<_>, _>>();
        return Some(said.map(|all| all.into_iter().next().unwrap_or("it wasn't running".to_owned())));
    }
    if want == Want::Mcp {
        // Again whenever the process that stays has ended and the agent asks for something.
        let join = || join().map(|pipe| (pipe.clone(), pipe));
        return Some(server::relay((std::io::stdin(), std::io::stdout()), join).map(|()| String::new()));
    }
    let pipe = match join() {
        Ok(pipe) => pipe,
        Err(why) => return Some(Err(why)),
    };
    Some(link::ask(want, &mut BufReader::new(pipe.clone()), &mut pipe.clone()))
}
