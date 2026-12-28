//! Return as the first thing that an agent does in an app that draws its text itself, with a draft of the person's in it that Return
//! sends. Nothing tells that there is one: the app names nothing that has the cursor, or only its window.

use objc2_application_services::AXUIElement;

use super::*;

/// One of them, installed for one try and gone after it, also if that fails.
struct Installed {
    name: &'static str,
}

impl Installed {
    fn new(folder: &std::path::Path, name: &'static str) -> Self {
        let it = Installed { name };
        it.gone();
        let app = folder.join(format!("{name}.app"));
        assert!(Command::new("cp").arg("-R").arg(app).arg("/Applications/").status().unwrap().success());
        let mac = Mac::default();
        form::wait("it to be found", || {
            engine::hands::Hands::find(&mac, name).filter(|a| a.installed && !a.running)
        });
        it
    }

    /// What it has written down so far.
    fn told(&self) -> Vec<String> {
        let book = std::fs::read_to_string(format!("/Applications/{}.txt", self.name));
        book.unwrap_or_default().lines().map(str::to_owned).collect()
    }

    fn sent(&self) -> usize {
        self.told().iter().filter(|t| t.starts_with("sent")).count()
    }

    fn up(&self) -> u32 {
        form::wait("it to be up", || self.told().iter().find_map(|t| t.strip_prefix("up ")?.parse().ok()))
    }

    fn gone(&self) {
        let _ = Command::new("pkill").args(["-KILL", "-x", self.name]).status();
        let _ = std::fs::remove_dir_all(format!("/Applications/{}.app", self.name));
        let _ = std::fs::remove_file(format!("/Applications/{}.txt", self.name));
    }
}

impl Drop for Installed {
    fn drop(&mut self) {
        self.gone();
    }
}

/// What the app says has the cursor: its window, or nothing.
fn names_its_window(pid: u32) -> bool {
    // SAFETY: a number.
    let app = unsafe { AXUIElement::new_application(pid as i32) };
    placed::ask(&app, "AXFocusedUIElement").is_some_and(|el| {
        let el = el.downcast_ref::<AXUIElement>().unwrap();
        assert!(placed::has_keys(pid, el), "it names something else than its window in use");
        true
    })
}

/// For the trial: with a fault planted, by which a window that says no more than that has no text. Both that we start have to be red.
pub(crate) fn with_a_fault() -> usize {
    // SAFETY: the other threads of this program read no variables meanwhile that change.
    unsafe { std::env::set_var("THIRDHAND_FAULT", "1") };
    let wrong = first_return();
    // SAFETY: as above.
    unsafe { std::env::remove_var("THIRDHAND_FAULT") };
    println!("FAULT planted: {wrong} went wrong, and it should be 2");
    usize::from(wrong != 2)
}

/// Gives how many of these went wrong.
pub(crate) fn first_return() -> usize {
    let folder = std::env::temp_dir().join(format!("thirdhand-draws-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build_one(&folder, "draws/main.swift", &["Drawn", "Named"]);
    let mut wrong = 0;
    for (name, by_us) in [("Drawn", false), ("Named", false), ("Drawn", true), ("Named", true)] {
        let it = Installed::new(&folder, name);
        let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
        if !by_us {
            let app = format!("/Applications/{name}.app");
            assert!(Command::new("open").args(["-g", &app]).status().unwrap().success());
            it.up();
            pause(2500);
        }
        // A step of ours starts it if it doesn't run.
        engine.look(&call(), Some(name), None, None);
        let pid = it.up();
        pause(2500);
        let out = engine.act(&call(), name, &json!([{"do": "press", "target": "return"}]));
        pause(500);
        let (said, sent) = (format!("{:?}", out.receipts), it.sent());
        // The test itself has to be right: the app says what it should, and Return from the person sends the draft.
        assert!(mac_hands::quirks::bring_without_windows(pid.into()));
        form::wait("it in front", || (form::front() == Some(pid)).then_some(()));
        pause(500);
        assert_eq!(names_its_window(pid), name == "Named");
        key(36, CGEventFlags::empty());
        form::wait("the person's own Return", || (it.sent() == sent + 1).then_some(()));
        let why = if by_us { ours::DRAFT } else { ours::ELSEWHERE };
        let ok = sent == 0 && said.contains(why);
        wrong += usize::from(!ok);
        let start = if by_us { "started by us" } else { "there before us" };
        println!(
            "{} {name}, {start}: Return sent {sent} drafts, {said}",
            if ok { "ok    " } else { "WRONG " }
        );
    }
    let _ = std::fs::remove_dir_all(&folder);
    wrong
}
