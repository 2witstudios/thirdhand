/// Embeds app.manifest: modern dialogs, real pixels, UTF-8.
fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    let at = std::env::current_dir().unwrap().join("app.manifest");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", at.display());
    println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:NO");
}
