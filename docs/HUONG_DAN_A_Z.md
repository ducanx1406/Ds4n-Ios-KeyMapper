# Hướng Dẫn Nhanh Từ A Đến Z — Ds4n iOS Player (v2.0.1-beta)

> **Bản cập nhật 2.0.1 Beta**: Giao diện **BlueStacks** gọn sạch full-bleed kèm thanh bên 38px, sửa triệt để **Xoay Ngang/Dọc (`⟳`)**, **Chuột Ngón Tay W3C Atomic** (ấn/kéo/vuốt/cuộn trực tiếp trên màn hình iPhone thật), **Tự Do Map Phím** (click bất kỳ đâu trong Controls Editor `⌨` để đặt phím mới & bấm phím gán ngay, kéo thả tự do, `×`/`Del` xóa), **`F1`** ẩn/khóa chuột + **Độ nhạy X / Y**, **Target FPS (15 / 30 / 60)**, và chỉ cần **1 file `Ds4nWDA-Runner-unsigned.ipa` duy nhất**.

---

## Phần 1: Cơ Chế Biến iOS Thành PC Player & App `.ipa` (Sideloadly)

### 1.1. Tại sao iOS khác Android (GG Mouse Pro)?
- Trên **Android**, ứng dụng có thể xin quyền *Accessibility* hoặc dùng *ADB* để tự chạm vào tọa độ `(x, y)` của bất kỳ game nào.
- Trên **iOS (không jailbreak)**, Apple bảo vệ sandbox rất chặt: **một ứng dụng bình thường tải hoặc sideload lên iPhone KHÔNG ĐƯỢC PHÉP tự gửi cú chạm sang một ứng dụng game khác**.
- Do đó, trên iOS không jailbreak, chỉ cần **1 thành phần duy nhất trên iPhone**:
  1. **`Ds4nWDA-Runner-unsigned.ipa` (WebDriverAgent + Logo Ds4n)**: Runner `XCUITest` cài qua **Sideloadly**, chạy nền mở cổng `8100` (nhận chạm/vuốt tốc độ cao, `waitForIdleTimeout=0`) và cổng `9100` (luồng màn hình MJPEG lên tới 60 FPS qua USB `usbmuxd`). *(`Ds4nCompanion-unsigned.ipa` hoàn toàn không bắt buộc.)*

### 1.2. Cách Cài & Chơi Trong 3 Bước
1. **Trên Windows**: Cài **Apple Devices** (Microsoft Store) + **Sideloadly** (`https://sideloadly.io/`). Tải `ds4n-ios-keymapper-v2.0.1-beta-windows-portable.zip` (đã có sẵn `ds4n-wda-bridge.exe`).
2. **Trên iPhone**: Cắm cáp USB -> Tin cậy PC -> Sideload **`Ds4nWDA-Runner-unsigned.ipa`** -> Cài đặt chung / Tin cậy nhà phát triển -> Bật **Developer Mode**.
3. **Chơi trên `Ds4n iOS Player`**:
   - Mở `ds4n-ios-keymapper.exe` -> App tự kết nối & bật WDA -> vào **View Màn**.
   - **Hiện chuột**: Click/kéo trái để chạm & vuốt, lăn chuột để cuộn trên iPhone.
   - **Nhấn `F1`**: Ẩn & khóa chuột kiểu BlueStacks, xoay tâm theo **Độ nhạy X / Y**, dùng `WASD`, `LMB`, `RMB`, `Space`, v.v. Mở thanh cài đặt **`⚙`** bên phải để chỉnh **15 / 30 / 60 FPS** & **Scale %**.

---

## Phần 2: Cách Thêm Code Vào Visual Studio & Chạy Thành App `.exe`

Bạn đã có sẵn **Visual Studio Community** và **Rust (`cargo` / `rustc`)** trên máy. Thực hiện theo các bước sau:

### Bước 1: Mở dự án trong Visual Studio
1. Mở **Visual Studio** -> chọn **Open a local folder** (Mở một thư mục cục bộ).
2. Trỏ đúng vào thư mục: `c:\Users\Cao Duc An\Downloads\Vibe PCMxIOS` (thư mục có chứa file `Cargo.toml`).
3. *(Khuyến nghị nếu dùng thêm VS Code)*: Cài extension `rust-analyzer` để tự động gợi ý code Rust, kiểm tra lỗi tức thì.

### Bước 2: Chạy và Biên dịch ngay trong Terminal của Visual Studio
1. Trong Visual Studio, mở Terminal tích hợp: menu **View -> Terminal** (hoặc tổ hợp phím `Ctrl + ~`).
2. Nếu lệnh `cargo` chưa có trong PATH của phiên bản PowerShell đó, chạy trước dòng sau:
   ```powershell
   $env:PATH = "$env:USERPROFILE\.cargo\bin;" + $env:PATH
   ```
