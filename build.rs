fn main() {
    println!("cargo:rerun-if-changed=assets/atolye.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/atolye.ico");
        res.set("ProductName", "Project Launcher");
        res.set("FileDescription", "Project Launcher");
        res.compile().expect("kaynak derlenemedi");
    }
}
