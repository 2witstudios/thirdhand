//! A real file for the page of the shop, and its window brought to it.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use engine::Outcome;
use engine::rules::{Answer, Rule, What, Where};
use hands::{Action, Site};
use serde_json::json;

use super::super::common::{Desk, SITE, allows};
use super::{DIALOG, desk};

pub(crate) const PHOTO: &str = "Photo: No file chosen";
pub(crate) const CANCEL: u64 = 8;

/// A real file, and the way to it through a link to its folder. All of it goes with this.
pub(crate) struct Made {
    pub(crate) at: PathBuf,
    pub(crate) real: String,
    pub(crate) way: String,
}

impl Made {
    pub(crate) fn new() -> Made {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let name = format!("together-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let at = std::env::temp_dir().join(name);
        std::fs::create_dir_all(at.join("real")).unwrap();
        let at = at.canonicalize().unwrap();
        std::fs::write(at.join("real/proof.txt"), "x").unwrap();
        std::os::unix::fs::symlink(at.join("real"), at.join("way")).unwrap();
        let path = |of: &str| at.join(of).join("proof.txt").to_str().unwrap().to_owned();
        Made { real: path("real"), way: path("way"), at }
    }

    /// The page, with the button asked about and a window that comes to a file at the third try.
    pub(crate) fn desk(&self) -> Desk {
        let mut desk = desk();
        desk.caller.kept.retain(|rule| rule.id != "unclear");
        desk.caller.kept.push(allows("sites", None, Where::AnySite));
        let mut world = desk.fake.world();
        let opens = world.apps[0].opens.as_mut().unwrap();
        (opens.bare, opens.way) = (true, Some(3));
        opens.disk.extend([&self.real, &self.way].map(|path| (path.clone(), self.real.clone())));
        drop(world);
        desk.person.yes.store(true, Ordering::Relaxed);
        desk
    }

    /// Whatever comes of it, the agent doesn't hear where its path leads.
    pub(crate) fn choose(&self, desk: &Desk) -> Outcome {
        let out = desk.does(&[("choose", PHOTO, &self.way)]);
        assert!(!out.text.contains(&self.real), "{}", out.text);
        out
    }

    pub(crate) fn folder(&self, button: &str) -> Rule {
        let folder = self.at.join("real/").to_str().unwrap().to_owned();
        Rule {
            control: Some(button.into()),
            exactly: Some(json!({ "folder": folder }).to_string()),
            ..allows("folder", Some(What::Upload), Where::Site(Site::Host(SITE.into())))
        }
    }

    pub(crate) fn both(&self) -> String {
        format!(", and give the website the file “{}”", self.real)
    }
}

impl Drop for Made {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.at);
    }
}

pub(crate) fn never(what: What) -> Rule {
    Rule { answer: Answer::Never, ..allows("no", Some(what), Where::AnySite) }
}

/// How often this control was pressed.
pub(crate) fn presses(desk: &Desk, n: u64) -> usize {
    let its = |a: &Action| matches!(a, Action::Press(c) if c.id.0 == 1_000 + n);
    desk.fake.world().journal.iter().filter(|e| its(&e.action)).count()
}

pub(crate) fn is_open(desk: &Desk) -> bool {
    !desk.fake.world().apps[0].nth(DIALOG).unwrap().hidden
}
