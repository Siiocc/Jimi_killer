fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("data/icon.ico")
            .set("ProductName", "Jimi_killer")
            .set("FileDescription", "Jimi_killer - 黑夜君临离线修改器");
        res.compile().expect("embed icon");
    }
    println!("cargo:rerun-if-changed=data/icon.ico");
}
