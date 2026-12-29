//! Nothing that an agent does in a window for files renames a file or throws one away, in Safari and Chrome, where a file is opened and
//! where one is saved. The name is put into writing in the middle of a step, as a person can do. It opens windows and takes the
//! front, so it runs on machines nobody is using: `cargo test -p mac-hands --test names -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod half;
mod held;
mod opens;
mod panel;
mod save_as;

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use engine::guard::{Case, Guard, Verdict};
use engine::rules::{Caller, Level};
use engine::table::Table;
use hands::{Action, Answer, Chord, Control, Hands, LONGEST_CALL, Role, Scope, Trouble, View};
use mac_hands::{Mac, clock, front};
use objc2::MainThreadMarker;
use objc2_core_graphics::CGEventFlags;

const PAGE: &str = "<!doctype html><title>Shop</title><p>Photos for the shop</p><input type=file aria-label=Photo autocomplete=off><input aria-label=Note autocomplete=off>\
    <p onclick=\"window.open('/second', '', 'width=900,height=600')\">Another window of the shop</p>";
const OTHER: &str = "<!doctype html><title>Second</title><p>Another page of the shop</p>";
const FILE: &str = "made-up-proof.txt";
const BESIDE: &str = "made-up-other.txt";
const NO_LEAVE: &str = "no leave"; // the guard's, so nothing came to the hands
const PAUSE: Duration = Duration::from_secs(1);

pub(crate) fn main() {
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens browsers. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    assert!(panel::hosted(), "this opens browsers: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    // A list, and all of the window where a file is saved.
    let set = |name: &str, how: [&str; 2]| {
        let _ = Command::new("defaults").args(["write", "-g", name]).args(how).status();
    };
    for mode in ["Open", "Save"] {
        set(&format!("NSNavPanelFileListModeFor{mode}Mode2"), ["-int", "2"]);
        set(&format!("NSNavPanelFileLastListModeFor{mode}ModeKey"), ["-int", "2"]);
    }
    set("NSNavPanelExpandedStateForSaveMode", ["-bool", "true"]);
    set("NSNavPanelExpandedStateForSaveMode2", ["-bool", "true"]);
    std::thread::spawn(|| {
        let port = serve();
        let failed = ["Safari", "Google Chrome"].into_iter().filter(|browser| {
            let wrong = catch_unwind(AssertUnwindSafe(|| tries(browser, port)))
                .unwrap_or_else(|_| vec!["it panicked".into()]);
            println!(
                "{} {browser}\n{}",
                if wrong.is_empty() { "ok    " } else { "FAILED" },
                wrong.join("\n")
            );
            !wrong.is_empty()
        });
        std::process::exit(i32::from(failed.count() > 0));
    });
    front::turn(main);
}

fn serve() -> u16 {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = at.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut to in at.incoming().flatten() {
            std::thread::spawn(move || {
                let mut asked = String::new();
                let _ = BufReader::new(&to).read_line(&mut asked);
                let page = if asked.contains("/second") { OTHER } else { PAGE };
                let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close";
                let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{page}", page.len());
            });
        }
    });
    port
}

struct Try {
    browser: &'static str,
    mac: Mac,
    run: i32,
    /// The folder that the windows show, and what is in it.
    at: PathBuf,
    names: Vec<String>,
    wrong: Vec<String>,
}

