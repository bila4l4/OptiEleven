//! What Windows shows of the program. It does not ask for administrator: seeing the state needs none.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=../../OptiEleven/assets/optieleven.ico");
    // the libraries only from the folder of Windows, also the ones that load before the first line
    println!("cargo::rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    let mut about = winresource::WindowsResource::new();
    about
        .set_icon("../../OptiEleven/assets/optieleven.ico")
        .set("ProductName", "OptiEleven")
        .set("FileDescription", "OptiEleven for the terminal")
        .set("OriginalFilename", "OptiEleven-Console.exe");
    about.compile().expect("the resources of the program");
}
