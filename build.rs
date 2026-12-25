fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico");
        res.set("ProductName", "Wallcraft");
        res.set(
            "FileDescription",
            "Wallcraft — Desktop & Lock Screen Wallpaper Manager",
        );
        res.set("InternalName", "Wallcraft");
        res.set("OriginalFilename", "Wallcraft.exe");
        res.set("FileVersion", "3.0.0.0");
        res.set("ProductVersion", "3.0.0.0");
        // Note: gpui already embeds the Windows Common-Controls v6 / DPI manifest.
        if let Err(err) = res.compile() {
            eprintln!("cargo:warning=winresource compile skipped: {err}");
        }
    }
}
