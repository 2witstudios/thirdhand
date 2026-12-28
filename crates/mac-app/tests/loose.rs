//! A program that cuts itself loose from whoever started it. Whether that matters depends on who starts the tests, so
//! this says what it found: on hosted machines the one that starts it has the permission.
#![allow(clippy::unwrap_used, clippy::panic)]

#[cfg(target_os = "macos")]
mod mac;

fn main() {
    #[cfg(target_os = "macos")]
    mac::main();
    #[cfg(not(target_os = "macos"))]
    println!("not run: this isn't a Mac");
}
