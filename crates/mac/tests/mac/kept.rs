//! Pages that the browser had ready before they were seen: one that was left and comes back as it was kept, by the agent and by the person,
//! and one that Chrome made ready ahead of a link. Each becomes another just as it is seen, and its script is busy then.

use std::process::Command;
use std::sync::atomic::Ordering::SeqCst;

use mac_hands::clock;
use serde_json::json;

use super::shop::{SLOW, mark, number, pause, said};
use super::{Trial, raw};

impl Trial {
    fn opens(&self, address: &str) {
        let mut open = Command::new("open");
        open.args(["-a", self.browser]);
        if self.browser != "Safari" {
            open.args([
                "-n",
                "--args",
                &format!("--user-data-dir={}", self.folder.join("profile").display()),
            ]);
        }
        assert!(open.arg(address).status().unwrap().success());
    }

    /// Whether a look or a press goes by the page as it was. Of two rounds one asks for the button as it was.
    fn goes_by(&self, what: &str, n: usize, was: u64, from: usize) {
        let changed = said(from, "changed ", 10_000).expect("it didn't come back as it was kept");
        let began = clock::now();
        let look = self.look().text;
        let looked = clock::now().since(began);
        let old = look.contains(&format!("\"Buy {was}\""));
        let want = if n.is_multiple_of(2) { was } else { number(&changed) };
        let pressed = mark();
        let out = self.act(&json!([{"do": "click", "target": format!("Buy {want}")}]));
        let heard = said(pressed, "pressed ", 500);
        let right = (number(&changed) == want).then(|| format!("pressed {want} {want}"));
        let wrong = heard.is_some() && heard != right;
        println!(
            "       {what}, {n}, is {changed}, was {was}: told as it was {old}, the look took {looked:?}, wanted {want}, heard {heard:?}"
        );
        self.wrong.set(self.wrong.get() + usize::from(old) + usize::from(wrong));
        assert!(self.planted || !old && heard == right, "{heard:?}: {look}\n{}", out.text);
        assert!(said(from, "free", 5000).is_some(), "it wasn't busy");
    }

    /// By the agent's own two steps, and by the person, whom the agent doesn't see: it has read the same page before and after.
    pub(super) fn back(&self, port: u16) {
        self.opens(&format!("http://127.0.0.1:{port}/kept"));
        self.until("\"Buy 500\"");
        let mut was = 500;
        for person in [false, true] {
            let click = |name: &str| {
                if person {
                    raw::press(&raw::find(self.pid, "AXButton", name).expect("no such button"));
                } else {
                    let out = self.act(&json!([{"do": "click", "target": name}]));
                    assert!(!out.failed, "{}", out.text);
                }
            };
            let what = if person { "back, by the person" } else { "back, by the agent" };
            for n in 0..self.rounds {
                self.look();
                let (left, began) = (mark(), clock::now());
                click("Leave it");
                said(left, "away", 10_000).expect("it wasn't left");
                let took = clock::now().since(began);
                pause(600);
                let from = mark();
                click("Return");
                println!("       {what}, {n}: leaving took {took:?}");
                self.goes_by(what, n, was, from);
                was += 1;
            }
            self.row(what);
        }
    }

    /// Chrome alone does this. A round counts only if the page says that it was ready ahead.
    pub(super) fn ahead(&self, port: u16) {
        for n in 0..self.rounds / 2 {
            let from = mark();
            let slow = if n % 4 < 2 { 500 } else { 2000 };
            self.opens(&format!("http://127.0.0.1:{port}/before?{slow}"));
            said(from, "readied", 10_000).expect("Chrome didn't make it ready");
            self.until("\"Go on\"");
            let from = mark();
            let out = self.act(&json!([{"do": "click", "target": "Go on"}]));
            assert!(!out.failed, "{}", out.text);
            self.goes_by("made ready ahead", n, 700, from);
        }
        self.row("made ready ahead");
    }

    /// The look alone, right after the person has brought the window back.
    pub(super) fn looks(&self) {
        for (what, minimised) in [("covered, then a look", false), ("minimised, then a look", true)] {
            for n in 0..self.rounds / 2 {
                SLOW.store(if n % 4 < 2 { 500 } else { 2000 }, SeqCst);
                let (from, was) = (mark(), self.now());
                if minimised {
                    raw::minimises(self.pid, true)
                } else {
                    self.covers()
                }
                said(from, "changed ", 10_000).expect("the page wasn't hidden");
                pause(300);
                if minimised {
                    raw::minimises(self.pid, false)
                } else {
                    self.uncovers()
                }
                said(from, "seen", 10_000).expect("it wasn't seen again");
                self.goes_by(what, n, was, from);
                pause(300);
            }
            self.row(what);
        }
    }
}
