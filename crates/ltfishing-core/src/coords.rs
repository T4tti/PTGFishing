use crate::emu::EmuType;
use crate::vision::{DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_WIDTH};

pub const OFFSET_TOP_MEMU: i32 = 32;
pub const OFFSET_LEFT_MEMU: i32 = 1;
pub const OFFSET_TOP_LD: i32 = 0;
pub const OFFSET_LEFT_LD: i32 = 0;

pub const INVENTORY_X: [i32; 6] = [150, 340, 540, 750, 940, 1150];
pub const INVENTORY_Y: [i32; 3] = [280, 520, 710];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogicalPoint {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickAction {
    Fishing,
    Jump,
    Store,
    Repair,
    OkOpenCard,
    OpenCard,
    OpenAllCard,
    OpenBalo,
    CloseBalo,
    ClosePopup,
    InventorySlot(u8),
}

pub fn action_point(action: ClickAction) -> Option<LogicalPoint> {
    match action {
        ClickAction::Fishing => Some(LogicalPoint { x: 1020, y: 440 }),
        ClickAction::Jump => Some(LogicalPoint { x: 1130, y: 570 }),
        ClickAction::Store => Some(LogicalPoint { x: 926, y: 610 }),
        ClickAction::Repair => Some(LogicalPoint { x: 650, y: 540 }),
        ClickAction::OkOpenCard => Some(LogicalPoint { x: 634, y: 616 }),
        ClickAction::OpenCard => Some(LogicalPoint { x: 1030, y: 570 }),
        ClickAction::OpenAllCard => Some(LogicalPoint { x: 217, y: 659 }),
        ClickAction::OpenBalo => Some(LogicalPoint { x: 1223, y: 404 }),
        ClickAction::CloseBalo => Some(LogicalPoint { x: 1230, y: 60 }),
        ClickAction::ClosePopup => Some(LogicalPoint { x: 650, y: 540 }),
        ClickAction::InventorySlot(pos) => {
            if !(1..=18).contains(&pos) {
                return None;
            }
            let idx = usize::from(pos - 1);
            Some(LogicalPoint {
                x: INVENTORY_X[idx % 6],
                y: INVENTORY_Y[idx / 6],
            })
        }
    }
}

pub fn scale_click(emu_type: EmuType, win_w: u32, win_h: u32, pt: LogicalPoint) -> (i32, i32) {
    let w_ratio = f64::from(win_w) / f64::from(DEFAULT_WINDOW_WIDTH);
    let h_ratio = f64::from(win_h) / f64::from(DEFAULT_WINDOW_HEIGHT);
    let new_x = (f64::from(pt.x) * w_ratio).ceil() as i32;
    let new_y = (f64::from(pt.y) * h_ratio).ceil() as i32;

    match emu_type {
        EmuType::Memu => (new_x + OFFSET_LEFT_MEMU, new_y + OFFSET_TOP_MEMU),
        EmuType::Ld => (new_x + OFFSET_LEFT_LD, new_y + OFFSET_TOP_LD),
    }
}
