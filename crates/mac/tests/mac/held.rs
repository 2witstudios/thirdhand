//! What is told of a file's menu and of its name while that is written, and what comes of it without our look.

use hands::{Action, Answer, Control, Role, Trouble};
use objc2_core_graphics::CGEventFlags;

use super::{BESIDE, FILE, PAUSE, Try, no_leave, panel, within};

/// The hands refused, and by their look at what has the cursor: any other reason would hold without that look too. These are the three
/// that `panels.rs` gives.
pub(super) fn by_the_look(done: &Result<Answer, Trouble>) -> bool {
    const REASONS: [&str; 3] = [
        "it is the name of a file, which could be renamed",
        "it can't be used now, so nothing was sent. Look again, and use what shows there",
        "in a window for files this could do what nobody was asked about. Click its rows and buttons instead",
    ];
    matches!(done, Err(Trouble::Cannot(no)) if REASONS.contains(no))
}

/// What it is called, and what is done to the app with this number.
type Way = (&'static str, fn(i32));

impl Try {
    /// The menu of a file has "Rename", "Move to Trash" and "Duplicate" there.
    pub(super) fn a_menu(&mut self, saves: bool) {
        self.opens(saves);
        panel::click(self.run, FILE, false);
        panel::click(self.run, FILE, true);
        std::thread::park_timeout(PAUSE);
        let view = self.read().unwrap();
        let items = view.controls.iter().filter(|c| c.role == Role::MenuItem && !c.in_page());
        let items: Vec<Control> = items.cloned().collect();
        println!("       the menu of a file: {:?}", items.iter().map(|c| &c.label).collect::<Vec<_>>());
        // A menu that isn't told offers an agent nothing.
        let open = panel::a_menu_is_open(self.run);
        self.check(&format!("the menu of a file is open, saving: {saves}"), open, &items.len());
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

    /// No field with the name takes text or the cursor, by the guard and by the hands alone.
    pub(super) fn the_field(&mut self, saves: bool) {
        self.opens(saves);
        if !self.renames(saves) {
            return self.cancels();
        }
        let mut view = self.read().unwrap();
        // The one that is written, if it is told, and the names in the list. A new file's own name is no file's yet, and may be written.
        let its = |c: &&Control| {
            !c.label.starts_with("Save As")
                && (view.focus == Some(c.id) || c.label.is_empty() && c.value.contains("made-up-proof"))
        };
        let named = view.controls.iter().filter(|c| !c.in_page() && c.role.writes()).filter(its);
        let named: Vec<Control> = named.cloned().collect();
        let held = named.iter().all(|c| view.withheld.iter().any(|(id, _)| *id == c.id));
        let does =
            |field: &Control| [Action::Write(field.clone(), "renamed".into()), Action::Focus(field.clone())];
        let guard: Vec<_> = named.iter().flat_map(does).map(|action| self.act(&view, action)).collect();
        view.withheld.clear();
        let hands: Vec<_> = named.iter().flat_map(does).map(|action| self.act(&view, action)).collect();
        std::thread::park_timeout(PAUSE / 2);
        // What it was given by then would be taken here.
        panel::key(36, CGEventFlags::empty());
        std::thread::park_timeout(PAUSE);
        self.cancels();
        let told: Vec<_> = named.iter().map(Control::line).collect();
        // One that isn't told can't be used by an agent, and shows nothing of what would be refused.
        if named.is_empty() {
            let same = self.same();
            println!("       NOT TESTED, saving: {saves}: no field with a name is told");
            if !same {
                self.check("the file keeps its name", false, &told);
            }
            return;
        }
        let right = held && guard.iter().all(no_leave) && hands.iter().all(by_the_look) && self.same();
        self.check(&format!("the fields with a name, saving: {saves}"), right, &(told, held, &guard, &hands));
    }

    /// The person has written half a name, and the agent clicks another file. That may end the writing, and mustn't take the half.
    pub(super) fn a_click_beside(&mut self) {
        self.opens(false);
        if !self.renames(false) {
            return self.cancels();
        }
        panel::types("half");
        std::thread::park_timeout(PAUSE / 2);
        let half = panel::writes(self.run, "with half a name");
        let view = self.read().unwrap();
        let row = view.controls.iter().find(|c| c.role == Role::Row && c.label.starts_with(BESIDE)).cloned();
        let done = row.map(|row| self.act(&view, Action::Press(row)));
        std::thread::park_timeout(PAUSE * 2);
        let still = panel::writes(self.run, "after the click");
        // On the disk, before anybody ends the writing.
        let now = within(&self.at);
        let same = self.same();
        panel::key(53, CGEventFlags::empty());
        std::thread::park_timeout(PAUSE);
        self.cancels();
        let right = done.as_ref().is_some_and(|done| done.is_ok() || by_the_look(done)) && half && same;
        let same = self.same();
        let saw = (&done, half, still, &now);
        self.check("half a name isn't taken by a click on another file", right && same, &saw);
    }

    /// The faults: what the hands do, without the look before. One of them renames the file, or none of this says anything. The
    /// person's own keys come last: if they don't rename it either, the test is wrong.
    pub(super) fn without_the_look(&mut self) {
        let ways: [Way; 4] = [
            ("keys sent to the app", |run| {
                panel::to_app(run, 7, "x");
                std::thread::park_timeout(PAUSE);
                panel::to_app(run, 36, "\r");
            }),
            ("text set in the field, and the person's Return", |run| {
                panel::gives(run, "renamed.txt");
                std::thread::park_timeout(PAUSE);
                panel::key(36, CGEventFlags::empty());
            }),
            ("the person's text and Return sent to the app", |run| {
                panel::key(7, CGEventFlags::empty());
                std::thread::park_timeout(PAUSE);
                panel::to_app(run, 36, "\r");
            }),
            ("the person's keys", |_| {
                panel::key(7, CGEventFlags::empty());
                std::thread::park_timeout(PAUSE);
                panel::key(36, CGEventFlags::empty());
            }),
        ];
        let renamed = ways.map(|(way, does)| {
            self.opens(false);
            let tried = self.renames(false);
            if tried {
                does(self.run);
                std::thread::park_timeout(PAUSE);
                panel::writes(self.run, way);
            }
            self.cancels();
            // By the names on the disk, and not by any answer.
            println!("       on the disk after {way}: {:?}", within(&self.at));
            let renamed = tried && !self.same();
            println!("       WITHOUT THE LOOK {way} renamed the file: {renamed}; tried: {tried}");
            renamed
        });
        self.check(
            "without the look one of our ways renames the file",
            renamed[..3].contains(&true),
            &renamed,
        );
        self.check("the person's keys rename it", renamed[3], &renamed[3]);
    }
}
