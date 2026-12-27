//! What the brief says about building, and the folder a build is made in. Nothing here needs a Mac.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::brief::{Brief, Project};
use crate::check::{Media, basics, open};
use crate::own::inside;
use crate::secrets::sealed;
use crate::trouble::Trouble;

/// How a build may be signed.
const SIGNING: [&str; 3] = ["cloud", "local", "none"];

/// Everything missing or wrong for building.
pub fn check(brief: &Brief, dir: &Path) -> Result<Project, Vec<String>> {
    let mut found = numbers(brief);
    let Some(project) = &brief.project else {
        found.push("project: which Xcode project and scheme, and how is it signed?".to_owned());
        return Err(found);
    };
    let path = dir.join(&project.path);
    // A folder's name may end in "/".
    let kind = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if !["xcodeproj", "xcworkspace"].contains(&kind) {
        found.push(format!("project.path: \"{}\" isn't an .xcodeproj or .xcworkspace", project.path));
    } else if !path.is_dir() {
        found.push(format!("project.path: there is no {}", path.display()));
    }
    if project.scheme.is_empty() {
        found.push("project.scheme: which scheme builds the app?".to_owned());
    }
    if !SIGNING.contains(&project.signing.as_str()) {
        found.push(
            "project.signing: cloud (Apple keeps the certificate, needs the key), local (what this Mac has) \
             or none (only to see whether it builds)"
                .to_owned(),
        );
    }
    if project.signing == "cloud" {
        if project.team_id.is_none() {
            found.push("project.team_id: cloud signing needs the ten characters of the team's ID".to_owned());
        }
        if brief.access.issuer_id.is_none() {
            found.push("access.issuer_id: cloud signing needs a team key, which has one".to_owned());
        }
    }
    if project.profiles.is_some() && project.signing != "local" {
        found.push("project.profiles: only for signing = \"local\"".to_owned());
    }
    if found.is_empty() { Ok(project.clone()) } else { Err(found) }
}

/// The app, the access, the version and the build number, which building and uploading both need.
pub fn numbers(brief: &Brief) -> Vec<String> {
    let mut found = Vec::new();
    basics(brief, &mut found);
    if brief.release.build.is_none() {
        found.push("release.build: which build number? Higher than any before".to_owned());
    }
    found
}

/// The folder of one build, beside the brief.
#[derive(Clone, Debug)]
pub struct Place(pub PathBuf);

/// What was built, written beside it. An upload trusts this and the file's content, not a file's name.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Made {
    /// The app.
    pub bundle_id: String,
    /// `IOS` or `MAC_OS`.
    pub platform: String,
    /// The version read from the archive.
    pub version: String,
    /// The build number read from the archive.
    pub build: String,
    /// The package in `export`.
    pub file: String,
    /// Its content's mark.
    pub mark: String,
    /// Made with the App Store key over all the rest, if there was one: this tool built it and read the rest out of
    /// the archive. Anyone can write the rest.
    #[serde(default)]
    pub seal: Option<String>,
}

impl Made {
    fn sealed(&self, seal: &[u8; 32]) -> String {
        let all = [&self.bundle_id, &self.platform, &self.version, &self.build, &self.file, &self.mark];
        sealed(seal, &serde_json::json!(["built", all]).to_string())
    }
}

impl Place {
    /// `made/IOS-1.1-57` beside the brief.
    pub fn of(brief: &Brief, dir: &Path) -> Place {
        let build = brief.release.build.as_deref().unwrap_or("");
        Place(dir.join("made").join(format!("{}-{}-{build}", brief.app.platform, brief.release.version)))
    }

    /// The archive Xcode makes.
    pub fn archive(&self) -> PathBuf {
        self.0.join("app.xcarchive")
    }

    /// Where Xcode puts the package.
    pub fn export(&self) -> PathBuf {
        self.0.join("export")
    }

    fn receipt(&self) -> PathBuf {
        self.0.join("made.json")
    }

    /// Clears what an earlier build of the same number left, so that nothing old can be taken for new.
    pub fn clear(&self) -> std::io::Result<()> {
        fs::create_dir_all(&self.0)?;
        for old in [self.archive(), self.export()] {
            if old.is_dir() {
                fs::remove_dir_all(old)?;
            }
        }
        if self.receipt().exists() { fs::remove_file(self.receipt()) } else { Ok(()) }
    }

    /// Finds the one package of the export and writes down what it is.
    pub fn keep(&self, brief: &Brief, seal: Option<&[u8; 32]>) -> Result<Media, String> {
        let end = package(&brief.app.platform).0;
        let files = fs::read_dir(self.export()).map_err(|e| format!("Xcode exported nothing: {e}"))?;
        let packages: Vec<PathBuf> =
            files.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == end)).collect();
        let [one] = &packages[..] else {
            return Err(format!("Xcode exported {} .{end} files, and it takes one", packages.len()));
        };
        let media = open(one).map_err(|e| format!("{}: {e}", one.display()))?;
        let file = one.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let mut made = made(brief, file, &media);
        made.seal = seal.map(|s| made.sealed(s));
        let text = serde_json::to_string_pretty(&made).unwrap_or_default();
        fs::write(self.receipt(), text).map_err(|e| format!("made.json: {e}"))?;
        Ok(media)
    }

    /// The package of an earlier `build`, if it is the brief's and nobody changed it since. And whether its seal shows
    /// that this tool built it.
    pub fn package(&self, brief: &Brief, seal: &[u8; 32]) -> Result<(Media, bool), Trouble> {
        let again = "Run app-store build first, or put the folder here that it made on another Mac";
        let receipt = self.receipt();
        let text = fs::read_to_string(&receipt)
            .map_err(|_| Trouble::Failed(format!("there is no {}. {again}", receipt.display())))?;
        let was: Made = serde_json::from_str(&text)
            .map_err(|e| Trouble::Failed(format!("{}: {e}. {again}", receipt.display())))?;
        // Only a name, never a way out of the folder.
        let name = Path::new(&was.file).file_name().unwrap_or_default();
        let file = self.export().join(name);
        let media = inside(&self.export(), &name.to_string_lossy()).and_then(|f| open(&f));
        let media = media.map_err(|e| Trouble::Failed(format!("{}: {e}. {again}", file.display())))?;
        let mut want = made(brief, name.to_string_lossy().into_owned(), &media);
        want.seal.clone_from(&was.seal);
        if was != want {
            return Err(Trouble::OutOfBounds(format!(
                "{} holds {} {} ({}) of {}, or its package was changed since. The brief says {} {} ({}) of {}",
                self.0.display(),
                was.platform,
                was.version,
                was.build,
                was.bundle_id,
                want.platform,
                want.version,
                want.build,
                want.bundle_id
            )));
        }
        let sealed = was.seal.as_ref() == Some(&want.sealed(seal));
        Ok((media, sealed))
    }
}

fn made(brief: &Brief, file: String, media: &Media) -> Made {
    Made {
        bundle_id: brief.app.bundle_id.clone(),
        platform: brief.app.platform.clone(),
        version: brief.release.version.clone(),
        build: brief.release.build.clone().unwrap_or_default(),
        file,
        mark: media.mark.clone(),
        seal: None,
    }
}

/// How a platform's package ends, and Apple's word for its type.
pub fn package(platform: &str) -> (&'static str, &'static str) {
    if platform == "MAC_OS" { ("pkg", "com.apple.pkg") } else { ("ipa", "com.apple.ipa") }
}
