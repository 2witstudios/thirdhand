//! Code that makes up a receipt, or gets past the guard, doesn't compile. Each file in `forge` tries
//! one way, and beside it stands what the compiler says, so it fails for that reason and no other.
//! `honest.rs` does the same things as they are meant, and compiles: it is a part of this test, so that the others only
//! have to be checked, and nothing is built for them.
//!
//! `TRYBUILD=overwrite cargo test -p engine --test forge` writes the compiler's words anew.

#[path = "forge/honest.rs"]
mod honest;

#[test]
fn forgeries_do_not_compile() {
    trybuild::TestCases::new().compile_fail("tests/forge/no_*.rs");
}

#[test]
fn what_is_meant_does() {
    honest::main();
}
