//! A brief with its files, and a run of the tool on the practice copy.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use app_store::apple::Pace;
use app_store::wire::Wire;
use app_store::{Outside, run};
use serde_json::{Value, json};

use asc::api::store::{OURS, to};
use asc::api::{Fake, key};

pub(crate) const PASSWORD: &str = "correct-horse-battery";
pub(crate) const FAST: Pace = Pace { look: Duration::ZERO, limited: Duration::ZERO, tries: 6 };

/// A folder with a brief and its pictures, gone afterwards.
pub(crate) struct Desk {
    pub(crate) dir: PathBuf,
    /// Its clock, in seconds.
    pub(crate) now: Cell<u64>,
}

/// Every secret the brief names.
pub(crate) fn secret(name: &str) -> Option<String> {
    match name {
        "ASC_KEY" => Some(key()),
        "DEMO_NAME" => Some("reviewer-1".to_owned()),
        "DEMO_PASSWORD" => Some(PASSWORD.to_owned()),
        _ => None,
    }
}

impl Desk {
    /// Every part said, in two languages.
    pub(crate) fn new() -> Desk {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("app-store-test-{}-{n}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let desk = Desk { dir, now: Cell::new(1_000_000_000) };
        for (name, side) in [("one", 1), ("two", 2), ("eins", 3)] {
            fs::write(desk.dir.join(format!("{name}.png")), png(1290, 2796, side)).unwrap();
        }
        fs::write(desk.dir.join("tour.mp4"), "\0\0\0\x11ftypnot a film").unwrap();
        fs::write(desk.dir.join("brief.toml"), include_str!("brief.toml")).unwrap();
        desk
    }

    /// The same with one text in the brief changed.
    pub(crate) fn with(self, from: &str, to: &str) -> Desk {
        let path = self.dir.join("brief.toml");
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains(from), "the brief has no {from}");
        fs::write(path, text.replacen(from, to, 1)).unwrap();
        self
    }

    pub(crate) fn run(&self, command: &str, fake: &Fake) -> Ran {
        self.run_with(command, fake, &secret)
    }

    /// `store` with the code of an earlier run.
    pub(crate) fn store(&self, code: &str, fake: &Fake) -> Ran {
        self.run_args(&["store", code], fake, &secret)
    }

    /// `submit` with the code of an earlier run.
    pub(crate) fn submit(&self, code: &str, wire: &dyn Wire) -> Ran {
        self.run_args(&["submit", code], wire, &secret)
    }

    pub(crate) fn run_with(&self, command: &str, fake: &Fake, env: &dyn Fn(&str) -> Option<String>) -> Ran {
        self.run_args(&[command], fake, env)
    }

    /// Where the tool keeps what it replaces.
    pub(crate) fn keeps(&self) -> PathBuf {
        self.dir.join("own").join("kept")
    }

