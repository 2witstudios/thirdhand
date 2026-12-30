//! Each rule, broken on purpose in a small copy of the layout. `breaks.sh` does the same to the real one.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// A folder that is gone afterwards.
struct Tree(PathBuf);

impl Tree {
    fn new(name: &str) -> Tree {
        let root = std::env::temp_dir().join(format!("rules-{}-{name}", std::process::id()));
        let tree = Tree(root);
        fs::create_dir_all(&tree.0).unwrap();
        tree.git(&["init", "-q"]);
        tree.write(".gitignore", "build/\ntarget/\n");
        tree.write("crates/engine/Cargo.toml", "[package]\n[lints]\nworkspace = true\n[dependencies]\n");
        tree.write(
            "crates/engine/src/lib.rs",
            "//! Apps have windows, and a machine has an edgeless screen.\n",
        );
        tree
    }

    fn git(&self, args: &[&str]) {
        assert!(Command::new("git").arg("-C").arg(&self.0).args(args).status().unwrap().success());
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// The one finding there is after writing this file.
    fn breaks(&self, path: &str, text: &str) -> String {
        assert_eq!(rules::check(&self.0), Vec::<String>::new(), "sound before");
        self.write(path, text);
        let found = rules::check(&self.0);
        assert_eq!(found.len(), 1, "{found:?}");
        found[0].clone()
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[track_caller]
fn says(found: &str, words: &str) {
    assert!(found.contains(words), "{found}");
}

/// What a hosted test waits for has to be there, a file or a folder, or it would never run again and nobody would see.
#[test]
fn a_test_that_waits_for_a_file_that_is_gone() {
    let list = "crates/mac/tests/mac/files.txt";
    let tree = Tree::new("watched");
    tree.write("crates/mac/src/front/back.rs", "// a\n");
    tree.write(list, "# Why.\n\ncrates/mac/src/front/\ncrates/mac/src/front/back.rs\n");
    says(
        &tree.breaks(list, "crates/mac/src/front/\ncrates/mac/src/files.rs\n"),
        "files.txt:2: crates/mac/src/files.rs is no longer there",
    );
    let tree = Tree::new("watched-folder");
    says(
        &tree.breaks(list, "crates/mac/src/files/\n"),
        "files.txt:1: crates/mac/src/files/ is no longer there",
    );
}

#[test]
fn a_workflow_that_every_tag_would_start() {
    let file = ".github/workflows/a.yml";
    let ways = [
        " { paths: [a/**] }",
        "\n    # Not for tags: they have none.\n    paths: [a/**]",
        "\n    paths-ignore: [a/**]",
    ];
    for (i, push) in ways.into_iter().enumerate() {
        let on = |push: &str| format!("on:\n  push:{push}\n  workflow_dispatch:\njobs:\n  a: b\n");
        let tree = Tree::new(&format!("tags{i}"));
        tree.write(".github/workflows/b.yml", &on(&push.replace("paths", "branches: [\"**\"], paths")));
        says(&tree.breaks(file, &on(push)), "a.yml: every tag would start it");
    }
}

#[test]
fn a_platform_or_app_named_in_the_engine() {
    for (i, line) in
        ["fn on_mac() {}", "struct WindowsHands;", "// as in Safari", "const X: &str = \"slack\";"]
            .into_iter()
            .enumerate()
    {
        let found = Tree::new(&format!("name{i}")).breaks("crates/engine/src/a.rs", line);
        says(&found, "crates/engine/src/a.rs:1: the engine names");
    }
    says(&Tree::new("name-file").breaks("crates/engine/src/uia.rs", ""), "names \"uia\"");
}

/// What a build makes isn't looked at, and nothing can hide in a folder that only sounds like it.
#[test]
fn a_file_in_a_folder_called_build() {
    for folder in ["build", "out", "target"] {
        let tree = Tree::new(&format!("hidden-{folder}"));
        let path = format!("crates/engine/src/{folder}/a.rs");
        tree.write(&path, "// as in Safari");
        if folder != "out" {
            assert!(rules::check(&tree.0).is_empty(), "git ignores it, so it can't be pushed");
            tree.git(&["add", "-f", &path]);
        }
        let found = rules::check(&tree.0);
        assert_eq!(found.len(), 1, "{folder}: {found:?}");
        says(&found[0], &format!("{path}:1: the engine names"));
    }
}

#[test]
fn unsafe_outside_the_platform_crates() {
    let bad = "fn a() {\n    unsafe { b() }\n}\n";
    says(&Tree::new("unsafe").breaks("crates/server/src/lib.rs", bad), "lib.rs:2: `unsafe`");
    let tree = Tree::new("safe");
    tree.write("crates/mac/src/lib.rs", bad);
    tree.write("crates/server/src/lib.rs", "// unsafe is a word here\n");
    assert!(rules::check(&tree.0).is_empty());
}

#[test]
fn the_keyboard_focus_given_anywhere_but_in_its_own_file() {
    let tree = Tree::new("focus");
    tree.write("crates/windows/src/focus.rs", "fn a() {\n    b.SetFocus();\n}\n");
    let found = tree
        .breaks("crates/windows/src/act.rs", "// SetFocus() is said here.\nfn a() {\n    b.SetFocus();\n}\n");
    says(&found, "crates/windows/src/act.rs:3: `SetFocus(`");
}

#[test]
fn a_file_over_400_lines() {
    let long = "// a\n".repeat(rules::LONGEST_FILE + 1);
    says(&Tree::new("long").breaks("proof/a.swift", &long), "401 lines");
    let tree = Tree::new("just");
    tree.write("proof/a.swift", &"// a\n".repeat(rules::LONGEST_FILE));
    assert!(rules::check(&tree.0).is_empty());
}

/// As many shipped lines in the shared code as there may be. The tree has one already.
fn fill_shared(tree: &Tree) {
    let left = rules::MOST_SHIPPED - 1;
    for i in 0..left.div_ceil(rules::LONGEST_FILE) {
        let lines = rules::LONGEST_FILE.min(left - i * rules::LONGEST_FILE);
        tree.write(&format!("crates/server/src/{i}.rs"), &"// a\n".repeat(lines));
    }
}

#[test]
fn more_shipped_lines_than_allowed() {
    let tree = Tree::new("shipped");
    fill_shared(&tree);
    let most = rules::MOST_SHIPPED;
    let words = format!("{} shipped lines in the shared code, and {most} is the most", most + 1);
    says(&tree.breaks("app/last.swift", "// a\n"), &words);
}

/// The App Store tools and each platform have a limit of their own. All of them can be full at once.
#[test]
fn more_lines_in_one_part_than_allowed() {
    let full = "// a\n".repeat(rules::LONGEST_FILE);
    let all_full = |name: &str| {
        let tree = Tree::new(name);
        let fill = |folder: &str, files: usize| {
            (0..files).for_each(|i| tree.write(&format!("{folder}/{i}.rs"), &full));
        };
        fill_shared(&tree);
        fill("crates/app-store/src", 20);
        tree.write("crates/app-store/src/rest.rs", &"// a\n".repeat(12));
        fill("crates/hands/src", 6);
        tree.write("crates/hands/src/rest.rs", &"// a\n".repeat(240));
        fill("crates/xcode-build/src", 3);
        tree.write("crates/xcode-build/src/rest.rs", &"// a\n".repeat(300));
        fill("crates/asking/src", 4);
        tree.write("crates/asking/src/rest.rs", &"// a\n".repeat(241));
        // A platform's crate and its app are counted together.
        fill("crates/windows/src", 23);
        tree.write("crates/windows/src/rest.rs", &"// a\n".repeat(184));
        fill("app/windows/src", 5);
        tree.write("app/windows/install.ps1", &"# a\n".repeat(111));
        // Its tests aren't counted.
        tree.write("app/windows/suite/test.py", &"# a\n".repeat(400));
        fill("crates/mac/src", 24);
        tree.write("crates/mac/src/rest.rs", &"// a\n".repeat(310));
        // On the Mac being an app is a part of its own.
        fill("crates/mac-app/src", 4);
        tree.write("app/mac/rest.rs", &full);
        tree.write("app/mac/more.rs", &"// a\n".repeat(343));
        // Counted by itself, and not once more with the app.
        tree.write("app/mac/install.sh", &"# a\n".repeat(65));
        // Tests aren't counted.
        tree.write("app/mac/tests/try.sh", &full);
        tree
    };
    let one_more = |name: &str, path: &str, what: &str| says(&all_full(name).breaks(path, "// a\n"), what);
    one_more("store", "crates/app-store/src/last.rs", "8013 shipped lines in crates/app-store/,");
    one_more("hands", "crates/hands/src/last.rs", "2641 shipped lines in crates/hands/,");
    one_more("xcode", "crates/xcode-build/src/last.rs", "1501 shipped lines in crates/xcode-build/,");
    one_more("asking", "crates/asking/src/last.rs", "1842 shipped lines in crates/asking/,");
    one_more(
        "windows",
        "crates/windows/src/last.rs",
        "11385 shipped lines in crates/windows/ and app/windows/,",
    );
    one_more(
        "suite",
        "app/windows/suite/last.rs",
        "11385 shipped lines in crates/windows/ and app/windows/,",
    );
    one_more("mac", "crates/mac/src/last.rs", "9911 shipped lines in crates/mac/,");
    let longer = "# a\n".repeat(66);
    let found = all_full("install").breaks("app/mac/install.sh", &longer);
    says(&found, "66 shipped lines in app/mac/install.sh,");
    let found = all_full("install-windows").breaks("app/windows/install.ps1", &"# a\n".repeat(112));
    says(&found, "112 shipped lines in app/windows/install.ps1,");
    one_more("mac-app", "app/mac/last.swift", "2344 shipped lines in crates/mac-app/ and app/mac/,");
}

#[test]
fn dependencies_too_many_or_without_a_reason() {
    let head = "[package]\n[lints]\nworkspace = true\n[dependencies]\n";
    let path = "crates/server/Cargo.toml";
    let bare = format!("{head}serde = \"1\"\n");
    says(&Tree::new("bare").breaks(path, &bare), "\"serde\" has no reason");
    let eleven: String = (0..11).map(|i| format!("a{i} = \"1\" # needed\n")).collect();
    says(&Tree::new("eleven").breaks(path, &format!("{head}{eleven}")), "11 direct dependencies");
    let table = "[package]\n[lints]\nworkspace = true\n[dependencies.serde]\nversion = \"1\"\n";
    says(&Tree::new("table").breaks(path, table), "on one line");
    says(&Tree::new("lints").breaks(path, "[package]\n"), "no lints");
    let tree = Tree::new("sound");
    tree.write(path, &format!("{head}engine.workspace = true\n# reads what agents send\nserde = \"1\"\n"));
    assert!(rules::check(&tree.0).is_empty());
}

/// What builds with Xcode is under the App Store tool, never the other way round.
#[test]
fn a_crate_of_ours_under_the_one_that_stands_alone() {
    let path = "crates/xcode-build/Cargo.toml";
    let head = "[package]\n[lints]\nworkspace = true\n[dependencies]\n";
    for (i, line) in [
        "app-store = { path = \"../app-store\" } # a reason",
        "asking.workspace = true # a reason",
        "engine = { workspace = true }",
        "other = { package = \"app-store\", path = \"../app-store\" } # a reason",
    ]
    .iter()
    .enumerate()
    {
        let found = Tree::new(&format!("alone{i}")).breaks(path, &format!("{head}{line}\n"));
        says(&found, "and on no crate of ours it may");
    }
    let tests = head.replace("[dependencies]", "[dev-dependencies]");
    let found =
        Tree::new("alone-tests").breaks(path, &format!("{tests}app-store.path = \"../app-store\" # a\n"));
    says(&found, "depends on \"app-store\"");
    let tree = Tree::new("alone-sound");
    tree.write(path, &format!("{head}# reads\nserde = \"1\"\n"));
    tree.write("crates/app-store/Cargo.toml", &format!("{head}# builds\nxcode-build.workspace = true\n"));
    assert!(rules::check(&tree.0).is_empty());
}

/// The app's part of the Mac has lines of its own. That is no way round the hands' limit as long as neither knows the other.
#[test]
fn the_macs_hands_and_its_app_joined_anywhere_but_in_the_app() {
    let head = "[package]\n[lints]\nworkspace = true\n[dependencies]\n";
    let app = "crates/mac-app/Cargo.toml";
    for (i, line) in
        ["mac-hands.workspace = true # a", "engine.workspace = true", "server = { path = \"../server\" } # a"]
            .iter()
            .enumerate()
    {
        let found = Tree::new(&format!("mac-app{i}")).breaks(app, &format!("{head}{line}\n"));
        says(&found, "crates/mac-app/ depends on");
    }
    for (i, path) in
        ["crates/mac/Cargo.toml", "crates/server/Cargo.toml", "app/windows/Cargo.toml"].iter().enumerate()
    {
        let line = "other = { package = \"mac-app\", path = \"../mac-app\" } # a reason";
        let found = Tree::new(&format!("mac-user{i}")).breaks(path, &format!("{head}{line}\n"));
        says(&found, "only app/mac/ may use `mac-app`");
    }
    let tree = Tree::new("mac-sound");
    tree.write(app, &format!("{head}# the system\nlibc = \"0.2\"\n"));
    tree.write(
        "app/mac/Cargo.toml",
        &format!("{head}# a\nmac-app.workspace = true\n# a\nmac-hands.workspace = true\n"),
    );
    assert!(rules::check(&tree.0).is_empty());
}

#[test]
fn a_fake_desktop_in_what_ships() {
    let head = "[package]\n[lints]\nworkspace = true\n";
    let paths = ["crates/server/Cargo.toml", "app/windows/Cargo.toml"];
    for path in paths {
        for (name, table, line) in [
            ("plain", "dependencies", "hands.workspace = true"),
            ("build", "build-dependencies", "hands = { path = \"../hands\" }"),
            ("some", "target.'cfg(unix)'.dependencies", "hands.workspace = true"),
            ("renamed", "dependencies", "desk = { path = \"../hands\", package = \"hands\" }"),
        ] {
            let text = format!("{head}[{table}]\n{line}\n");
            says(&Tree::new(name).breaks(path, &text), "only `dev-dependencies` can have it");
        }
        let tree = Tree::new("tested");
        tree.write(path, &format!("{head}[dependencies]\n# hands a file on\nserde = \"1\"\n[dev-dependencies]\nhands.workspace = true\n"));
        assert!(rules::check(&tree.0).is_empty());
    }
}

#[test]
fn a_test_file_that_is_no_target() {
    let head = "[package]\nautotests = false\n[lints]\nworkspace = true\n";
    let form = "[[bin]]\nname = \"form\"\npath = \"tests/form/main.rs\"\n";
    let sound = |name: &str| {
        let tree = Tree::new(name);
        tree.write(
            "crates/desk/Cargo.toml",
            &format!("{head}{form}[[test]]\nname = \"listed\"\n[[test]]\nname = \"wide\"\n"),
        );
        tree.write("crates/desk/tests/form/main.rs", "mod shown;\n");
        tree.write("crates/desk/tests/form/shown.rs", "");
        tree.write(
            "crates/desk/tests/listed.rs",
            "mod stage;\n#[path = \"odd/place.rs\"]\npub(crate) mod odd;\n",
        );
        tree.write("crates/desk/tests/stage/mod.rs", "mod lights;\n");
        tree.write("crates/desk/tests/stage/lights.rs", "mod red;\n");
        tree.write("crates/desk/tests/stage/lights/red.rs", "");
        tree.write("crates/desk/tests/odd/place.rs", "");
        tree.write("crates/desk/tests/wide/main.rs", "");
        // The crate's own tests, kept beside the others.
        tree.write("crates/desk/src/lib.rs", "mod front;\n");
        tree.write("crates/desk/src/front.rs", "mod back;\n");
        tree.write(
            "crates/desk/src/front/back.rs",
            "#[cfg(test)]\n#[path = \"../../tests/unit/back.rs\"]\nmod tests;\n",
        );
        tree.write("crates/desk/tests/unit/back.rs", "");
        tree
    };
    says(&sound("left").breaks("crates/desk/tests/left.rs", ""), "tests/left.rs: no test target");
    says(&sound("deep").breaks("crates/desk/tests/stage/dark.rs", ""), "stage/dark.rs: no test target");
    says(&sound("beside").breaks("crates/desk/tests/unit/rows.rs", ""), "unit/rows.rs: no test target");
    let tree = sound("commented");
    tree.write(
        "crates/desk/Cargo.toml",
        &format!("{head}{form}[[test]]\nname = \"listed\"\n# name = \"wide\"\n"),
    );
    says(&rules::check(&tree.0).join("\n"), "wide/main.rs: no test target");
    // Where cargo finds them by itself, it needs no list.
    let tree = Tree::new("by-itself");
    tree.write("crates/desk/Cargo.toml", "[package]\n[lints]\nworkspace = true\n");
    tree.write("crates/desk/tests/any.rs", "");
    assert!(rules::check(&tree.0).is_empty());
}

#[test]
fn something_personal() {
    let at = |who: &str, host: &str| format!("write to {who}@{host}\n");
    says(&Tree::new("mail").breaks("docs/a.md", &at("ada", "lovelace.dev")), "docs/a.md:1: an email address");
    says(&Tree::new("home").breaks("docs/a.md", concat!("in /Us", "ers/ada/notes")), "home folder");
    says(&Tree::new("home2").breaks("docs/a.md", concat!("in C:\\Us", "ers\\ada\\notes")), "home folder");
    let tree = Tree::new("nobody");
    tree.write("docs/a.md", &at("ada", "example.com"));
    assert!(rules::check(&tree.0).is_empty());
}
