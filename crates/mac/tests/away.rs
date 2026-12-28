//! What works while nobody can see the screen. On another system there is nothing to try, but it has to build.

#[cfg(target_os = "macos")]
#[path = "mac/away.rs"]
mod mac;

fn main() {
    #[cfg(target_os = "macos")]
    mac::main();
    #[cfg(not(target_os = "macos"))]
    println!("not run: this isn't a Mac");
}
