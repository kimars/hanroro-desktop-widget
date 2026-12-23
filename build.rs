fn main() {
    #[cfg(windows)]
    {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/icon.ico")
            .set_manifest_file("distribution/rust/app.manifest")
            .set("ProductName", "한로로 바탕화면 위젯")
            .set("FileDescription", "한로로 위젯 · Rust")
            .set("CompanyName", "마스")
            .set("LegalCopyright", "Copyright 마스");
        r.compile().expect("Windows version resource");
    }
}
