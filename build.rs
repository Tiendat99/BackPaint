fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico");
        res.set("ProductName", "BackPaint");
        res.set(
            "FileDescription",
            "BackPaint — Desktop & Lock Screen Wallpaper Manager",
        );
        res.set("InternalName", "BackPaint");
        res.set("OriginalFilename", "BackPaint.exe");
        let pkg_ver = env!("CARGO_PKG_VERSION");
        let file_ver = format!("{pkg_ver}.0");
        res.set("FileVersion", &file_ver);
        res.set("ProductVersion", &file_ver);
        // Note: gpui already embeds the Windows Common-Controls v6 / DPI manifest.
        if let Err(err) = res.compile() {
            eprintln!("cargo:warning=winresource compile skipped: {err}");
        }
    }
}
