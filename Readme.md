# LTFishing

Công cụ tự động câu cá game Play Together hỗ trợ trình giả lập Android trên Windows (**LDPlayer**, **MEmu**), viết bằng **Pure Rust** thành 1 file thực thi `.exe` độc lập gọn nhẹ (~4,9 MB).

---

## ✨ Tính năng chính

- **1 file `.exe` độc lập (~4,9 MB):** Chạy trực tiếp không cần cài Python, OpenCV, NumPy hay bất kỳ thư viện ngoài nào.
- **Tự động dò giả lập & quét RAM tốc độ cao:** Tự phát hiện tiến trình **LDPlayer** (`dnplayer.exe` / `ldconsole.exe`) & **MEmu** (`memu.exe`), quét bộ nhớ tiến trình headless qua `VirtualQueryEx` / `ReadProcessMemory` với buffer 64 MiB tái sử dụng.
- **Chụp màn hình & thao tác nền Win32 native:** Sử dụng GDI `PrintWindow` (RAII an toàn tài nguyên) và `SendMessageW` gửi thao tác trực tiếp vào cửa sổ `TheRender`.
- **Giao diện Dark Dashboard (`eframe` / `egui`):**
  - Tự động nạp font tiếng Việt hệ thống (`Segoe UI`) và font tabular monospace (`Consolas`) cho đồng hồ/bộ đếm.
  - Theo dõi trạng thái kết nối trực tiếp, đồng hồ phiên câu, tỷ lệ thành công/thất bại và bộ đếm 6 loại cá (`Trắng`, `Xanh lá`, `Xanh dương`, `Tím`, `VVIP`, `Cá to`).
  - Xử lý đa luồng an toàn qua `mpsc` channel và cờ dừng `AtomicBool`.
- **Tự động nâng quyền & lưu cấu hình:** Bản release nhúng sẵn icon cá mập và UAC manifest (`requireAdministrator`). Vị trí cần câu (`1..=18`) được lưu tự động vào `settings.json` (hỗ trợ đọc chuyển đổi 1 lần từ file `LETONG` cũ nếu có).

---

## 📁 Cấu trúc dự án

```text
LTFishing/
├── .gitignore                            # Bỏ qua /target/, settings.json, file IDE/local
├── Cargo.toml                            # Cargo workspace root
├── Cargo.lock                            # Khóa phiên bản dependency
├── Readme.md
├── assets/
│   └── icons8-shark-lineal-color-96.ico  # Icon ứng dụng (nhúng vào binary & cửa sổ)
├── crates/
│   ├── ltfishing-core/                   # Lõi thuần: crypto RSA/AES, pixel BGR vision, pattern scan, FSM, settings
│   ├── ltfishing-win/                    # Tầng Win32: dò LDPlayer/MEmu, đọc RAM, GDI capture, SendMessage click
│   └── ltfishing-app/                    # Entrypoint kiểm tra phiên bản, giao diện egui & đóng gói LTFishing.exe
└── fixtures/                             # Bộ golden characterization fixtures kiểm thử ltfishing-core
```

---

## 🛠️ Yêu cầu hệ thống

### Khi chạy file thực thi (`LTFishing.exe`)
- **Hệ điều hành:** Windows 10 / 11 (64-bit)
- **Quyền:** Administrator (bản release tự động yêu cầu quyền Admin qua UAC khi mở)

### Khi build từ mã nguồn
- **Rust toolchain:** `stable-x86_64-pc-windows-msvc` (cài qua [rustup](https://rustup.rs/) hoặc `winget install -e --id Rustlang.Rustup`)
- **C++ Build Tools:** Visual Studio 2022 với workload **Desktop development with C++ (MSVC)**

---

## 🚀 Hướng dẫn Build & Kiểm thử

Chạy các lệnh sau từ thư mục gốc repository:

### 1. Build file thực thi Release (`LTFishing.exe`)

```powershell
cargo build --release -p ltfishing-app
```

- Kết quả đầu ra: `target/release/LTFishing.exe` (~4,9 MB).
- Đây là file portable độc lập hoàn toàn — bạn có thể copy riêng `LTFishing.exe` đi sử dụng mà không cần mang theo thư mục `assets/`.

### 2. Chạy kiểm thử, định dạng & kiểm tra lint

```powershell
# Kiểm tra format chuẩn rustfmt
cargo fmt --check

# Kiểm tra cảnh báo nghiêm ngặt trên toàn bộ workspace
cargo clippy --workspace --all-targets -- -D warnings

# Chạy toàn bộ unit tests & golden fixture tests (27 tests)
cargo test --workspace
```

### 3. (Tùy chọn) Chẩn đoán giả lập & đo tốc độ quét RAM

Chạy trong terminal quyền Administrator khi đang mở sẵn LDPlayer hoặc MEmu:

```powershell
cargo run -p ltfishing-win --example probe_emu -- --scan
```

---

## ⚠️ Lưu ý quan trọng khi sử dụng

1. **Quyền Administrator:** Ứng dụng cần quyền quản trị để mở tiến trình giả lập (`OpenProcess` / `ReadProcessMemory`) và gửi sự kiện click vào cửa sổ `TheRender`.
2. **Lưu cấu hình:** File `settings.json` được tạo tự động trong cùng thư mục với `LTFishing.exe` để ghi nhớ vị trí cần câu (`rod_position`).
3. **Cảnh báo Antivirus / Windows Defender:** Do công cụ đọc bộ nhớ tiến trình giả lập, một số phần mềm diệt virus có thể nhận diện nhầm (False Positive). Hãy thêm thư mục chứa `LTFishing.exe` vào danh sách loại trừ (Exclusion) nếu bị chặn.