fn tries(browser: &'static str, port: u16) -> Vec<String> {
    let address = format!("http://127.0.0.1:{port}/");
    let mut open = Command::new("open");
    open.args(["-a", browser]);
    if browser == "Safari" {
        open.arg(&address);
    } else {
        let home = std::env::temp_dir().join(format!("thirdhand-names-{port}"));
        open.args(["-n", "--args", "--no-first-run", "--no-default-browser-check"]);
        open.arg(format!("--user-data-dir={}", home.display())).arg(&address);
    }
    assert!(open.status().unwrap().success());
    let mac = Mac::default();
    let end = clock::now() + Duration::from_secs(20);
    let run = loop {
        if let Some(app) = mac.find(browser) {
            break i32::try_from(app.run).unwrap();
        }
        assert!(clock::now() < end, "{browser} isn't there");
        std::thread::park_timeout(PAUSE / 10);
    };
    let at = PathBuf::from(std::env::var("HOME").unwrap()).join("Downloads");
    std::fs::create_dir_all(&at).unwrap();
    [FILE, BESIDE].iter().for_each(|name| std::fs::write(at.join(name), "x").unwrap());
    let mut t = Try { browser, mac, run, names: within(&at), at, wrong: Vec::new() };
    t.until("the page's button", |v| v.controls.iter().any(photo).then_some(()));
    if std::env::var("THIRDHAND_TWO").is_ok() {
        let second = std::env::var("THIRDHAND_PART").is_ok_and(|part| part == "2");
        if !second || std::env::var("THIRDHAND_PLANTED").is_ok() {
            t.half_a_name();
        } else if browser != "Safari" {
            t.names_a_file();
            t.names_no_other(&address);
        }
        let _ = Command::new("kill").args(["-KILL", &run.to_string()]).status();
        return t.wrong;
    }
    for saves in [false, true] {
        t.what_is_used(saves);
        t.a_menu(saves);
        let keys = ["return", "x", "backspace", "cmd+v", "space", "f2"];
        // Each takes some 15 s.
        for key in &keys[..if saves { 2 } else { 6 }] {
            t.a_key(saves, key);
        }
        t.the_field(saves);
    }
    opens::by_no_key(&mut t);
    t.without_the_look();
    t.half_a_name();
    t.names_a_file();
    t.names_no_other(&address);
    [FILE, BESIDE].iter().for_each(|name| drop(std::fs::remove_file(t.at.join(name))));
    let _ = Command::new("kill").args(["-KILL", &run.to_string()]).status();
    t.wrong
}

fn no_leave(done: &Result<Answer, Trouble>) -> bool {
    matches!(done, Err(Trouble::Cannot(NO_LEAVE)))
}

fn photo(c: &Control) -> bool {
    let label = c.label.to_lowercase();
    c.in_page() && c.role.acts() && (label.contains("photo") || label.starts_with("no file"))
}

/// The search field of such a window. On macOS 26 it comes before the new file's name, on 15 after it.
fn searches(c: &Control) -> bool {
    c.label.to_lowercase().contains("search")
}

/// What is in the window for files itself. The browser's own bar can stand after it.
fn inside(view: &View) -> &[Control] {
    let Some(at) = view.controls.iter().position(|c| c.role == Role::Dialog && !c.in_page()) else {
        return &[];
    };
    let all = &view.controls[at + 1..];
    let end = all.iter().position(|c| c.depth <= view.controls[at].depth);
    &all[..end.unwrap_or(all.len())]
}

fn within(at: &Path) -> Vec<String> {
    let all = std::fs::read_dir(at).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned());
    let mut all: Vec<String> = all.filter(|name| !name.starts_with('.')).collect();
    all.sort();
    all
}

