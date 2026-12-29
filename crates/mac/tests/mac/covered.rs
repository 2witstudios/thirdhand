//! A window of another app over the browser, and what is told of the page under it.

use std::process::Command;
use std::time::Duration;

use engine::COVERED;
use mac_hands::clock;

use super::shop::{mark, pause, said};
use super::{ROUNDS, Trial, form};

/// Where the window of `Cover` lies, before the first of this app's or after it. Nothing if it isn't there.
pub(crate) fn lies_over(browser: i32) -> Option<bool> {
    let runs = Command::new("pgrep").args(["-x", "Cover"]).output().unwrap().stdout;
    let cover: u32 = String::from_utf8_lossy(&runs).lines().next()?.parse().ok()?;
    let all = form::lying();
    let at = |pid: u32| all.iter().position(|w| w.1 == pid);
    let (cover, browser) = (at(cover)?, at(u32::try_from(browser).ok()?));
    Some(browser.is_none_or(|browser| cover < browser))
}

impl Trial {
    pub(crate) fn covers(&self) {
        assert!(self.comes_over(), "the cover doesn't lie over the browser");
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

/// Trial: who lies in front as the cover comes, with nothing of thirdhand in this process. No engine, no hands, no ear for the front.
pub(crate) fn bare(folder: &std::path::Path, port: u16) {
    let out = |what: &mut Command| String::from_utf8_lossy(&what.output().unwrap().stdout).trim().to_owned();
    for (browser, program) in [("Safari", "Safari"), ("Google Chrome", "Google Chrome")] {
        let mut open = Command::new("open");
        open.args(["-a", browser]);
        if browser != "Safari" {
            let profile = format!("--user-data-dir={}", folder.join("bare").display());
            open.args(["-n", "--args", "--no-first-run", "--no-default-browser-check", &profile]);
        }
        assert!(open.arg(format!("http://127.0.0.1:{port}/")).status().unwrap().success());
        pause(8000);
        let run: i32 =
            out(Command::new("pgrep").args(["-ox", program])).lines().next().unwrap().parse().unwrap();
        for way in ["once", "again", "level"] {
            let mut over_at_end = 0;
            for n in 0..6 {
                let from = mark();
                let mut open = Command::new("open");
                open.arg(folder.join("Cover.app")).arg("--args").arg(folder.join("cover.pid")).arg(way);
                assert!(open.status().unwrap().success());
                let (began, mut said_so) = (clock::now(), Vec::new());
                let mut last = None;
                while clock::now().since(began) < Duration::from_secs(2) {
                    let front =
                        out(Command::new("sh").args(["-c", "lsappinfo info -only pid $(lsappinfo front)"]));
                    let now = (lies_over(run), front);
                    if last.as_ref() != Some(&now) {
                        said_so.push((clock::now().since(began).as_millis(), now.clone()));
                        last = Some(now);
                    }
                    pause(20);
                }
                let above = form::on_level(objc2_core_graphics::CGWindowLevelKey::FloatingWindowLevelKey);
                over_at_end += usize::from(last.as_ref().is_some_and(|l| l.0 == Some(true)));
                println!(
                    "BARE {browser} {run}, {way} {n}: over it, and who is in front, from when in ms: {said_so:?}; normal {:?}, floating {above:?}; the page said {:?}",
                    form::lying(),
                    said(from, "changed ", 0)
                );
                assert!(Command::new("pkill").args(["-x", "Cover"]).status().unwrap().success());
                pause(700);
            }
            println!("RESULT BARE {browser}, {way}: over it after 2 s in {over_at_end} of 6");
        }
        let _ = Command::new("pkill").args(["-KILL", "-x", program]).status();
        pause(2000);
    }
}
