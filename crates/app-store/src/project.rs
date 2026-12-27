//! What the brief says about building. The building itself is in `xcode-build`, which knows no brief.

use std::path::Path;

pub use xcode_build::project::{Place, Project, Wanted, package};

use crate::brief::Brief;
use crate::check::basics;

/// Everything missing or wrong for building.
pub fn check(brief: &Brief, dir: &Path) -> Result<Project, Vec<String>> {
    let mut found = numbers(brief);
    let Some(project) = &brief.project else {
        found.push("project: which Xcode project and scheme, and how is it signed?".to_owned());
        return Err(found);
    };
    found.extend(project.gaps(dir, brief.access.issuer_id.is_some()));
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

/// The one build that the brief is about.
pub fn wanted(brief: &Brief) -> Wanted<'_> {
    Wanted {
        bundle_id: &brief.app.bundle_id,
        platform: &brief.app.platform,
        version: &brief.release.version,
        build: brief.release.build.as_deref().unwrap_or(""),
    }
}

#[cfg(test)]
mod tests {
    /// Only `xcode_build::programs` does, which gives them few of our variables.
    #[test]
    fn nothing_here_starts_a_program_itself() {
        let sources = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for file in std::fs::read_dir(sources).unwrap().flatten().map(|f| f.path()) {
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            assert!(!text.contains(concat!("Command", "::new")), "{}", file.display());
        }
    }
}
