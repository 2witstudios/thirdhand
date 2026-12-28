//! A person at work, simulated. They type, click, drag, copy, paste and change windows while an agent works
//! behind them, and `witness` says what they lost and what was borrowed from them.
//!
//!   witness [--seed N] [--front MS] [--keyboard MS] [--opening KEYS] [--writer 1-5] [--all-keys]
//!
//! With `--writer` they type with the rhythm of people who write a text (`rhythm.rs`): 1 pauses least, 5 most. With `--all-keys` they often
//! press Return and Tab, copy and paste after the round too: keys that do more than a letter where they don't belong.
//!
//! It prints `ready` when the person has begun and `round` when they have done one of everything. Then they go on typing. Tell it on
//! stdin what the agent is doing, a line for each step. When stdin ends, after the round, it prints a report.
//! It exits with 1 if anything was lost, and 2 if it couldn't watch.
mod desk;
mod hands;
mod judge;
mod plan;
mod rhythm;
mod story;

use hands::Mouse;
use judge::Limits;
use plan::{Rng, Task, Typing};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, Command, ExitCode, Stdio},
    sync::{Arc, Mutex, MutexGuard, PoisonError, atomic::{AtomicBool, Ordering}},
    thread::{sleep, spawn},
    time::Duration,
};
use story::{Did, Got, NOBODY, Seen, Story, THE_NOTES, now};

type Error = Box<dyn std::error::Error>;
type Shared<T> = Arc<Mutex<T>>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
fn wait(ms: u64) {
    sleep(Duration::from_millis(ms));
}
/// For the test driver, which reads line by line.
fn tell(line: &str) {
    println!("{line}");
    std::io::stdout().flush().ok();
}

const NAMES: [&str; 2] = ["left", "right"];

/// One of the person's windows, from outside.
struct Window {
    process: Child,
    /// Where its inside begins on the screen, once it is there.
    inside: Shared<Option<(i32, i32)>>,
}

