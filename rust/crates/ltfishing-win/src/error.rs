use thiserror::Error;

#[derive(Debug, Error)]
pub enum WinError {
    #[error("emulator not found: {0}")]
    EmulatorNotFound(String),
    #[error("window not found: {0}")]
    WindowNotFound(String),
    #[error("failed to open process PID {pid}: {source}")]
    OpenProcessFailed {
        pid: u32,
        source: windows::core::Error,
    },
    #[error("failed to read memory at 0x{addr:x}: {source}")]
    ReadMemoryFailed {
        addr: usize,
        source: windows::core::Error,
    },
    #[error("screen capture failed: {0}")]
    CaptureFailed(String),
    #[error("invalid click action: {0}")]
    InvalidAction(String),
}
