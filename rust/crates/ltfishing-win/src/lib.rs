//! Windows Win32 and emulator integration layer for LTFishing.

pub mod capture;
pub mod error;
pub mod memory;
pub mod process;

pub use error::WinError;
