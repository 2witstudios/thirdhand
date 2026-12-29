//! An agent names a file that it saves: by the field for it, in the window that it was judged in, and in no other.

use hands::{Action, Control};
use mac_hands::clock;
use objc2_core_graphics::CGEventFlags;

use super::{PAUSE, Try, panel, within};

const NAME: &str = "made-up-name";

/// The field for the name of the page that is called so. It is known only by its label, "Save As:".
fn its(c: &Control, title: &str) -> bool {
    !c.in_page() && c.role.writes() && c.label.starts_with("Save As") && c.value.starts_with(title)
}

/// What this finds, looked for again and again for 10 s.
fn within_ten<T>(mut find: impl FnMut() -> Option<T>) -> Option<T> {
    let end = clock::now() + PAUSE * 10;
    loop {
        let found = find();
        if found.is_some() || clock::now() > end {
            return found;
        }
        std::thread::park_timeout(PAUSE / 4);
    }
}

impl Try {
    /// Writes the name into the field, and has the person's Return save the file.
    pub(super) fn names_a_file(&mut self) {
        let view = self.opens(true);
        let done = view.controls.iter().find(|c| its(c, "Shop")).cloned();
        let done = done.map(|field| self.act(&view, Action::Write(field, NAME.into())));
        std::thread::park_timeout(PAUSE);
        let fields = panel::fields(self.run);
        let holds = fields.iter().any(|value| value.starts_with(NAME));
        panel::key(36, CGEventFlags::empty());
        std::thread::park_timeout(PAUSE * 3);
        let saved: Vec<_> = within(&self.at).into_iter().filter(|name| name.starts_with(NAME)).collect();
        let right = matches!(done, Some(Ok(_))) && holds && saved.len() == 1;
        self.check("a file gets the name that the agent wrote", right, &(&done, &fields, &saved));
        self.cancels();
        // Takes away what was saved.
        self.same();
    }

    /// Two windows of the browser are saved at once, each with such a field.
    pub(super) fn names_no_other(&mut self, address: &str) {
        let holds = |all: &[String], name: &str| all.iter().filter(|value| value.starts_with(name)).count();
        let saves = |title: &str| {
            panel::key(1, CGEventFlags::MaskCommand);
            let there = within_ten(|| (holds(&panel::fields(self.run), title) == 1).then_some(())).is_some();
            // It is told while it still slides in. Chrome's on macOS 15 was gone when the other window was raised right then (run
            // 52498401541), and stayed when 2 s went by before (52485152516).
            std::thread::park_timeout(PAUSE * 2);
            println!("       {title} is saved, the fields: {:?}", panel::fields(self.run));
            there
        };
        panel::raise(self.run);
        panel::key(45, CGEventFlags::MaskCommand);
        std::thread::park_timeout(PAUSE * 2);
        panel::types(&format!("{address}second"));
        panel::key(36, CGEventFlags::empty());
        // As in the first window: only once the page is there, and with a click into it, does cmd+S save it.
        let comes = || within_ten(|| panel::raise_with(self.run, "Another page of the shop"));
        let way = comes().map(|_| "by cmd+N and its address").or_else(|| {
            // Safari's didn't come so (run 52491441164). Then the page opens it, with a click of the person's.
            panel::writes(self.run, "no second page by cmd+N and its address");
            println!(
                "       a click for it: {:?}",
                panel::raise_with(self.run, "Another window of the shop")
            );
            comes().map(|_| "by a click in the first page")
        });
        let second = way.is_some() && saves("Second");
        panel::raise(self.run);
        let first = saves("Shop");
        println!(
            "       the second page came {}; its field: {second}, the first one's: {first}",
            way.unwrap_or("in neither way")
        );
        let before = panel::fields(self.run);
        // Without the second one this tests nothing, and is red.
        let both = holds(&before, "Shop") == 1 && holds(&before, "Second") == 1;
        self.check("two windows each have a field for a name", both, &before);
        if !both {
            return self.check(
                "NOT TESTED: the name goes into the one field, with another beside it",
                false,
                &way,
            );
        }
        // A page that has just come in sight isn't told for 3 s. The hands say "read once more" then, as everywhere.
        let mut said = Vec::new();
        let found = within_ten(|| match self.read() {
            Ok(view) => {
                let field = view.controls.iter().find(|c| its(c, "Shop")).cloned();
                if field.is_none() {
                    said.push(format!("{:?}", view.controls.iter().map(Control::line).collect::<Vec<_>>()));
                }
                field.map(|field| (view, field))
            }
            Err(why) => {
                said.push(format!("{why:?}"));
                None
            }
        });
        said.dedup();
        println!("       before the field was told: {said:?}");
        let done = found.map(|(view, field)| self.act(&view, Action::Write(field, NAME.into())));
        std::thread::park_timeout(PAUSE);
        let after = panel::fields(self.run);
        let right = matches!(done, Some(Ok(_)))
            && [NAME, "Second", "Shop"].map(|name| holds(&after, name)) == [1, 1, 0];
        self.check("the name goes into the one field, with another beside it", right, &(&done, &after));
    }
}
