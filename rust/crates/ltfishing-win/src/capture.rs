use std::ffi::c_void;
use std::mem::size_of;
use std::thread;
use std::time::Duration;

use ltfishing_core::emu::{EmuProcess, EmuType};
use ltfishing_core::vision::{
    banker_round_i32, from_bgra_cropped, BgrFrame, DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_WIDTH,
};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits,
    GetWindowDC, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    HBITMAP, HDC, HGDIOBJ, SRCCOPY,
};
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::UI::Shell::{GetScaleFactorForDevice, DEVICE_PRIMARY};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetDesktopWindow, GetWindowRect, IsWindow,
};

use crate::error::WinError;

const CROP_TOP_MEMU: i32 = 32;
const CROP_LEFT_MEMU: i32 = 1;
const CROP_LEFT_LD: i32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CropRect {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

pub fn parse_emu_window_name(namepg: &str) -> Option<(String, EmuType)> {
    if let Some(prefix) = namepg.strip_suffix(" - LD") {
        if !prefix.is_empty() {
            return Some((prefix.to_string(), EmuType::Ld));
        }
    }
    if let Some(prefix) = namepg.strip_suffix(" - MEMU") {
        if !prefix.is_empty() {
            return Some((prefix.to_string(), EmuType::Memu));
        }
    }
    None
}

pub fn compute_ld_crop_offsets(scale_rate: f64) -> (i32, i32) {
    let safe_scale = if scale_rate > 0.0 { scale_rate } else { 1.0 };
    ((34.0 / safe_scale) as i32, (1.0 / safe_scale) as i32)
}

#[allow(clippy::too_many_arguments)]
pub fn compute_capture_crop(
    emu_type: EmuType,
    scale_rate: f64,
    buf_w: u32,
    buf_h: u32,
    win_rect: (i32, i32, i32, i32),
    render_rect: Option<(i32, i32, i32, i32)>,
    win_w: i32,
    win_h: i32,
) -> CropRect {
    let (left, top, _, _) = win_rect;
    let bw = buf_w as i32;
    let bh = buf_h as i32;

    let (cl, ct, cr, cb) = if let Some((rl, rt, rr, rb)) = render_rect {
        let cl = banker_round_i32(f64::from(rl - left) * scale_rate).max(0);
        let ct = banker_round_i32(f64::from(rt - top) * scale_rate).max(0);
        let cr = banker_round_i32(f64::from(rr - left) * scale_rate).min(bw);
        let cb = banker_round_i32(f64::from(rb - top) * scale_rate).min(bh);
        (cl, ct, cr, cb)
    } else if emu_type == EmuType::Memu {
        let cl = banker_round_i32(f64::from(CROP_LEFT_MEMU) * scale_rate);
        let ct = banker_round_i32(f64::from(CROP_TOP_MEMU) * scale_rate);
        let cr = banker_round_i32(f64::from(win_w + CROP_LEFT_MEMU) * scale_rate);
        let cb = banker_round_i32(f64::from(win_h + CROP_TOP_MEMU) * scale_rate);
        (cl, ct, cr, cb)
    } else {
        let (crop_top_ld, _) = compute_ld_crop_offsets(scale_rate);
        let cl = banker_round_i32(f64::from(CROP_LEFT_LD) * scale_rate);
        let ct = banker_round_i32(f64::from(crop_top_ld) * scale_rate);
        let cr = banker_round_i32(f64::from(win_w + CROP_LEFT_LD) * scale_rate);
        let cb = banker_round_i32(f64::from(win_h + crop_top_ld) * scale_rate);
        (cl, ct, cr, cb)
    };

    let left_u = cl.clamp(0, bw.saturating_sub(1)) as u32;
    let top_u = ct.clamp(0, bh.saturating_sub(1)) as u32;
    let right_u = cr.clamp((left_u as i32) + 1, bw.max(1)) as u32;
    let bottom_u = cb.clamp((top_u as i32) + 1, bh.max(1)) as u32;

    CropRect {
        left: left_u,
        top: top_u,
        right: right_u,
        bottom: bottom_u,
    }
}

struct WindowDcGuard(HWND, HDC);
impl Drop for WindowDcGuard {
    fn drop(&mut self) {
        if !self.1.is_invalid() {
            // SAFETY: `self.1` was returned by `GetWindowDC(self.0)`.
            unsafe {
                ReleaseDC(self.0, self.1);
            }
        }
    }
}

struct CompatDcGuard(HDC);
impl Drop for CompatDcGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` was created by `CreateCompatibleDC`.
            let _ = unsafe { DeleteDC(self.0) };
        }
    }
}

struct BitmapGuard(HBITMAP);
impl Drop for BitmapGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` was created by `CreateCompatibleBitmap` and is no longer selected.
            let _ = unsafe { DeleteObject(HGDIOBJ(self.0 .0)) };
        }
    }
}

