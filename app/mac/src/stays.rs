//! The process that stays.

use std::collections::HashMap;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::channel;
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, Once, PoisonError};
use std::time::Duration;

use engine::guard::{Question, Said};
use engine::{Engine, Limits};
use mac_app::ends::{Ear, News};
use mac_app::{exchange, introduce, permission, place, socket};
use mac_hands::person::{STOP, StopKey, stop_key};
use mac_hands::question::{self, Pressed, confirm};
use mac_hands::{Allowed, Mac, allowed, front};
use objc2::MainThreadMarker;
use server::{Host, Peer, Served, Window};

use crate::callers::Callers;

/// The question window. With `refuse_all` nobody is asked, and the answer is no.
struct Screen {
    refuse_all: bool,
}

impl Window for Screen {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        if self.refuse_all {
            return Said::No;
        }
        let longer = server::longer(question).map(|(button, _)| button);
        match confirm(&server::heading(question), &server::words(question), longer, over) {
            Pressed::Once => Said::Once,
            Pressed::Longer => Said::Job,
            Pressed::Dont => Said::No,
            Pressed::Nothing => Said::Nothing,
            Pressed::Unseen => Said::Nobody,
        }
    }

    fn confirm(&self, heading: &str, words: &str, over: &dyn Fn() -> bool) -> bool {
        !self.refuse_all && confirm(heading, words, None, over) == Pressed::Once
    }

    fn reached(&self) -> bool {
        question::reached()
    }

    fn before(&self) -> Option<String> {
        exchange::before().ok().map(|before| before.version)
    }

    fn missing(&self) -> Option<&'static str> {
        static ASKED: Once = Once::new();
        if allowed() != Allowed::Nothing {
            return None;
        }
        // Only once, since an agent may try again and again.
        ASKED.call_once(permission::ask);
        Some(&NOT_ALLOWED)
    }
}

static NOT_ALLOWED: LazyLock<String> = LazyLock::new(|| {
    format!(
        "Third Hand doesn't have macOS's permission to use other apps, so nothing was done. Only the person can give \
         it: in System Settings, Privacy & Security, {}. Ask them to, and then try again.",
        permission::to_do()
    )
});

/// The agents that are connected. Each is served on a thread of its own.
#[derive(Default)]
struct Open {
    all: Mutex<All>,
    less: Condvar,
}

#[derive(Default)]
struct All {
    sockets: HashMap<u64, UnixStream>,
    ending: bool,
}

impl Open {
    fn all(&self) -> MutexGuard<'_, All> {
        self.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Hears nobody any more, and waits until all that was under way has ended and been answered.
    fn close(&self) {
        let mut all = self.all();
        all.ending = true;
        for socket in all.sockets.values() {
            let _ = socket.shutdown(Shutdown::Read);
        }
        drop(self.less.wait_timeout_while(all, LAST, |all| !all.sockets.is_empty()));
    }
}

/// How long the calls under way get to end when the process does. A step takes 1.5 s at most.
const LAST: Duration = Duration::from_secs(5);

struct Stays {
    host: Host,
    hands: Arc<Mac>,
    open: Open,
}

impl Stays {
    fn serve(&self, number: u64, socket: UnixStream) {
        let token = introduce::peer(&socket);
        let peer = Peer { process: token.as_ref().and_then(introduce::number), token };
        let (Ok(from), Ok(to)) = (socket.try_clone(), socket.try_clone()) else { return };
        let mut all = self.open.all();
        if all.ending {
            return;
        }
        all.sockets.insert(number, socket);
        drop(all);
        let served = self.host.serve(from, to, peer);
        self.open.all().sockets.remove(&number);
        self.open.less.notify_all();
        if served == Served::Quit {
            self.end();
        }
    }

    /// Leaves everything as the person had it. Not by Stop, which would hold after the next start too.
    fn end(&self) -> ! {
        self.open.close();
        front::give_back();
        self.hands.rest();
        std::process::exit(0)
    }
}

pub(crate) fn serve(refuse_all: bool) -> Result<String, String> {
    let main = MainThreadMarker::new().ok_or("this has to be the main thread")?;
    let (folder, id) = (place::folder()?, place::id()?);
    let (note, others) = place::notes(&folder, &id);
    let taken = socket::take()?;
    // Before the host looks at the note, so that a stop in between is heard.
    let ear = Ear::on(&folder)?;
    front::watch(main);
    let (press, pressed) = channel();
    let key = stop_key(main, move || {
        let _ = press.send(());
    });
    let hands = Arc::new(Mac::default());
    let engine = Engine::new(Arc::clone(&hands) as _, Limits::default());
    let who = Box::new(Callers::hear(&id));
    let host = Host::new(engine, Box::new(Screen { refuse_all }), who, note).stopping_also(others);
    let news = place::news(&folder, &id);
    let went_back = std::fs::remove_file(&news).is_ok().then(|| {
        let own = env!("CARGO_PKG_VERSION");
        format!("An update of thirdhand didn't start, so it went back to {own} by itself.")
    });
    let no_key = (key != StopKey::Works).then(|| {
        format!(
            "Tell the person: another program uses thirdhand's stop key, {STOP}, too, so the key may do nothing here. \
             `thirdhand stop` always works."
        )
    });
    let news: Vec<String> = went_back.into_iter().chain(no_key).collect();
    let host = if news.is_empty() { host } else { host.tell_once(news.join("\n\n")) };
    let stays = Arc::new(Stays { host, hands, open: Open::default() });
    let stops = Arc::clone(&stays);
    std::thread::spawn(move || {
        for () in pressed {
            // This one stops. That another copy couldn't be told has nobody to hear it here.
            let _ = stops.host.stop();
        }
    });
    let serves = Arc::clone(&stays);
    std::thread::spawn(move || {
        for (number, socket) in (0..).zip(taken.listener.incoming().flatten()) {
            let stays = Arc::clone(&serves);
            std::thread::spawn(move || stays.serve(number, socket));
        }
    });
    std::thread::spawn(move || {
        loop {
            match ear.next() {
                News::End => {
                    // It ends all the same: the system won't wait.
                    let _ = stays.host.keep_stop();
                    stays.end();
                }
                News::Folder => stays.host.look_at_note(),
            }
        }
    });
    front::turn(main)
}
