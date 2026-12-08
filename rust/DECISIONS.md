# LTFishing Rust Migration — Architectural Decision Records

Tài liệu này ghi nhận toàn bộ quyết định kiến trúc đã được người dùng phê duyệt tại Vòng 1 (2026-12-08) làm chuẩn tham chiếu cho quá trình migrate ứng dụng LTFishing (2,094 dòng Python, bản build `cx_Freeze` 200.7 MB) sang Rust.

## ADR-001: Hình thái đích là Pure Rust Standalone Binary
Status: accepted (2026-12-08)
Context: Ứng dụng LTFishing hiện có 2,094 dòng Python trên 11 file trong `src/`, đóng gói qua `cx_Freeze` thành thư mục `src/build/exe.win-amd64-3.14/` nặng 200.7 MB. Việc giữ mô hình hybrid PyO3 vẫn kéo theo Python runtime, Tkinter, OpenCV, NumPy và lỗi đa luồng của Tkinter.
Decision: Viết lại toàn bộ ứng dụng thành một file thực thi Pure Rust độc lập trên Windows x64 (`LTFishing.exe`, ~3–8 MB), loại bỏ hoàn toàn phụ thuộc Python, OpenCV, NumPy, Pillow và Tkinter ở runtime. Giữ nguyên thư mục `src/` làm bản tham chiếu cho đến khi người dùng xác nhận cutover.
Consequences: Không phụ thuộc môi trường Python trên máy người dùng; giảm mạnh kích thước phân phối và loại bỏ chi phí FFI/copy buffer khi quét RAM. Không dùng bridge PyO3 ở runtime cuối cùng.

## ADR-002: Thư viện GUI `eframe` / `egui` với luồng xử lý tách biệt
Status: superseded by ADR-007 (2026-12-08) — giữ nguyên `eframe` / `egui` + `mpsc`, thay giao diện hồng Tkinter cũ bằng Dark Layered Dashboard (`440x500`)
Context: Giao diện hiện tại (`src/UI.py`) là cửa sổ Tkinter cố định `470x490`, nền hồng `#efa7b5`, có các bộ đếm màu sắc riêng theo độ hiếm cá và hộp thoại phụ `Shutdown Option`. Trong bản Python, các thread nền (`onConnect`, `onStart`) gọi trực tiếp `label.config(...)` gây rủi ro race condition với UI thread.
Decision: Dùng `eframe` / `egui` (backend `glow`) tái tạo giao diện `470x490` nền `#efa7b5`, các bộ đếm màu sắc và modal `Shutdown Option`. Tách hoàn toàn vòng lặp câu cá và tác vụ nền sang worker thread riêng, giao tiếp với UI qua `std::sync::mpsc` channels và cờ dừng `Arc<AtomicBool>`. Nạp font TrueType hệ thống Windows (`C:\Windows\Fonts\segoeui.ttf`, fallback `comic.ttf` / `arial.ttf`) vào `egui::FontDefinitions` để hiển thị đầy đủ dấu tiếng Việt.
Consequences: Sửa triệt để lỗi thread-safety của Tkinter; giữ nguyên bố cục và nhãn tiếng Việt quen thuộc. Yêu cầu máy chạy hỗ trợ OpenGL tối thiểu cho `glow` (có thể cân nhắc fallback `native-windows-gui` nếu gặp môi trường không có GPU/RDP sau này bằng ADR mới).

## ADR-003: Phạm vi tính năng & Dọn bỏ Dead Code
Status: superseded by ADR-007 (2026-12-08) — loại bỏ thêm các tính năng Khóa máy, Tắt máy (Shutdown Option) và Báo lỗi (Facebook link) theo yêu cầu người dùng
Context: Mã nguồn `src/` chứa một số phần không được gọi hoặc đã vô hiệu hóa hoàn toàn: `ImageServiceWin.findImg` (`cv2.matchTemplate` không có caller), nút `Tùy chọn` (`optionBut` luôn `DISABLED`, `onOption` rỗng), `ckSellFish` và 12 cờ `ckKeep*` luôn `False`, `tapOKSaleButton` / `tapOKSellCrowned` rỗng, `util.encryptRequest` không được gọi, và optional import `screen_brightness_control` không nằm trong `requirements.txt`.
Decision: Bảo toàn 100% hành vi đang hoạt động thực tế của LTFishing (kiểm tra phiên bản từ `https://min.letong.io.vn/info/version/v2` giải mã RSA-OAEP-SHA256 + AES-256-GCM, fail-open khi mất mạng/lỗi server; dò LDPlayer & MEmu; quét RAM chunk 64 MB tìm `baloAddress`; auto-fishing FSM state `0..25`; phân loại độ hiếm cá; xử lý card/popup/rác; khóa máy `LockWorkStation` & hẹn giờ tắt máy `shutdown -s -t` / `-a`). Dọn bỏ toàn bộ dead code nêu trên (giữ `encrypt_request` chỉ nếu cần test đối chứng hoặc bỏ khỏi app runtime).
Consequences: Loại bỏ hoàn toàn nhu cầu kéo `opencv-python` và `Pillow` vào bản Rust; mã nguồn gọn, dễ kiểm thử và bảo trì.

