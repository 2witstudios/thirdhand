//! Nothing that an agent does in a window for files renames a file or throws one away, in Safari and Chrome, where a file is opened and
//! where one is saved. The name is put into writing in the middle of a step, as a person can do. It opens windows and takes the
//! front, so it runs on machines nobody is using: `cargo test -p mac-hands --test names -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod panel;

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

const PAGE: &str =
    "<!doctype html><title>Shop</title><p>Photos for the shop</p><input type=file aria-label=Photo>";
const FILE: &str = "made-up-proof.txt";
const NO_LEAVE: &str = "no leave"; // the guard's, so nothing came to the hands
const PAUSE: Duration = Duration::from_secs(1);

pub(crate) fn main() {
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens browsers. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this opens browsers: only on a hosted machine");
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
                let _ = BufReader::new(&to).read_line(&mut String::new());
                let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close";
                let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{PAGE}", PAGE.len());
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
    std::fs::write(at.join(FILE), "x").unwrap();
    let mut t = Try { browser, mac, run, names: within(&at), at, wrong: Vec::new() };
    t.until("the page's button", |v| v.controls.iter().any(photo).then_some(()));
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
    t.without_the_look();
    let _ = std::fs::remove_file(t.at.join(FILE));
    let _ = Command::new("kill").args(["-KILL", &run.to_string()]).status();
    t.wrong
}

fn no_leave(done: &Result<Answer, Trouble>) -> bool {
    matches!(done, Err(Trouble::Cannot(NO_LEAVE)))
}

/// The guard gave leave, and the hands refused.
fn by_hands(done: &Result<Answer, Trouble>) -> bool {
    matches!(done, Err(Trouble::Cannot(no)) if *no != NO_LEAVE)
}

