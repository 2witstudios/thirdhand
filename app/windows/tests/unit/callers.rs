use std::path::Path;
use std::sync::atomic::AtomicUsize;

use super::*;

const HERE: &str = r"D:\a\AppData\Local\PurePoint\pu-engine.exe";
const SINCE: [u16; 3] = [0, 23, 0];
const NUMBER: u32 = 7;

fn wanted(since: Option<[u16; 3]>) -> Wanted {
    Wanted { program: HERE.into(), pipe: String::new(), since }
}

/// What is thought of a program that has all of it, but for what is said here.
struct Seen {
    file: Option<&'static str>,
    version: Option<[u16; 3]>,
    serves: Result<Option<u32>, Unclear>,
}

const RIGHT: Seen = Seen { file: Some(HERE), version: Some(SINCE), serves: Ok(Some(NUMBER)) };

fn judge(seen: &Seen, since: Option<[u16; 3]>) -> Judged {
    wanted(since).weigh(NUMBER, &|| seen.file.map(PathBuf::from), &|| seen.version, &|| seen.serves)
}

#[test]
fn the_installed_purepoint_that_serves_the_person_is_believed() {
    assert_eq!(judge(&RIGHT, Some(SINCE)), Judged::Yes);
    assert_eq!(judge(&Seen { version: Some([1, 0, 0]), ..RIGHT }, Some(SINCE)), Judged::Yes);
}

#[test]
fn a_program_that_lies_elsewhere_is_a_stranger() {
    for file in [
        None,
        Some("pu-engine.exe"),
        Some(r"D:\a\.pu\bin\pu-engine.exe"),
        Some(r"D:\a\AppData\Local\PurePoint\pu.exe"),
        Some(r"D:\a\AppData\Local\PurePoint\pu-engine.exe\pu-engine.exe"),
    ] {
        assert_eq!(judge(&Seen { file, ..RIGHT }, Some(SINCE)), Judged::Stranger, "{file:?}");
    }
}

#[test]
fn another_one_than_the_person_s_own_isn_t_believed() {
    assert_eq!(judge(&Seen { serves: Ok(Some(8)), ..RIGHT }, Some(SINCE)), Judged::No(ELSEWHERE.into()));
    // Whether there is one can't be told, or there is none just now.
    for serves in [Err(Unclear), Ok(None)] {
        assert_eq!(judge(&Seen { serves, ..RIGHT }, Some(SINCE)), Judged::Unclear);
    }
}

#[test]
fn one_that_is_too_old_hears_which_isn_t() {
    for version in [None, Some([0, 22, 9]), Some([0, 0, 24])] {
        let Judged::No(why) = judge(&Seen { version, ..RIGHT }, Some(SINCE)) else { panic!("{version:?}") };
        assert!(why.contains("PurePoint 0.23.0 can"), "{why}");
    }
    // As long as none is named, none is believed.
    assert!(matches!(judge(&RIGHT, None), Judged::No(_)));
}

#[test]
fn one_that_was_updated_hears_that_it_has_to_start_again() {
    let old = r"D:\a\AppData\Local\PurePoint\pu-engine.exe.old-1";
    assert_eq!(judge(&Seen { file: Some(old), ..RIGHT }, Some(SINCE)), Judged::No(OLD.into()));
    // The same while it is looked at: what was read of the file is then another's.
    let looks = AtomicUsize::new(0);
    let file = || Some(if looks.fetch_add(1, Ordering::SeqCst) == 0 { HERE } else { old }.into());
    let judged = wanted(Some(SINCE)).weigh(NUMBER, &file, &|| Some(SINCE), &|| Ok(Some(NUMBER)));
    assert_eq!(judged, Judged::Unclear);
}

