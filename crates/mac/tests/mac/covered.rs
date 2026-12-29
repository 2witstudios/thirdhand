//! A window of another app over the browser, and what is told of the page under it.

use std::process::Command;
use std::time::Duration;

use engine::COVERED;
use mac_hands::clock;

use super::shop::{mark, pause, said};
use super::{ROUNDS, Trial, form};

/// Whether the window of `Cover` lies before the first of this app's. Nothing if one of them has none in the list.
fn lies_over(browser: i32) -> Option<bool> {
    let runs = Command::new("pgrep").args(["-x", "Cover"]).output().unwrap().stdout;
    let cover: u32 = String::from_utf8_lossy(&runs).lines().next()?.parse().ok()?;
    let all = form::lying();
    let at = |pid: u32| all.iter().position(|w| w.1 == pid);
    let (cover, browser) = (at(cover)?, at(u32::try_from(browser).ok()?)?);
    Some(cover < browser)
}

impl Trial {
    pub(crate) fn covers(&self) {
        assert!(self.comes_over(), "the cover doesn't lie over the browser");
        // macOS can put it behind just after it has come, and it comes forward again within 0.3 s.
        pause(500);
        assert_eq!(lies_over(self.pid), Some(true), "the cover didn't stay over the browser");
    }

    /// Opens it, and says whether it came over the browser.
    fn comes_over(&self) -> bool {
        let mut open = Command::new("open");
        open.arg(self.folder.join("Cover.app")).arg("--args").arg(self.folder.join("cover.pid"));
        assert!(open.status().unwrap().success());
        let from = clock::now();
        while lies_over(self.pid) != Some(true) {
            if clock::now().since(from) > Duration::from_secs(3) {
                println!("       the cover isn't over {}: {:?}", self.pid, form::lying());
                return false;
            }
            pause(20);
        }
        true
    }

    pub(crate) fn uncovers(&self) {
        assert!(Command::new("pkill").args(["-x", "Cover"]).status().unwrap().success());
    }

    /// Nothing is asked of the page, which may not notice. A round counts only if the cover lay over the browser before the look and after it.
    pub(crate) fn covered(&self) {
        let (mut valid, mut told) = (0, 0);
        for n in 0..ROUNDS {
            let from = mark();
            let came = self.comes_over();
            pause(500);
            let before = lies_over(self.pid);
            let seen = self.look().text;
            let after = lies_over(self.pid);
            let counts = came && before == Some(true) && after == Some(true);
            let is = seen.contains("\"Buy ") || !seen.contains(COVERED);
            println!(
                "       {} covered, {n}: over it before the look {before:?}, after it {after:?}, told {is}, the page said {:?}",
                self.browser,
                said(from, "changed ", 0)
            );
            valid += usize::from(counts);
            told += usize::from(counts && is);
            self.uncovers();
            // It is told again, if it wasn't.
            self.until("\"Buy ");
        }
        println!(
            "       {} covered: told {told} times, in {valid} rounds that count, of {ROUNDS}",
            self.browser
        );
        assert_eq!(told, 0, "a page that isn't drawn was told");
        assert!(valid >= ROUNDS * 3 / 4, "the cover didn't lie over the browser, so this shows nothing");
        self.covers();
        self.hidden(COVERED);
        self.uncovers();
        self.until(&format!("\"Buy {}\"", self.now()));
    }
}
