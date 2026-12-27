//! How an app is built, and the folder a build is made in. Nothing here needs a Mac.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::file::{Found, inside};
use crate::trouble::Trouble;

/// How a build may be signed.
const SIGNING: [&str; 3] = ["cloud", "local", "none"];

/// How the app is built.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    /// The `.xcodeproj` or `.xcworkspace`, seen from the brief.
    pub path: String,
    /// The scheme that builds the app.
    pub scheme: String,
    /// If it isn't the one the scheme archives with.
    pub configuration: Option<String>,
    /// The team's ten characters.
    pub team_id: Option<String>,
    /// `cloud`, `local` or `none`.
    pub signing: String,
    /// For manual signing: the profile's name for each bundle ID.
    pub profiles: Option<BTreeMap<String, String>>,
}

impl Project {
    /// Everything wrong with it, seen from the folder of the brief. `issuer` is whether the key belongs to a team.
    pub fn gaps(&self, dir: &Path, issuer: bool) -> Vec<String> {
        let mut found = Vec::new();
        let path = dir.join(&self.path);
        // A folder's name may end in "/".
        let kind = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !["xcodeproj", "xcworkspace"].contains(&kind) {
            found.push(format!("project.path: \"{}\" isn't an .xcodeproj or .xcworkspace", self.path));
        } else if !path.is_dir() {
            found.push(format!("project.path: there is no {}", path.display()));
        }
        if self.scheme.is_empty() {
            found.push("project.scheme: which scheme builds the app?".to_owned());
        }
        if !SIGNING.contains(&self.signing.as_str()) {
            found.push(
                "project.signing: cloud (Apple keeps the certificate, needs the key), local (what this Mac has) \
                 or none (only to see whether it builds)"
                    .to_owned(),
            );
        }
        if self.signing == "cloud" {
            if self.team_id.is_none() {
                found.push(
                    "project.team_id: cloud signing needs the ten characters of the team's ID".to_owned(),
                );
            }
            if !issuer {
                found.push("access.issuer_id: cloud signing needs a team key, which has one".to_owned());
            }
        }
        if self.profiles.is_some() && self.signing != "local" {
            found.push("project.profiles: only for signing = \"local\"".to_owned());
        }
        found
    }
}

/// What is to be built. The archive has to hold exactly this.
#[derive(Clone, Copy, Debug)]
pub struct Wanted<'a> {
    /// The app.
    pub bundle_id: &'a str,
    /// `IOS` or `MAC_OS`.
    pub platform: &'a str,
    /// The version.
    pub version: &'a str,
    /// The build number.
    pub build: &'a str,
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
}

impl Place {
    /// `made/IOS-1.1-57` beside the brief.
    pub fn of(wanted: &Wanted<'_>, dir: &Path) -> Place {
        let Wanted { platform, version, build, .. } = wanted;
        Place(dir.join("made").join(format!("{platform}-{version}-{build}")))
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
    pub fn keep(&self, wanted: &Wanted<'_>) -> Result<Found, String> {
        let end = package(wanted.platform).0;
        let files = fs::read_dir(self.export()).map_err(|e| format!("Xcode exported nothing: {e}"))?;
        let packages: Vec<PathBuf> =
            files.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == end)).collect();
        let [one] = &packages[..] else {
            return Err(format!("Xcode exported {} .{end} files, and it takes one", packages.len()));
        };
        let file = one.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let found = inside(&self.export(), &file).map_err(|e| format!("{}: {e}", one.display()))?;
        let text = serde_json::to_string_pretty(&made(wanted, file, &found)).unwrap_or_default();
        fs::write(self.receipt(), text).map_err(|e| format!("made.json: {e}"))?;
        Ok(found)
    }

    /// The package of an earlier `build`, if it is the brief's and nobody changed it since.
    pub fn package(&self, wanted: &Wanted<'_>) -> Result<Found, Trouble> {
        let again = "Run app-store build first, or put the folder here that it made on another Mac";
        let receipt = self.receipt();
        let text = fs::read_to_string(&receipt)
            .map_err(|_| Trouble::Failed(format!("there is no {}. {again}", receipt.display())))?;
        let was: Made = serde_json::from_str(&text)
            .map_err(|e| Trouble::Failed(format!("{}: {e}. {again}", receipt.display())))?;
        // Only a name, never a way out of the folder.
        let name = Path::new(&was.file).file_name().unwrap_or_default();
        let file = self.export().join(name);
        let found = inside(&self.export(), &name.to_string_lossy());
        let found = found.map_err(|e| Trouble::Failed(format!("{}: {e}. {again}", file.display())))?;
        let want = made(wanted, name.to_string_lossy().into_owned(), &found);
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
        Ok(found)
    }
}

fn made(wanted: &Wanted<'_>, file: String, found: &Found) -> Made {
    Made {
        bundle_id: wanted.bundle_id.to_owned(),
        platform: wanted.platform.to_owned(),
        version: wanted.version.to_owned(),
        build: wanted.build.to_owned(),
        file,
        mark: found.mark.clone(),
    }
}

/// How a platform's package ends, and Apple's word for its type.
pub fn package(platform: &str) -> (&'static str, &'static str) {
    if platform == "MAC_OS" { ("pkg", "com.apple.pkg") } else { ("ipa", "com.apple.ipa") }
}
