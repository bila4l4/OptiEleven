//! The release goes inside of the installer: `OPTIELEVEN_ZIP` says where it is. Without it the program is built the same, and
//! says that it is damaged: so the checks of the code need no release.

use std::path::PathBuf;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=setup.manifest");
    println!("cargo::rerun-if-changed=../../OptiEleven/assets/optieleven.ico");
    println!("cargo::rerun-if-env-changed=OPTIELEVEN_ZIP");
    let zip = std::env::var_os("OPTIELEVEN_ZIP").map(PathBuf::from).unwrap_or_else(|| {
        let none = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo says it")).join("none");
        std::fs::write(&none, "").expect("cargo made the folder");
        none
    });
    println!("cargo::rerun-if-changed={}", zip.display());
    println!("cargo::rustc-env=RELEASE={}", zip.display());
    // the libraries only from the folder of Windows, also the ones that load before the first line: it runs in Downloads
    println!("cargo::rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    let mut about = winresource::WindowsResource::new();
    about
        .set_icon("../../OptiEleven/assets/optieleven.ico")
        .set_manifest_file("setup.manifest")
        .set("ProductName", "OptiEleven")
        .set("FileDescription", "OptiEleven")
        .set("OriginalFilename", "OptiEleven-Setup.exe");
    about.compile().expect("the resources of the program");
}