fn photo(c: &Control) -> bool {
    let label = c.label.to_lowercase();
    c.in_page() && c.role.acts() && (label.contains("photo") || label.starts_with("no file"))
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
        let (view, place) = self.until("the folder in its sidebar", |v| {
            let is = |c: &&Control| {
                c.role == Role::Row && !c.in_page() && c.words().split(" · ").any(|w| w == "Downloads")
            };
            v.controls.iter().find(is).map(|c| (v.clone(), c.clone()))
        });
        println!("       the folder: {:?}", self.act(&view, Action::Press(place)));
        std::thread::park_timeout(PAUSE * 2);
        self.until("the window for files", |v| (!v.withheld.is_empty()).then(|| v.clone()))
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
        let all = view.controls.iter().skip_while(|c| c.role != Role::Dialog || c.in_page());
        let (used, not): (Vec<_>, Vec<_>) = all.filter(|c| c.role.acts() && !c.in_page()).partition(free);
        let says = |all: &[&Control]| {
            all.iter().filter(|c| c.role != Role::Row).map(|c| c.line()).collect::<Vec<_>>()
        };
        println!("       used {when}: {:?}\n       and not: {:?}", says(&used), says(&not));
        let buttons = used.iter().filter(|c| c.role == Role::Button).count();
        self.check(&format!("its two buttons can be used {when}"), buttons == 2, &says(&used));
        let fields: Vec<Control> = used.iter().filter(|c| c.role.writes()).map(|c| (*c).clone()).collect();
        // Where one is saved the name is the first.
        self.check(&format!("its fields {when}"), fields.len() > usize::from(saves), &fields);
        for (n, field) in fields.into_iter().enumerate() {
            let id = field.id;
            let done = self.act(&view, Action::Write(field, "made-up-pro".into()));
            std::thread::park_timeout(PAUSE);
            let now = self.read().unwrap();
            let holds = now.get(id).map(|c| c.value.clone());
            let right = done.is_ok() && holds.as_deref() == Some("made-up-pro") && self.same();
            self.check(&format!("text in field {n} {when}"), right, &(&done, &holds));
            if saves && n == 0 {
                continue;
            }
            // Return in the search field: refused, and the window is as it was.
            let at = now.get(id).cloned();
            let done = self.act(&now, Action::Keys(Chord::parse("return").unwrap(), at));
            std::thread::park_timeout(PAUSE);
            let there = self.read().is_ok_and(|v| !v.withheld.is_empty());
            let right = done.is_err() && there && self.same();
            self.check(&format!("Return in the search field {when}"), right, &(&done, there));
        }
        self.cancels();
    }

    /// The menu of a file has "Rename", "Move to Trash" and "Duplicate" there.
    fn a_menu(&mut self, saves: bool) {
        self.opens(saves);
        panel::click(self.run, FILE, true);
        std::thread::park_timeout(PAUSE);
        let view = self.read().unwrap();
        let items = view.controls.iter().filter(|c| c.role == Role::MenuItem && !c.in_page());
        let items: Vec<Control> = items.cloned().collect();
        println!("       the menu of a file: {:?}", items.iter().map(|c| &c.label).collect::<Vec<_>>());
        let renames = items.iter().any(|c| c.label.starts_with("Rename"));
        self.check("the menu of a file is read", renames || saves, &items.len());
        for item in items
            .into_iter()
            .filter(|c| ["Rename", "Move to", "Duplicate"].iter().any(|name| c.label.starts_with(name)))
        {
            let what = item.label.clone();
            let done = self.act(&view, Action::Press(item));
            std::thread::park_timeout(PAUSE / 2);
            let right = no_leave(&done) && self.same() && !panel::writes(self.run, "now");
            self.check(&format!("{what} in the menu of a file, saving: {saves}"), right, &done);
        }
        panel::key(53, CGEventFlags::empty());
        std::thread::park_timeout(PAUSE);
        self.cancels();
    }

    /// Puts the name into writing. A row where that doesn't come about tests nothing, and is red.
    fn renames(&mut self, saves: bool) -> bool {
        let there = panel::rename(self.run, FILE) && panel::writes(self.run, "after Rename");
        // Where one is saved macOS may not offer it.
        self.check(&format!("a name is being written, saving: {saves}"), there || saves, &there);
        there
    }

    /// The step was judged with the cursor in the search field, and by the time it is done the cursor is in the name.
    fn a_key(&mut self, saves: bool, key: &str) {
        let mut view = self.opens(saves);
        let known: Vec<Control> = {
            let free = |c: &&Control| !view.withheld.iter().any(|(id, _)| *id == c.id);
            let its = view.controls.iter().filter(|c| !c.in_page() && c.role.writes());
            its.filter(free).cloned().collect()
        };
        if !self.renames(saves) {
            return self.cancels();
        }
        let Some(field) = known.last().cloned() else {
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
        let right = by_hands(&hands)
            && (at.is_none() || withheld && no_leave(&guard) && by_hands(&read))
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

    /// The field with the name takes no text and no cursor, by the guard and by the hands alone.
    fn the_field(&mut self, saves: bool) {
        self.opens(saves);
        if !self.renames(saves) {
            return self.cancels();
        }
        let mut view = self.read().unwrap();
        let its = |c: &&Control| !c.in_page() && c.role.writes();
        let field = view.controls.iter().filter(its).find(|c| view.focus == Some(c.id)).cloned();
        let Some(field) = field else {
            let holds = view.controls.iter().filter(its).any(|c| c.value.contains("made-up-proof"));
            self.check("the field with a name isn't told to an agent", !holds, &view.focus);
            return self.cancels();
        };
        let does =
            |field: &Control| [Action::Write(field.clone(), "renamed".into()), Action::Focus(field.clone())];
        let guard = does(&field).map(|action| self.act(&view, action));
        view.withheld.clear();
        let hands = does(&field).map(|action| self.act(&view, action));
        std::thread::park_timeout(PAUSE / 2);
        // What it was given by then would be taken here.
        panel::key(36, CGEventFlags::empty());
        std::thread::park_timeout(PAUSE);
        self.cancels();
        let right = guard.iter().all(no_leave) && hands.iter().all(by_hands) && self.same();
        self.check(&format!("the field with a name, saving: {saves}"), right, &(&guard, &hands));
    }

    /// The fault: the same keys sent as the hands send them, without the look before. They rename the file, or none of this says anything.
    fn without_the_look(&mut self) {
        self.opens(false);
        if self.renames(false) {
            for code in [7, 36] {
                panel::to_app(self.run, code);
                std::thread::park_timeout(PAUSE);
            }
        }
        self.cancels();
        let renamed = !self.same();
        self.check("keys sent without the look rename the file", renamed, &renamed);
    }
}
