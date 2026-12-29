//! What Windows shows of the program: its icon, its name and its version.

use std::fmt::Write;
use std::path::Path;

/// The pictures of a folder, inside of the program: a list of names and bytes, in the order of the names.
fn pictures(folder: &str, list: &str) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
    println!("cargo::rerun-if-changed={}", folder.display());
    let files = std::fs::read_dir(&folder).expect("the pictures are in the repository");
    let mut names: Vec<_> = files.flatten().map(|file| file.path()).collect();
    // they are looked for by their name, without its end
    names.sort_by_key(|file| file.file_stem().map(ToOwned::to_owned));
    let mut code = String::from("&[\n");
    for file in
        names.iter().filter(|file| file.extension().is_some_and(|end| end == "png" || end == "svg"))
    {
        let file = file.canonicalize().expect("it was just seen");
        let name = file.file_stem().expect("it has a name").to_string_lossy().into_owned();
        writeln!(code, "({name:?}, include_bytes!({:?})),", file.display()).expect("a text grows");
    }
    code.push(']');
    let out = std::env::var_os("OUT_DIR").expect("cargo says it");
    std::fs::write(Path::new(&out).join(list), code).expect("cargo made the folder");
}

fn main() {
    // of the programs that can be installed, and of the window
    pictures("../../OptiEleven/assets/apps", "logos.rs");
    pictures("assets/icons", "icons.rs");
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
