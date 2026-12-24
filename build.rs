fn main() {
    #[cfg(feature = "original-ui")]
    {
        println!("cargo:rerun-if-changed=src/qt_ui");
        println!("cargo:rerun-if-changed=ui");
        let mut config = cpp_build::Config::new();
        config.include(std::env::var("DEP_QT_INCLUDE_PATH").expect("Qt include path"));
        #[cfg(windows)]
        config.flag("/utf-8");
        for flag in std::env::var("DEP_QT_COMPILE_FLAGS")
            .unwrap_or_default()
            .split(';')
            .filter(|s| !s.is_empty())
        {
            config.flag(flag);
        }
        config.build("src/qt_ui/mod.rs");
        println!("cargo:rustc-link-lib=Qt6UiTools");
    }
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
