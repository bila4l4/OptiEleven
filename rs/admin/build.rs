//! Windows asks for administrator when this program starts: it says so in its manifest.
//! The question of Windows shows the name and the icon that are put here.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=../../OptiEleven/assets/optieleven.ico");
    println!("cargo::rustc-link-arg-bins=/MANIFEST:EMBED");
    println!(
        "cargo::rustc-link-arg-bins=/MANIFESTUAC:level='requireAdministrator' uiAccess='false'"
    );
    let mut about = winresource::WindowsResource::new();
    about
        .set_icon("../../OptiEleven/assets/optieleven.ico")
        .set("ProductName", "OptiEleven")
        .set("FileDescription", "OptiEleven")
        .set("OriginalFilename", "OptiEleven-Admin.exe");
    about.compile().expect("the resources of the program");
}
