use super::*;

/// PurePoint is built against this name.
#[test]
fn only_the_installed_program_has_the_name_that_others_know() {
    let installed = Path::new(r"D:\ü\AppData\Local\Programs\thirdhand\thirdhand.exe");
    let named = |this: &str| named("S-1-5-21-1", Path::new(this), Some(installed));
    let known = r"\\.\pipe\thirdhand-S-1-5-21-1";
    assert_eq!(named(r"d:\Ü\appdata\local\programs\thirdhand\THIRDHAND.EXE"), known);
    let other = named(r"C:\work\thirdhand.exe");
    assert_eq!(other, format!("{known}-{}", "f46848e4e00e20fa"), "the same in each version");
    assert_ne!(other, named(r"C:\work\thirdhand.exe.old"));
    assert_ne!(super::named("S-1-5-21-1", installed, None), known, "nobody knows where that is");
}

#[test]
fn a_pipe_says_who_serves_it_and_none_is_not_unclear() {
    let name = format!(r"\\.\pipe\thirdhand-test-{}", std::process::id());
    assert_eq!(serves(&name), Ok(None));
    let wide = HSTRING::from(&name);
    // SAFETY: the name outlives the call.
    let one = unsafe {
        CreateNamedPipeW(&wide, PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED, PIPE_TYPE_BYTE, 1, 64, 64, 0, None)
    };
    let _one = Handle(one);
    assert_eq!(serves(&name), Ok(Some(std::process::id())));
    // It took that call for a client, and has no room for another.
    assert_eq!(serves(&name), Err(Unclear));
}

/// 0.3.2 has these names for these paths. Rust doesn't promise that they stay so.
#[test]
fn the_former_name_is_the_one_of_0_3_2() {
    let named = |this: &str| formerly("S-1-5-21-1", Path::new(this));
    assert_eq!(named(r"C:\Work\thirdhand.exe"), named(r"c:\work\THIRDHAND.EXE"));
    assert_eq!(named(r"C:\work\thirdhand.exe"), r"\\.\pipe\thirdhand-S-1-5-21-1-96594ec9ccbc633b");
}
