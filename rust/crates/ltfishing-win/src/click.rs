use std::ffi::c_void;
use std::thread;
use std::time::Duration;

use ltfishing_core::coords::{action_point, scale_click, ClickAction, LogicalPoint};
use ltfishing_core::emu::{EmuProcess, EmuType};
use ltfishing_core::vision::{DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_WIDTH};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetClientRect, GetWindowRect, IsWindow, SendMessageW,
    WM_LBUTTONDOWN, WM_LBUTTONUP,
};

use crate::capture::parse_emu_window_name;
use crate::error::WinError;

const MK_LBUTTON: usize = 0x0001;

pub fn make_lparam(x: i32, y: i32) -> isize {
    let lo = (x as u32) & 0xFFFF;
    let hi = ((y as u32) & 0xFFFF) << 16;
    (hi | lo) as i32 as isize
}

pub fn find_render_hwnd(parent_hwnd: isize) -> isize {
    if parent_hwnd == 0 {
        return 0;
    }
    let parent = HWND(parent_hwnd as *mut c_void);
    // SAFETY: `parent` is non-null; `w!` literals are null-terminated UTF-16.
    let child = unsafe {
        FindWindowExW(parent, HWND::default(), w!("RenderWindow"), w!("TheRender"))
            .ok()
            .filter(|h| !h.is_invalid())
            .or_else(|| {
                FindWindowExW(parent, HWND::default(), w!("subWin"), w!("TheRender"))
                    .ok()
                    .filter(|h| !h.is_invalid())
            })
            .or_else(|| {
                FindWindowExW(parent, HWND::default(), PCWSTR::null(), w!("TheRender"))
                    .ok()
                    .filter(|h| !h.is_invalid())
            })
            .or_else(|| {
                FindWindowExW(parent, HWND::default(), PCWSTR::null(), PCWSTR::null())
                    .ok()
                    .filter(|h| !h.is_invalid())
            })
    };
    child.map(|h| h.0 as isize).unwrap_or(parent_hwnd)
}

fn find_window_by_title(title: &str) -> Option<HWND> {
    let wide = HSTRING::from(title);
    // SAFETY: `wide` is null-terminated UTF-16.
    unsafe { FindWindowW(PCWSTR::null(), &wide) }
        .ok()
        .filter(|h| !h.is_invalid())
}

fn is_valid_window(hwnd: HWND) -> bool {
    !hwnd.is_invalid() && unsafe { IsWindow(hwnd).as_bool() }
}

pub struct WinClicker {
    parent_hwnd: HWND,
    hwnd: HWND,
    emu_type: EmuType,
    win_width: u32,
    win_height: u32,
}

// SAFETY: Win32 `HWND`s are process-wide window handles safe to move between threads.
unsafe impl Send for WinClicker {}

impl WinClicker {
    pub fn new(entry: Option<&EmuProcess>, emu_name: &str) -> Result<Self, WinError> {
        let (title, parsed_type) = parse_emu_window_name(emu_name)
            .ok_or_else(|| WinError::WindowNotFound(emu_name.to_string()))?;
        let emu_type = entry.and_then(|e| e.emu_type).unwrap_or(parsed_type);

        let parent_hwnd = entry
            .and_then(|e| e.hwnd)
            .map(|raw| HWND(raw as *mut c_void))
            .filter(|&h| is_valid_window(h))
            .or_else(|| find_window_by_title(&title))
            .ok_or_else(|| WinError::WindowNotFound(emu_name.to_string()))?;

        let render_raw = entry
            .and_then(|e| e.render_hwnd)
            .filter(|&raw| raw != 0)
            .unwrap_or_else(|| find_render_hwnd(parent_hwnd.0 as isize));
        let hwnd = HWND(render_raw as *mut c_void);

        let (win_width, win_height) = Self::query_window_size(parent_hwnd, hwnd, emu_type);

        Ok(Self {
            parent_hwnd,
            hwnd,
            emu_type,
            win_width,
            win_height,
        })
    }

