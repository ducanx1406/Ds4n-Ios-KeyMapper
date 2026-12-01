# Ds4n iOS Keymapper (`v1.0.0`)

> **Ngôn ngữ**: Pure Rust (`eframe` / `egui`) + Companion iOS SwiftUI (`Ds4nCompanion`)
> **Giấy phép**: [MIT License](./LICENSE) — **Copyright (c) 2026 Ds4n** (Bắt buộc giữ thông báo bản quyền `Ds4n` trong mọi bản sửa đổi/phân phối lại, xem [NOTICE.md](./NOTICE.md)).

**Ds4n iOS Keymapper** là bộ công cụ mã nguồn mở viết hoàn toàn bằng **Rust** giúp bạn:
1. Kiểm tra & cài đặt các thành phần cần thiết trên Windows & iOS ngay tại **Setup Gate** trước khi mở khóa màn hình chơi game.
2. Hiển thị hiệu ứng chuyển cảnh mượt mà sang giao diện **View Màn & Map Phím** ngay khi hệ thống xác nhận đủ điều kiện.
3. Xem màn hình iPhone (luồng MJPEG qua `usbmuxd` + `WebDriverAgent`, hoặc **Sandbox 60 FPS** để test offline), kéo-thả các nút `WASD`, `Mouse Look FPS`, `Fire`, `Tap Key`, `Macro` theo từng tựa game (**PUBG Mobile**, **Liên Quân Mobile**, **Free Fire**, **Genshin Impact**...).
4. Đọc hướng dẫn kết nối trực tiếp, cách dùng **Sideloadly**, cách mở trong **Visual Studio**, build `.exe` gửi bạn bè, và phát hành **GitHub Release (`1.0.0` -> `1.0.1` -> `1.2.0`)**.

---

## Cấu Trúc Dự Án

```text
Vibe PCMxIOS/
├── Cargo.toml                         # Cấu hình Rust & phiên bản (1.0.0)
├── LICENSE                            # Giấy phép MIT (Copyright (c) 2026 Ds4n)
├── NOTICE.md                          # Quy định giữ bản quyền Ds4n khi sửa đổi
├── CHANGELOG.md                       # Lịch sử phiên bản (1.0.0, mẫu 1.0.1 & 1.2.0)
├── build_release.ps1                  # Script đóng gói file .exe + .zip sẵn gửi cho người khác
├── src/
│   ├── main.rs                        # Điểm khởi chạy ứng dụng & thanh điều hướng
│   ├── models.rs                      # Kiểu dữ liệu Profile, Node map phím, Prerequisite
│   ├── theme.rs                       # Giao diện tối hiện đại Ds4n
│   ├── usbmux.rs                      # Client usbmuxd thuần Rust (127.0.0.1:27015) + Port Forwarder
│   ├── prereq.rs                      # Bộ kiểm tra thành phần hệ thống & cài nhanh
│   ├── wda_client.rs                  # Client WebDriverAgent HTTP + MJPEG + Sandbox Canvas
│   ├── input_engine.rs                # Win32 Key/Mouse Polling & chuyển đổi tọa độ iOS
│   └── ui/
│       ├── setup_gate.rs              # Màn hình Setup Gate & hướng dẫn kết nối trực tiếp
│       ├── transition.rs              # Hiệu ứng chuyển cảnh mở khóa sang View Màn
│       ├── screen_view.rs             # Giao diện View Màn & kéo-thả Map Phím
│       └── guide_view.rs              # Hướng dẫn A-Z & Thông tin bản quyền Ds4n
├── ios-companion/                     # Mã nguồn SwiftUI app iPhone (Ds4n Companion)
│   ├── project.yml                    # Cấu hình XcodeGen tạo project Xcode
│   ├── Ds4nCompanion/                 # App SwiftUI hướng dẫn & ReplayKit
│   └── Ds4nBroadcastExtension/        # Extension ReplayKit thu khung hình màn hình iPhone
├── .github/workflows/release.yml      # GitHub Actions tự build .exe (Windows) + .ipa (macOS)
└── docs/HUONG_DAN_A_Z.md              # Tài liệu chi tiết từ A đến Z
```

---

## Khởi Chạy Nhanh (Windows)

```powershell
# Đảm bảo Cargo có trong PATH
$env:PATH = "$env:USERPROFILE\.cargo\bin;" + $env:PATH

# Chạy kiểm thử đơn vị
cargo test

# Chạy bản debug
cargo run

# Hoặc build file .exe tối ưu & đóng gói zip gửi cho bạn bè
.\build_release.ps1
```

Xem chi tiết toàn bộ quy trình từ A đến Z trong [docs/HUONG_DAN_A_Z.md](./docs/HUONG_DAN_A_Z.md).
