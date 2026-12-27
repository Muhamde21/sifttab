fn main() {
    println!("cargo:rerun-if-changed=assets/sifttab.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        #[cfg(windows)]
        {
            let mut res = winres::WindowsResource::new();
            res.set_icon("assets/sifttab.ico");
            res.set("ProductName", "SiftTab");
            res.set("FileDescription", "SiftTab — Ultra-light web browser");
            if let Err(err) = res.compile() {
                panic!("Failed to embed Windows icon/resources: {err}");
            }
        }
    }
}
