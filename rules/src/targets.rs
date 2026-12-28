//! Test files nobody runs. With `autotests = false` cargo builds only the targets a manifest lists, and says
//! nothing of a file that isn't one: `cargo test` stays green without it.

use std::collections::{BTreeMap, BTreeSet};

use crate::File;

/// Files in a crate's `tests/` that are neither a target its manifest lists nor a module of one, or of the crate itself.
pub(crate) fn check(files: &[File]) -> Vec<String> {
    let texts: BTreeMap<&str, &str> = files.iter().map(|f| (f.path.as_str(), f.text.as_str())).collect();
    let mut found = Vec::new();
    for (path, manifest) in &texts {
        let Some(home) = path.strip_suffix("Cargo.toml") else { continue };
        if !keys(manifest).any(|k| k == ("[package]", "autotests", "false")) {
            continue;
        }
        let mut built = BTreeSet::new();
        let itself = [format!("{home}src/lib.rs"), format!("{home}src/main.rs")];
        for target in listed(home, manifest).into_iter().chain(itself) {
            follow(&target, true, &texts, &mut built);
        }
        let tests = format!("{home}tests/");
        let left = texts.keys().filter(|p| p.starts_with(&tests) && p.ends_with(".rs"));
        found.extend(left.filter(|p| !built.contains(**p)).map(|p| {
            format!("{p}: no test target, so it is never built or run; list it under `[[test]]` in {path}")
        }));
    }
    found
}

/// Each `key = value` with the table it stands in, without quotes and comments.
fn keys(manifest: &str) -> impl Iterator<Item = (&str, &str, &str)> {
    let mut table = "";
    manifest.lines().filter_map(move |line| {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') {
            table = line;
            return None;
        }
        let (key, value) = line.split_once('=')?;
        Some((table, key.trim(), value.trim().trim_matches(['"', '\''])))
    })
}

/// Where the listed targets begin. A test without a path is found by its name, in one of two places.
fn listed(home: &str, manifest: &str) -> Vec<String> {
    let mut all = Vec::new();
    for (table, key, value) in keys(manifest) {
        match (table, key) {
            (t, "path") if t.starts_with("[[") => all.push(format!("{home}{value}")),
            ("[[test]]", "name") => {
                all.push(format!("{home}tests/{value}.rs"));
                all.push(format!("{home}tests/{value}/main.rs"));
            }
            _ => {}
        }
    }
    all
}

/// This file and the modules it names, if it is there.
fn follow(path: &str, begins: bool, texts: &BTreeMap<&str, &str>, built: &mut BTreeSet<String>) {
    let Some(text) = texts.get(path) else { return };
    if !built.insert(path.to_owned()) {
        return;
    }
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = name.trim_end_matches(".rs");
    let under = if begins || stem == "mod" { folder.to_owned() } else { format!("{folder}/{stem}") };
    let mut said = None;
    for line in text.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("#[path = \"") {
            said = rest.split('"').next();
        } else if let Some(module) = module(line) {
            match said.take() {
                Some(place) => follow(&joined(folder, place), true, texts, built),
                None => {
                    follow(&format!("{under}/{module}.rs"), false, texts, built);
                    follow(&format!("{under}/{module}/mod.rs"), false, texts, built);
                }
            }
        }
    }
}

/// A path as seen from a folder, without its `..`.
fn joined(folder: &str, place: &str) -> String {
    let mut parts: Vec<&str> = folder.split('/').collect();
    for part in place.split('/') {
        if part == ".." {
            parts.pop();
        } else {
            parts.push(part);
        }
    }
    parts.join("/")
}

/// The name in `mod name;`, public or not.
fn module(line: &str) -> Option<&str> {
    let line = line.split("//").next()?.trim();
    let (before, name) = line.strip_suffix(';')?.rsplit_once(' ')?;
    (before == "mod" || before.starts_with("pub") && before.ends_with(" mod")).then_some(name)
}