## ADR-004: Lưu cấu hình chuẩn JSON & Migrate một lần từ `LETONG`
Status: accepted (2026-12-08)
Context: Bản Python lưu file `LETONG` cạnh file thực thi bằng Python `pickle` (198 bytes, protocol 5 `SHORT_BINUNICODE` chứa chuỗi 14 số nguyên cách nhau bởi khoảng trắng/xuống dòng), nhưng `UI.loadSettings` / `UI.storeSettings` thực tế chỉ đọc duy nhất phần tử thứ 14 (chỉ số 13, giá trị 1-based của `rodPosition`) và ghi 13 số `0` cố định.
Decision: Lưu cấu hình mới tại `settings.json` cạnh `LTFishing.exe` với schema `{ "rod_position": 1 }` (hợp lệ `1..=18`). Khi khởi động, nếu chưa có `settings.json` nhưng tồn tại file `LETONG` cũ, thực hiện đọc/migrate một lần: giải mã payload UTF-8 từ khung Python pickle (`\x80\x05...\x8c<len><utf8>\x94.`), tách token theo khoảng trắng, lấy phần tử thứ 14 (1-based `1..=18`, mặc định `1` nếu lỗi hoặc ngoài biên), và lưu ra `settings.json` khi thoát hoặc thay đổi.
Consequences: Không cần kéo crate `serde-pickle` nặng hay phụ thuộc định dạng Python pickle lâu dài, đồng thời người dùng nâng cấp từ bản Python không bị mất vị trí cần câu đã lưu.

## ADR-005: Chiến lược kiểm chứng & Toolchain Pure Rust Workspace
Status: accepted (2026-12-08)
Context: Máy phát triển hiện chưa cài `cargo`/`rustc` (đã có sẵn Visual Studio 2022 Community với bộ VC++ tools) và package `rust-anything` npm thiếu optional binary `rust-anything-win32-x64`. Ngoài ra LTFishing là ứng dụng GUI + Win32 RAM scanner nên luồng `app front-door / app lift` (dành cho CLI/HTTP/library) không bao phủ trực tiếp được UI và `PrintWindow`.
Decision: Cài Rust stable toolchain (`x86_64-pc-windows-msvc`) qua `rustup`, tổ chức workspace Cargo sạch tại `rust/` gồm 3 crate (`ltfishing-core`, `ltfishing-win`, `ltfishing-app`). Dùng script Python đọc-chỉ (`rust/scripts/export_fixtures.py`) xuất bộ Golden Characterization Fixtures (`rust/fixtures/`) từ chính `src/` để kiểm chứng `ltfishing-core` 1:1 qua `cargo test`. Bắt buộc đạt `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, cấm `unwrap`/`expect`/`panic!` trên các đường lỗi có thể xảy ra, và cô lập mọi `unsafe` Win32 FFI kèm comment `// SAFETY:`.
Consequences: Tách bạch rõ phần logic thuần (test tự động 100% deterministic) khỏi phần Win32 API (test tích hợp trực tiếp trên Windows + LDPlayer/MEmu).

## ADR-006: Mục tiêu đóng gói, UAC Manifest & Các điểm dừng kiểm duyệt
Status: accepted (2026-12-08)
Context: LTFishing cần quyền Administrator để gọi `OpenProcess` / `ReadProcessMemory` vào tiến trình giả lập và gửi `SendMessage` vào cửa sổ render.
Decision: Target chuẩn `x86_64-pc-windows-msvc` cho Windows 10/11 64-bit. Đóng gói 1 file duy nhất `LTFishing.exe` (`#![windows_subsystem = "windows"]`, tối ưu release `lto = true`, `strip = true`), nhúng icon `src/assets/icons8-shark-lineal-color-96.ico` và manifest yêu cầu quyền `requireAdministrator` qua `winresource`. Áp dụng quy trình 3 Wave với điểm dừng báo cáo bắt buộc cho người dùng duyệt sau mỗi Wave (Wave 1 → Wave 2 → Wave 3).
Consequences: Người dùng chỉ cần chạy 1 file `.exe` duy nhất (Windows tự bật UAC prompt); giữ nguyên `src/` để đối chiếu song song đến khi chốt cutover.

## ADR-007: Loại bỏ Khóa máy/Tắt máy/Báo lỗi & Tái thiết kế UI theo ui-ux-pro-max
Status: accepted (2026-12-08)
Context: Người dùng yêu cầu loại bỏ các tính năng phụ (`Khóa máy`, `Tắt máy` + modal hẹn giờ, `Báo lỗi` mở link Facebook) để app tập trung hoàn toàn vào auto câu cá, đồng thời áp dụng quy chuẩn `ui-ux-pro-max` nâng cấp giao diện thay cho bố cục hồng Tkinter cũ (`#efa7b5`).
Decision: Loại bỏ toàn bộ nút/hộp thoại và Win32 helper của `Khóa máy` (`LockWorkStation`, `is_device_locked`, `is_screen_capturable`), `Tắt máy` (`shutdown -s -t` / `-a`), và `Báo lỗi` (`FACEBOOK_SUPPORT_URL`). Tái thiết kế cửa sổ `eframe`/`egui` (`440x500`) theo phong cách Dark Layered Dashboard (`#0F1221` canvas, `#171C30` cards, `#1E2540` elevated tiles, `#7C3AED` primary, `#10B981` Start CTA, `#F43F5E` Stop CTA, `#F1F5F9`/`#94A3B8` text), dùng `segoeui.ttf` cho văn bản tiếng Việt + `consola.ttf` tabular monospace cho đồng hồ/bộ đếm, và nhúng logo cá mập trực tiếp làm texture tiêu đề.
Consequences: Giao diện gọn gàng, độ tương phản cao, số liệu rõ ràng kèm nhãn tiếng Việt (không phụ thuộc màu sắc đơn lẻ) và giảm phụ thuộc Win32 (`Win32_System_Shutdown` được gỡ bỏ).
