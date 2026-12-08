# LTFishing Domain & Symbol Glossary

Tài liệu chuẩn hóa tên kiểu, hằng số, offset bộ nhớ, tọa độ và trạng thái game giữa mã nguồn Python (`src/`) và Cargo workspace (`rust/`). Mọi crate trong `rust/` phải sử dụng thống nhất các định danh này.

## 1. Ánh xạ Module & Kiểu dữ liệu

| Python (`src/`) | Rust Crate / Module | Tên Rust chuẩn | Ghi chú |
|---|---|---|---|
| `applicationProperties.py` | `ltfishing-core::config` | `APP_NAME`, `VERSION`, `BASE_URL`, `VERSION_URL`, `LANDING_PAGE_URL`, `BAD_VERSION`, `FACEBOOK_SUPPORT_URL`, `PRIVATE_KEY_PEM`, `PUBLIC_KEY_PEM` | Hằng số ứng dụng |
| `LETONG` (`loadSettings` / `storeSettings`) | `ltfishing-core::settings` | `Settings` (`rod_position: u8`), `load_settings`, `save_settings`, `parse_legacy_letong` | JSON thay thế pickle + migrate 1 lần |
| `TranscryptService.py` + `util.py` | `ltfishing-core::crypto` | `is_new_version_released`, `decrypt_response_json`, `encrypt_request`, `rsa_decrypt_string`, `aes_gcm_decrypt` | RSA-OAEP SHA256 + AES-256-GCM |
| `EmuProcessModel.py` | `ltfishing-core::emu` | `EmuType` (`Ld`, `Memu`), `EmuProcess` | Thông tin tiến trình giả lập |
| `ImageServiceWin.py` (thuần) | `ltfishing-core::vision` | `BgrColor`, `BgrFrame`, `FishRarity`, `color_match`, `banker_round_i32` | Không dùng OpenCV/NumPy |
| `ClickService.py` (tọa độ) | `ltfishing-core::coords` | `LogicalPoint`, `ClickAction`, `scale_click`, `inventory_slot_point` | Chuẩn `1280x720` |
| `ProcessService.py` (scanner thuần) | `ltfishing-core::pattern` | `MemoryRegion`, `MemoryReader`, `scan_bytes_for_balo`, `scan_regions_chunked` | Mẫu 14 byte, chunk 64 MB |
| `UI.py` (logic câu cá) | `ltfishing-core::fsm` | `EmulatorBackend`, `Clock`, `FishingEngine`, `FishingStats`, `UiEvent` | Tách rời UI |
| `UI.py` (`formatOnlineTime`) | `ltfishing-core::timer` | `format_online_time(seconds: u64) -> String` | Định dạng `HH:MM:SS` |
| `ProcessService.py` (Win32) | `ltfishing-win::process` | `discover_emulators`, `is_device_locked` | `ldconsole.exe`, Registry, `EnumWindows` |
| `ProcessService.py` + `FishingService.py` | `ltfishing-win::memory` | `ProcessHandle`, `WinMemoryReader`, `FishingMemory` | `VirtualQueryEx` + `ReadProcessMemory` |
| `ImageServiceWin.py` (Win32) | `ltfishing-win::capture` | `WinCapture`, `is_screen_capturable`, `lock_workstation` | `PrintWindow(..., 2)` + DPI |
| `ClickService.py` (Win32) | `ltfishing-win::click` | `WinClicker`, `find_render_hwnd` | `SendMessageW` `WM_LBUTTONDOWN/UP` |
| `boot.py` | `ltfishing-app::boot` | `check_version_on_boot`, `BootOutcome` | `ureq` + `MessageBoxW` |
| `UI.py` (giao diện) | `ltfishing-app::ui` | `LtFishingApp`, `ShutdownModalState` | `eframe` / `egui` `470x490` |

## 2. Mẫu tìm kiếm RAM & Offsets (`ProcessService.py`, `FishingService.py`)

- **Mẫu 14 byte (`bytes_pattern_Search`)**:
  - Prefix (6 bytes): `[0x20, 0x41, 0xCD, 0xCC, 0x4C, 0x3E]`
  - Wildcard (6 bytes): `......` (bất kỳ giá trị nào)
  - Suffix (2 bytes): `[0x00, 0x00]`
  - `PATTERN_LEN = 14`
- **Offsets (`i32` little-endian)**:
  - `OFFSET_BALO: usize = 238` (`balo_addr = match_addr + 238`)
  - `OFFSET_FISH_STATE: usize = 324` (`balo_addr + 324`)
  - `OFFSET_ROD: usize = 549` (`balo_addr + 549`; `== 0` nghĩa là chưa cầm cần)
  - Trạng thái balo tại `balo_addr + 0`: `300` = đang mở, `0` = đang đóng.
- **Vùng nhớ ưu tiên (`VirtualQueryEx`)**:
  - `MEM_COMMIT = 0x1000`, bỏ qua `PAGE_GUARD` (`0x100`) và `PAGE_NOACCESS` (`0x01`) / `0`.
  - `primary_regions`: `Protect == 0x40` (`PAGE_EXECUTE_READWRITE`).
  - `fallback_regions`: `Protect == 0x04` (`PAGE_READWRITE`) — chỉ quét nếu `primary_regions` không ra kết quả.
  - Kích thước chunk đọc: `CHUNK_SIZE = 64 * 1024 * 1024` (64 MiB), `OVERLAP = 14` bytes.

## 3. Bảng trạng thái câu cá (`UI.py` lines 719–812)

