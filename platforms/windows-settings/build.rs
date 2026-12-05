//! Embed the icon and the application manifest (themed controls, DPI
//! awareness) when cross-building for Windows with MinGW.
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=../../packaging/windows/burmese.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu")
    {
        return;
    }
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86") => "i686".to_string(),
        Ok(a) => a.to_string(),
        Err(_) => return,
    };
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let icon = dir.join("../../packaging/windows/burmese.ico");
    let manifest = dir.join("app.manifest");
    let rc = out.join("app.rc");
    // 24 = RT_MANIFEST, id 1 = the process manifest.
    std::fs::write(
        &rc,
        format!(
            "1 ICON \"{}\"\n1 24 \"{}\"\n",
            icon.display(),
            manifest.display()
        ),
    )
    .unwrap();
    let obj = out.join("app.res.o");
    let status = Command::new(format!("{arch}-w64-mingw32-windres"))
        .arg(&rc)
        .args(["-O", "coff", "-o"])
        .arg(&obj)
        .status()
        .expect("windres (mingw-w64) is needed to build the Windows settings app");
    assert!(status.success(), "windres failed");
    println!("cargo:rustc-link-arg-bins={}", obj.display());
}
