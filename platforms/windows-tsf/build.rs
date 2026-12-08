//! Windows build steps (MinGW cross-build):
//! * 32-bit Windows decorates stdcall exports (_DllGetClassObject@12); the
//!   linker maps them back to the plain names COM looks up.
//! * Embed version information (Properties → Details; code signing checks the
//!   product name and version).
use std::path::PathBuf;
use std::process::Command;

fn main() {
    if std::env::var("TARGET").as_deref() == Ok("i686-pc-windows-gnu") {
        println!("cargo:rustc-link-arg=-Wl,--enable-stdcall-fixup");
    }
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
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc = out.join("version.rc");
    std::fs::write(
        &rc,
        version_info(
            "burmese_ime_tsf.dll",
            "Burmify: phonetic Burmese input method",
            2,
        ),
    )
    .unwrap();
    let obj = out.join("version.res.o");
    let status = Command::new(format!("{arch}-w64-mingw32-windres"))
        .arg(&rc)
        .args(["-O", "coff", "-o"])
        .arg(&obj)
        .status()
        .expect("windres (mingw-w64) is needed to build the Windows input method");
    assert!(status.success(), "windres failed");
    println!("cargo:rustc-link-arg-cdylib={}", obj.display());
}

/// A VERSIONINFO resource. `file_type`: 1 = application, 2 = DLL.
fn version_info(file: &str, description: &str, file_type: u32) -> String {
    let v = env!("CARGO_PKG_VERSION");
    let n: Vec<&str> = v.split(['.', '-']).take(3).collect();
    let comma = format!("{},{},{},0", n[0], n[1], n[2]);
    format!(
        r#"1 VERSIONINFO
FILEVERSION {comma}
PRODUCTVERSION {comma}
FILEOS 0x40004
FILETYPE {file_type}
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Burmify contributors"
      VALUE "FileDescription", "{description}"
      VALUE "FileVersion", "{v}"
      VALUE "InternalName", "{file}"
      VALUE "LegalCopyright", "Copyright 2026 Mg Pyue. Apache License 2.0"
      VALUE "OriginalFilename", "{file}"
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
