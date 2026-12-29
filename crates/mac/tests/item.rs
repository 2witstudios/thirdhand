//! A trial, not for main: one menu item in real browsers, the same for two versions of the hands.

#[cfg(target_os = "macos")]
#[path = "mac/item.rs"]
mod mac;

fn main() {
    #[cfg(target_os = "macos")]
    mac::main();
    #[cfg(not(target_os = "macos"))]
    println!("not run: this isn't a Mac");
}
