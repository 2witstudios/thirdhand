//! Puts `app.manifest` in the program: today's dialogs, real pixels, and no administrator. And its version, by which PurePoint
//! tells it from the ones up to 0.3.2: those have none, and know their pipe by another name.

fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
        let made = std::env::var("OUT_DIR").unwrap_or_default() + "\\version.res";
        let number = |name: &str| std::env::var(name).ok().and_then(|n| n.parse().ok()).unwrap_or(0);
        let version =
            ["CARGO_PKG_VERSION_MAJOR", "CARGO_PKG_VERSION_MINOR", "CARGO_PKG_VERSION_PATCH"].map(number);
        if let Err(why) = std::fs::write(&made, resource(version)) {
            println!("cargo::error=the version can't be written: {why}");
        }
        for kind in ["bins", "examples"] {
            println!("cargo:rustc-link-arg-{kind}=/MANIFEST:EMBED");
            println!("cargo:rustc-link-arg-{kind}=/MANIFESTINPUT:{folder}\\app.manifest");
            println!("cargo:rustc-link-arg-{kind}=/MANIFESTUAC:NO");
            println!("cargo:rustc-link-arg-{kind}={made}");
        }
    }
}

/// A resource file with one VS_VERSIONINFO in it, as Windows' own compiler for them writes it. Nothing is said in words.
fn resource([major, minor, patch]: [u16; 3]) -> Vec<u8> {
    let words = |all: &[u16]| all.iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<u8>>();
    let head = |size: u16, kind: u16, name: u16, flags: u16, language: u16| {
        words(&[size, 0, 32, 0, 0xFFFF, kind, 0xFFFF, name, 0, 0, flags, language, 0, 0, 0, 0])
    };
    let key: Vec<u16> = "VS_VERSION_INFO\0".encode_utf16().collect();
    // VS_FIXEDFILEINFO: its mark, its own version, those of the file and the product, the mask and no flags, Windows, an app.
    let version = [minor, major, 0, patch];
    let fixed =
        [&[0x04BD, 0xFEEF, 0, 1][..], &version, &version, &[0x3F, 0, 0, 0, 4, 4, 1, 0, 0, 0, 0, 0, 0, 0]]
            .concat();
    let info = [&[92, 52, 0][..], &key, &[0], &fixed].concat();
    // An empty one comes first. The kind 16 is a version, and 0x409 is English.
    [head(0, 0, 0, 0, 0), head(92, 16, 1, 0x30, 0x409), words(&info)].concat()
}