    pub(crate) fn run_args(
        &self,
        args: &[&str],
        wire: &dyn Wire,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Ran {
        let outside = Outside {
            env,
            wire: Some(wire),
            pace: FAST,
            now: &|| self.now.get(),
            person: None,
            hidden: app_store::secrets::Secrets::default(),
            programs: app_store::programs::Programs::only_from(self.dir.clone()),
            keeps: Some(self.keeps()),
            page: None,
        };
        let mut said = String::new();
        let mut args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        args.insert(1, self.dir.join("brief.toml").display().to_string());
        let code = run(&args, &outside, &mut |line| said += &format!("{line}\n"));
        Ran { code, said }
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// Every line of what was replaced, run after run.
pub(crate) fn kept(keeps: &std::path::Path) -> Vec<Value> {
    let files = fs::read_dir(keeps).into_iter().flatten().flatten().map(|f| f.path());
    let mut files: Vec<PathBuf> = files.collect();
    files.sort();
    let text: String = files.iter().map(|f| fs::read_to_string(f).unwrap()).collect();
    text.lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

pub(crate) struct Ran {
    pub(crate) code: u8,
    pub(crate) said: String,
}

impl Ran {
    /// The code at its end, for the same command again.
    #[track_caller]
    pub(crate) fn code_said(&self) -> String {
        let line = self.said.lines().find_map(|l| l.strip_prefix("code    "));
        let line = line.unwrap_or_else(|| panic!("no code in:\n{}", self.said));
        line.split_whitespace().next().unwrap().to_owned()
    }

    #[track_caller]
    pub(crate) fn ends(self, code: u8, says: &str) -> Ran {
        assert_eq!(self.code, code, "{}", self.said);
        assert!(self.said.contains(says), "no \"{says}\" in:\n{}", self.said);
        self
    }
}

/// Whether every pair of a fault and a request is tried, which takes minutes of a processor. app-store.yml does so on
/// each pull request that touches this.
pub(crate) fn every() -> bool {
    std::env::var_os("EVERY_FAULT").is_some()
}

/// Whether this pair has its turn. Otherwise one in so many has: the faults change from one request to the next, so
/// that each request still meets some and each fault is still met.
pub(crate) fn turn(pair: usize, of: usize) -> bool {
    every() || pair.is_multiple_of(of)
}

/// Shares the work of a long test among four threads: each takes the moments that leave its number.
pub(crate) fn in_parts(work: impl Fn(&dyn Fn(u32) -> bool) + Sync) {
    std::thread::scope(|scope| {
        for part in 0..4 {
            let work = &work;
            scope.spawn(move || work(&move |at| at % 4 == part));
        }
    });
}

/// The practice copy with build 57 of 1.1 uploaded and processed.
pub(crate) fn apple() -> Fake {
    let fake = Fake::new();
    build(&fake, "VALID", Value::Null);
    fake
}

pub(crate) fn build(fake: &Fake, state: &str, encryption: Value) {
    let about = json!({ "version": "57", "processingState": state, "expired": false,
        "usesNonExemptEncryption": encryption, "buildAudienceType": "APP_STORE_ELIGIBLE" });
    let links = json!({ "app": to("apps", OURS), "preReleaseVersion": to("preReleaseVersions", "IOS 1.1") });
    fake.store.borrow_mut().add(OURS, "builds", about, links);
}

/// What the account holds in the end, without ids, for comparing two runs.
pub(crate) fn result(fake: &Fake) -> Vec<String> {
    let store = fake.store.borrow();
    let name = |id: &str| {
        let t = store.things.iter().find(|t| t.id == id);
        t.map(|t| format!("{} {}{}", t.kind, t.text("locale"), t.text("referenceName"))).unwrap_or_default()
    };
    let count = RefCell::new(BTreeMap::<String, u32>::new());
    let shown =
        store.things.iter().filter(|t| t.kind != "appAssetLibraryPlacementOrderingRequests").map(|t| {
            // Only the order of placements means something, within their slot.
            let slot = ["placementType", "placementGroup"].map(|n| t.text(n)).join(" ");
            let slot = format!("{slot} {}", t.linked("appStoreVersionLocalization"));
            let mut count = count.borrow_mut();
            let place = count.entry(slot).and_modify(|n| *n += 1).or_insert(1);
            let place = if t.kind == "appAssetLibraryPlacements" { *place } else { 0 };
            let links: Vec<String> = t
                .links
                .iter()
                .filter(|(n, _)| *n != "left")
                .map(|(n, l)| {
                    format!(
                        "{n}={}",
                        if l.is_array() { l.to_string() } else { name(l["id"].as_str().unwrap_or("")) }
                    )
                })
                .collect();
            format!("{place} {} {} {links:?}", t.kind, Value::Object(t.attributes.clone()))
        });
    let mut all: Vec<String> = shown.collect();
    all.sort();
    all
}

/// A PNG's head, which is all the tool reads. `side` makes one different from another.
pub(crate) fn png(width: u32, height: u32, side: u8) -> Vec<u8> {
    let head = [&width.to_be_bytes()[..], &height.to_be_bytes(), &[8, 2, 0, 0, 0]].concat();
    [b"\x89PNG\r\n\x1a\n", &13_u32.to_be_bytes()[..], b"IHDR", &head, &[0; 4], &[side; 40]].concat()
}
