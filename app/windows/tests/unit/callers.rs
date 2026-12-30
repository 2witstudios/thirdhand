use std::path::Path;
use std::sync::atomic::AtomicUsize;

use super::*;

const HERE: &str = r"D:\a\AppData\Local\PurePoint\pu-engine.exe";
const COPY: &str = r"D:\a\.pu\bin\pu-engine.exe";
const NUMBER: u32 = 7;
const FROM: Version = [0, 23, 0];

fn wanted() -> Wanted {
    Wanted { programs: vec![HERE.into(), COPY.into()], pipe: String::new(), since: Some(FROM) }
}

fn judge(file: Option<&str>, serves: Result<Option<u32>, Unclear>) -> Judged {
    wanted().weigh(NUMBER, false, &|| file.map(PathBuf::from), &|_| Some(FROM), &|| serves)
}

#[test]
fn the_purepoint_that_serves_the_person_is_believed() {
    for file in [HERE, COPY, &HERE.to_uppercase()] {
        assert_eq!(judge(Some(file), Ok(Some(NUMBER))), Judged::Yes, "{file}");
    }
}

/// Nor is its file read. PurePoint's pipe is opened only for one with its name.
#[test]
fn a_program_that_lies_elsewhere_is_a_stranger() {
    for file in [
        "pu-engine.exe",
        r"D:\b\.pu\bin\pu-engine.exe",
        r"D:\a\AppData\Local\PurePoint\pu.exe",
        r"D:\a\AppData\Local\PurePoint\pu-engine.exe\pu-engine.exe",
    ] {
        let judged =
            wanted().weigh(NUMBER, false, &|| Some(file.into()), &|_| unreachable!("{file}"), &|| {
                if file.ends_with("pu-engine.exe") { Ok(Some(8)) } else { unreachable!("{file}") }
            });
        assert_eq!(judged, Judged::Stranger, "{file}");
    }
}

/// It isn't believed for that. But whoever chose the folder hears why nothing comes in the chat.
#[test]
fn the_person_s_own_in_another_folder_hears_that() {
    let elsewhere = Some(r"E:\Programs\PurePoint\PU-Engine.exe");
    assert_eq!(judge(elsewhere, Ok(Some(NUMBER))), Judged::No(FOLDER));
    for serves in [Ok(Some(8)), Ok(None), Err(Unclear)] {
        assert_eq!(judge(elsewhere, serves), Judged::Stranger);
    }
    assert_eq!(judge(Some(r"E:\other.exe"), Ok(Some(NUMBER))), Judged::Stranger);
}

#[test]
fn another_one_than_the_person_s_own_isn_t_believed() {
    assert_eq!(judge(Some(HERE), Ok(Some(8))), Judged::No(ELSEWHERE));
    // Whether there is one can't be told, or there is none just now. Or it isn't told what runs there.
    assert_eq!(judge(Some(HERE), Err(Unclear)), Judged::Unclear(UNCLEAR));
    assert_eq!(judge(Some(HERE), Ok(None)), Judged::Unclear(NOWHERE));
    assert_eq!(judge(None, Ok(Some(NUMBER))), Judged::Unclear(UNCLEAR));
}

/// Its number may be another's by then. If only the clock was set back, it hears so.
#[test]
fn one_that_began_after_it_joined_isn_t_believed() {
    let later = |file: &str| {
        wanted().weigh(NUMBER, true, &|| Some(file.into()), &|_| Some(FROM), &|| Ok(Some(NUMBER)))
    };
    assert_eq!((later(HERE), later("other.exe")), (Judged::No(CLOCK), Judged::Stranger));
}

#[test]
fn one_that_was_updated_hears_that_it_has_to_start_again() {
    for old in [format!("{HERE}.old-1"), format!("{COPY}.old-20")] {
        assert_eq!(judge(Some(&old), Ok(Some(NUMBER))), Judged::No(OLD));
        // The same while it is looked at: the version is then the one of the new file in its place.
        let looks = AtomicUsize::new(0);
        let file = || Some(if looks.fetch_add(1, Ordering::SeqCst) == 0 { HERE } else { &old }.into());
        let judged = wanted().weigh(NUMBER, false, &file, &|_| Some(FROM), &|| Ok(Some(NUMBER)));
        assert_eq!(judged, Judged::Unclear(UNCLEAR));
    }
}