impl Window {
    fn open(desk: usize, story: &Shared<Story>) -> Result<Self, Error> {
        let mut process = Command::new(std::env::current_exe()?).args(["desk", NAMES[desk], &(60 + 360 * desk).to_string(), "90"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let inside = Shared::default();
        let (lines, seen, story) = (process.stdout.take().ok_or("no output")?, Arc::clone(&inside), Arc::clone(story));
        spawn(move || {
            for line in BufReader::new(lines).lines().map_while(Result::ok) {
                let Ok(m) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
                let at = m["at"].as_u64().unwrap_or_default();
                if let Some(what) = m["got"].as_str() {
                    lock(&story).got.push(Got { at, desk, what: what.into() });
                } else if let (Some(x), Some(y)) = (m["inside"][0].as_i64(), m["inside"][1].as_i64()) {
                    let now = Some((x as i32, y as i32));
                    let was = std::mem::replace(&mut *lock(&seen), now);
                    // The person never moves a window, so once they work, a move is someone else's.
                    let mut story = lock(&story);
                    if story.began > 0 && was != now {
                        story.got.push(Got { at, desk, what: format!("a move to {x},{y}") });
                    }
                }
            }
        });
        Ok(Self { process, inside })
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        self.process.kill().ok();
        self.process.wait().ok();
    }
}

struct Person {
    windows: [Window; 2],
    story: Shared<Story>,
    /// The window they are working in.
    desk: usize,
    pointer: (i32, i32),
    copies: [u32; 2],
    copied: String,
}

impl Person {
    fn did(&self, what: String) {
        lock(&self.story).did.push(Did { at: now(), desk: self.desk, what });
    }

    fn on_screen(&self, (x, y): (i32, i32)) -> (i32, i32) {
        let (left, top) = lock(&self.windows[self.desk].inside).unwrap_or_default();
        (left + x, top + y)
    }

    /// Moves the pointer there as a hand does, in a tenth of a second or so.
    fn go(&mut self, spot: (i32, i32), how: Mouse) {
        const PARTS: i32 = 10;
        let ((x, y), (a, b)) = (self.on_screen(spot), self.pointer);
        let from = now();
        lock(&self.story).moving.push((from, u64::MAX));
        for i in 1..=PARTS {
            hands::mouse(how, a + (x - a) * i / PARTS, b + (y - b) * i / PARTS);
            wait(12);
        }
        self.pointer = (x, y);
        if let Some(last) = lock(&self.story).moving.last_mut() {
            *last = (from, now());
        }
    }

    /// A hand comes to rest first. Windows may also deliver a move after a click that follows it at once.
    fn button(&mut self, what: Mouse, spot: (i32, i32)) {
        wait(30);
        self.did(format!("{} {},{}", if what == Mouse::Down { "down" } else { "up" }, spot.0, spot.1));
        hands::mouse(what, self.pointer.0, self.pointer.1);
    }

    fn click(&mut self, spot: (i32, i32)) {
        self.go(spot, Mouse::Move);
        self.button(Mouse::Down, spot);
        wait(45);
        self.button(Mouse::Up, spot);
    }

    fn act(&mut self, task: Task) {
        match task {
            Task::Type(keys) => {
                for (c, pause) in keys {
                    wait(pause);
                    self.did(format!("key {}", hands::called(c)));
                    hands::key(c, false);
                }
            }
            Task::Click(x, y) => self.click((x, y)),
            Task::Drag(from, to) => {
                self.go(from, Mouse::Move);
                self.button(Mouse::Down, from);
                wait(60);
                self.go(to, Mouse::Drag);
                self.button(Mouse::Up, to);
            }
            Task::Copy => {
                self.copies[self.desk] += 1;
                self.copied = format!("{} {}", NAMES[self.desk], self.copies[self.desk]);
                self.did(format!("copy {}", self.copied));
                hands::key('c', true);
            }
            Task::Paste => {
                self.did(format!("paste {}", self.copied));
                hands::key('v', true);
            }
            Task::Switch(x, y) => {
                self.desk = 1 - self.desk;
                self.go((x, y), Mouse::Move);
                lock(&self.story).switched.push((now(), self.desk));
                self.button(Mouse::Down, (x, y));
                wait(45);
                self.button(Mouse::Up, (x, y));
            }
        }
    }
}

/// Which of the person's windows lie where, front to back. Of the left app's two, the notes are the lower on the screen.
fn order(own: &[(u32, i32)], ours: [u32; 2]) -> Vec<usize> {
    let notes = own.iter().filter(|w| w.0 == ours[0]).map(|w| w.1).max();
    own.iter().map(|w| if w.0 == ours[1] { 1 } else if Some(w.1) == notes { THE_NOTES } else { 0 }).collect()
}

/// Notes each change of the front, the pointer, the clipboard and open menus, about every 5 ms.
fn watch(ours: [u32; 2], story: &Mutex<Story>, over: &AtomicBool) {
    hands::first_in_line();
    let (mut front, mut pointer, mut copies, mut menu) = (0, hands::pointer(), hands::clipboard_changes(), None);
    let (mut cover, mut lie) = (None, Vec::new());
    let mut last = now();
    while !over.load(Ordering::Relaxed) {
        let (before, mut seen) = (std::mem::replace(&mut last, now()), Vec::new());
        let f = hands::front();
        if f != front {
            front = f;
            seen.push(Seen::Front(ours.iter().position(|p| *p == f).ok_or_else(|| if f == 0 { NOBODY.into() } else { hands::name(f) })));
        }
        let p = hands::pointer();
        if p != pointer {
            pointer = p;
            seen.push(Seen::Pointer(p.0, p.1));
        }
        let c = hands::clipboard_changes();
        if c != copies {
            copies = c;
            seen.push(Seen::Clipboard);
        }
        let all = hands::windows(ours);
        if all.menu != menu {
            menu.clone_from(&all.menu);
            seen.push(Seen::Menu(all.menu));
        }
        if all.cover != cover {
            cover.clone_from(&all.cover);
            seen.push(Seen::Cover(all.cover));
        }
        let own = order(&all.own, ours);
        if own != lie {
            lie.clone_from(&own);
            seen.push(Seen::Order(own));
        }
        let at = now();
        let mut story = lock(story);
        story.seen.extend(seen.into_iter().map(|s| (at, s)));
        // A machine this busy may hold the watcher up. Its round is some 10 ms otherwise.
        if at - before > 20_000 {
            story.blind.push((before, at));
        }
        drop(story);
        wait(5);
    }
}

fn work(seed: u64, mut typing: Typing, all_keys: bool, limits: Limits) -> Result<bool, Error> {
    let story = Shared::<Story>::default();
    let windows = [Window::open(0, &story)?, Window::open(1, &story)?];
    let ours = [windows[0].process.id(), windows[1].process.id()];
    let mut tries = 0;
    while windows.iter().any(|w| lock(&w.inside).is_none()) {
        tries += 1;
        if tries > 200 {
            return Err("its windows didn't open".into());
        }
        wait(50);
    }
    wait(500);
    for w in &windows {
        writeln!(w.process.stdin.as_ref().ok_or("no input")?, "on top")?;
    }
    wait(300);

    let mut person = Person { windows, story: Arc::clone(&story), desk: 0, pointer: hands::pointer(), copies: [0; 2], copied: String::new() };
    // The right one first, so that it ends up between the left app's two.
    for desk in [1, 0] {
        person.desk = desk;
        person.click((30, 30));
        wait(700);
    }
    if hands::front() != ours[0] {
        let (there, got) = (hands::front(), &lock(&story).got);
        let there = if there == ours[1] { "its right one".to_owned() } else { hands::name(there) };
        return Err(format!("a click didn't bring its left window to the front; {there} is there. They were told {got:?}, and the system {} it send events", if hands::may_send() { "lets" } else { "doesn't let" }).into());
    }
    if !lock(&story).got.iter().any(|g| g.what == "up 30,30") {
        let (s, lying) = (lock(&story), hands::windows(ours));
        let may = if hands::may_send() { "lets" } else { "doesn't let" };
        return Err(format!("its click didn't arrive. It did {:?} and was told {:?}. The pointer is at {:?}, {:?} lies over its windows, and the system {may} it send events", s.did, s.got, hands::pointer(), lying.cover).into());
    }
    // What an agent drew on the screen can stay a while after it is done, and belongs to the round before.
    let mut all = hands::windows(ours);
    for _ in 0..200 {
        if all.cover.is_none() {
            break;
        }
        wait(50);
        all = hands::windows(ours);
    }
    if let Some(by) = all.cover {
        return Err(format!("{by} lies over one of its windows, and has for ten seconds").into());
    }
    if order(&all.own, ours) != [0, 1, THE_NOTES] {
        return Err(format!("its windows lie in the order {:?}", order(&all.own, ours)).into());
    }
    {
        let mut s = lock(&story);
        *s = Story { began: now(), switched: vec![(0, 0)], seen: vec![(now(), Seen::Front(Ok(0)))], ..Story::default() };
    }
    let (over, told) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let watcher = { let (story, over) = (Arc::clone(&story), Arc::clone(&over)); spawn(move || watch(ours, &story, &over)) };
    {
        let (story, told) = (Arc::clone(&story), Arc::clone(&told));
        spawn(move || {
            for line in std::io::stdin().lines().map_while(Result::ok) {
                lock(&story).steps.push((now(), line));
            }
            told.store(true, Ordering::Relaxed);
        });
    }
    tell("ready");
    let mut rng = Rng::new(seed);
    for (task, think) in plan::round(&mut rng, &mut typing) {
        person.act(task);
        wait(think);
    }
    tell("round");
    while !told.load(Ordering::Relaxed) {
        let (task, think) = if all_keys { typing.any(&mut rng) } else { typing.some(&mut rng) };
        person.act(task);
        wait(think);
    }
    // What is still on its way.
    wait(700);
    lock(&story).ended = now();
    over.store(true, Ordering::Relaxed);
    watcher.join().map_err(|_| "the watcher broke")?;
    let report = judge::judge(&lock(&story), limits);
    tell(&serde_json::to_string(&report)?);
    Ok(report["ok"] == true)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |flag: &str, or| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(or);
    let done = match args.first().map(String::as_str) {
        Some("desk") if args.len() == 4 => desk::run(&args[1], args[2].parse().unwrap_or(0), args[3].parse().unwrap_or(0)).map(|()| true),
        // Nobody may be at this computer.
        _ if std::env::var("RUNNER_ENVIRONMENT").as_deref() != Ok("github-hosted") && !args.iter().any(|a| a == "--nobody-here") => {
            Err("this types and clicks. Run it on a hosted machine, through a workflow, or with --nobody-here".into())
        }
        _ if number("--writer", 0) > 5 => Err("there are five kinds of writer".into()),
        _ => work(number("--seed", now()), number("--writer", 0).checked_sub(1).map_or(Typing::Phrases, |kind| Typing::Writer(kind as usize, 0)), args.iter().any(|a| a == "--all-keys"), Limits { front: number("--front", 0), keyboard: number("--keyboard", 0), opening: number("--opening", 0) as usize }),
    };
    match done {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("witness: {e}");
            ExitCode::from(2)
        }
    }
}
