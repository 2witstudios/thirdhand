//! Whose a frame is that its page says is there for looks only, in real browsers. On another system there is nothing to try, but it has
//! to build.

#[cfg(target_os = "macos")]
#[path = "mac/frames.rs"]
mod mac;

fn main() {
    #[cfg(target_os = "macos")]
    mac::main();
    #[cfg(not(target_os = "macos"))]
    println!("not run: this isn't a Mac");
}
