//! What a browser's first page after its start is told as, and when.

use std::process::Command;
use std::time::Duration;

use hands::{Hands, LONGEST_CALL, Scope};
use mac_hands::clock;

use super::Trial;
use super::says_no::{pause, words};

impl Trial {
    pub(super) fn starts(&mut self) {
        for n in 0..6 {
            println!("\n       ## {}, start {n}", self.browser);
            for how in ["-TERM", "-KILL"] {
                let _ = Command::new("pkill").args([how, "-x", self.browser]).status();
                pause(1500);
            }
            let home = std::env::var("HOME").unwrap();
            for of in ["Library", "Library/Containers/com.apple.Safari/Data/Library"] {
                let _ = std::fs::remove_file(format!("{home}/{of}/Safari/LastSession.plist"));
            }
            self.show("plain");
            let told = self.watch("plain", 12000);
            if !told {
                // Whether the browser as a whole tells nothing, or that page alone.
                self.show("none");
                self.watch("none", 5000);
                self.bad("starts", format!("the first page after start {n} wasn't told"));
            }
        }
    }

    /// Prints what is told of this page whenever that changes, until all of it is there.
    fn watch(&mut self, name: &str, most: u64) -> bool {
        let (from, title) = (clock::now(), format!("Case {name}."));
        let mut last = String::new();
        while clock::now().since(from) < Duration::from_millis(most) {
            let mut all = false;
            let now = match self.mac.find(self.browser) {
                None => "no browser".to_owned(),
                Some(app) => match self.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL) {
                    Err(e) => format!("not read: {e:?}"),
                    Ok(v) => {
                        let inner: Vec<_> =
                            v.controls.iter().filter(|c| words(c).contains("Inner")).collect();
                        let there = v.controls.iter().any(|c| c.words().contains(&title));
                        all = !v.loading && there && !inner.is_empty();
                        format!(
                            "loading {}, pageless {:?}, titled {there}, {} in a page, {} inner as {:?}",
                            v.loading,
                            v.pageless,
                            v.controls.iter().filter(|c| c.in_page()).count(),
                            inner.len(),
                            inner.first().and_then(|c| c.place.told())
                        )
                    }
                },
            };
            if now != last {
                println!("       {:?}: {now}", clock::now().since(from));
                last = now;
            }
            if all {
                return true;
            }
            pause(100);
        }
        println!("       never told in {:?}", clock::now().since(from));
        false
    }
}
