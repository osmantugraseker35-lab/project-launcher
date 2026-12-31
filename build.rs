fn main() {
    println!("cargo:rerun-if-changed=assets/atolye.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/atolye.ico");
        res.set("ProductName", "Atölye");
        res.set("FileDescription", "Atölye");
        res.compile().expect("kaynak derlenemedi");
    }
}
