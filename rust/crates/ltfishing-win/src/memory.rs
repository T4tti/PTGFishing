use std::ffi::c_void;
use std::mem::size_of;

use ltfishing_core::fsm::{OFFSET_FISH_STATE, OFFSET_ROD};
use ltfishing_core::pattern::{
    scan_regions_chunked, MemoryReader, MemoryRegion, DEFAULT_CHUNK_SIZE,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Memory::{VirtualQueryEx, MEMORY_BASIC_INFORMATION};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ};

use crate::error::WinError;

const MEM_COMMIT: u32 = 0x1000;
const PAGE_GUARD: u32 = 0x100;
const PAGE_EXECUTE_READWRITE: u32 = 0x40;
const PAGE_READWRITE: u32 = 0x04;
const MAX_SCAN_ADDR: usize = 0x7FFF_FFFF_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionPriority {
    Skip,
    Primary,
    Fallback,
}

pub fn classify_mbi(state: u32, protect: u32) -> RegionPriority {
    if state != MEM_COMMIT || (protect & PAGE_GUARD) != 0 || matches!(protect & 0xFF, 0 | 1) {
        return RegionPriority::Skip;
    }
    match protect {
        PAGE_EXECUTE_READWRITE => RegionPriority::Primary,
        PAGE_READWRITE => RegionPriority::Fallback,
        _ => RegionPriority::Skip,
    }
}

struct HandleReader(HANDLE);

impl MemoryReader for HandleReader {
    fn read_into(&self, addr: usize, buf: &mut [u8]) -> usize {
        let mut bytes_read: usize = 0;
        // SAFETY: `self.0` is a valid open process handle with `PROCESS_VM_READ`, and `buf` is a
        // valid writable byte slice of `buf.len()` bytes.
        let ok = unsafe {
            ReadProcessMemory(
                self.0,
                addr as *const c_void,
                buf.as_mut_ptr() as *mut c_void,
                buf.len(),
                Some(&mut bytes_read),
            )
        };
        if ok.is_ok() {
            bytes_read
        } else {
            0
        }
    }
}

pub struct ProcessHandle {
    pid: u32,
    handle: HANDLE,
    scan_buf: Vec<u8>,
}

// SAFETY: Win32 process handles are process-wide and safe to transfer across threads when owned exclusively.
unsafe impl Send for ProcessHandle {}

impl Drop for ProcessHandle {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            // SAFETY: `self.handle` was returned by `OpenProcess` and is owned solely by `Self`.
            let _ = unsafe { CloseHandle(self.handle) };
        }
    }
}

