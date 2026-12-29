fn main() {
    #[cfg(windows)]
    {
        let icon_path = std::path::Path::new("../../assets/icons/icon.ico");
        println!("cargo:rerun-if-changed={}", icon_path.display());
        if icon_path.exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon(icon_path.to_str().unwrap());
            let version = env!("CARGO_PKG_VERSION");
            res.set("FileVersion", version);
            res.set("ProductVersion", version);
            res.set("ProductName", "diff");
            res.set("FileDescription", "diff - League of Legends companion");
            res.set("CompanyName", "diff contributors");
            res.set("LegalCopyright", "MIT License");
            if let Err(err) = res.compile() {
                println!("cargo:warning=Failed to embed Windows icon resource: {err}");
            }
        }
    }
}
