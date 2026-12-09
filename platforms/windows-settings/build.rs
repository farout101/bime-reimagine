//! Embed the icon, the application manifest (themed controls, DPI awareness)
//! and version information when cross-building for Windows with MinGW.
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=../../packaging/windows/burmify-settings.ico");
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
    let icon = dir.join("../../packaging/windows/burmify-settings.ico");
    let manifest = dir.join("app.manifest");
    let rc = out.join("app.rc");
    // 24 = RT_MANIFEST, id 1 = the process manifest.
    std::fs::write(
        &rc,
        format!(
            "1 ICON \"{}\"\n1 24 \"{}\"\n{}",
            icon.display(),
            manifest.display(),
            version_info()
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

/// VERSIONINFO resource (Properties → Details; code signing checks it).
fn version_info() -> String {
    let v = env!("CARGO_PKG_VERSION");
    let n: Vec<&str> = v.split(['.', '-']).take(3).collect();
    let comma = format!("{},{},{},0", n[0], n[1], n[2]);
    format!(
        r#"1 VERSIONINFO
FILEVERSION {comma}
PRODUCTVERSION {comma}
FILEOS 0x40004
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Burmify contributors"
      VALUE "FileDescription", "Burmify Settings"
      VALUE "FileVersion", "{v}"
      VALUE "InternalName", "burmify-settings.exe"
      VALUE "LegalCopyright", "Copyright 2026 Mg Pyue. Apache License 2.0"
      VALUE "OriginalFilename", "burmify-settings.exe"
      VALUE "ProductName", "Burmify"
      VALUE "ProductVersion", "{v}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    )
}