impl ProcessHandle {
    pub fn open_read(pid: u32) -> Result<Self, WinError> {
        // SAFETY: `OpenProcess` is a standard Win32 call; we check its `Result` before storing `HANDLE`.
        let handle =
            unsafe { OpenProcess(PROCESS_VM_READ | PROCESS_QUERY_INFORMATION, false, pid) }
                .map_err(|source| WinError::OpenProcessFailed { pid, source })?;
        if handle.is_invalid() {
            return Err(WinError::OpenProcessFailed {
                pid,
                source: windows::core::Error::from_win32(),
            });
        }
        Ok(Self {
            pid,
            handle,
            scan_buf: Vec::new(),
        })
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    pub fn read_i32(&self, addr: usize) -> Result<i32, WinError> {
        let mut raw = [0u8; 4];
        let mut bytes_read: usize = 0;
        // SAFETY: `self.handle` is a valid process handle and `raw` is a 4-byte stack buffer.
        unsafe {
            ReadProcessMemory(
                self.handle,
                addr as *const c_void,
                raw.as_mut_ptr() as *mut c_void,
                raw.len(),
                Some(&mut bytes_read),
            )
        }
        .map_err(|source| WinError::ReadMemoryFailed { addr, source })?;
        if bytes_read != 4 {
            return Err(WinError::ReadMemoryFailed {
                addr,
                source: windows::core::Error::from_win32(),
            });
        }
        Ok(i32::from_le_bytes(raw))
    }

    pub fn read_u8(&self, addr: usize) -> Result<u8, WinError> {
        let mut raw = [0u8; 1];
        let mut bytes_read: usize = 0;
        // SAFETY: `self.handle` is a valid process handle and `raw` is a 1-byte stack buffer.
        unsafe {
            ReadProcessMemory(
                self.handle,
                addr as *const c_void,
                raw.as_mut_ptr() as *mut c_void,
                1,
                Some(&mut bytes_read),
            )
        }
        .map_err(|source| WinError::ReadMemoryFailed { addr, source })?;
        if bytes_read != 1 {
            return Err(WinError::ReadMemoryFailed {
                addr,
                source: windows::core::Error::from_win32(),
            });
        }
        Ok(raw[0])
    }

    pub fn collect_regions(&self) -> (Vec<MemoryRegion>, Vec<MemoryRegion>) {
        let mut primary = Vec::new();
        let mut fallback = Vec::new();
        let mut addr: usize = 0;

        while addr < MAX_SCAN_ADDR {
            let mut mbi = MEMORY_BASIC_INFORMATION::default();
            // SAFETY: `self.handle` has `PROCESS_QUERY_INFORMATION` and `mbi` is properly sized.
            let queried = unsafe {
                VirtualQueryEx(
                    self.handle,
                    Some(addr as *const c_void),
                    &mut mbi,
                    size_of::<MEMORY_BASIC_INFORMATION>(),
                )
            };
            if queried == 0 {
                break;
            }
            let base = mbi.BaseAddress as usize;
            let next_region = base.saturating_add(mbi.RegionSize);
            if next_region <= addr {
                break;
            }

            let region = MemoryRegion {
                base,
                size: mbi.RegionSize,
                protect: mbi.Protect.0,
            };
            match classify_mbi(mbi.State.0, mbi.Protect.0) {
                RegionPriority::Primary => primary.push(region),
                RegionPriority::Fallback => fallback.push(region),
                RegionPriority::Skip => {}
            }
            addr = next_region;
        }

        (primary, fallback)
    }

    pub fn scan_balo_addresses(&mut self) -> Vec<usize> {
        let (primary, fallback) = self.collect_regions();
        if self.scan_buf.len() != DEFAULT_CHUNK_SIZE {
            self.scan_buf.resize(DEFAULT_CHUNK_SIZE, 0);
        }
        let reader = HandleReader(self.handle);
        let mut results = scan_regions_chunked(&reader, &primary, &mut self.scan_buf);
        if results.is_empty() && !fallback.is_empty() {
            results = scan_regions_chunked(&reader, &fallback, &mut self.scan_buf);
        }
        results
    }
}

impl MemoryReader for ProcessHandle {
    fn read_into(&self, addr: usize, buf: &mut [u8]) -> usize {
        HandleReader(self.handle).read_into(addr, buf)
    }
}

pub struct FishingMemory<'a> {
    pub handle: &'a ProcessHandle,
    pub balo_addr: usize,
}

impl<'a> FishingMemory<'a> {
    pub fn fish_state(&self) -> Result<i32, WinError> {
        self.handle.read_i32(self.balo_addr + OFFSET_FISH_STATE)
    }

    pub fn balo_state(&self) -> Result<i32, WinError> {
        self.handle.read_i32(self.balo_addr)
    }

    pub fn is_not_holding_rod(&self) -> Result<bool, WinError> {
        Ok(self.handle.read_i32(self.balo_addr + OFFSET_ROD)? == 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_mbi_protection_rules() {
        assert_eq!(classify_mbi(0x1000, 0x40), RegionPriority::Primary);
        assert_eq!(classify_mbi(0x1000, 0x04), RegionPriority::Fallback);
        assert_eq!(classify_mbi(0x1000, 0x140), RegionPriority::Skip);
        assert_eq!(classify_mbi(0x1000, 0x104), RegionPriority::Skip);
        assert_eq!(classify_mbi(0x1000, 0x01), RegionPriority::Skip);
        assert_eq!(classify_mbi(0x1000, 0x00), RegionPriority::Skip);
        assert_eq!(classify_mbi(0x2000, 0x40), RegionPriority::Skip);
        assert_eq!(classify_mbi(0x10000, 0x40), RegionPriority::Skip);
    }

    #[test]
    fn test_open_invalid_pid_returns_err() {
        assert!(matches!(
            ProcessHandle::open_read(0),
            Err(WinError::OpenProcessFailed { pid: 0, .. })
        ));
    }
}
