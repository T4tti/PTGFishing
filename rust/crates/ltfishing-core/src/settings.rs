use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SettingsError {
    #[error("failed to read/write settings: {0}")]
    Io(#[from] std::io::Error),
    #[error("failed to serialize settings: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub rod_position: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self { rod_position: 1 }
    }
}

fn clamp_rod_position(pos: u8) -> u8 {
    pos.clamp(1, 18)
}

fn extract_pickle_text(bytes: &[u8]) -> Option<&str> {
    if bytes.is_empty() {
        return None;
    }

    // Standard Python pickle protocol 2..5 stream
    if bytes.first() == Some(&0x80) {
        let mut idx = 2; // skip PROTO + version
        if idx >= bytes.len() {
            return None;
        }
        if bytes[idx] == 0x95 {
            // FRAME opcode + 8-byte u64 frame length
            idx = idx.checked_add(9)?;
        }
        if idx >= bytes.len() {
            return None;
        }
        let (start, len) = match bytes[idx] {
            0x8c | 0x55 => {
                // SHORT_BINUNICODE / SHORT_BINSTRING
                let len = *bytes.get(idx + 1)? as usize;
                (idx + 2, len)
            }
            0x8d | 0x54 => {
                // BINUNICODE / BINSTRING
                let raw_len: [u8; 4] = bytes.get(idx + 1..idx + 5)?.try_into().ok()?;
                (idx + 5, u32::from_le_bytes(raw_len) as usize)
            }
            _ => return None,
        };
        let end = start.checked_add(len)?;
        let payload = bytes.get(start..end)?;
        return std::str::from_utf8(payload).ok();
    }

    std::str::from_utf8(bytes).ok()
}

pub fn parse_legacy_letong(bytes: &[u8]) -> Option<u8> {
    let text = extract_pickle_text(bytes)?;
    let token = text.split_whitespace().nth(13)?;
    let val = token.parse::<u8>().ok()?;
    (1..=18).contains(&val).then_some(val)
}

pub fn load_settings(settings_path: &Path, legacy_letong_path: Option<&Path>) -> Settings {
    if let Ok(raw) = std::fs::read_to_string(settings_path) {
        if let Ok(parsed) = serde_json::from_str::<Settings>(&raw) {
            return Settings {
                rod_position: clamp_rod_position(parsed.rod_position),
            };
        }
    }

    if let Some(letong_path) = legacy_letong_path {
        if let Ok(bytes) = std::fs::read(letong_path) {
            if let Some(pos) = parse_legacy_letong(&bytes) {
                return Settings { rod_position: pos };
            }
        }
    }

    Settings::default()
}

pub fn save_settings(settings_path: &Path, settings: &Settings) -> Result<(), SettingsError> {
    let normalized = Settings {
        rod_position: clamp_rod_position(settings.rod_position),
    };
    let json = serde_json::to_string_pretty(&normalized)?;
    std::fs::write(settings_path, json)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_protocol5_pickle(payload: &str) -> Vec<u8> {
        let b = payload.as_bytes();
        let mut out = vec![0x80, 0x05, 0x95, 0, 0, 0, 0, 0, 0, 0, 0];
        if b.len() <= u8::MAX as usize {
            out.push(0x8c);
            out.push(b.len() as u8);
        } else {
            out.push(0x8d);
            out.extend_from_slice(&(b.len() as u32).to_le_bytes());
        }
        out.extend_from_slice(b);
        out.push(0x94);
        out.push(b'.');
        out
    }

    #[test]
    fn test_legacy_letong_migration_cases() {
        let sample = include_bytes!("../../../fixtures/letong_sample.bin");
        assert_eq!(parse_legacy_letong(sample), Some(1));

        let p18 = make_protocol5_pickle("0 0 0 0 0 0 0 0 0 0 0 0 0 18");
        assert_eq!(parse_legacy_letong(&p18), Some(18));

        for bad in ["0", "19", "-1", "abc"] {
            let p = make_protocol5_pickle(&format!("0 0 0 0 0 0 0 0 0 0 0 0 0 {bad}"));
            assert_eq!(parse_legacy_letong(&p), None, "expected None for {bad}");
        }

        assert_eq!(parse_legacy_letong(b"\x80\x05\x8c\xff"), None);
        assert_eq!(parse_legacy_letong(b""), None);

        let dir = tempfile::tempdir().expect("tempdir");
        let json_path = dir.path().join("settings.json");
        let letong_path = dir.path().join("LETONG");
        std::fs::write(
            &letong_path,
            make_protocol5_pickle("0 0 0 0 0 0 0 0 0 0 0 0 0 12"),
        )
        .expect("write letong");

        // Migrates from LETONG when settings.json missing
        assert_eq!(
            load_settings(&json_path, Some(&letong_path)),
            Settings { rod_position: 12 }
        );

        // Prefers settings.json when present
        std::fs::write(&json_path, r#"{"rod_position": 5}"#).expect("write json");
        assert_eq!(
            load_settings(&json_path, Some(&letong_path)),
            Settings { rod_position: 5 }
        );

        // Defaults to 1 when both missing
        let missing_json = dir.path().join("missing.json");
        let missing_letong = dir.path().join("missing_letong");
        assert_eq!(
            load_settings(&missing_json, Some(&missing_letong)),
            Settings { rod_position: 1 }
        );
    }

    #[test]
    fn test_save_and_reload_settings_roundtrip() {
        let dir = tempfile::tempdir().expect("tempdir");
        let json_path = dir.path().join("settings.json");

        save_settings(&json_path, &Settings { rod_position: 7 }).expect("save 7");
        assert_eq!(
            load_settings(&json_path, None),
            Settings { rod_position: 7 }
        );

        save_settings(&json_path, &Settings { rod_position: 0 }).expect("save 0");
        assert_eq!(
            load_settings(&json_path, None),
            Settings { rod_position: 1 }
        );

        save_settings(&json_path, &Settings { rod_position: 25 }).expect("save 25");
        assert_eq!(
            load_settings(&json_path, None),
            Settings { rod_position: 18 }
        );
    }
}
