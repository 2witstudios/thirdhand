//! The process that stays.

use std::sync::Arc;

use engine::guard::{Question, Said};
use engine::{Engine, Limits};
use mac_app::ends::{Ear, News};
use mac_app::{place, socket};
use mac_hands::question::{Pressed, confirm};
use mac_hands::{Mac, front};
use objc2::MainThreadMarker;
use server::{Host, PATIENCE, Peer, Served, Strangers, Window};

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
        match confirm(&server::heading(question), &server::words(question), longer, PATIENCE, over) {
            Pressed::Once => Said::Once,
            Pressed::Longer => Said::Job,
            Pressed::Dont => Said::No,
            Pressed::Nothing => Said::Nothing,
            Pressed::Unseen => Said::Nobody,
        }
    }

    fn resume(&self, over: &dyn Fn() -> bool) -> bool {
        let words = "You stopped it. Allow only if it was you who asked for this just now.";
        let heading = "Let agents use this Mac's apps again?";
        !self.refuse_all && confirm(heading, words, None, PATIENCE, over) == Pressed::Once
    }
}

pub(crate) fn serve(refuse_all: bool) -> Result<String, String> {
    let main = MainThreadMarker::new().ok_or("this has to be the main thread")?;
    let folder = place::folder()?;
    let taken = socket::take()?;
    // Before the host looks at the note, so that a stop in between is heard.
    let ear = Ear::on(&folder)?;
    front::watch(main);
    let hands = Arc::new(Mac::default());
    let engine = Engine::new(Arc::clone(&hands) as _, Limits::default());
    let host = Host::new(engine, Box::new(Screen { refuse_all }), Box::new(Strangers), place::note(&folder));
    let host = Arc::new(host);
    let serves = (Arc::clone(&host), Arc::clone(&hands));
    std::thread::spawn(move || {
        for to in taken.listener.incoming().flatten() {
            let (host, hands) = (Arc::clone(&serves.0), Arc::clone(&serves.1));
            std::thread::spawn(move || {
                let Ok(from) = to.try_clone() else { return };
                if host.serve(from, to, Peer::default()) == Served::Quit {
                    end(&hands);
                }
            });
        }
    });
    std::thread::spawn(move || {
        loop {
            match ear.next() {
                News::End => end(&hands),
                News::Folder => {
                    if place::note(&folder).try_exists().unwrap_or(true) && !host.is_stopped() {
                        host.stop();
                    }
                }
            }
        }
    });
    front::turn(main)
}

/// Leaves everything as the person had it.
fn end(hands: &Mac) -> ! {
    front::give_back();
    hands.rest();
    std::process::exit(0)
}