/// Nothing that names an account is written down here, so this only holds its form.
#[test]
fn the_person_s_own_is_known_by_their_account() {
    let here = Wanted::here().unwrap();
    assert!(here.program.is_absolute() && here.program.ends_with(r"PurePoint\pu-engine.exe"));
    let hash = here.pipe.strip_prefix(r"\\.\pipe\purepoint-").and_then(|rest| rest.strip_suffix("-daemon"));
    assert!(hash.is_some_and(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit())));
}

/// Callers whose PurePoint is this very process, and what the person presses.
fn callers(name: &str, asks: impl Fn(&dyn Fn() -> bool) -> Pressed + Send + Sync + 'static) -> Callers {
    let name = kept_as(name);
    assert!(kept::forget(&name));
    again(&name, asks)
}

fn kept_as(name: &str) -> String {
    format!("test-callers-{name}-{}", std::process::id())
}

fn again(name: &str, asks: impl Fn(&dyn Fn() -> bool) -> Pressed + Send + Sync + 'static) -> Callers {
    let wanted = Wanted { program: std::env::current_exe().unwrap(), ..wanted(Some(SINCE)) };
    Callers::new(Some(wanted), name, Box::new(asks))
}

/// Joins as one that was judged like this.
fn joins(callers: &Callers, n: u8, judged: Judged) -> Peer {
    let pipe = Pipe::to_itself().unwrap();
    let client = Client::of(&pipe).unwrap();
    let end = End { client, judged: Mutex::new(judged), asked: AtomicBool::new(false) };
    lock(&callers.0.ends).push(([n; 32], Arc::new(end)));
    Peer { process: None, token: Some([n; 32]) }
}

fn speaks(callers: &Callers, peer: &Peer) -> bool {
    let known = callers.is(peer, "PurePoint");
    // The two always come together.
    assert_eq!(known.speaks_for_person, known.caller.layers.is_empty());
    known.speaks_for_person
}

fn waits(callers: &Callers, peer: &Peer) -> bool {
    callers.waits(peer, &|_| {}, &|| false)
}

#[test]
fn without_the_person_s_yes_even_the_right_one_doesn_t_speak() {
    let count = Arc::new(AtomicUsize::new(0));
    let asked = Arc::clone(&count);
    let callers = callers("no", move |_| {
        asked.fetch_add(1, Ordering::SeqCst);
        Pressed::Dont
    });
    let peer = joins(&callers, 1, Judged::Yes);
    assert!(!speaks(&callers, &peer) && callers.why(&peer) == NOT_YET);
    assert!(!waits(&callers, &peer) && !speaks(&callers, &peer));
    // A no holds until thirdhand ends, for the next connection too.
    assert!(!waits(&callers, &peer) && !waits(&callers, &joins(&callers, 2, Judged::Yes)));
    assert_eq!((count.load(Ordering::SeqCst), callers.leave()), (1, Some(Leave::No)));
    assert_eq!(callers.why(&peer), NO);
}

#[test]
fn only_the_right_one_is_asked_about() {
    let callers = callers("wrong", |_| unreachable!("somebody is asked"));
    for (n, judged) in [(1, Judged::Stranger), (2, Judged::No("why".into()))] {
        let peer = joins(&callers, n, judged);
        assert!(!waits(&callers, &peer));
    }
    assert!(!waits(&callers, &Peer { process: Some(std::process::id()), token: None }));
    // The yes is for nobody else either.
    callers.give();
    for (n, judged) in [(3, Judged::Stranger), (4, Judged::No("why".into()))] {
        let peer = joins(&callers, n, judged);
        assert!(!speaks(&callers, &peer));
    }
    assert!(!speaks(&callers, &Peer::default()));
    assert!(kept::forget(&callers.0.kept));
}

