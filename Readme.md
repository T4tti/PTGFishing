# LTFishing

Công cụ tự động câu cá hỗ trợ trên các trình giả lập Android (LDPlayer, MEmu,...).

---

## 📋 Yêu cầu hệ thống

- **Hệ điều hành:** Windows 10 / 11 (64-bit)
- **Python:** Khuyên dùng Python 3.10 – 3.12 (hoặc Python 3.x tương thích)
- **Quyền:** Chạy với quyền Administrator để hỗ trợ thao tác cửa sổ và can thiệp bộ nhớ tiến trình giả lập.

---

## 🛠️ Cài đặt môi trường

1. **Clone hoặc tải mã nguồn:**
   ```bash
   git clone <repo-url>
   cd LTFishing
   ```

2. **Cài đặt các thư viện cần thiết:**
   ```bash
   cd src
   pip install -r requirements.txt
   ```

---

## 🚀 Chạy từ mã nguồn (Development)

Trong thư mục `src`:
```bash
python boot.py
```
*(Hoặc chạy trực tiếp giao diện: `python UI.py`)*

---

## 📦 Hướng dẫn Build file thực thi (.exe)

### Cách 1: Build bằng `cx_Freeze` (Khuyên dùng - Chuẩn theo dự án)

Dự án đã cấu hình sẵn kịch bản đóng gói trong file [setup.py](file:///d:/LDPlayer/LTFishing/src/setup.py) sử dụng `cx_Freeze`.

1. **Di chuyển vào thư mục `src`:**
   ```bash
   cd src
   ```

2. **Thực thi lệnh build:**
   ```bash
   python setup.py build
   ```

3. **Kết quả:**
   - Sản phẩm build sẽ nằm tại thư mục:
     `src/build/exe.win-amd64-<phiên_bản_python>/`
   - File thực thi chính: `LTFishing.exe`
   - Các tài nguyên như thư mục `assets/` và file dữ liệu `LETONG` sẽ được tự động copy vào cùng thư mục với file `.exe`.

4. *(Tùy chọn)* **Tạo bộ cài đặt Windows Installer (.msi):**
   ```bash
   python setup.py bdist_msi
   ```
   File `.msi` sẽ được tạo trong thư mục `src/dist/`.

---

### Cách 2: Đóng gói thành 1 file .exe duy nhất bằng `PyInstaller` (Tham khảo thêm)

Nếu bạn muốn tạo một file `.exe` dạng portable độc lập (standalone):

1. **Cài đặt PyInstaller:**
   ```bash
   pip install pyinstaller
   ```

2. **Chạy lệnh đóng gói:**
   ```bash
   cd src
   pyinstaller --noconsole --name "LTFishing" --icon="assets/icons8-shark-lineal-color-96.ico" --add-data "assets;assets" --add-data "LETONG;." boot.py
   ```

3. **Kết quả:**
   - File `LTFishing.exe` duy nhất sẽ nằm trong thư mục `src/dist/`.

---

## ⚠️ Lưu ý quan trọng khi Build & Sử dụng

1. **Quyền Administrator:**
   - Khi chạy file `.exe` (hoặc chạy qua mã nguồn), hãy nhấp chuột phải và chọn **Run as administrator** để công cụ có đủ quyền đọc/ghi bộ nhớ tiến trình (`pymem`) và tương tác cửa sổ giả lập (`pywin32`).

2. **File tài nguyên kèm theo:**
   - Luôn đảm bảo thư mục `assets/` (chứa icon) và file `LETONG` nằm cùng thư mục với file `LTFishing.exe` nếu build dạng folder (`cx_Freeze`).

3. **Cảnh báo Antivirus / Windows Defender:**
   - Do công cụ có các tính năng tương tác bộ nhớ tiến trình (Memory reading/hooking qua `pymem`), một số phần mềm diệt virus có thể nhận diện nhầm (False Positive). Hãy thêm thư mục build vào danh sách loại trừ (Exclusion) nếu bị chặn.

