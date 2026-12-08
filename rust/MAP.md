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

## Bảng theo dõi Unit & Wave

| Wave | Unit / Crate | Nguồn Python tương ứng | Trạng thái | Tiêu chí Gate / Kiểm chứng |
|---|---|---|---|---|
| Wave 0 | `toolchain-setup` | — | `open` | `rustc`, `cargo`, `rustfmt`, `clippy` hoạt động trên `x86_64-pc-windows-msvc`; workspace biên dịch rỗng OK |
| Wave 0 | `golden-fixtures` | [TranscryptService.py](file:///d:/LDPlayer/LTFishing/src/TranscryptService.py), [util.py](file:///d:/LDPlayer/LTFishing/src/util.py), [ImageServiceWin.py](file:///d:/LDPlayer/LTFishing/src/ImageServiceWin.py), [ClickService.py](file:///d:/LDPlayer/LTFishing/src/ClickService.py), [ProcessService.py](file:///d:/LDPlayer/LTFishing/src/ProcessService.py), [LETONG](file:///d:/LDPlayer/LTFishing/src/LETONG) | `open` | Script `export_fixtures.py` sinh đầy đủ `rust/fixtures/*` từ mã nguồn Python |
| Wave 1 | `ltfishing-core::config-settings` | [applicationProperties.py](file:///d:/LDPlayer/LTFishing/src/applicationProperties.py), [UI.py](file:///d:/LDPlayer/LTFishing/src/UI.py#L75-L101) | `open` | Unit test JSON roundtrip + parse `LETONG` hợp lệ/lỗi/ngoài biên |
| Wave 1 | `ltfishing-core::crypto` | [TranscryptService.py](file:///d:/LDPlayer/LTFishing/src/TranscryptService.py), [util.py](file:///d:/LDPlayer/LTFishing/src/util.py) | `open` | Khớp 100% `crypto_vectors.json` (RSA-OAEP-SHA256 + AES-256-GCM + version check) |
| Wave 1 | `ltfishing-core::vision-coords` | [ImageServiceWin.py](file:///d:/LDPlayer/LTFishing/src/ImageServiceWin.py#L179-L281), [ClickService.py](file:///d:/LDPlayer/LTFishing/src/ClickService.py#L49-L177) | `open` | Khớp 100% `vision_vectors.json` & `click_vectors.json`, bao gồm `ceil`, banker's rounding & clamping |
| Wave 1 | `ltfishing-core::pattern-scan` | [ProcessService.py](file:///d:/LDPlayer/LTFishing/src/ProcessService.py#L331-L382) | `open` | Khớp `pattern_vectors.json`, test cross-chunk overlap & deduplication |
| Wave 1 | `ltfishing-core::fishing-fsm` | [UI.py](file:///d:/LDPlayer/LTFishing/src/UI.py#L506-L887) | `open` | Mock backend test đủ 18 state, `get_data` disambiguation, `store_fish` 5s timeout, `failed_count` 3/5, hủy luồng |
| **Checkpoint 1** | **Gate Wave 1** | — | `open` | `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p ltfishing-core` pass 100% → **Dừng báo cáo người dùng** |
| Wave 2 | `ltfishing-win::win-process` | [EmuProcessModel.py](file:///d:/LDPlayer/LTFishing/src/EmuProcessModel.py), [ProcessService.py](file:///d:/LDPlayer/LTFishing/src/ProcessService.py#L1-L329) | `open` | Dò LDPlayer (`ldconsole.exe`, Registry, `--comment leidian<N>`) & MEmu, `is_device_locked` |
| Wave 2 | `ltfishing-win::win-memory` | [ProcessService.py](file:///d:/LDPlayer/LTFishing/src/ProcessService.py#L324-L438), [FishingService.py](file:///d:/LDPlayer/LTFishing/src/FishingService.py) | `open` | RAII `ProcessHandle`, `VirtualQueryEx` + `ReadProcessMemory` 64 MB, `FishingMemory` 3 offset |
| Wave 2 | `ltfishing-win::win-capture` | [ImageServiceWin.py](file:///d:/LDPlayer/LTFishing/src/ImageServiceWin.py#L47-L178) | `open` | DPI scale, `PrintWindow(..., 2)`, crop `TheRender` thành `BgrFrame`, RAII GDI cleanup |
| Wave 2 | `ltfishing-win::win-click` | [ClickService.py](file:///d:/LDPlayer/LTFishing/src/ClickService.py#L10-L177) | `open` | `_find_render_hwnd`, `GetClientRect` refresh, `SendMessageW(WM_LBUTTONDOWN/UP)` |
| Wave 2 | `ltfishing-win::live-probe` | — | `open` | `examples/probe_emu.rs` đo hiệu năng quét RAM & chụp màn hình trên LDPlayer/MEmu thực tế |
| **Checkpoint 2** | **Gate Wave 2** | — | `open` | Workspace `fmt`/`clippy`/`test` pass + test thực tế trên giả lập Windows → **Dừng báo cáo người dùng** |
| Wave 3 | `ltfishing-app::boot-version` | [boot.py](file:///d:/LDPlayer/LTFishing/src/boot.py) | `open` | Check version `min.letong.io.vn`, Win32 `MessageBoxW`, `ShellExecuteW`, fail-open |
| Wave 3 | `ltfishing-app::egui-ui` | [UI.py](file:///d:/LDPlayer/LTFishing/src/UI.py) | `open` | UI `470x490` `#efa7b5`, font tiếng Việt, modal `Shutdown Option`, lock screen monitor, worker `mpsc` |
| Wave 3 | `ltfishing-app::windows-packaging` | [setup.py](file:///d:/LDPlayer/LTFishing/src/setup.py) | `open` | Release `LTFishing.exe` (~3–8 MB), icon cá mập + UAC `requireAdministrator` |
| **Checkpoint 3** | **Gate Wave 3** | — | `open` | Build release pass, smoke test toàn diện & so sánh kích thước/tốc độ vs bản Python → **Dừng báo cáo người dùng để duyệt cutover** |

## Ngoài phạm vi / Dead Code loại bỏ (ADR-003)
- `ImageServiceWin.findImg` (`cv2.matchTemplate` không có caller).
- Nút `Tùy chọn` (`optionBut` disabled, `onOption` rỗng), `ckSellFish`, 12 cờ `ckKeep*`, `tapOKSaleButton`, `tapOKSellCrowned`.
- Optional dependency `screen_brightness_control` (không nằm trong `requirements.txt`).
- Giữ nguyên `src/` (không xóa hoặc sửa mã Python) trong suốt quá trình migration.
