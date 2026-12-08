use std::thread;
use std::time::{Duration, Instant};

use ltfishing_core::coords::ClickAction;
use ltfishing_core::fsm::{Clock, EmulatorBackend};
use ltfishing_core::vision::BgrFrame;

use crate::capture::WinCapture;
use crate::click::WinClicker;
use crate::memory::ProcessHandle;

#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn sleep(&self, dur: Duration) {
        thread::sleep(dur);
    }

    fn now(&self) -> Instant {
        Instant::now()
    }
}

pub struct WinEmulatorBackend {
    pub process: ProcessHandle,
    pub capture: WinCapture,
    pub clicker: WinClicker,
}

impl EmulatorBackend for WinEmulatorBackend {
    fn capture_frame(&mut self) -> Result<BgrFrame, String> {
        self.capture.capture_screen().map_err(|e| e.to_string())
    }

    fn click(&mut self, action: ClickAction) -> Result<(), String> {
        self.clicker.click_action(action).map_err(|e| e.to_string())
    }

    fn scan_balo_candidates(&mut self) -> Result<Vec<usize>, String> {
        Ok(self.process.scan_balo_addresses())
    }

    fn read_i32(&self, addr: usize) -> Result<i32, String> {
        self.process.read_i32(addr).map_err(|e| e.to_string())
    }
}
