#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod boot;
mod ui;

fn main() {
    if boot::run_boot_check() == boot::BootDecision::Exit {
        return;
    }
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let _ = ui::run_ui(exe_dir);
}
