#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmuType {
    Ld,
    Memu,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EmuProcess {
    pub display_name: String,
    pub create_time: f64,
    pub emu_type: Option<EmuType>,
    pub headless_pid: Option<u32>,
    pub hwnd: Option<isize>,
    pub render_hwnd: Option<isize>,
}
