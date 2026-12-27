//! What a crate depends on: few things, each with a reason beside it.

use crate::{ALONE, KNOWS_MAC_APP, MOST_DEPENDENCIES};

/// Findings in one `Cargo.toml`.
pub(crate) fn check(path: &str, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let (mut inside, mut ships, mut count, mut reason) = (false, false, 0, false);
    for (n, line) in (1..).zip(text.lines()) {
        let line = line.trim();
        if line.starts_with('[') {
            let table = line.trim_matches(['[', ']']);
            inside = table.ends_with("dependencies");
            ships = inside && !table.ends_with("dev-dependencies");
            if !inside && table.contains("dependencies.") {
                found.push(format!(
                    "{path}:{n}: write a dependency on one line, so its reason can stand by it"
                ));
            }
        } else if ships && fake(line) {
            found.push(format!("{path}:{n}: `hands` is for tests, so only `dev-dependencies` can have it"));
        } else if inside && !line.is_empty() && !line.starts_with('#') {
            let name = line.split(['=', '.', ' ']).next().unwrap_or(line);
            if let Some(alone) = ALONE.iter().find(|alone| path.starts_with(**alone) && ours(line)) {
                found.push(format!(
                    "{path}:{n}: {alone} depends on \"{name}\", and on no crate of ours it may"
                ));
            }
            if !path.starts_with(KNOWS_MAC_APP) && names(line, "mac-app") {
                found.push(format!("{path}:{n}: only {KNOWS_MAC_APP} may use `mac-app`"));
            }
            if local(line) {
                continue;
            }
            count += 1;
            if !reason && !line.contains(" # ") {
                found.push(format!("{path}:{n}: \"{name}\" has no reason; say in a comment why we need it"));
            }
        }
        reason = line.starts_with("# ");
    }
    if count > MOST_DEPENDENCIES {
        found.push(format!("{path}: {count} direct dependencies, and {MOST_DEPENDENCIES} is the most"));
    }
    if path.starts_with("crates/") && !text.contains("[lints") {
        found.push(format!("{path}: no lints; add `[lints]` with `workspace = true`"));
    }
    found
}

/// The fake desktop.
fn fake(line: &str) -> bool {
    names(line, "hands")
}

/// Whether this line has that crate of ours, by whatever name it is used.
fn names(line: &str, which: &str) -> bool {
    let line = line.split(" # ").next().unwrap_or(line);
    !line.starts_with('#') && line.split(|c: char| !c.is_alphanumeric() && c != '-').any(|w| w == which)
}

/// One of our own crates, however it is written: the workspace names no others.
fn ours(line: &str) -> bool {
    line.contains("path") || line.contains("workspace")
}

/// One of our own crates, which needs no reason.
fn local(line: &str) -> bool {
    line.contains("path =") || line.starts_with("engine") || line.starts_with("hands")
}
