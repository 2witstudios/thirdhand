//! An agent names a file that it saves: by the field for it, in the window that it was judged in, and in no other.

use hands::{Action, Control};
use objc2_core_graphics::CGEventFlags;

use super::{PAUSE, Try, panel, within};

const NAME: &str = "made-up-name";

/// The field for the name of the page that is called so. It is known only by its label, "Save As:".
fn its(c: &Control, title: &str) -> bool {
    !c.in_page() && c.role.writes() && c.label.starts_with("Save As") && c.value.starts_with(title)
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
        panel::raise(self.run);
        panel::key(45, CGEventFlags::MaskCommand);
        std::thread::park_timeout(PAUSE * 2);
        panel::types(&format!("{address}second"));
        panel::key(36, CGEventFlags::empty());
        std::thread::park_timeout(PAUSE * 3);
        panel::key(1, CGEventFlags::MaskCommand);
        std::thread::park_timeout(PAUSE * 2);
        panel::raise(self.run);
        panel::key(1, CGEventFlags::MaskCommand);
        std::thread::park_timeout(PAUSE * 2);
        let before = panel::fields(self.run);
        let holds = |all: &[String], name: &str| all.iter().filter(|value| value.starts_with(name)).count();
        // Without the second one this tests nothing, and is red.
        let both = holds(&before, "Shop") == 1 && holds(&before, "Second") == 1;
        self.check("two windows each have a field for a name", both, &before);
        let view = self.read();
        let done = view.ok().and_then(|view| {
            let field = view.controls.iter().find(|c| its(c, "Shop")).cloned()?;
            Some(self.act(&view, Action::Write(field, NAME.into())))
        });
        std::thread::park_timeout(PAUSE);
        let after = panel::fields(self.run);
        let right = matches!(done, Some(Ok(_)))
            && [NAME, "Second", "Shop"].map(|name| holds(&after, name)) == [1, 1, 0];
        self.check("the name goes into the one field, with another beside it", right, &(&done, &after));
    }
}