struct SelectedObjectGuard(HDC, HGDIOBJ);
impl Drop for SelectedObjectGuard {
    fn drop(&mut self) {
        if !self.1.is_invalid() {
            // SAFETY: Restores the previous GDI object into `self.0` before `BitmapGuard` drops.
            unsafe {
                SelectObject(self.0, self.1);
            }
        }
    }
}

fn get_window_scale() -> f64 {
    // SAFETY: `GetScaleFactorForDevice` takes a standard enum value and has no pointer args.
    let factor = unsafe { GetScaleFactorForDevice(DEVICE_PRIMARY) };
    if factor.0 > 0 {
        f64::from(factor.0) / 100.0
    } else {
        1.0
    }
}

fn find_window_by_title(title: &str) -> Option<HWND> {
    let wide = HSTRING::from(title);
    // SAFETY: `wide` is null-terminated UTF-16 (`HSTRING`).
    unsafe { FindWindowW(PCWSTR::null(), &wide) }
        .ok()
        .filter(|h| !h.is_invalid())
}

fn find_render_child(parent: HWND) -> Option<HWND> {
    // SAFETY: `parent` is a valid HWND and literals are null-terminated (`w!`).
    unsafe {
        FindWindowExW(parent, HWND::default(), w!("RenderWindow"), w!("TheRender"))
            .ok()
            .filter(|h| !h.is_invalid())
            .or_else(|| {
                FindWindowExW(parent, HWND::default(), PCWSTR::null(), w!("TheRender"))
                    .ok()
                    .filter(|h| !h.is_invalid())
            })
    }
}

fn window_rect(hwnd: HWND) -> Option<(i32, i32, i32, i32)> {
    let mut r = RECT::default();
    // SAFETY: `r` is a valid mutable `RECT`.
    unsafe { GetWindowRect(hwnd, &mut r) }.ok()?;
    Some((r.left, r.top, r.right, r.bottom))
}

fn is_valid_window(hwnd: HWND) -> bool {
    !hwnd.is_invalid() && unsafe { IsWindow(hwnd).as_bool() }
}

pub struct WinCapture {
    hwnd: HWND,
    render_hwnd: Option<HWND>,
    emu_type: EmuType,
    scale_rate: f64,
    win_width: i32,
    win_height: i32,
}

// SAFETY: Win32 `HWND`s are process-wide window identifiers safe to transfer across threads.
unsafe impl Send for WinCapture {}

impl WinCapture {
    pub fn new(entry: Option<&EmuProcess>, emu_name: &str) -> Result<Self, WinError> {
        let (title, parsed_type) = parse_emu_window_name(emu_name)
            .ok_or_else(|| WinError::WindowNotFound(emu_name.to_string()))?;
        let emu_type = entry.and_then(|e| e.emu_type).unwrap_or(parsed_type);

        let hwnd = entry
            .and_then(|e| e.hwnd)
            .map(|raw| HWND(raw as *mut c_void))
            .filter(|&h| is_valid_window(h))
            .or_else(|| find_window_by_title(&title))
            .ok_or_else(|| WinError::WindowNotFound(emu_name.to_string()))?;

        let render_hwnd = entry
            .and_then(|e| e.render_hwnd)
            .map(|raw| HWND(raw as *mut c_void))
            .filter(|&h| is_valid_window(h))
            .or_else(|| find_render_child(hwnd));

        let scale_rate = get_window_scale();
        let (win_width, win_height) = Self::initial_window_size(
            hwnd,
            render_hwnd,
            emu_type,
            scale_rate,
        );

        Ok(Self {
            hwnd,
            render_hwnd,
            emu_type,
            scale_rate,
            win_width,
            win_height,
        })
    }

