fn main() {
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/sifttab.ico");
        res.set("ProductName", "SiftTab");
        res.set("FileDescription", "SiftTab — Ultra-light web browser");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Failed to embed Windows icon: {err}");
        }
    }
}
