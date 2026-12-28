//! The stop key with a second program that has the same keys, and with one that has them for itself alone.

use std::ffi::c_void;
use std::path::Path;
use std::process::{Child, Command, Stdio};

use mac_hands::person::stop_key_now;
use objc2_core_graphics::CGEventFlags;

use super::{Asker, ESCAPE, at_hardware, pause, press, wait};

#[repr(C)]
struct Id(u32, u32);

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn RegisterEventHotKey(
        key: u32,
        with: u32,
        id: Id,
        target: *mut c_void,
        options: u32,
        out: *mut *mut c_void,
    ) -> i32;
}

/// A program that has the stop key for itself alone, until it is ended.
pub(super) fn alone() {
    const CONTROL_OPTION: u32 = 0x1800;
    let mut out = std::ptr::null_mut();
    // SAFETY: the shape in Carbon's headers, and a place of ours.
    let error = unsafe {
        RegisterEventHotKey(
            u32::from(ESCAPE),
            CONTROL_OPTION,
            Id(7, 7),
            GetApplicationEventTarget(),
            1,
            &raw mut out,
        )
    };
    println!("alone: {error}");
    loop {
        std::thread::park();
    }
}

struct Alone(Child);

impl Alone {
    fn start(log: &Path) -> Alone {
        let out = Stdio::from(std::fs::File::create(log).unwrap());
        let child = Command::new(std::env::current_exe().unwrap()).arg("alone").stdout(out).spawn().unwrap();
        let alone = Alone(child);
        let said = wait("the other program", || {
            std::fs::read_to_string(log).ok().filter(|said| said.ends_with('\n'))
        });
        println!("       another program asks to have the stop key {}", said.trim());
        alone
    }
}

impl Drop for Alone {
    fn drop(&mut self) {
        let _ = self.0.kill().and_then(|()| self.0.wait());
    }
}

/// The program that asks says again and again whether its stop key works, if this is "key".
pub(super) fn says(how: &str) {
    if how == "key" {
        std::thread::spawn(|| {
            loop {
                eprintln!("the stop key is {:?}", stop_key_now());
                pause(300);
            }
        });
    }
}

/// Waits until it says this of its stop key.
fn becomes(asker: &Asker, what: &str) {
    let last = |log: &str| log.lines().rfind(|l| l.starts_with("the stop key is ")).map(str::to_owned);
    wait(&format!("the stop key to be {what}"), || {
        last(&asker.log()).filter(|said| *said == format!("the stop key is {what}"))
    });
}

/// How often it heard the stop key.
fn heard(asker: &Asker) -> usize {
    asker.log().lines().filter(|l| *l == "the stop key").count()
}

fn pressed() {
    press(ESCAPE, CGEventFlags::MaskControl.union(CGEventFlags::MaskAlternate), 0, at_hardware);
    pause(700);
}

pub(super) fn tries(folder: &Path) {
    // One that was there before another took the key for itself alone, and one that comes after that.
    for name in ["before", "after"] {
        let other = || Alone::start(&folder.join(format!("{name}.txt")));
        let (asker, other) = if name == "before" {
            let asker = Asker::start(folder, name, "key");
            becomes(&asker, "Works");
            (asker, other())
        } else {
            let other = other();
            (Asker::start(folder, name, "key"), other)
        };
        becomes(&asker, "Taken");
        pressed();
        assert_eq!(heard(&asker), 0, "it said that the key was taken, and it works");
        drop(other);
        becomes(&asker, "Works");
        pressed();
        assert_eq!(heard(&asker), 1, "it said that the key works, and it doesn't");
    }
    println!(
        "ok     it notices when another program takes the stop key for itself alone, and when it is back"
    );
    let (one, two) = (Asker::start(folder, "one", "key"), Asker::start(folder, "two", "key"));
    for asker in [&one, &two] {
        becomes(asker, "Works");
    }
    pressed();
    for asker in [&one, &two] {
        wait("both to hear the stop key", || (heard(asker) > 0).then_some(()));
        assert_eq!(heard(asker), 1, "each hears of each press once");
        assert!(
            !asker.log().contains("it has the focus"),
            "the stop key gave it the focus:\n{}",
            asker.log()
        );
        assert_eq!(asker.said(), None, "the stop key answered it:\n{}", asker.log());
    }
    println!("ok     two copies hear of the stop key, and no question does");
}
