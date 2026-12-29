//! The form, the person's app in front of it, and nobody to answer a question.

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::Arc;
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::{Call, Engine, Limits};
use hands::contract::Stage;
use hands::{Hands, Moment};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{OpenThread, ResumeThread, SuspendThread, THREAD_SUSPEND_RESUME};
use windows_hands::Windows;

use crate::person::{self, in_front};

pub(crate) struct Form {
    pub(crate) hands: Windows,
    pub(crate) book: PathBuf,
    pub(crate) apps: Vec<Child>,
}

impl Stage for Form {
    fn hands(&self) -> &dyn Hands {
        &self.hands
    }
    fn told(&self) -> Vec<String> {
        std::fs::read_to_string(&self.book).unwrap_or_default().lines().map(str::to_owned).collect()
    }
    fn front(&self) -> Option<u64> {
        in_front()
    }
}

impl Drop for Form {
    fn drop(&mut self) {
        for app in &mut self.apps {
            let _ = app.kill().and_then(|()| app.wait());
        }
    }
}

pub(crate) fn wait(hands: &Windows, what: &str, done: impl Fn() -> bool) {
    let end: Moment = hands.now() + Duration::from_secs(10);
    while !done() {
        // Asked only at the end: some of what is waited for is there for a few milliseconds.
        let why = || format!("a {} in front, {:?}", person::what_is_in_front(), hands.person());
        assert!(hands.now() < end, "{what}: {}, apps {:?}", why(), hands.apps());
        std::thread::yield_now();
    }
}

pub(crate) fn open(folder: &Path, n: usize, shows: &str) -> Form {
    let book = folder.join(format!("{n}.txt"));
    let copy = |name: &str| {
        let to = folder.join(name);
        if !to.exists() {
            std::fs::copy(env!("CARGO_BIN_EXE_contract-form"), &to).unwrap();
        }
        to
    };
    person::put_away();
    let mut form = Form { hands: Windows::new(), book, apps: Vec::new() };
    form.apps.push(Command::new(copy("Contract.exe")).arg(&form.book).arg(shows).spawn().unwrap());
    wait(&form.hands, "the form", || form.hands.find("Contract").is_some_and(|a| a.running));
    // Its window is there before it looks at messages, and a first read can find it silent (once, on ARM).
    wait(&form.hands, "its first answer", || person::answers(person::shown(form.apps[0].id().into())));
    let theirs =
        Command::new(copy("Someone.exe")).arg(folder.join("someone.txt")).arg("front").spawn().unwrap();
    let pid = u64::from(theirs.id());
    form.apps.push(theirs);
    // It asks for the front once, and is refused if the test before did a step just now: nobody touches
    // anything here, so Windows lets no app come forward for a moment.
    wait(&form.hands, "the app in front", || {
        if in_front() != Some(pid)
            && let Some(window) = person::if_shown(pid)
        {
            person::switch_to(window);
        }
        form.hands.person().front.app == Some(pid)
    });
    form
}

#[allow(dead_code)]
pub(crate) fn pass(form: &Form, ms: u64) {
    let end = form.hands.now() + Duration::from_millis(ms);
    while form.hands.now() < end {
        std::thread::yield_now();
    }
}

/// Nothing is heard of the person until this is done. What they do meanwhile is heard after it.
#[allow(dead_code)]
pub(crate) fn unheard<T>(hands: &Windows, does: impl FnOnce() -> T) -> T {
    // SAFETY: a thread of this program, and it goes on whatever happens in between.
    unsafe {
        let ears = OpenThread(THREAD_SUSPEND_RESUME, false, person::ears()).unwrap();
        // It can be holding what others need just then. So they are asked first, and it goes on once more if they get no answer.
        while !std::thread::scope(|s| {
            assert!(SuspendThread(ears) != u32::MAX, "it can't be held");
            let asks = s.spawn(|| hands.person());
            let end = hands.now() + Duration::from_millis(200);
            while !asks.is_finished() && hands.now() < end {
                std::thread::yield_now();
            }
            asks.is_finished() || ResumeThread(ears) == u32::MAX
        }) {}
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(does));
        assert!(ResumeThread(ears) != u32::MAX, "it can't go on");
        CloseHandle(ears).unwrap();
        done.unwrap()
    }
}

pub(crate) struct Nobody;
impl Ask for Nobody {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        Said::Nobody
    }
}

/// A new folder for the files of one test.
#[allow(dead_code)]
pub(crate) fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("thirdhand-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// The engine, and a caller who may do everything without being asked.
pub(crate) fn at_full() -> (Engine, Call<'static>) {
    // One agent from its first step to its last, as over a connection.
    let agent = Some(engine::rules::Whose::Connection(1));
    let caller = engine::rules::Caller { agent, ..engine::rules::Caller::at(engine::rules::Level::Full) };
    let call = Call { caller, person: &Nobody, cancelled: &|| false };
    (Engine::new(Arc::new(Windows::new()), Limits::default()), call)
}

/// Another thirdhand that works in the form. Ends it, also when a test fails: it would go on working in the
/// apps of the next.
pub(crate) struct Works(Child);

/// The test program has to have a `works_until_it_is_ended`.
#[allow(dead_code)]
pub(crate) fn at_work() -> Works {
    let me = std::env::current_exe().unwrap();
    let args = ["--ignored", "--exact", "works_until_it_is_ended"];
    Works(Command::new(me).args(args).env("WORKS", "1").spawn().unwrap())
}

impl Drop for Works {
    fn drop(&mut self) {
        let _ = self.0.kill().and_then(|()| self.0.wait());
    }
}
