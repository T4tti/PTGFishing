use std::time::Duration;

use ltfishing_core::config::{BAD_VERSION, LANDING_PAGE_URL, VERSION, VERSION_URL};
use ltfishing_core::crypto::{decrypt_response_json, is_new_version_released};
use serde_json::Value;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDYES, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO, SW_SHOWNORMAL,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionStatus {
    Deprecated,
    UpdateAvailable { latest: String },
    UpToDate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootDecision {
    Proceed,
    Exit,
}

pub fn evaluate_version_payload(val: &Value) -> VersionStatus {
    let Some(data) = val.get("data") else {
        return VersionStatus::UpToDate;
    };
    let name = data.get("name").and_then(Value::as_str).unwrap_or("");
    if name == BAD_VERSION {
        return VersionStatus::Deprecated;
    }
    if let Some(tag_name) = data.get("tagName").and_then(Value::as_str) {
        if is_new_version_released(VERSION, tag_name) {
            return VersionStatus::UpdateAvailable {
                latest: tag_name.to_string(),
            };
        }
    }
    VersionStatus::UpToDate
}

pub fn open_url(url: &str) {
    let url_w = HSTRING::from(url);
    // SAFETY: `url_w` and `w!("open")` are null-terminated UTF-16 strings; `ShellExecuteW` is standard Win32 shell open.
    unsafe {
        ShellExecuteW(
            HWND::default(),
            w!("open"),
            &url_w,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn run_boot_check() -> BootDecision {
    let resp = match ureq::get(VERSION_URL)
        .timeout(Duration::from_secs(2))
        .call()
    {
        Ok(r) => r,
        Err(_) => return BootDecision::Proceed,
    };

    let Ok(body) = resp.into_string() else {
        return BootDecision::Proceed;
    };

    let Ok(decrypted) = decrypt_response_json(&body) else {
        return BootDecision::Proceed;
    };

    match evaluate_version_payload(&decrypted) {
        VersionStatus::Deprecated => {
            // SAFETY: UTF-16 string literals (`w!`) are valid null-terminated strings.
            unsafe {
                MessageBoxW(
                    HWND::default(),
                    w!("Tool không còn được hỗ trợ"),
                    w!("Không hỗ trợ"),
                    MB_OK | MB_ICONINFORMATION,
                );
            }
            BootDecision::Exit
        }
        VersionStatus::UpdateAvailable { .. } => {
            // SAFETY: UTF-16 string literals (`w!`) are valid null-terminated strings.
            let choice = unsafe {
                MessageBoxW(
                    HWND::default(),
                    w!("Đã có phiên bản mới.\nBạn có muốn cập nhật không?"),
                    w!("Phiên bản mới"),
                    MB_YESNO | MB_ICONQUESTION,
                )
            };
            if choice == IDYES {
                open_url(LANDING_PAGE_URL);
                return BootDecision::Exit;
            }
            BootDecision::Proceed
        }
        VersionStatus::UpToDate => BootDecision::Proceed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_evaluate_version_payload() {
        let deprecated = json!({"data": {"tagName": "3.1.0", "name": "DEPRECATED"}});
        assert_eq!(
            evaluate_version_payload(&deprecated),
            VersionStatus::Deprecated
        );

        let newer = json!({"data": {"tagName": "3.2.0", "name": "RELEASE"}});
        assert_eq!(
            evaluate_version_payload(&newer),
            VersionStatus::UpdateAvailable {
                latest: "3.2.0".to_string()
            }
        );

        let same = json!({"data": {"tagName": "3.1.0", "name": "RELEASE"}});
        assert_eq!(evaluate_version_payload(&same), VersionStatus::UpToDate);

        let malformed = json!({"unexpected": true});
        assert_eq!(
            evaluate_version_payload(&malformed),
            VersionStatus::UpToDate
        );
    }
}
