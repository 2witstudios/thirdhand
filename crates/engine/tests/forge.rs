//! Code that makes up a receipt, or gets past the guard, doesn't compile. Each file in `forge` tries
//! one way, and beside it stands what the compiler says, so it fails for that reason and no other.
//! `honest.rs` does the same things as they are meant, and compiles.
//!
//! `TRYBUILD=overwrite cargo test -p engine --test forge` writes the compiler's words anew.

#[test]
fn forgeries_do_not_compile() {
    let t = trybuild::TestCases::new();
    t.pass("tests/forge/honest.rs");
    t.compile_fail("tests/forge/no_*.rs");
}
