fn main() {
    slint_build::compile("ui/app.slint").expect("Slint build failed");

    // cfg(windows) di build.rs melihat mesin pembuild, bukan target
    // (pelajaran dari Lyrion buatan Claude).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Morph");
        res.set("FileDescription", "Morph — dynamic island desktop dengan maskot interaktif");
        res.set("CompanyName", "Fathul");
        res.set("LegalCopyright", "Copyright (c) 2026 Fathul — MIT License");
        res.set("FileVersion", env!("CARGO_PKG_VERSION"));
        res.set("ProductVersion", env!("CARGO_PKG_VERSION"));
        if let Err(e) = res.compile() {
            println!("cargo:warning=icon resource gagal: {e}");
        }
    }
}
