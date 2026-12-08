# LTFishing Rust Migration Map

## Mục tiêu
Xây dựng ứng dụng Pure Rust Windows x64 (`LTFishing.exe`, single binary) bảo toàn 100% hành vi đang hoạt động của ứng dụng Python trong [src/](file:///d:/LDPlayer/LTFishing/src/), đồng thời giữ nguyên `src/` làm bản tham chiếu đến khi người dùng xác nhận cutover.

## Chỉ mục Quyết định Kiến trúc (ADRs)
- [ADR-001](file:///d:/LDPlayer/LTFishing/rust/DECISIONS.md): Hình thái đích Pure Rust standalone binary
- [ADR-002](file:///d:/LDPlayer/LTFishing/rust/DECISIONS.md): GUI `eframe` / `egui` tách luồng worker + font tiếng Việt
- [ADR-003](file:///d:/LDPlayer/LTFishing/rust/DECISIONS.md): Phạm vi tính năng & dọn bỏ dead code
- [ADR-004](file:///d:/LDPlayer/LTFishing/rust/DECISIONS.md): Lưu cấu hình `settings.json` + migrate một lần từ `LETONG`
- [ADR-005](file:///d:/LDPlayer/LTFishing/rust/DECISIONS.md): Kiểm chứng bằng Golden Fixtures & chuẩn clippy/fmt
- [ADR-006](file:///d:/LDPlayer/LTFishing/rust/DECISIONS.md): Target Win64 MSVC, UAC manifest, icon & 3 Checkpoint
- [ADR-007](file:///d:/LDPlayer/LTFishing/rust/DECISIONS.md): Loại bỏ Khóa máy/Tắt máy/Báo lỗi & Tái thiết kế UI Dark Layered Dashboard (`ui-ux-pro-max`)

## Bảng theo dõi Unit & Wave

| Wave | Unit / Crate | Nguồn Python tương ứng | Trạng thái | Tiêu chí Gate / Kiểm chứng |
|---|---|---|---|---|
| Wave 0 | `toolchain-setup` | — | `done` | `rustc 1.100.1`, `cargo 1.100.1`, `rustfmt`, `clippy` trên `x86_64-pc-windows-msvc`; workspace biên dịch OK (`5d77fbc`) |
| Wave 0 | `golden-fixtures` | [TranscryptService.py](file:///d:/LDPlayer/LTFishing/src/TranscryptService.py), [util.py](file:///d:/LDPlayer/LTFishing/src/util.py), [ImageServiceWin.py](file:///d:/LDPlayer/LTFishing/src/ImageServiceWin.py), [ClickService.py](file:///d:/LDPlayer/LTFishing/src/ClickService.py), [ProcessService.py](file:///d:/LDPlayer/LTFishing/src/ProcessService.py), [LETONG](file:///d:/LDPlayer/LTFishing/src/LETONG) | `done` | `export_fixtures.py` đã xuất 5 file `rust/fixtures/*` từ `src/` (`48e7276`) |
| Wave 1 | `ltfishing-core::config-settings` | [applicationProperties.py](file:///d:/LDPlayer/LTFishing/src/applicationProperties.py), [UI.py](file:///d:/LDPlayer/LTFishing/src/UI.py#L75-L101) | `done` | Unit test JSON roundtrip + migrate `LETONG` (`2/2` pass, `a80b5ea`) |
| Wave 1 | `ltfishing-core::crypto` | [TranscryptService.py](file:///d:/LDPlayer/LTFishing/src/TranscryptService.py), [util.py](file:///d:/LDPlayer/LTFishing/src/util.py) | `done` | Khớp 100% `crypto_vectors.json` (`3/3` pass, `7104e44`) |
| Wave 1 | `ltfishing-core::vision-coords` | [ImageServiceWin.py](file:///d:/LDPlayer/LTFishing/src/ImageServiceWin.py#L179-L281), [ClickService.py](file:///d:/LDPlayer/LTFishing/src/ClickService.py#L49-L177) | `done` | Khớp 100% `vision_vectors.json` & `click_vectors.json` + banker rounding (`4/4` pass, `8c2e99f`) |
| Wave 1 | `ltfishing-core::pattern-scan` | [ProcessService.py](file:///d:/LDPlayer/LTFishing/src/ProcessService.py#L331-L382) | `done` | Khớp `pattern_vectors.json` + cross-chunk deduplication (`2/2` pass, `b0c28e9`) |
| Wave 1 | `ltfishing-core::fishing-fsm` | [UI.py](file:///d:/LDPlayer/LTFishing/src/UI.py#L506-L887) | `done` | Mock backend test đủ 18 state, disambiguation, 5s timeout, `failed_count` 3/5, stop (`4/4` pass, `b532d65`) |
| **Checkpoint 1** | **Gate Wave 1** | — | `done` | `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` (`15/15` pass: 9 unit + 6 golden fixtures) |
| Wave 2 | `ltfishing-win::win-process` | [EmuProcessModel.py](file:///d:/LDPlayer/LTFishing/src/EmuProcessModel.py), [ProcessService.py](file:///d:/LDPlayer/LTFishing/src/ProcessService.py#L1-L329) | `done` | Dò LDPlayer (`ldconsole.exe`, Registry, `--comment leidian<N>`) & MEmu, `is_device_locked` (`3/3` pass, `ac3eb4b`) |
| Wave 2 | `ltfishing-win::win-memory` | [ProcessService.py](file:///d:/LDPlayer/LTFishing/src/ProcessService.py#L324-L438), [FishingService.py](file:///d:/LDPlayer/LTFishing/src/FishingService.py) | `done` | RAII `ProcessHandle`, `VirtualQueryEx` + `ReadProcessMemory` 64 MB, `FishingMemory` 3 offset (`2/2` pass, `ffa3b00`) |
| Wave 2 | `ltfishing-win::win-capture` | [ImageServiceWin.py](file:///d:/LDPlayer/LTFishing/src/ImageServiceWin.py#L47-L178) | `done` | DPI scale, `PrintWindow(..., 2)`, crop `TheRender` thành `BgrFrame`, RAII GDI cleanup (`2/2` pass, `65d166f`) |
| Wave 2 | `ltfishing-win::win-click` | [ClickService.py](file:///d:/LDPlayer/LTFishing/src/ClickService.py#L10-L177) | `done` | `find_render_hwnd`, `GetClientRect` refresh, `SendMessageW(WM_LBUTTONDOWN/UP)` + `WinEmulatorBackend` (`2/2` pass, `d43f1ef`) |
| Wave 2 | `ltfishing-win::live-probe` | — | `done` | `examples/probe_emu.rs` biên dịch & chạy kiểm chứng `is_device_locked`, `is_screen_capturable` khớp `ImageGrab.grab()` |
| **Checkpoint 2** | **Gate Wave 2** | — | `done` | Workspace `fmt`/`clippy` (`-D warnings`), `24/24` tests pass + `probe_emu` chạy OK |
| Wave 3 | `ltfishing-app::boot-version` | [boot.py](file:///d:/LDPlayer/LTFishing/src/boot.py) | `done` | Check version `min.letong.io.vn`, Win32 `MessageBoxW`, `ShellExecuteW`, fail-open (`1/1` pass, `6fd88a2`) |
| Wave 3 | `ltfishing-app::egui-ui` | [UI.py](file:///d:/LDPlayer/LTFishing/src/UI.py) | `done` | Dark Layered Dashboard `440x500` (`#0F1221`), font tiếng Việt + tabular monospace, badge trạng thái, 6 thẻ độ hiếm, worker `mpsc` (`2/2` pass) |
| Wave 3 | `ltfishing-app::windows-packaging` | [setup.py](file:///d:/LDPlayer/LTFishing/src/setup.py) | `done` | Release `LTFishing.exe` (**5,161,984 bytes ≈ 4.92 MB** vs 200.7 MB Python), icon cá mập + UAC `requireAdministrator` |
| **Checkpoint 3** | **Gate Wave 3** | — | `done` | `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (**27/27 pass**) + release build OK |

## Ngoài phạm vi / Dead Code loại bỏ (ADR-003 & ADR-007)
- Tính năng `Khóa máy` (`LockWorkStation`, `is_device_locked`, `is_screen_capturable`), `Tắt máy` (modal `Shutdown Option`, `shutdown -s -t` / `-a`), và `Báo lỗi` (`FACEBOOK_SUPPORT_URL`).
- `ImageServiceWin.findImg` (`cv2.matchTemplate` không có caller).
- Nút `Tùy chọn` (`optionBut` disabled, `onOption` rỗng), `ckSellFish`, 12 cờ `ckKeep*`, `tapOKSaleButton`, `tapOKSellCrowned`.
- Optional dependency `screen_brightness_control` (không nằm trong `requirements.txt`).
- Giữ nguyên `src/` (không xóa hoặc sửa mã Python) trong suốt quá trình migration.
