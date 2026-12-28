//! A second process of the same program. While a list is open it has the person's keyboard, so if we end in the
//! middle, killed or not, this one shuts it. It is told of each list before that
//! opens, and learns of our end when nothing more can come.

use std::io::{BufRead, BufReader, Write, stdin, stdout};
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};

use engine::hands::{LONGEST_CALL, Moment};

use crate::ax::El;
use crate::popups::shut::Shut;
use crate::windows::{Menus, Open};
use crate::{clock, ears, lock, quirks};

const ASKED: &str = "--shut-what-is-open";

struct Helper {
    child: Child,
    to: ChildStdin,
    /// One for each line it has read.
    knows: Receiver<()>,
}

static HELPER: Mutex<Option<Helper>> = Mutex::new(None);

fn start() -> Option<Helper> {
    let mut child = Command::new(std::env::current_exe().ok()?)
        .arg(ASKED)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        // launchd ends what is left of a program's group along with it, and this has to outlive us.
        .process_group(0)
        .spawn()
        .ok()?;
    let (to, from) = (child.stdin.take()?, child.stdout.take()?);
    let (tell, knows) = channel();
    std::thread::spawn(move || {
        for _ in BufReader::new(from).lines().map_while(Result::ok) {
            if tell.send(()).is_err() {
                break;
            }
        }
    });
    Some(Helper { child, to, knows })
}

/// Sees that it is running.
pub(crate) fn ready() -> bool {
    let mut helper = lock(&HELPER);
    let runs = helper.as_mut().is_some_and(|h| matches!(h.child.try_wait(), Ok(None)));
    if !runs {
        *helper = start();
    }
    helper.is_some()
}

/// Tells it that this app is about to open a list. True once it knows.
pub(crate) fn about(menus: &Menus) -> bool {
    let all = std::iter::once(menus.pid.into()).chain(menus.before.iter().copied());
    tell(&all.map(|n: i64| n.to_string()).collect::<Vec<_>>().join(" "))
}

/// Tells it that nothing is open any more.
pub(crate) fn over() {
    tell("");
}

fn tell(line: &str) -> bool {
    let mut helper = lock(&HELPER);
    let Some(h) = helper.as_mut() else { return false };
    let told = writeln!(h.to, "{line}").is_ok() && h.knows.recv_timeout(quirks::HELPER).is_ok();
    if !told {
        // It didn't answer, so what it says later would be taken for the answer to something else.
        let _ = h.child.kill();
        let _ = h.child.wait();
        *helper = None;
    }
    told
}

/// Is that second process, if this one was started as it, and says so once its work is over. A program that uses
/// the Mac hands calls this before anything else, and ends if it says yes.
pub fn served() -> bool {
    if std::env::args().nth(1).as_deref() != Some(ASKED) {
        return false;
    }
    let mut open = String::new();
    for line in stdin().lines().map_while(Result::ok) {
        open = line;
        if writeln!(stdout(), "known").is_err() {
            break;
        }
    }
    let mut said = open.split(' ').filter_map(|n| n.parse::<i64>().ok());
    if let Some(pid) = said.next().and_then(|pid| i32::try_from(pid).ok()) {
        let (menus, until) = (Menus { pid, before: said.collect() }, clock::now() + LONGEST_CALL * 2);
        shut(&menus, until);
    }
    true
}

/// Shuts the list, also if it comes only now: it can have been asked for just before.
fn shut(menus: &Menus, until: Moment) {
    let (looks, mut shut, mut seen) = (clock::now() + quirks::HELPER_LOOKS, Shut::default(), false);
    while !clock::left(until).is_zero() {
        match menus.open() {
            Open::Yes => {
                seen = true;
                shut.tell(menus, Ok(menu(&El::app(menus.pid), 0, until).as_ref()), true, until);
            }
            Open::No if seen => break,
            _ if !seen && clock::left(looks).is_zero() => break,
            _ => {}
        }
        ears::next(until.min(clock::now() + quirks::WINDOW_SERVER));
    }
}

/// The first menu with something in it, outside the menu bar.
fn menu(el: &El, depth: usize, until: Moment) -> Option<El> {
    let inside = el.get("AXChildren", until).map(|c| c.elements()).unwrap_or_default();
    match el.get("AXRole", until).map(|r| r.text()).as_deref() {
        Ok("AXMenuBar") | Err(_) => None,
        Ok("AXMenu") if !inside.is_empty() => Some(el.clone()),
        Ok(_) if depth > 60 => None,
        Ok(_) => inside.iter().find_map(|c| menu(c, depth + 1, until)),
    }
}
