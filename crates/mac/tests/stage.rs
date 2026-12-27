//! The stage for the contract tests: the form comes up behind another app, and has been told nothing.
//! It opens windows and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands -- --ignored`.
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used)]

mod form;

#[test]
#[ignore = "opens windows and takes the front"]
fn the_form_opens_behind_another_app() {
    let folder = std::env::temp_dir().join(format!("thirdhand-stage-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build(&folder);
    // Again and again, since every contract test gets a stage of its own.
    for n in 0..5 {
        let form = form::open(&folder, n);
        assert_eq!(form.told(), Vec::<String>::new());
        assert_ne!(form.run, form.theirs);
        assert_eq!(form::front(), Some(form.theirs));
    }
    std::fs::remove_dir_all(&folder).unwrap();
}
