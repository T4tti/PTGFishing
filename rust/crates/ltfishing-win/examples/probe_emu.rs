use std::time::Instant;

use ltfishing_win::capture::{is_screen_capturable, WinCapture};
use ltfishing_win::memory::ProcessHandle;
use ltfishing_win::process::{discover_emulators, is_device_locked, resolve_headless_pid};

fn main() {
    let scan_enabled = std::env::args().any(|a| a == "--scan");

    println!("device_locked: {}", is_device_locked());
    println!("screen_capturable: {}", is_screen_capturable());

    let inv = discover_emulators();
    println!(
        "discovered: {} player procs, {} headless procs, {} named windows",
        inv.emus.len(),
        inv.headless.len(),
        inv.named_windows.len()
    );
    for w in &inv.named_windows {
        println!(
            "  - {} | type={:?} | headless_pid={:?} | hwnd={:?} | render_hwnd={:?}",
            w.display_name, w.emu_type, w.headless_pid, w.hwnd, w.render_hwnd
        );
    }

    if let Some(first) = inv.named_windows.first() {
        match WinCapture::new(Some(first), &first.display_name) {
            Ok(mut cap) => match cap.capture_screen_raw() {
                Ok(frame) => {
                    println!(
                        "capture OK: {}x{} (is_balo_appear={})",
                        frame.width,
                        frame.height,
                        frame.is_balo_appear()
                    );
                }
                Err(e) => println!("capture failed: {e}"),
            },
            Err(e) => println!("WinCapture::new failed: {e}"),
        }

        if scan_enabled {
            if let Some(pid) = resolve_headless_pid(&inv, &first.display_name) {
                match ProcessHandle::open_read(pid) {
                    Ok(mut proc_handle) => {
                        let t0 = Instant::now();
                        let candidates = proc_handle.scan_balo_addresses();
                        println!(
                            "scan PID {} finished in {} ms -> {} candidates: {:?}",
                            pid,
                            t0.elapsed().as_millis(),
                            candidates.len(),
                            candidates
                                .iter()
                                .map(|a| format!("0x{a:x}"))
                                .collect::<Vec<_>>()
                        );
                    }
                    Err(e) => println!("OpenProcess({pid}) failed: {e}"),
                }
            } else {
                println!("no headless PID resolved for {}", first.display_name);
            }
        }
    }
}