| State (`i32`) | Nhãn trạng thái tiếng Việt | Hành động chính trong FSM |
|---:|---|---|
| `0` | `Đang rảnh` (hoặc `Lỗi thả cần 5 lần` khi `failed_count == 5`) | Kiểm tra `failed_count == 3` (`solve_problem`) / `5` (dừng); cập nhật counter từ `previous_state == 9` hoặc `8 \| 12`; sleep `0.3s`, bấm Fishing, sleep `1.0s`, `previous_state = 0`, `failed_count += 1` |
| `1` | `Đang thả cần câu` | Chỉ cập nhật UI |
| `3` | `Đã thả cần câu` | Reset `failed_count = 0`, `is_big_fish = false` |
| `4` | `Cá xuất hiện` | Chỉ cập nhật UI |
| `5` | `Cá cắn` | Bấm Jump, sleep `0.3s` |
| `6` | `Đang kéo cá` | Chỉ cập nhật UI |
| `7` | `Cá bay lên` | Chỉ cập nhật UI |
| `8` | `Câu thất bại` | `previous_state = 8` |
| `9` | `Câu thành công` | Lần đầu (`previous_state != 9`): gọi `store_fish`, sleep `0.3s`. Các lần lặp (`previous_state == 9`): chụp màn hình và xử lý theo thứ tự `is_card` → `is_in_closeable(result_screen)` → `is_popup_fish` → `is_opening_card` → `is_popup_appear`; đặt `previous_state = 9` |
| `11` | `Cần hỏng` | Sleep `0.6s`, bấm Repair (`(650,540)` x2 cách `1.0s`), sleep `0.6s` |
| `12` | `Đứt dây` | `previous_state = 12` |
| `15` | `Cá vip cắn` | Nếu `previous_state != 15`: bấm Jump, `previous_state = 15` |
| `16` | `Đang câu cá vip` | Chỉ cập nhật UI |
| `17` | `Cá vip đang lướt` | Bấm Jump, `is_big_fish = true`, sleep `0.3s` |
| `18` | `Đang kéo cá vip` | Chỉ cập nhật UI |
| `20` | `Cá vip vào balo` | `is_big_fish = true`, sleep `5.0s` |
| `24` | `Cá choáng` | Bấm Jump |
| `25` | `Cá hết choáng` | Chỉ cập nhật UI |

Chu kỳ poll vòng lặp chính: `40ms` (`0.04s`, 25 Hz).

## 4. Không gian tọa độ (`1280x720`) & Màu BGR (`ImageServiceWin.py`, `ClickService.py`)

### Hằng số màu BGR (lưu ý thứ tự kênh `B, G, R` của Win32 BGRX / OpenCV)
- `FISH_POPUP_WHITE`: `[255, 255, 255]`
- `FISH_ARRAY`: `[230, 240, 248]`
- `WHITE_ARRAY`: `[197, 224, 228]`
- `GREEN_ARRAY`: `[103, 228, 163]`
- `BLUE_ARRAY`: `[217, 198, 89]`
- `PURPLE_ARRAY`: `[232, 147, 231]`
- `CROWN_ARRAY`: `[22, 187, 243]`
- `IN_CLOSEABLE_SCREEN_ARRAY`: `[243, 197, 65]`
- `BALO_ARRAY`: `[66, 65, 228]`
- `COLOR_TOLERANCE = 5` (mặc định), `STORE_FISH_BG_TOLERANCE = 20` (dùng trong `storeFish`).

### Vùng kiểm tra ảnh (`x, y, w, h` trên `1280x720`)
- `is_popup_fish`: `(1200, 170, 9, 9)` — mọi pixel ở hàng `0` khớp `FISH_POPUP_WHITE` (`tol=5`).
- `get_fish_crown_img`: `(1032, 152, 9, 9)`.
- `get_fish_background_img`: `(1024, 262, 9, 9)` — kiểm tra `is_vvip_type` (hàng `0` có pixel khác `row[0][0]`), hoặc pixel tâm `(4, 4)` với `tol=20` theo thứ tự `PURPLE` → `BLUE` → `GREEN` → mặc định `White`.
- `get_result_screen_img`: `(680, 603, 9, 9)` — khớp `IN_CLOSEABLE_SCREEN_ARRAY` tại `(0, 0)`.
- `is_popup_appear`: `(580, 545, 1, 1)` — khớp `IN_CLOSEABLE_SCREEN_ARRAY`.
- `is_trash`: `(1064, 434, 1, 1)` — **không** khớp `FISH_ARRAY`.
- `is_card`: `(950, 560, 9, 9)` và `(1105, 560, 9, 9)` — cả hai khớp `IN_CLOSEABLE_SCREEN_ARRAY` tại `(0, 0)`.
- `is_opening_card`: `(217, 659, 1, 1)` — **không** khớp `IN_CLOSEABLE_SCREEN_ARRAY`.
- `is_balo_appear`: `(1213, 390, 9, 9)` — pixel `(0, 0)` khớp `BALO_ARRAY`.

### Tọa độ Click (`1280x720`) & Offset giả lập
- `Fishing`: `(1020, 440)` | `Jump`: `(1130, 570)` | `Store`: `(926, 610)`
- `Repair`: `(650, 540)` x2 (nghỉ `1.0s`) | `OkOpenCard`: `(634, 616)` | `OpenCard`: `(1030, 570)`
- `OpenAllCard`: `(217, 659)` | `OpenBalo`: `(1223, 404)` | `CloseBalo`: `(1230, 60)` | `ClosePopup`: `(650, 540)`
- `InventorySlot(pos 1..=18)`: `X = [150, 340, 540, 750, 940, 1150]`, `Y = [280, 520, 710]` (`col = (pos - 1) % 6`, `row = (pos - 1) / 6`).
- Offset click theo giả lập: `Memu => (+1, +32)`, `Ld => (0, 0)`. Thời gian giữ nhấn chuột: `80ms`.