/// It is the version of the file that runs, and not of the other place.
#[test]
fn one_that_is_too_old_hears_which_isn_t() {
    let with = |here, since| {
        let version = |file: &Path| if file == Path::new(COPY) { here } else { Some(FROM) };
        Wanted { since, ..wanted() }
            .weigh(NUMBER, false, &|| Some(COPY.into()), &version, &|| Ok(Some(NUMBER)))
    };
    for old in [None, Some([0, 22, 9]), Some([0, 0, 24]), Some([0, 0, 0]), Some([0, 1, 0])] {
        assert_eq!(with(old, Some(FROM)), Judged::Older(FROM), "{old:?}");
    }
    for new in [FROM, [0, 23, 1], [1, 0, 0]] {
        assert_eq!(with(Some(new), Some(FROM)), Judged::Yes, "{new:?}");
    }
    // As long as none is named none is believed, and the one of a trial is never released.
    assert_eq!(with(Some([99, 0, 0]), None), Judged::No(NONE));
    assert!(SINCE.is_none_or(|since| since[0] == 0), "{SINCE:?}");
    let callers = callers("older", |_| unreachable!("somebody is asked"));
    let why = callers.why(&joins(&callers, 1, Judged::Older(FROM)));
    assert!(why.ends_with("PurePoint 0.23.0 can"), "{why}");
}

/// Nothing that names an account is written down here, so this only holds its form.
#[test]
fn the_person_s_own_is_known_by_their_account() {
    let here = Wanted::here().unwrap();
    assert!(here.programs.iter().all(|program| program.is_absolute()));
    let ends = |n: usize, with| here.programs[n].ends_with(with);
    assert!(ends(0, r"AppData\Local\PurePoint\pu-engine.exe") && ends(1, r".pu\bin\pu-engine.exe"));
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
    let wanted =
        Wanted { programs: vec![std::env::current_exe().unwrap()], pipe: String::new(), since: Some(FROM) };
    Callers::new(Some(wanted), name, Box::new(asks))
}

/// Joins as one that was judged like this.
fn joins(callers: &Callers, n: u8, judged: Judged) -> Peer {
    let pipe = Pipe::to_itself().unwrap();
    let client = Client::of(&pipe).unwrap();
    let end = End { client, pipe, judged: Mutex::new(judged), asked: AtomicBool::new(false) };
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
    for (n, judged) in [(1, Judged::Stranger), (2, Judged::No("why"))] {
        let peer = joins(&callers, n, judged);
        assert!(!waits(&callers, &peer));
    }
    assert!(!waits(&callers, &Peer { process: Some(std::process::id()), token: None }));
    // The yes is for nobody else either.
    callers.give();
    for (n, judged) in [(3, Judged::Stranger), (4, Judged::No("why"))] {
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
    let other = Callers::new(Some(wanted()), &first.0.kept, Box::new(|_| Pressed::Dont));
    assert!(!speaks(&other, &joins(&other, 1, Judged::Yes)));
    assert!(kept::forget(&first.0.kept));
}

#[test]
fn no_answer_is_no_no_and_asks_once_for_each_connection() {
    let count = Arc::new(AtomicUsize::new(0));
    let asked = Arc::clone(&count);
    let callers = callers("nobody", move |_| {
        asked.fetch_add(1, Ordering::SeqCst);
        // As if the time was up.
        std::thread::sleep(PATIENCE);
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

/// The agent's client gave up on its call. That says nothing of the person.
#[test]
fn a_call_that_ended_early_doesn_t_use_up_the_question() {
    let count = Arc::new(AtomicUsize::new(0));
    let asked = Arc::clone(&count);
    let callers = callers("early", move |_| match asked.fetch_add(1, Ordering::SeqCst) {
        0 => Pressed::Nothing,
        _ => Pressed::Allow,
    });
    let peer = joins(&callers, 1, Judged::Yes);
    assert!(!waits(&callers, &peer) && waits(&callers, &peer));
    assert!(kept::forget(&callers.0.kept));
}

/// Whoever isn't PurePoint hears nothing of it.
#[test]
fn a_stranger_hears_only_that_it_is_one() {
    let callers = callers("stranger", |_| Pressed::Dont);
    let stranger = Strangers.why(&Peer::default());
    assert_eq!(callers.why(&Peer::default()), stranger);
    assert_eq!(callers.why(&joins(&callers, 1, Judged::Stranger)), stranger);
    assert_eq!(callers.why(&joins(&callers, 2, Judged::No(OLD))), OLD);
}

/// What was thought of a connection is kept, but it is of the process that joined. That one can leave its end to another.
#[test]
fn a_yes_ends_with_the_process_that_it_was_for() {
    let callers = callers("ended", |_| Pressed::Allow);
    // It waits for a line.
    let mut other = std::process::Command::new("cmd")
        .args(["/d", "/c", "set /p x="])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let client = Client::numbered(other.id(), u64::MAX).unwrap();
    let end = End {
        client,
        pipe: Pipe::to_itself().unwrap(),
        judged: Mutex::new(Judged::Yes),
        asked: AtomicBool::new(false),
    };
    lock(&callers.0.ends).push(([1; 32], Arc::new(end)));
    let peer = Peer { process: None, token: Some([1; 32]) };
    callers.give();
    assert!(speaks(&callers, &peer));
    drop(other.stdin.take());
    other.wait().unwrap();
    assert!(!speaks(&callers, &peer) && !waits(&callers, &peer));
    assert_eq!(callers.why(&peer), Strangers.why(&peer));
    assert!(kept::forget(&callers.0.kept));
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
