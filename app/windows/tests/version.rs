//! PurePoint takes a thirdhand whose file says no version for 0.3.2 or older, and never joins it.
#![cfg(windows)]

#[test]
fn the_program_says_its_version_in_its_file() {
    let program = std::path::Path::new(env!("CARGO_BIN_EXE_thirdhand"));
    let said = windows_hands::programs::version(program).map(|v| v.map(|n| n.to_string()).join("."));
    assert_eq!(said.as_deref(), Some(env!("CARGO_PKG_VERSION")));
}
