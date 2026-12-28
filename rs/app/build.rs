//! What Windows shows of the program: its icon, its name and its version.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=../../OptiEleven/assets/optieleven.ico");
    let mut about = winresource::WindowsResource::new();
    about
        .set_icon("../../OptiEleven/assets/optieleven.ico")
        .set("ProductName", "OptiEleven")
        .set("FileDescription", "OptiEleven")
        .set("OriginalFilename", "OptiEleven.exe");
    about.compile().expect("the resources of the program");
    if std::env::var_os("CARGO_FEATURE_RUNTIME").is_some() {
        windows_reactor_setup::as_self_contained();
    }
}
