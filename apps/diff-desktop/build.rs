fn main() {
    #[cfg(windows)]
    {
        let icon_path = std::path::Path::new("../diff-app/src-tauri/icons/icon.ico");
        println!("cargo:rerun-if-changed={}", icon_path.display());
        if icon_path.exists() {
            let mut res = tauri_winres::WindowsResource::new();
            res.set_icon(icon_path.to_str().unwrap());
            if let Err(err) = res.compile() {
                println!("cargo:warning=Failed to embed Windows icon resource: {err}");
            }
        }
    }
}
