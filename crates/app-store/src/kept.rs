//! What `fill` found and replaced, in a file beside the brief, so that it can be put back. And what it wrote itself,
//! so that the person is asked before it replaces what somebody else did.
//!
//! What the tool wrote is kept only as a seal made with the App Store key, once Apple has taken it. So nobody without
//! the key can pass a text off as the tool's own, and nobody can guess a text from its seal.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::apple::Apple;
use crate::brief::Brief;
use crate::moment;
use crate::plan::{Act, Change, Write};
use crate::secrets::sealed;
use crate::trouble::Trouble;

/// The file, and what is known from it.
pub(crate) struct Kept<'a> {
    path: PathBuf,
    apple: &'a Apple<'a>,
    seal: [u8; 32],
    app: String,
    version: String,
    own: RefCell<BTreeSet<String>>,
}

impl<'a> Kept<'a> {
    /// `Notes.toml` has `Notes.kept.jsonl` beside it. There is none before the first write.
    pub(crate) fn open(brief_path: &Path, apple: &'a Apple<'a>, brief: &Brief) -> Result<Kept<'a>, Trouble> {
        let path = brief_path.with_extension("kept.jsonl");
        let mut text = String::new();
        let read = file(&path, false).and_then(|f| f.map_or(Ok(0), |mut f| f.read_to_string(&mut text)));
        read.map_err(|e| Trouble::Failed(format!("{}: {e}", path.display())))?;
        let lines = text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok());
        let own = lines.filter_map(|l| l["wrote"].as_str().map(str::to_owned)).collect();
        let app = format!("{} {}", brief.app.bundle_id, brief.app.platform);
        let version = brief.release.version.clone();
        Ok(Kept { path, apple, seal: apple.seal(), app, version, own: RefCell::new(own) })
    }

    /// The file's name, for people.
    pub(crate) fn name(&self) -> String {
        self.path.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }

    /// Whether this app was filled in with this brief before, by the person or with their yes.
    pub(crate) fn knows_app(&self) -> bool {
        self.own.borrow().contains(&self.sealed("the app", &Value::Null))
    }

    /// From now on it is known.
    pub(crate) fn know_app(&self) -> Result<(), Trouble> {
        self.seal(self.sealed("the app", &Value::Null))
    }

    /// Those of its changes that replace something this tool didn't write.
    pub(crate) fn foreign<'w>(&self, write: &'w Write) -> Vec<&'w Change> {
        write.changes.iter().filter(|c| fills(write) && self.is_foreign(c)).collect()
    }

    /// Whether this replaces something this tool didn't write.
    pub(crate) fn is_foreign(&self, change: &Change) -> bool {
        replaces(change) && !self.own.borrow().contains(&self.sealed(field(&change.what), &change.have))
    }

    /// Notes what this write replaces. Comes before the write is sent: what can't be kept isn't replaced.
    pub(crate) fn note(&self, write: &Write, now: u64) -> Result<usize, Trouble> {
        let mut lines = String::new();
        let mut count = 0;
        for change in write.changes.iter().filter(|c| fills(write) && replaces(c)) {
            // The brief's folder isn't where an account belongs.
            let secret = change.what.contains("password") || change.what.contains("demo name");
            let was = if secret { json!("not kept") } else { self.apple.hidden(&change.have) };
            let line = json!({ "at": moment::said(now), "app": self.app, "version": self.version,
                "replaced": change.what, "was": was });
            lines += &format!("{line}\n");
            count += 1;
        }
        self.append(&lines)?;
        Ok(count)
    }

    /// Apple has these from this tool, word for word.
    pub(crate) fn own<'c>(&self, changes: impl Iterator<Item = &'c Change>) -> Result<(), Trouble> {
        for change in changes.filter(|c| !empty(&c.want)) {
            self.seal(self.sealed(field(&change.what), &change.want))?;
        }
        Ok(())
    }

    fn seal(&self, seal: String) -> Result<(), Trouble> {
        if self.own.borrow().contains(&seal) {
            return Ok(());
        }
        self.append(&format!("{}\n", json!({ "wrote": seal })))?;
        self.own.borrow_mut().insert(seal);
        Ok(())
    }

    fn append(&self, lines: &str) -> Result<(), Trouble> {
        if lines.is_empty() {
            return Ok(());
        }
        self.write(lines).map_err(|e| {
            Trouble::Failed(format!(
                "what is there now couldn't be kept, so it isn't replaced: {}: {e}",
                self.path.display()
            ))
        })
    }

    fn write(&self, lines: &str) -> std::io::Result<()> {
        let mut file = file(&self.path, true)?.ok_or_else(|| std::io::Error::other("it is gone"))?;
        let end = file.seek(SeekFrom::End(0))?;
        // Half a line, as a full disk leaves it, would take the next one with it.
        let mut last = [b'\n'];
        if end > 0 {
            file.seek(SeekFrom::Start(end - 1))?;
            file.read_exact(&mut last)?;
        }
        let lines = if last == [b'\n'] { lines.to_owned() } else { format!("\n{lines}") };
        file.write_all(lines.as_bytes())?;
        file.sync_all()?;
        let mut there = String::new();
        file.seek(SeekFrom::Start(end))?;
        file.read_to_string(&mut there)?;
        if there == lines { Ok(()) } else { Err(std::io::Error::other("it doesn't hold what was written")) }
    }

    fn sealed(&self, field: &str, value: &Value) -> String {
        sealed(&self.seal, &json!([self.app, field, value]).to_string())
    }
}

/// Opens the file itself, and nothing that a link or a pipe in its place leads to. None when there is none.
fn file(path: &Path, make: bool) -> std::io::Result<Option<File>> {
    let mut options = OpenOptions::new();
    options.read(true).append(make);
    let there = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound && !make => return Ok(None),
        // `create_new` follows no link either.
        Err(e) if e.kind() == ErrorKind::NotFound => {
            // It can hold the name and phone number for App Review.
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            return options.create_new(true).open(path).map(Some);
        }
        there => there?,
    };
    if !there.is_file() {
        return Err(std::io::Error::other("something else than a file is in its place"));
    }
    let file = options.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        let now = file.metadata()?;
        if (now.dev(), now.ino(), now.nlink()) != (there.dev(), there.ino(), 1) {
            return Err(std::io::Error::other("another file was put in its place"));
        }
    }
    Ok(Some(file))
}

/// Whether it fills in the version or the app's details. Testers and the encryption answer have questions of their own.
pub(crate) fn fills(write: &Write) -> bool {
    match &write.act {
        Act::Send { path, .. } => {
            !["/v1/betaGroups/", "/v1/builds/"].iter().any(|other| path.starts_with(other))
        }
        Act::Upload { .. } => false,
    }
}

/// Whether this takes something away. "NONE" and "no" are answers too: nothing shows who gave them.
fn replaces(change: &Change) -> bool {
    !empty(&change.have) && (change.what != "phased" || change.have != Value::Bool(false))
}

fn empty(value: &Value) -> bool {
    value.is_null() || value == ""
}

/// Whether Apple puts this there itself when a version is made. It is kept and counted, and alone it is no reason to
/// ask: before submitting, the person hears when the version goes out.
pub(crate) fn from_apple(change: &Change) -> bool {
    change.what == "release" && change.have == "AFTER_APPROVAL"
}

/// A picture belongs to its slot, whatever its place there is called.
pub(crate) fn field(what: &str) -> &str {
    what.split(": ").next().unwrap_or("")
}
