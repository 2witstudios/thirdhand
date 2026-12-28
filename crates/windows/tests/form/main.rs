//! The apps the tests work on, in Windows' own toolkit: `contract-form <file>` shows the form and writes
//! down there what it is told. With `lists` behind that it shows tabs, a table and a list instead, with
//! `hollow` a menu bar it draws itself, whose only menu shows nothing, with
//! `front` it is the app someone else is using, with `started` one they have just started, with `two` it has a
//! window for the agent and one for them, and with `ask`
//! it puts a question to the person.

#[cfg(windows)]
mod form;
#[cfg(windows)]
mod own;
#[cfg(windows)]
mod two;

fn main() {
    #[cfg(windows)]
    {
        let mut args = std::env::args().skip(1);
        form::note_in(args.next().unwrap_or_default());
        match args.next().as_deref() {
            Some("ask") => form::question(),
            Some("started") => form::started(),
            Some("two") => two::run(),
            other => form::run(other.unwrap_or("")),
        }
    }
}
