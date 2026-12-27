//! Puts `app.manifest` in the program: today's dialogs, real pixels, and no administrator.

fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
        for kind in ["bins", "examples"] {
            println!("cargo:rustc-link-arg-{kind}=/MANIFEST:EMBED");
            println!("cargo:rustc-link-arg-{kind}=/MANIFESTINPUT:{folder}\\app.manifest");
            println!("cargo:rustc-link-arg-{kind}=/MANIFESTUAC:NO");
        }
    }
}
