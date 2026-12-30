fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let obj = std::path::Path::new(&manifest)
        .join("packaging")
        .join("RD-EverSearch.ico.obj");
    println!("cargo:rerun-if-changed={}", obj.display());
    // 图形版与命令行版都嵌入同一套应用图标，资源管理器 / 任务栏 / 属性页显示一致。
    if std::env::var_os("CARGO_FEATURE_GUI").is_some()
        || std::env::var_os("CARGO_FEATURE_CLI").is_some()
    {
        println!("cargo:rustc-link-arg={}", obj.display());
    }
}