//! The apps the tests work on, in Windows' own toolkit: `contract-form <file>` shows the form and writes
//! down there what it is told. With `lists` behind that it shows tabs, a table and a list instead, with
//! `hollow` a menu bar it draws itself, whose only menu shows nothing, with
//! `front` it is the app someone else is using, with `started` one they have just started, with `two` it has a
//! window for the agent and one for them, with `drawn` it draws its text itself, and with `ask`
//! it puts a question to the person.

#[cfg(windows)]
mod drawn;
#[cfg(windows)]
mod form;
#[cfg(windows)]
mod moves;
#[cfg(windows)]
mod own;
#[cfg(windows)]
mod two;

fn main() {
    #[cfg(windows)]
    {
        let mut args = std::env::args().skip(1);
        let file = args.next().unwrap_or_default();
        // What an agent starts gets a file and nothing else, so the file's name says what is to be shown.
        let shows = args.next().or_else(|| file.rsplit_once('.').map(|(_, kind)| kind.to_owned()));
        form::note_in(file);
        match shows.as_deref() {
            Some("draft") => two::alone("their draft"),
            Some("empty") => two::alone(""),
            // As an app does that runs already.
            Some("again") => {}
            Some("ask") => form::question(),
            Some("started") => form::started(),
            Some("two") => two::run(),
            Some("drawn") => drawn::run(),
            other => form::run(other.unwrap_or("")),
        }
    }
}
