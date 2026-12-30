fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let obj = std::path::Path::new(&manifest)
        .join("..")
        .join("packaging")
        .join("RD-EverSearch.ico.obj");
    println!("cargo:rerun-if-changed={}", obj.display());
    println!("cargo:rustc-link-arg={}", obj.display());
}