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
        res.set("FileVersion", "1.0.0.0");
        res.set("ProductVersion", "1.0.0.0");
        // Note: gpui already embeds the Windows Common-Controls v6 / DPI manifest.
        if let Err(err) = res.compile() {
            eprintln!("cargo:warning=winresource compile skipped: {err}");
        }
    }
}
