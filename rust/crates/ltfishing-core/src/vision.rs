use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const DEFAULT_WINDOW_WIDTH: u32 = 1280;
pub const DEFAULT_WINDOW_HEIGHT: u32 = 720;
pub const COLOR_TOLERANCE: u8 = 5;
pub const STORE_FISH_BG_TOLERANCE: u8 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BgrColor(pub [u8; 3]);

pub const FISH_POPUP_WHITE: BgrColor = BgrColor([255, 255, 255]);
pub const FISH_ARRAY: BgrColor = BgrColor([230, 240, 248]);
pub const WHITE_ARRAY: BgrColor = BgrColor([197, 224, 228]);
pub const GREEN_ARRAY: BgrColor = BgrColor([103, 228, 163]);
pub const BLUE_ARRAY: BgrColor = BgrColor([217, 198, 89]);
pub const PURPLE_ARRAY: BgrColor = BgrColor([232, 147, 231]);
pub const CROWN_ARRAY: BgrColor = BgrColor([22, 187, 243]);
pub const IN_CLOSEABLE_SCREEN_ARRAY: BgrColor = BgrColor([243, 197, 65]);
pub const BALO_ARRAY: BgrColor = BgrColor([66, 65, 228]);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FishRarity {
    White,
    Green,
    Blue,
    Purple,
    Vvip,
    Big,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FishClassification {
    Trash,
    Card,
    Rarity(FishRarity),
}

#[derive(Debug, Error)]
pub enum VisionError {
    #[error("invalid BGRA buffer dimensions or crop bounds")]
    InvalidBuffer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BgrFrame {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

pub fn banker_round_i32(v: f64) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    v.round_ties_even() as i32
}

pub fn color_match(pixel: BgrColor, target: BgrColor, tol: u8) -> bool {
    if pixel == target {
        return true;
    }
    let tol_i16 = i16::from(tol);
    (i16::from(pixel.0[0]) - i16::from(target.0[0])).abs() <= tol_i16
        && (i16::from(pixel.0[1]) - i16::from(target.0[1])).abs() <= tol_i16
        && (i16::from(pixel.0[2]) - i16::from(target.0[2])).abs() <= tol_i16
}

pub fn from_bgra_cropped(
    bgra: &[u8],
    buf_w: u32,
    buf_h: u32,
    crop_left: u32,
    crop_top: u32,
    crop_right: u32,
    crop_bot: u32,
) -> Result<BgrFrame, VisionError> {
    let total_pixels = (buf_w as usize)
        .checked_mul(buf_h as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or(VisionError::InvalidBuffer)?;
    if bgra.len() < total_pixels
        || crop_left >= crop_right
        || crop_top >= crop_bot
        || crop_right > buf_w
        || crop_bot > buf_h
    {
        return Err(VisionError::InvalidBuffer);
    }

    let out_w = crop_right - crop_left;
    let out_h = crop_bot - crop_top;
    let mut data = Vec::with_capacity((out_w as usize) * (out_h as usize) * 3);

    for y in crop_top..crop_bot {
        let row_start = (y as usize) * (buf_w as usize) * 4;
        for x in crop_left..crop_right {
            let px = row_start + (x as usize) * 4;
            data.push(bgra[px]);
            data.push(bgra[px + 1]);
            data.push(bgra[px + 2]);
        }
    }

    Ok(BgrFrame {
        width: out_w,
        height: out_h,
        data,
    })
}

impl BgrFrame {
    pub fn from_bgr(width: u32, height: u32, data: Vec<u8>) -> Result<Self, VisionError> {
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(3));
        if expected != Some(data.len()) {
            return Err(VisionError::InvalidBuffer);
        }
        Ok(Self {
            width,
            height,
            data,
        })
    }

    pub fn pixel(&self, x: u32, y: u32) -> Option<BgrColor> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 3;
        Some(BgrColor([
            self.data[idx],
            self.data[idx + 1],
            self.data[idx + 2],
        ]))
    }

    pub fn crop(&self, x: i32, y: i32, w: i32, h: i32) -> Option<BgrFrame> {
        if self.width == 0 || self.height == 0 || w <= 0 || h <= 0 {
            return None;
        }
        let img_w = self.width as usize;
        let img_h = self.height as usize;
        let scale_x = img_w as f64 / f64::from(DEFAULT_WINDOW_WIDTH);
        let scale_y = img_h as f64 / f64::from(DEFAULT_WINDOW_HEIGHT);

        let new_x =
            ((f64::from(x) * scale_x).ceil() as isize).clamp(0, (img_w - 1) as isize) as usize;
        let new_y =
            ((f64::from(y) * scale_y).ceil() as isize).clamp(0, (img_h - 1) as isize) as usize;
        let new_w = ((f64::from(w) * scale_x).ceil() as isize).max(1) as usize;
        let new_h = ((f64::from(h) * scale_y).ceil() as isize).max(1) as usize;

        let end_x = (new_x + new_w).min(img_w);
        let end_y = (new_y + new_h).min(img_h);
        let out_w = end_x.saturating_sub(new_x);
        let out_h = end_y.saturating_sub(new_y);
        if out_w == 0 || out_h == 0 {
            return None;
        }

        let mut data = Vec::with_capacity(out_w * out_h * 3);
        for row in new_y..end_y {
            let start = (row * img_w + new_x) * 3;
            let end = start + out_w * 3;
            data.extend_from_slice(&self.data[start..end]);
        }

        Some(BgrFrame {
            width: out_w as u32,
            height: out_h as u32,
            data,
        })
    }

    pub fn get_fish_crown_img(&self) -> Option<BgrFrame> {
        self.crop(1032, 152, 9, 9)
    }

    pub fn get_fish_background_img(&self) -> Option<BgrFrame> {
        self.crop(1024, 262, 9, 9)
    }

    pub fn get_result_screen_img(&self) -> Option<BgrFrame> {
        self.crop(680, 603, 9, 9)
    }

    pub fn is_popup_fish(&self) -> bool {
        let Some(sub) = self.crop(1200, 170, 9, 9) else {
            return false;
        };
        if sub.width == 0 || sub.height == 0 {
            return false;
        }
        (0..sub.width).all(|x| {
            sub.pixel(x, 0)
                .is_some_and(|p| color_match(p, FISH_POPUP_WHITE, COLOR_TOLERANCE))
        })
    }

    pub fn is_white_type(&self) -> bool {
        self.pixel(0, 0)
            .is_some_and(|p| color_match(p, WHITE_ARRAY, COLOR_TOLERANCE))
    }

    pub fn is_green_type(&self) -> bool {
        self.pixel(0, 0)
            .is_some_and(|p| color_match(p, GREEN_ARRAY, COLOR_TOLERANCE))
    }

    pub fn is_blue_type(&self) -> bool {
        self.pixel(0, 0)
            .is_some_and(|p| color_match(p, BLUE_ARRAY, COLOR_TOLERANCE))
    }

    pub fn is_purple_type(&self) -> bool {
        self.pixel(0, 0)
            .is_some_and(|p| color_match(p, PURPLE_ARRAY, COLOR_TOLERANCE))
    }

    pub fn is_vvip_type(&self) -> bool {
        let Some(first) = self.pixel(0, 0) else {
            return false;
        };
        (0..self.width).any(|x| self.pixel(x, 0).is_some_and(|p| p != first))
    }

    pub fn is_crowned(&self) -> bool {
        self.data.chunks_exact(3).any(|px| {
            color_match(
                BgrColor([px[0], px[1], px[2]]),
                CROWN_ARRAY,
                COLOR_TOLERANCE,
            )
        })
    }

    pub fn is_in_closeable_screen(&self) -> bool {
        self.pixel(0, 0)
            .is_some_and(|p| color_match(p, IN_CLOSEABLE_SCREEN_ARRAY, COLOR_TOLERANCE))
    }

    pub fn is_popup_appear(&self) -> bool {
        self.crop(580, 545, 1, 1)
            .and_then(|sub| sub.pixel(0, 0))
            .is_some_and(|p| color_match(p, IN_CLOSEABLE_SCREEN_ARRAY, COLOR_TOLERANCE))
    }

    pub fn is_trash(&self) -> bool {
        let Some(px) = self.crop(1064, 434, 1, 1).and_then(|sub| sub.pixel(0, 0)) else {
            return false;
        };
        !color_match(px, FISH_ARRAY, COLOR_TOLERANCE)
    }

    pub fn is_card(&self) -> bool {
        let left_ok = self
            .crop(950, 560, 9, 9)
            .and_then(|sub| sub.pixel(0, 0))
            .is_some_and(|p| color_match(p, IN_CLOSEABLE_SCREEN_ARRAY, COLOR_TOLERANCE));
        let right_ok = self
            .crop(1105, 560, 9, 9)
            .and_then(|sub| sub.pixel(0, 0))
            .is_some_and(|p| color_match(p, IN_CLOSEABLE_SCREEN_ARRAY, COLOR_TOLERANCE));
        left_ok && right_ok
    }

    pub fn is_opening_card(&self) -> bool {
        let Some(px) = self.crop(217, 659, 1, 1).and_then(|sub| sub.pixel(0, 0)) else {
            return false;
        };
        !color_match(px, IN_CLOSEABLE_SCREEN_ARRAY, COLOR_TOLERANCE)
    }

    pub fn is_balo_appear(&self) -> bool {
        self.crop(1213, 390, 9, 9)
            .and_then(|sub| sub.pixel(0, 0))
            .is_some_and(|p| color_match(p, BALO_ARRAY, COLOR_TOLERANCE))
    }

    pub fn classify_fish(&self, is_big_fish: bool) -> FishClassification {
        if self.is_trash() {
            return FishClassification::Trash;
        }
        if self.is_card() {
            return FishClassification::Card;
        }
        if is_big_fish {
            return FishClassification::Rarity(FishRarity::Big);
        }
        let Some(bg) = self.get_fish_background_img() else {
            return FishClassification::Rarity(FishRarity::White);
        };
        if bg.is_vvip_type() {
            return FishClassification::Rarity(FishRarity::Vvip);
        }
        let center_pixel = if bg.width > 4 && bg.height > 4 {
            bg.pixel(4, 4)
        } else {
            bg.pixel(0, 0)
        };
        let Some(px) = center_pixel else {
            return FishClassification::Rarity(FishRarity::White);
        };
        if color_match(px, PURPLE_ARRAY, STORE_FISH_BG_TOLERANCE) {
            FishClassification::Rarity(FishRarity::Purple)
        } else if color_match(px, BLUE_ARRAY, STORE_FISH_BG_TOLERANCE) {
            FishClassification::Rarity(FishRarity::Blue)
        } else if color_match(px, GREEN_ARRAY, STORE_FISH_BG_TOLERANCE) {
            FishClassification::Rarity(FishRarity::Green)
        } else {
            FishClassification::Rarity(FishRarity::White)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_banker_rounding_and_tiny_frame_clamping() {
        assert_eq!(banker_round_i32(2.5), 2);
        assert_eq!(banker_round_i32(3.5), 4);
        assert_eq!(banker_round_i32(0.5), 0);
        assert_eq!(banker_round_i32(-2.5), -2);
        assert_eq!(banker_round_i32(-3.5), -4);

        let empty = BgrFrame::from_bgr(0, 0, vec![]).expect("empty frame");
        assert!(empty.crop(100, 100, 9, 9).is_none());
        assert!(!empty.is_popup_fish());
        assert!(!empty.is_balo_appear());

        let tiny = BgrFrame::from_bgr(10, 10, vec![0; 10 * 10 * 3]).expect("tiny frame");
        let sub = tiny.crop(1200, 170, 9, 9).expect("clamped crop");
        assert!(sub.width >= 1 && sub.height >= 1);
    }

    #[test]
    fn test_from_bgra_cropped_extracts_bgr() {
        // 2x2 BGRA image
        let bgra = vec![
            1, 2, 3, 255, 4, 5, 6, 255, // row 0
            7, 8, 9, 255, 10, 11, 12, 255, // row 1
        ];
        let frame = from_bgra_cropped(&bgra, 2, 2, 1, 0, 2, 2).expect("crop");
        assert_eq!(frame.width, 1);
        assert_eq!(frame.height, 2);
        assert_eq!(frame.pixel(0, 0), Some(BgrColor([4, 5, 6])));
        assert_eq!(frame.pixel(0, 1), Some(BgrColor([10, 11, 12])));
    }
}
