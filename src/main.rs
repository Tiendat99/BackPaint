#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod config;
mod engine;
mod history;
mod i18n;
mod image_ops;
mod logger;
mod os;
mod sources;
mod ui;
mod updater;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(exit_code) = cli::handle_args(&args) {
        std::process::exit(exit_code);
    }

    let _guard = match os::ipc::acquire_gui_lock() {
        Some(g) if g.is_primary => g,
        _ => {
            logger::info("BackPaint đang chạy sẵn; bỏ qua mở thêm cửa sổ trùng.");
            return;
        }
    };

    ui::run_app();
}
