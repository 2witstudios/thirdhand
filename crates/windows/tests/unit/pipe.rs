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
    // It took that call for a client, and has no room for another. That isn't somebody else's.
    assert_eq!(serves(&name), Err(Unclear));
    assert!(!taken(&wide, &me().unwrap()));
}

/// 0.3.2 has these names for these paths. Rust doesn't promise that they stay so.
#[test]
fn the_former_name_is_the_one_of_0_3_2() {
    let named = |this: &str| formerly("S-1-5-21-1", Path::new(this));
    assert_eq!(named(r"C:\Work\thirdhand.exe"), named(r"c:\work\THIRDHAND.EXE"));
    assert_eq!(named(r"C:\work\thirdhand.exe"), r"\\.\pipe\thirdhand-S-1-5-21-1-96594ec9ccbc633b");
}

/// Whoever finds none would take this for an older version, and the name could be somebody else's by then.
#[test]
fn the_name_is_never_free_while_it_serves() {
    let named = |_: &str| HSTRING::from(format!(r"\\.\pipe\thirdhand-test-gap-{}", std::process::id()));
    let (tell, told) = std::sync::mpsc::channel();
    let first = std::sync::Once::new();
    std::thread::spawn(move || {
        serve(named, |pipe| {
            drop(pipe);
            first.call_once(|| {
                let _ = tell.send(serves(&named("").to_string()));
            });
        })
    });
    let name = named("").to_string();
    while serves(&name) == Ok(None) {
        std::thread::yield_now();
    }
    let within = told.recv_timeout(Duration::from_secs(5));
    assert_eq!(within, Ok(Ok(Some(std::process::id()))));
}
