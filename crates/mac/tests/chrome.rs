//! Opens Chrome by these hands once, and writes down who is in front by their own record. For `proof/front/probe.py`.

#[cfg(target_os = "macos")]
#[path = "mac/chrome.rs"]
mod mac;

fn main() {
    #[cfg(target_os = "macos")]
    mac::main();
    #[cfg(not(target_os = "macos"))]
    println!("not run: this isn't a Mac");
}