    fn query_window_size(parent_hwnd: HWND, hwnd: HWND, emu_type: EmuType) -> (u32, u32) {
        if !is_valid_window(hwnd) {
            return (DEFAULT_WINDOW_WIDTH, DEFAULT_WINDOW_HEIGHT);
        }

        let mut client = RECT::default();
        // SAFETY: `hwnd` is a valid HWND and `client` is a valid mutable `RECT`.
        if unsafe { GetClientRect(hwnd, &mut client) }.is_ok() {
            let w = client.right - client.left;
            let h = client.bottom - client.top;
            if w > 0 && h > 0 {
                if emu_type == EmuType::Memu && hwnd == parent_hwnd {
                    return ((w - 39).max(1) as u32, (h - 31).max(1) as u32);
                }
                return (w as u32, h as u32);
            }
        }

        let mut rect = RECT::default();
        // SAFETY: `hwnd` is a valid HWND and `rect` is a valid mutable `RECT`.
        if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok() {
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            if emu_type == EmuType::Memu {
                return ((w - 39).max(1) as u32, (h - 31).max(1) as u32);
            }
            if w > 0 && h > 0 {
                return (w as u32, h as u32);
            }
        }

        (DEFAULT_WINDOW_WIDTH, DEFAULT_WINDOW_HEIGHT)
    }

    fn refresh_metrics_if_needed(&mut self) {
        if !is_valid_window(self.hwnd) {
            return;
        }
        let mut client = RECT::default();
        // SAFETY: `self.hwnd` is validated by `IsWindow`.
        if unsafe { GetClientRect(self.hwnd, &mut client) }.is_ok() {
            let w = client.right - client.left;
            let h = client.bottom - client.top;
            if w > 0 && h > 0 {
                let (wu, hu) = if self.emu_type == EmuType::Memu && self.hwnd == self.parent_hwnd {
                    ((w - 39).max(1) as u32, (h - 31).max(1) as u32)
                } else {
                    (w as u32, h as u32)
                };
                self.win_width = wu;
                self.win_height = hu;
            }
        }
    }

    pub fn click_logical(&mut self, x: i32, y: i32) -> Result<(), WinError> {
        self.refresh_metrics_if_needed();
        let (tx, ty) = scale_click(
            self.emu_type,
            self.win_width,
            self.win_height,
            LogicalPoint { x, y },
        );
        let lparam = LPARAM(make_lparam(tx, ty));
        // SAFETY: `self.hwnd` is a Win32 HWND; `WM_LBUTTONDOWN/UP` are synchronous window messages.
        unsafe {
            SendMessageW(self.hwnd, WM_LBUTTONDOWN, WPARAM(MK_LBUTTON), lparam);
        }
        thread::sleep(Duration::from_millis(80));
        // SAFETY: Same valid `self.hwnd` and `lparam`.
        unsafe {
            SendMessageW(self.hwnd, WM_LBUTTONUP, WPARAM(0), lparam);
        }
        Ok(())
    }

    pub fn click_action(&mut self, action: ClickAction) -> Result<(), WinError> {
        let pt = action_point(action)
            .ok_or_else(|| WinError::InvalidAction(format!("{action:?}")))?;
        self.click_logical(pt.x, pt.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_make_lparam_bit_packing() {
        assert_eq!(make_lparam(1020, 440), ((440 << 16) | 1020));
        assert_eq!(make_lparam(0, 0), 0);
        assert_eq!(make_lparam(-1, 10), ((10 << 16) | 0xFFFF));
    }

    #[test]
    fn test_invalid_inventory_slot_returns_err() {
        assert!(action_point(ClickAction::InventorySlot(0)).is_none());
        assert!(action_point(ClickAction::InventorySlot(19)).is_none());
        let mut clicker = WinClicker {
            parent_hwnd: HWND::default(),
            hwnd: HWND::default(),
            emu_type: EmuType::Ld,
            win_width: 1280,
            win_height: 720,
        };
        assert!(matches!(
            clicker.click_action(ClickAction::InventorySlot(0)),
            Err(WinError::InvalidAction(_))
        ));
    }
}
