//! What Windows shows of the program: its icon, its name and its version.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=tray.manifest");
    println!("cargo::rerun-if-changed=../../OptiEleven/assets/optieleven.ico");
    // the libraries only from the folder of Windows, also the ones that load before the first line
    println!("cargo::rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    let mut about = winresource::WindowsResource::new();
    about
        .set_icon("../../OptiEleven/assets/optieleven.ico")
        .set_manifest_file("tray.manifest")
        .set("ProductName", "OptiEleven")
        // the name that Windows shows in the settings of the icons of the taskbar
        .set("FileDescription", "OptiEleven Boost")
        .set("OriginalFilename", "OptiEleven-Tray.exe");
    about.compile().expect("the resources of the program");
}