3. Kiểm tra code & chạy thử test:
   ```powershell
   cargo test
   ```
4. Khởi chạy app ở chế độ phát triển:
   ```powershell
   cargo run
   ```
5. Biên dịch thành file `.exe` hoàn chỉnh (bản Release tối ưu):
   ```powershell
   cargo build --release
   ```
   File thành phẩm nằm tại:
   `target\release\ds4n-ios-keymapper.exe`

---

## Phần 3: Cách Gửi File Cho Người Khác Sử Dụng

App được viết bằng **Pure Rust**, biên dịch tĩnh các thành phần giao diện (`eframe`/`egui`), nên người nhận **không cần cài Rust, Python hay Visual Studio**!

1. Chạy script có sẵn trong thư mục dự án:
   ```powershell
   .\build_release.ps1
   ```
2. Script sẽ tạo thư mục `dist\` chứa:
   - `ds4n-ios-keymapper-v1.0.0-windows-portable.zip` (gồm `ds4n-ios-keymapper.exe`, `LICENSE`, `NOTICE.md`, `README.md`).
3. Gửi file `.zip` đó cho người khác. Người nhận chỉ cần giải nén và chạy `ds4n-ios-keymapper.exe` (lưu ý nếu người nhận muốn cắm iPhone thật thì máy họ chỉ cần có sẵn *Apple Devices* / *iTunes* từ Microsoft Store).

---

## Phần 4: Hướng Dẫn Up Source Lên GitHub Công Khai & Phát Hành Phiên Bản (`1.0.0` -> `1.0.1` -> `1.2.0`)

### 4.1. Đẩy mã nguồn lên GitHub công khai lần đầu
1. Đăng nhập GitHub -> Nhấn **New Repository** -> Đặt tên `ds4n-ios-keymapper` -> Chọn **Public** -> Không tick tạo README/License (vì dự án đã có sẵn) -> Nhấn **Create repository**.
2. Tại thư mục dự án, mở Terminal và chạy (nếu máy chưa có `git` trong PATH, dùng Git đi kèm Visual Studio hoặc cài từ `https://git-scm.com/`):
   ```powershell
   git init
   git add .
   git commit -m "feat: release Ds4n iOS Keymapper v1.0.0"
   git branch -M main
   git remote add origin https://github.com/<USERNAME_CUA_BAN>/ds4n-ios-keymapper.git
   git push -u origin main
   ```

### 4.2. Phát hành từng phiên bản Release kèm file `.exe` và `.ipa` tự động
File `.github/workflows/release.yml` đã được cấu hình sẵn: **mỗi khi bạn đẩy một git tag bắt đầu bằng chữ `v` (ví dụ `v1.0.0`, `v1.0.1`, `v1.2.0`), GitHub Actions sẽ tự động build cả `.exe` (Windows) lẫn `.ipa` (macOS) và đăng lên trang Releases công khai kèm mã nguồn!**

- **Phát hành bản đầu tiên `1.0.0`**:
  ```powershell
  git tag v1.0.0
  git push origin v1.0.0
  ```
- **Khi ra bản sửa lỗi nhỏ `1.0.1`**:
  1. Mở `Cargo.toml` đổi `version = "1.0.0"` thành `version = "1.0.1"`.
  2. Cập nhật `CHANGELOG.md` mục `[1.0.1]`.
  3. Commit và đẩy tag mới:
     ```powershell
     git add Cargo.toml CHANGELOG.md
     git commit -m "chore: bump version to 1.0.1"
     git push origin main
     git tag v1.0.1
     git push origin v1.0.1
     ```
- **Khi ra bản cập nhật tính năng lớn `1.2.0`**:
  1. Mở `Cargo.toml` đổi `version = "1.2.0"` (và `ios-companion/project.yml` nếu muốn đồng bộ `MARKETING_VERSION: "1.2.0"`).
  2. Cập nhật `CHANGELOG.md` mục `[1.2.0]`.
  3. Commit và đẩy tag `v1.2.0`:
     ```powershell
     git add .
     git commit -m "feat: release Ds4n iOS Keymapper v1.2.0"
     git push origin main
     git tag v1.2.0
     git push origin v1.2.0
     ```

Sau vài phút chạy ở tab **Actions** trên GitHub, vào mục **Releases** của repo bạn sẽ thấy đủ:
- `ds4n-ios-keymapper-vX.Y.Z-windows-x86_64.exe`
- `ds4n-ios-keymapper-vX.Y.Z-windows-portable.zip`
- `Ds4nCompanion-unsigned.ipa`
- `Source code (zip)` & `Source code (tar.gz)` công khai kèm giấy phép MIT của **Ds4n**.
