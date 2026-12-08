# LTFishing

Công cụ tự động câu cá hỗ trợ trên các trình giả lập Android (**LDPlayer**, **MEmu**) cho Windows.

Ứng dụng đã được migrate sang **Pure Rust** (`rust/`): đóng gói thành **1 file `LTFishing.exe` duy nhất (~4,9 MB)**, giao diện Dark Dashboard (`eframe` / `egui`), không phụ thuộc Python, OpenCV, NumPy hay Pillow ở runtime. Thư mục `src/` được giữ nguyên làm bản tham chiếu.

---

## 📋 Yêu cầu hệ thống (Bản Rust)

### Để chạy `LTFishing.exe`
- **Hệ điều hành:** Windows 10 / 11 (64-bit)
- **Quyền:** Administrator (bản release đã nhúng sẵn UAC manifest `requireAdministrator` để đọc bộ nhớ tiến trình giả lập và gửi click vào cửa sổ render)

### Để phát triển & build từ mã nguồn
- **Rust toolchain:** Rust stable target `x86_64-pc-windows-msvc` (`rustup`, kèm `rustfmt` và `clippy`)
- **C++ Build Tools:** Visual Studio 2022 (hoặc Build Tools) với thành phần *Desktop development with C++*

---

## 🗂️ Cấu trúc dự án

```text
LTFishing/
├── rust/
│   ├── Cargo.toml                 # Cargo workspace
│   ├── DECISIONS.md               # Các quyết định kiến trúc (ADR-001..ADR-007)
│   ├── GLOSSARY.md                # Từ điển chuẩn hóa offset RAM, trạng thái & màu BGR
│   ├── MAP.md                     # Lộ trình & trạng thái migration
│   ├── fixtures/                  # Dữ liệu kiểm chứng đối chiếu 1:1 với Python
│   └── crates/
│       ├── ltfishing-core/        # Lõi thuần: crypto, settings, vision BGR, pattern scan, FSM
│       ├── ltfishing-win/         # Tích hợp Win32: dò LDPlayer/MEmu, VirtualQueryEx/RPM, PrintWindow, SendMessageW
│       └── ltfishing-app/         # Boot check, UI Dark Dashboard (eframe/egui) & đóng gói .exe
└── src/                           # Mã nguồn Python gốc (tham chiếu)
```

---

## 🚀 Build, Kiểm thử & Chạy (Pure Rust)

1. **Kiểm tra định dạng, lint và chạy toàn bộ test (27 unit & golden fixture tests):**
   ```powershell
   cargo fmt --manifest-path rust/Cargo.toml --check
   cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
   cargo test --manifest-path rust/Cargo.toml --workspace
   ```

2. **Build file thực thi `.exe` độc lập (Release LTO):**
   ```powershell
   cargo build --manifest-path rust/Cargo.toml --release -p ltfishing-app
   ```
   - Kết quả: `rust/target/release/LTFishing.exe` (~4,9 MB, đã nhúng icon và UAC manifest `requireAdministrator`).

3. *(Tùy chọn)* **Công cụ chẩn đoán giả lập & quét RAM trực tiếp:**
   ```powershell
   cargo run --manifest-path rust/Cargo.toml -p ltfishing-win --example probe_emu -- --scan
   ```

---

## 🎮 Hướng dẫn sử dụng nhanh

1. Mở giả lập **LDPlayer** hoặc **MEmu** và vào màn hình câu cá (có biểu tượng balo / chấm than).
2. Chạy `LTFishing.exe` (xác nhận hộp thoại UAC Administrator).
3. Chọn đúng cửa sổ giả lập (hoặc bấm **Làm mới**), chọn **Vị trí cần câu** (`Ô 1` – `Ô 18`), rồi bấm **Kết nối**.
4. Khi trạng thái hiển thị **Sẵn sàng**, bấm **Bắt đầu câu**. Theo dõi thời gian, số lần thành công/thất bại và thống kê 6 loại cá ngay trên bảng điều khiển.

---

## ⚠️ Lưu ý quan trọng

1. **Quyền Administrator:** Bản release `LTFishing.exe` tự động yêu cầu quyền Administrator để sử dụng `OpenProcess` / `ReadProcessMemory` đọc trạng thái game trong tiến trình headless giả lập và `SendMessageW` gửi thao tác click.
2. **File cấu hình (`settings.json`):** Vị trí cần câu được lưu tự động vào `settings.json` đặt cạnh `LTFishing.exe`. Nếu thư mục có sẵn file `LETONG` của bản Python cũ và chưa có `settings.json`, ứng dụng sẽ tự động migrate vị trí cần câu một lần ở lần chạy đầu tiên.
3. **Cảnh báo Antivirus / Windows Defender:** Do ứng dụng đọc bộ nhớ tiến trình giả lập, một số phần mềm diệt virus có thể nhận diện nhầm (False Positive). Hãy thêm thư mục chứa `LTFishing.exe` vào danh sách loại trừ (Exclusion) nếu bị chặn.

---

## 🐍 Phiên bản Python gốc (`src/` — Tham chiếu)

Mã nguồn Python gốc vẫn được giữ nguyên trong `src/` để đối chiếu:

- **Chạy từ mã nguồn:**
  ```powershell
  cd src
  pip install -r requirements.txt
  python boot.py
  ```
- **Đóng gói bằng `cx_Freeze`:**
  ```powershell
  cd src
  python setup.py build
  ```
- **Đóng gói 1 file bằng `PyInstaller`:**
  ```powershell
  cd src
  pyinstaller --noconsole --name "LTFishing" --icon="assets/icons8-shark-lineal-color-96.ico" --add-data "assets;assets" --add-data "LETONG;." boot.py
  ```
