# LTFishing

Công cụ tự động câu cá hỗ trợ các trình giả lập Android trên Windows (**LDPlayer**, **MEmu**), đã được migrate sang **Pure Rust** thành 1 file thực thi độc lập gọn nhẹ (~4,9 MB).

---

## ✨ Điểm nổi bật (Phiên bản Pure Rust)

- **1 file `.exe` độc lập (~4,9 MB):** Loại bỏ hoàn toàn Python runtime, OpenCV, NumPy, Pillow và Tkinter (giảm ~97,5% so với bản đóng gói Python `cx_Freeze` ~200,7 MB).
- **Quét RAM & chụp màn hình Win32 native:** Dùng trực tiếp `VirtualQueryEx` / `ReadProcessMemory` với buffer 64 MiB tái sử dụng (zero-copy) và GDI `PrintWindow` RAII an toàn tài nguyên.
- **Giao diện Dark Dashboard hiện đại (`eframe` / `egui`):** Tách hoàn toàn luồng câu cá qua `mpsc` channel (khắc phục lỗi thread-safety của Tkinter), hiển thị đồng hồ/bộ đếm tabular monospace, trạng thái kết nối trực tiếp và 6 thẻ độ hiếm cá có nhãn tiếng Việt rõ ràng.
- **Tự động nâng quyền Administrator:** Bản release nhúng sẵn icon cá mập và UAC manifest (`requireAdministrator`).
- **Cấu hình chuẩn `settings.json`:** Tự động đọc và chuyển đổi 1 lần giá trị vị trí cần câu từ file `LETONG` cũ nếu tồn tại cạnh file `.exe`.

---

## 📁 Cấu trúc dự án

```text
LTFishing/
├── rust/                                 # Ứng dụng Pure Rust (Khuyên dùng)
│   ├── Cargo.toml                        # Cargo workspace
│   ├── DECISIONS.md                      # Các quyết định kiến trúc (ADR-001..ADR-007)
│   ├── GLOSSARY.md                       # Chuẩn hóa offset RAM, state 0..25, tọa độ & màu BGR
│   ├── MAP.md                            # Bản đồ tiến độ migration theo Wave
│   ├── fixtures/                         # Golden characterization fixtures xuất từ Python
│   └── crates/
│       ├── ltfishing-core/               # Lõi thuần: crypto RSA/AES, pixel vision, pattern scan, FSM, settings
│       ├── ltfishing-win/                # Win32: dò LDPlayer/MEmu, đọc RAM, GDI capture, SendMessage click
│       └── ltfishing-app/                # Entrypoint boot check + giao diện egui + đóng gói LTFishing.exe
└── src/                                  # Mã nguồn Python gốc (giữ lại làm bản tham chiếu)
```

---

## 🛠️ Yêu cầu hệ thống & Build bản Rust (Khuyên dùng)

### Yêu cầu khi chạy `LTFishing.exe`
- **Hệ điều hành:** Windows 10 / 11 (64-bit)
- **Quyền:** Administrator (bản release tự động bật hộp thoại UAC khi mở)

### Yêu cầu khi build từ mã nguồn
- **Rust toolchain:** `stable-x86_64-pc-windows-msvc` (cài qua [rustup](https://rustup.rs/) hoặc `winget install -e --id Rustlang.Rustup`)
- **Build Tools:** Visual Studio 2022 với bộ **Desktop development with C++ (MSVC)**

### Build file thực thi Release (`LTFishing.exe`)

```powershell
cargo build --manifest-path rust/Cargo.toml --release -p ltfishing-app
```

- File đầu ra duy nhất: `rust/target/release/LTFishing.exe` (~4,9 MB).
- Có thể copy riêng file `LTFishing.exe` sang bất kỳ thư mục nào để chạy (không cần thư mục `assets/` đi kèm).

### Chạy kiểm thử, Lint & Chẩn đoán giả lập

```powershell
# Kiểm tra định dạng & cảnh báo nghiêm ngặt
cargo fmt --manifest-path rust/Cargo.toml --check
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings

# Chạy toàn bộ unit tests & golden fixture tests đối chứng với Python
cargo test --manifest-path rust/Cargo.toml --workspace

# (Tùy chọn) Chẩn đoán dò giả lập & đo tốc độ quét RAM (chạy trong terminal Administrator)
cargo run --manifest-path rust/Cargo.toml -p ltfishing-win --example probe_emu -- --scan
```

---

## 🐍 Phiên bản Python gốc (Tham chiếu / Legacy)

Thư mục `src/` được giữ nguyên để đối chiếu hành vi. Nếu cần chạy hoặc đóng gói bản Python cũ:

```powershell
cd src
pip install -r requirements.txt

# Chạy trực tiếp từ mã nguồn
python boot.py

# Đóng gói bằng cx_Freeze -> src/build/exe.win-amd64-<python>/LTFishing.exe
python setup.py build

# Hoặc đóng gói 1 file bằng PyInstaller -> src/dist/LTFishing.exe
pyinstaller --noconsole --name "LTFishing" --icon="assets/icons8-shark-lineal-color-96.ico" --add-data "assets;assets" --add-data "LETONG;." boot.py
```

---

## ⚠️ Lưu ý quan trọng khi sử dụng

1. **Quyền Administrator:** Cần chạy với quyền quản trị để đọc bộ nhớ tiến trình giả lập (`Ld9BoxHeadless.exe` / `MEmuHeadless.exe`) và gửi sự kiện click vào cửa sổ `TheRender`.
2. **Lưu cấu hình:** Bản Rust tự động tạo và lưu file `settings.json` cùng thư mục với `LTFishing.exe`. Nếu trong thư mục có sẵn file `LETONG` từ bản cũ và chưa có `settings.json`, ứng dụng sẽ tự động đọc lại vị trí cần câu ở lần chạy đầu tiên.
3. **Cảnh báo Antivirus / Windows Defender:** Do ứng dụng đọc bộ nhớ tiến trình giả lập (`OpenProcess` / `ReadProcessMemory`), một số phần mềm diệt virus có thể báo nhầm (False Positive). Hãy thêm thư mục chứa `LTFishing.exe` vào danh sách loại trừ (Exclusion) nếu bị chặn.