    fn initial_window_size(
        hwnd: HWND,
        render_hwnd: Option<HWND>,
        emu_type: EmuType,
        scale_rate: f64,
    ) -> (i32, i32) {
        if let Some(rh) = render_hwnd {
            if is_valid_window(rh) {
                if let Some((l, t, r, b)) = window_rect(rh) {
                    if r - l > 0 && b - t > 0 {
                        return (r - l, b - t);
                    }
                }
            }
        }
        if !is_valid_window(hwnd) {
            return (DEFAULT_WINDOW_WIDTH as i32, DEFAULT_WINDOW_HEIGHT as i32);
        }
        if let Some((l, t, r, b)) = window_rect(hwnd) {
            let w = r - l;
            let h = b - t;
            return match emu_type {
                EmuType::Memu => (w - 41, h - 33),
                EmuType::Ld => (
                    w - (38.0 / scale_rate) as i32,
                    h - (34.0 / scale_rate) as i32,
                ),
            };
        }
        (DEFAULT_WINDOW_WIDTH as i32, DEFAULT_WINDOW_HEIGHT as i32)
    }

    pub fn window_size(&self) -> (u32, u32) {
        (
            self.win_width.max(1) as u32,
            self.win_height.max(1) as u32,
        )
    }

    pub fn capture_screen_raw(&mut self) -> Result<BgrFrame, WinError> {
        let (left, top, right, bottom) = window_rect(self.hwnd)
            .ok_or_else(|| WinError::CaptureFailed("GetWindowRect failed".into()))?;
        let w = ((f64::from(right - left) * self.scale_rate).ceil() as i32).max(1);
        let h = ((f64::from(bottom - top) * self.scale_rate).ceil() as i32).max(1);

        // SAFETY: `self.hwnd` is a valid HWND; RAII guards guarantee ReleaseDC/DeleteDC/DeleteObject.
        let hwnd_dc = unsafe { GetWindowDC(self.hwnd) };
        if hwnd_dc.is_invalid() {
            return Err(WinError::CaptureFailed("GetWindowDC failed".into()));
        }
        let _hwnd_dc_guard = WindowDcGuard(self.hwnd, hwnd_dc);

        // SAFETY: `hwnd_dc` is a valid HDC.
        let save_dc = unsafe { CreateCompatibleDC(hwnd_dc) };
        if save_dc.is_invalid() {
            return Err(WinError::CaptureFailed("CreateCompatibleDC failed".into()));
        }
        let _save_dc_guard = CompatDcGuard(save_dc);

        // SAFETY: `hwnd_dc` is valid and `w, h >= 1`.
        let save_bmp = unsafe { CreateCompatibleBitmap(hwnd_dc, w, h) };
        if save_bmp.is_invalid() {
            return Err(WinError::CaptureFailed(
                "CreateCompatibleBitmap failed".into(),
            ));
        }
        let _bmp_guard = BitmapGuard(save_bmp);

        // SAFETY: `save_dc` and `save_bmp` are valid GDI handles; `_sel_guard` restores old object before `_bmp_guard` drops.
        let old_obj = unsafe { SelectObject(save_dc, HGDIOBJ(save_bmp.0)) };
        let _sel_guard = SelectedObjectGuard(save_dc, old_obj);

        // SAFETY: `self.hwnd` and `save_dc` are valid; flag 2 = PW_RENDERFULLCONTENT.
        let ok = unsafe { PrintWindow(self.hwnd, save_dc, PRINT_WINDOW_FLAGS(2)) };
        if !ok.as_bool() {
            return Err(WinError::CaptureFailed("PrintWindow returned FALSE".into()));
        }

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down DIB matching GDI GetBitmapBits layout
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
        // SAFETY: `bgra` is sized to `w * h * 4` bytes and `bmi` matches 32-bit top-down BGRA.
        let scanlines = unsafe {
            GetDIBits(
                save_dc,
                save_bmp,
                0,
                h as u32,
                Some(bgra.as_mut_ptr() as *mut c_void),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        };
        if scanlines == 0 {
            return Err(WinError::CaptureFailed("GetDIBits failed".into()));
        }

        let r_rect = self
            .render_hwnd
            .filter(|&rh| is_valid_window(rh))
            .and_then(window_rect);
        if let Some((rl, rt, rr, rb)) = r_rect {
            self.win_width = (rr - rl).max(1);
            self.win_height = (rb - rt).max(1);
        }

        let crop = compute_capture_crop(
            self.emu_type,
            self.scale_rate,
            w as u32,
            h as u32,
            (left, top, right, bottom),
            r_rect,
            self.win_width,
            self.win_height,
        );

        from_bgra_cropped(
            &bgra,
            w as u32,
            h as u32,
            crop.left,
            crop.top,
            crop.right,
            crop.bottom,
        )
        .map_err(|e| WinError::CaptureFailed(e.to_string()))
    }

    pub fn capture_screen(&mut self) -> Result<BgrFrame, WinError> {
        let frame = self.capture_screen_raw()?;
        thread::sleep(Duration::from_millis(150));
        Ok(frame)
    }
}

pub fn is_screen_capturable() -> bool {
    // SAFETY: `GetDesktopWindow` returns the desktop HWND; RAII guards manage DCs & bitmap.
    let desktop = unsafe { GetDesktopWindow() };
    // SAFETY: `desktop` is a valid HWND.
    let dc = unsafe { GetWindowDC(desktop) };
    if dc.is_invalid() {
        return false;
    }
    let _dc_guard = WindowDcGuard(desktop, dc);

    // SAFETY: `dc` is a valid HDC.
    let mem_dc = unsafe { CreateCompatibleDC(dc) };
    if mem_dc.is_invalid() {
        return false;
    }
    let _mem_dc_guard = CompatDcGuard(mem_dc);

    // SAFETY: `dc` is a valid HDC for a 1x1 test bitmap.
    let bmp = unsafe { CreateCompatibleBitmap(dc, 1, 1) };
    if bmp.is_invalid() {
        return false;
    }
    let _bmp_guard = BitmapGuard(bmp);

    // SAFETY: `mem_dc` and `bmp` are valid GDI handles.
    let old = unsafe { SelectObject(mem_dc, HGDIOBJ(bmp.0)) };
    let _sel = SelectedObjectGuard(mem_dc, old);

    // SAFETY: `mem_dc` and `dc` are valid; copies 1x1 pixel to verify desktop capture works.
    unsafe { BitBlt(mem_dc, 0, 0, 1, 1, dc, 0, 0, SRCCOPY) }.is_ok()
}

pub fn lock_workstation() -> bool {
    // SAFETY: `LockWorkStation` takes no parameters and has no memory safety invariants.
    unsafe { LockWorkStation() }.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_emu_window_name() {
        assert_eq!(
            parse_emu_window_name("LDPlayer - LD"),
            Some(("LDPlayer".to_string(), EmuType::Ld))
        );
        assert_eq!(
            parse_emu_window_name("My - Tab - MEMU"),
            Some(("My - Tab".to_string(), EmuType::Memu))
        );
        assert_eq!(parse_emu_window_name("invalid"), None);
    }

    #[test]
    fn test_compute_crop_bounds() {
        assert_eq!(compute_ld_crop_offsets(1.0), (34, 1));
        assert_eq!(compute_ld_crop_offsets(1.25), (27, 0));
        assert_eq!(compute_ld_crop_offsets(1.5), (22, 0));

        let rect = compute_capture_crop(
            EmuType::Ld,
            1.25,
            1700,
            1000,
            (100, 100, 1400, 850),
            Some((102, 134, 1382, 854)),
            1280,
            720,
        );
        assert_eq!(rect.left, 2);
        assert_eq!(rect.top, 42);
        assert_eq!(rect.right, 1602);
        assert_eq!(rect.bottom, 942);

        let memu_rect = compute_capture_crop(
            EmuType::Memu,
            1.0,
            1321,
            753,
            (0, 0, 1321, 753),
            None,
            1280,
            720,
        );
        assert_eq!(
            memu_rect,
            CropRect {
                left: 1,
                top: 32,
                right: 1281,
                bottom: 752
            }
        );
    }
}