#[test]
fn a_yes_is_kept_for_that_program_alone() {
    let first = callers("yes", |_| Pressed::Allow);
    let peer = joins(&first, 1, Judged::Yes);
    let told = AtomicUsize::new(0);
    let tells = |most| {
        assert_eq!(most, PATIENCE);
        told.fetch_add(1, Ordering::SeqCst);
    };
    assert!(first.waits(&peer, &tells, &|| false) && speaks(&first, &peer));
    assert_eq!(told.load(Ordering::SeqCst), 1);
    // After thirdhand has started again.
    let next = again(&first.0.kept, |_| unreachable!("they are asked again"));
    assert!(speaks(&next, &joins(&next, 1, Judged::Yes)));
    let other = Wanted { program: HERE.into(), ..wanted(Some(SINCE)) };
    let other = Callers::new(Some(other), &first.0.kept, Box::new(|_| Pressed::Dont));
    assert!(!speaks(&other, &joins(&other, 1, Judged::Yes)));
    assert!(kept::forget(&first.0.kept));
}

#[test]
fn no_answer_is_no_no_and_asks_once_for_each_connection() {
    let count = Arc::new(AtomicUsize::new(0));
    let asked = Arc::clone(&count);
    let callers = callers("nobody", move |_| {
        asked.fetch_add(1, Ordering::SeqCst);
        Pressed::Nothing
    });
    let (one, two) = (joins(&callers, 1, Judged::Yes), joins(&callers, 2, Judged::Yes));
    assert!(!waits(&callers, &one) && !waits(&callers, &one) && !waits(&callers, &two));
    assert_eq!((count.load(Ordering::SeqCst), callers.leave()), (2, Some(Leave::Unasked)));
}

#[test]
fn all_that_come_meanwhile_wait_for_one_answer() {
    let (ask, press) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)));
    let (asked, pressed) = (Arc::clone(&ask), Arc::clone(&press));
    let callers = callers("many", move |over| {
        asked.fetch_add(1, Ordering::SeqCst);
        while !pressed.load(Ordering::SeqCst) && !over() {
            std::thread::park_timeout(Duration::from_millis(1));
        }
        Pressed::Allow
    });
    let peers = [1, 2, 3].map(|n| joins(&callers, n, Judged::Yes));
    let told = AtomicUsize::new(0);
    let tells = |_| {
        told.fetch_add(1, Ordering::SeqCst);
    };
    std::thread::scope(|scope| {
        let all = peers.map(|peer| {
            let (callers, tells) = (&callers, &tells);
            scope.spawn(move || callers.waits(&peer, tells, &|| false))
        });
        while told.load(Ordering::SeqCst) < 3 {
            std::thread::yield_now();
        }
        // One whose call has ended doesn't wait on.
        assert!(!callers.waits(&joins(&callers, 4, Judged::Yes), &|_| {}, &|| true));
        press.store(true, Ordering::SeqCst);
        assert!(all.map(|one| one.join().unwrap()).iter().all(|yes| *yes));
    });
    assert_eq!(ask.load(Ordering::SeqCst), 1);
    assert!(kept::forget(&callers.0.kept));
}

/// Whoever isn't PurePoint hears nothing of it.
#[test]
fn a_stranger_hears_only_that_it_is_one() {
    let callers = callers("stranger", |_| Pressed::Dont);
    let stranger = Strangers.why(&Peer::default());
    assert_eq!(callers.why(&Peer::default()), stranger);
    assert_eq!(callers.why(&joins(&callers, 1, Judged::Stranger)), stranger);
    assert_eq!(callers.why(&joins(&callers, 2, Judged::No(OLD.into()))), OLD);
}

#[test]
fn who_has_gone_is_forgotten() {
    let callers = callers("gone", |_| Pressed::Dont);
    let pipe = Pipe::to_itself().unwrap();
    let (one, two) = (callers.joins(&pipe).unwrap(), callers.joins(&pipe).unwrap());
    assert_ne!(one.token, two.token, "each connection is looked at by itself");
    drop(one);
    assert_eq!(lock(&callers.0.ends).len(), 1);
    drop(two);
    assert!(lock(&callers.0.ends).is_empty() && Path::new(HERE).is_absolute());
}
