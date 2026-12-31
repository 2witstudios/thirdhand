"""apply.py <checkout>: puts the trial into its web test. Without TRIAL the test is as it was."""
import pathlib, shutil, sys
at = pathlib.Path(sys.argv[1]) / "crates/mac/tests/mac"; web = at / "web.rs"; s = web.read_text("utf-8")
def swap(old, new):
    global s
    assert s.count(old) == 1, old
    s = s.replace(old, new)
swap("mod clicks;\n", "mod clicks;\n#[allow(dead_code)]\nmod form;\nmod trial;\n")
swap("        let port = serve();\n", """        let port = serve();
        if std::env::var("TRIAL").is_ok() {
            for browser in ["Google Chrome", "Safari"] {
                let ok = std::panic::catch_unwind(|| trial::tries(browser, port)).is_ok();
                println!("{} {browser}", if ok { "ok    " } else { "FAILED" });
            }
            std::process::exit(0);
        }
""")
web.write_text(s, "utf-8"); shutil.copy(pathlib.Path(__file__).with_name("trial.rs"), at / "trial.rs")
