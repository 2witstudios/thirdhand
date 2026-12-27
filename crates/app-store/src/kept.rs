//! What `fill` found and replaced, in a file beside the brief, so that it can be put back. And what it wrote itself,
//! so that the person is asked before it replaces what somebody else did.
//!
//! What the tool wrote is kept only as a seal made with the App Store key. So nobody without the key can pass a text
//! off as the tool's own, and nobody can guess a text from its seal.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::apple::Apple;
use crate::brief::Brief;
use crate::moment;
use crate::plan::{Act, Change, Write};
use crate::trouble::Trouble;

/// Apple puts these there itself, so they are nobody's work.
const UNTOUCHED: [&str; 3] = ["", "NONE", "AFTER_APPROVAL"];

/// The file, and what is known from it.
pub(crate) struct Kept {
    path: PathBuf,
    seal: [u8; 32],
    app: String,
    version: String,
    own: RefCell<BTreeSet<String>>,
}

impl Kept {
    /// `Notes.toml` has `Notes.kept.jsonl` beside it. There is none before the first write.
    pub(crate) fn open(brief_path: &Path, apple: &Apple<'_>, brief: &Brief) -> Result<Kept, Trouble> {
        let path = brief_path.with_extension("kept.jsonl");
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(Trouble::Failed(format!("{}: {e}", path.display()))),
        };
        let lines = text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok());
        let own = lines.filter_map(|l| l["wrote"].as_str().map(str::to_owned)).collect();
        let app = format!("{} {}", brief.app.bundle_id, brief.app.platform);
        let version = brief.release.version.clone();
        Ok(Kept { path, seal: apple.seal(), app, version, own: RefCell::new(own) })
    }

    /// The file's name, for people.
    pub(crate) fn name(&self) -> String {
        self.path.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }

    /// Those of its changes that replace something this tool didn't write.
    pub(crate) fn foreign<'w>(&self, write: &'w Write) -> Vec<&'w Change> {
        let own = self.own.borrow();
        replaced(write).filter(|c| !own.contains(&self.sealed(field(c), &c.have))).collect()
    }

    /// Notes what this write replaces, and that what it puts there is ours. Comes before the write is sent: what
    /// can't be kept isn't replaced.
    pub(crate) fn note(&self, write: &Write, now: u64) -> Result<usize, Trouble> {
        if !fills(write) {
            return Ok(0);
        }
        let mut lines = String::new();
        let mut count = 0;
        for change in replaced(write) {
            let was = if change.what.contains("password") { json!("not kept") } else { change.have.clone() };
            let line = json!({ "at": moment::said(now), "app": self.app, "version": self.version,
                "replaced": change.what, "was": was });
            lines += &format!("{line}\n");
            count += 1;
        }
        for change in write.changes.iter().filter(|c| filled(&c.want)) {
            let seal = self.sealed(field(change), &change.want);
            if self.own.borrow_mut().insert(seal.clone()) {
                lines += &format!("{}\n", json!({ "wrote": seal }));
            }
        }
        self.append(&lines).map_err(|e| {
            Trouble::Failed(format!(
                "what is there now couldn't be kept, so it isn't replaced: {}: {e}",
                self.path.display()
            ))
        })?;
        Ok(count)
    }

    fn append(&self, lines: &str) -> std::io::Result<()> {
        let mut options = OpenOptions::new();
        options.append(true).create(true);
        // It can hold the name and phone number for App Review.
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&self.path)?;
        file.write_all(lines.as_bytes())?;
        file.sync_all()
    }

    fn sealed(&self, field: &str, value: &Value) -> String {
        let text = json!([self.app, field, value]).to_string();
        let inner = Sha256::new().chain_update(self.seal).chain_update(text).finalize();
        let outer = Sha256::new().chain_update(self.seal).chain_update(inner).finalize();
        outer.iter().map(|b| format!("{b:02x}")).collect()
    }
}

/// Whether it fills in the version or the app's details. Testers and the encryption answer have questions of their own.
fn fills(write: &Write) -> bool {
    match &write.act {
        Act::Send { path, .. } => {
            let other = ["/v1/betaGroups/", "/v1/builds/", "/v1/appAssetLibraryPlacementOrderingRequests"];
            !other.iter().any(|o| path.starts_with(o))
        }
        Act::Upload { .. } => false,
    }
}

fn replaced(write: &Write) -> impl Iterator<Item = &Change> {
    write.changes.iter().filter(|c| fills(write) && filled(&c.have))
}

fn filled(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => false,
        Value::String(s) => !UNTOUCHED.contains(&s.as_str()),
        _ => true,
    }
}

/// A picture belongs to its slot, whatever its place there is called.
fn field(change: &Change) -> &str {
    change.what.split(": ").next().unwrap_or("")
}
