//! Windows Win32 and emulator integration layer for LTFishing.

pub mod backend;
pub mod capture;
pub mod click;
pub mod error;
pub mod memory;
pub mod process;

pub use error::WinError;