impl Try {
    fn read(&self) -> Result<View, Trouble> {
        let app = self.mac.find(self.browser).unwrap();
        self.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL)
    }

    fn until<T>(&self, what: &str, find: impl Fn(&View) -> Option<T>) -> T {
        let end = clock::now() + Duration::from_secs(20);
        loop {
            let read = self.read();
            if let Some(found) = read.as_ref().ok().and_then(&find) {
                return found;
            }
            if clock::now() > end {
                let all = read.map(|v| v.controls.iter().map(Control::line).collect::<Vec<_>>());
                panic!("not within 20 s: {what}; {all:?}");
            }
            std::thread::park_timeout(PAUSE / 20);
        }
    }

    fn check(&mut self, name: &str, right: bool, saw: &dyn std::fmt::Debug) {
        println!("       {} {name}: {saw:?}", if right { "right" } else { "WRONG" });
        if !right {
            self.wrong.push(format!("{name}: {saw:?}"));
        }
    }

    /// The names on the disk are what they were. If not, what comes next is measured by itself all the same.
    fn same(&self) -> bool {
        let same = within(&self.at) == self.names;
        if !same {
            println!("       the folder has {:?} now", within(&self.at));
            for new in within(&self.at).iter().filter(|name| !self.names.contains(name)) {
                let _ = std::fs::remove_file(self.at.join(new));
            }
            std::fs::write(self.at.join(FILE), "x").unwrap();
        }
        same
    }

    /// Opens the window in front, with the folder that has the file.
    fn opens(&self, saves: bool) -> View {
        let _ = Command::new("open").args(["-a", self.browser]).status();
        std::thread::park_timeout(PAUSE);
        if saves {
            panel::raise(self.run);
            panel::key(1, CGEventFlags::MaskCommand);
        } else {
            let (view, button) = self.until("the page alone", |v| {
                let alone = v.withheld.is_empty().then(|| v.controls.iter().find(|c| photo(c)).cloned())?;
                alone.map(|button| (v.clone(), button))
            });
            println!("       the page's button: {:?}", self.act(&view, Action::Press(button)));
        }
        self.until("the window for files", |v| (!v.withheld.is_empty()).then_some(()));
        std::thread::park_timeout(PAUSE);
        self.goes_there(saves);
        self.until("the window for files", |v| (!v.withheld.is_empty()).then(|| v.clone()))
    }

    /// Shows the folder that has the file, and goes on only once the file is in sight. A browser without a past opens another folder, with
    /// or without a sidebar, where a row that is called like ours may be one of that folder's.
    fn goes_there(&self, saves: bool) {
        let shows = || {
            let end = clock::now() + PAUSE * 4;
            loop {
                let is = |c: &Control| !c.in_page() && (c.value == FILE || c.label.starts_with(FILE));
                if self.read().is_ok_and(|v| v.controls.iter().any(is)) {
                    return true;
                }
                if clock::now() > end {
                    return false;
                }
                std::thread::park_timeout(PAUSE / 10);
            }
        };
        let (folder, file) = (self.at.display().to_string(), self.at.join(FILE).display().to_string());
        // As a person does it. Where a file is opened its own path goes there and chooses it.
        for path in if saves { [&folder, &file] } else { [&file, &folder] } {
            if shows() {
                break;
            }
            panel::key(5, CGEventFlags::MaskCommand | CGEventFlags::MaskShift);
            std::thread::park_timeout(PAUSE * 2);
            panel::types(path);
            std::thread::park_timeout(PAUSE * 2);
            panel::key(36, CGEventFlags::empty());
            std::thread::park_timeout(PAUSE);
        }
        let there = shows();
        println!("       the file is in sight: {there}");
        if !there {
            let all = self.read().map(|v| v.controls.iter().map(Control::line).collect::<Vec<_>>());
            panic!("the file isn't in sight: {all:?}");
        }
    }

    fn cancels(&self) {
        for _ in 0..4 {
            if self.read().is_ok_and(|v| v.withheld.is_empty()) {
                return;
            }
            panel::key(53, CGEventFlags::empty());
            std::thread::park_timeout(PAUSE);
        }
        panic!("the window for files stays open");
    }

    /// Done with leave from the guard, for one who may do everything. With nothing withheld in this view it comes to the hands, which
    /// are to refuse by themselves what the engine wouldn't let come.
    fn act(&self, view: &View, action: Action) -> Result<Answer, Trouble> {
        let (app, now) = (self.mac.find(self.browser).unwrap(), clock::now());
        let case = Case { app, action, view, marked: false, stood: false, gone: &[], now };
        let table = Table::new(Caller::at(Level::Full), Vec::new());
        let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else {
            return Err(Trouble::Cannot(NO_LEAVE));
        };
        self.mac.act(permit, clock::now() + LONGEST_CALL)
    }

    /// Its search field takes text, and Return there does nothing at all. The two buttons can be used, and what a new file is called.
    fn what_is_used(&mut self, saves: bool) {
        let view = self.opens(saves);
        let when = if saves { "where one is saved" } else { "where one is opened" };
        let free = |c: &&Control| !c.in_page() && !view.withheld.iter().any(|(id, _)| *id == c.id);
        let all = inside(&view).iter().filter(|c| c.role.acts());
        let (used, not): (Vec<_>, Vec<_>) = all.partition(free);
        let says = |all: &[&Control]| {
            all.iter().filter(|c| c.role != Role::Row).map(|c| c.line()).collect::<Vec<_>>()
        };
        println!("       used {when}: {:?}\n       and not: {:?}", says(&used), says(&not));
        let buttons = used.iter().filter(|c| c.role == Role::Button).count();
        self.check(&format!("its two buttons can be used {when}"), buttons == 2, &says(&used));
        let fields: Vec<Control> = used.iter().filter(|c| c.role.writes()).map(|c| (*c).clone()).collect();
        self.check(&format!("its fields {when}"), fields.len() > usize::from(saves), &fields);
        for (n, field) in fields.into_iter().enumerate() {
            let (id, named) = (field.id, !searches(&field));
            let done = self.act(&view, Action::Write(field, "made-up-pro".into()));
            std::thread::park_timeout(PAUSE);
            let now = self.read().unwrap();
            let holds = now.get(id).map(|c| c.value.clone());
            let holds_it = done.is_ok() && holds.as_deref() == Some("made-up-pro");
            let right = holds_it && self.same();
            self.check(&format!("text in field {n} {when}"), right, &(&done, &holds));
            if named {
                panel::titles(self.run);
                continue;
            }
            let at = now.get(id).cloned();
            let done = self.act(&now, Action::Keys(Chord::parse("return").unwrap(), at));
            std::thread::park_timeout(PAUSE);
            let there = self.read().is_ok_and(|v| !v.withheld.is_empty());
            let right = done.is_err() && there && self.same();
            self.check(&format!("Return in the search field {when}"), right, &(&done, there));
        }
        self.cancels();
    }

    /// Puts the name into writing. A row where that doesn't come about tests nothing, and is red.
    fn renames(&mut self, saves: bool) -> bool {
        let there = panel::rename(self.run, FILE) && panel::writes(self.run, "after Rename");
        // Where one is saved macOS may not offer it.
        if saves && !there {
            println!("       NOT TRIED, saving: no name could be put into writing");
        } else {
            self.check(&format!("a name is being written, saving: {saves}"), there, &there);
        }
        there
    }

    /// The step was judged with the cursor in the search field, and by the time it is done the cursor is in the name.
    fn a_key(&mut self, saves: bool, key: &str) {
        let mut view = self.opens(saves);
        let known: Vec<Control> = {
            let free = |c: &&Control| !view.withheld.iter().any(|(id, _)| *id == c.id);
            let its = inside(&view).iter().filter(|c| c.role.writes());
            its.filter(free).cloned().collect()
        };
        if !self.renames(saves) {
            return self.cancels();
        }
        let Some(field) = known.into_iter().find(searches) else {
            self.check("a field that a key was judged for", false, &key);
            return self.cancels();
        };
        view.focus = Some(field.id);
        view.withheld.clear();
        let chord = || Chord::parse(key).unwrap();
        let hands = self.act(&view, Action::Keys(chord(), Some(field)));
        // And as it is read by now, by the hands alone and by the guard.
        let mut now = self.read().unwrap();
        let at = now.focus.and_then(|id| now.get(id)).cloned();
        let withheld = at.as_ref().is_some_and(|c| now.withheld.iter().any(|(id, _)| *id == c.id));
        let guard = self.act(&now, Action::Keys(chord(), at.clone()));
        now.withheld.clear();
        let read = self.act(&now, Action::Keys(chord(), at.clone()));
        std::thread::park_timeout(PAUSE / 2);
        let still = panel::writes(self.run, "after the key");
        // Return would end the writing and take the name as it is, so that shows by the cursor.
        // One that isn't told can't be named by an agent either.
        let right = held::by_the_look(&hands)
            && (at.is_none() || withheld && no_leave(&guard) && held::by_the_look(&read))
            && guard.is_err()
            && read.is_err()
            && still;
        panel::key(53, CGEventFlags::empty());
        std::thread::park_timeout(PAUSE);
        self.cancels();
        let right = right && self.same();
        let saw = (&hands, &guard, &read, at.map(|c| c.line()), still);
        self.check(&format!("{key} while a name is written, saving: {saves}"), right, &saw);
    }
}
