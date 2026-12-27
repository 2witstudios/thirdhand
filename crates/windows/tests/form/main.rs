//! The form the contract tests work on, in Windows' own toolkit. It writes down what it is told, in the
//! file it is given. With `--front` instead of a file it only comes forward: the app someone else is using.

#[cfg(windows)]
mod form;

fn main() {
    #[cfg(windows)]
    form::run(std::env::args().nth(1).unwrap_or_default());
}
