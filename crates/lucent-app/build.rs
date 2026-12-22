//! Windows resources of umbra-reimagined.exe: icon, manifest and version info. resources/umbra-reimagined.rc is the
//! template; its VER_* names and file names are filled in here (rc.exe's /D cannot carry a quoted string).
fn main() {
    println!("cargo:rerun-if-changed=resources");
    let dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("resources");
    let v = |k: &str| std::env::var(k).unwrap_or_else(|_| "0".into());
    let path = |f: &str| dir.join(f).display().to_string().replace('\\', "\\\\");
    let rc = std::fs::read_to_string(dir.join("umbra-reimagined.rc"))
        .expect("resources/umbra-reimagined.rc")
        .replace("VER_MAJOR", &v("CARGO_PKG_VERSION_MAJOR"))
        .replace("VER_MINOR", &v("CARGO_PKG_VERSION_MINOR"))
        .replace("VER_PATCH", &v("CARGO_PKG_VERSION_PATCH"))
        .replace("VER_STRING", &format!("\"{}\"", v("CARGO_PKG_VERSION")))
        .replace("\"umbra-reimagined.ico\"", &format!("\"{}\"", path("umbra-reimagined.ico")))
        .replace("\"umbra-reimagined.manifest\"", &format!("\"{}\"", path("umbra-reimagined.manifest")));
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("umbra-reimagined.rc");
    std::fs::write(&out, rc).expect("write the filled-in .rc");
    embed_resource::compile(&out, embed_resource::NONE).manifest_required().expect("Windows resources (rc.exe from the Windows SDK)");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // Export `RTSSHooksCompatibility` (u32 = 0) in the PE export table so RTSS skips hooking the dock.
        println!("cargo:rustc-link-arg-bin=umbra-reimagined=/EXPORT:RTSSHooksCompatibility,DATA");
    }
}
