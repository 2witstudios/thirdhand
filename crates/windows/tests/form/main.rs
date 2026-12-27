//! The apps the tests work on, in Windows' own toolkit: `contract-form <file>` shows the form and writes
//! down there what it is told. With `lists` behind that it shows tabs, a table and a list instead, with
//! `front` it is the app someone else is using, and with `ask` it puts a question to the person.

#[cfg(windows)]
mod form;

fn main() {
    #[cfg(windows)]
    {
        let mut args = std::env::args().skip(1);
        form::note_in(args.next().unwrap_or_default());
        match args.next().as_deref() {
            Some("ask") => form::question(windows_hands::question::Offer::Once),
            Some("ask-until") => form::question(windows_hands::question::Offer::UntilClosed),
            other => form::run(other == Some("front"), other == Some("lists")),
        }
    }
}
