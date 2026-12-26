//! Windows only: puts the icon, version and manifest into the .exe. Uses the resource compiler that comes with the
//! C tools (windres for the gnu targets, rc.exe for msvc), so no extra library is needed.
use std::path::PathBuf;
use std::process::Command;
use std::{env, fs};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/autoclicker.ico");
    println!("cargo:rerun-if-changed=packaging/windows/autoclicker.manifest");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let root = env::var("CARGO_MANIFEST_DIR").unwrap().replace('\\', "/");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let numbers = version.replace('.', ",") + ",0";
    let rc = out.join("autoclicker.rc");
    let text = format!(
        r#"1 ICON "{root}/assets/autoclicker.ico"
1 24 "{root}/packaging/windows/autoclicker.manifest"
1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
FILEOS 0x40004
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo" BEGIN BLOCK "040904b0" BEGIN
    VALUE "FileDescription", "AutoClicker"
    VALUE "FileVersion", "{version}"
    VALUE "OriginalFilename", "AutoClicker.exe"
    VALUE "ProductName", "AutoClicker"
    VALUE "ProductVersion", "{version}"
    VALUE "LegalCopyright", "GPL-3.0"
  END END
  BLOCK "VarFileInfo" BEGIN VALUE "Translation", 0x409, 1200 END
END
"#
    );
    fs::write(&rc, text).unwrap();
    let msvc = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    let res = out.join(if msvc { "autoclicker.res" } else { "autoclicker.o" });
    let mut c = if msvc {
        let mut c = Command::new("rc.exe");
        c.arg("/nologo").arg("/fo").arg(&res).arg(&rc);
        c
    } else {
        let cpu = env::var("CARGO_CFG_TARGET_ARCH").unwrap().replace("x86", "i686").replace("i686_64", "x86_64");
        let mut c = Command::new(if cfg!(windows) { "windres".into() } else { format!("{cpu}-w64-mingw32-windres") });
        c.arg("-i").arg(&rc).arg("-o").arg(&res);
        c
    };
    match c.status() {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", res.display()),
        r => println!("cargo:warning=No icon and modern look in the .exe: the resource compiler didn't work ({r:?})"),
    }
}
