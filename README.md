# Ds4n iOS Keymapper (`v1.1.0`)

> **Ngôn ngữ**: Pure Rust (`eframe` / `egui`) + Zero-CLI WDA Bridge + Companion iOS SwiftUI (`Ds4nCompanion`)
> **Giấy phép**: [MIT License](./LICENSE) — **Copyright (c) 2026 Ds4n** (Bắt buộc giữ thông báo bản quyền `Ds4n` trong mọi bản sửa đổi/phân phối lại, xem [NOTICE.md](./NOTICE.md)).

**Ds4n iOS Keymapper** là bộ công cụ mã nguồn mở giúp biến iPhone/iPad thành thiết bị chơi game bằng bàn phím & chuột PC (tương tự GG Mouse trên Android) theo hướng **Zero-CLI — cắm cáp là chạy, không cần người dùng gõ lệnh CMD**:
1. **Setup Gate thông minh**: Tự động kiểm tra Apple USB Driver, tự bật USB Port Forward (`18100 -> 8100`, `19100 -> 9100`) và **tự động kích hoạt WDA trên iPhone** qua Userspace Tunnel (không cần quyền Admin trên iOS 17.4+/18/26+).
2. **Hiệu ứng chuyển cảnh mượt mà**: Chỉ mở khóa giao diện **View Màn & Map Phím** khi đủ thành phần (hoặc chế độ Sandbox Offline 60 FPS để thử nghiệm).
3. **Keymap Studio đầy đủ**: Kéo-thả nút `WASD`, `Mouse Look FPS`, `Fire`, `Tap Key`, `Macro`, kèm sẵn profile **PUBG Mobile**, **Liên Quân**, **Free Fire**, **Genshin Impact**.
4. **Đầy đủ file đóng gói cho người dùng cuối**: Trên GitHub Releases có sẵn `ds4n-ios-keymapper-windows-portable.zip` (kèm sẵn `ds4n-wda-bridge.exe` không cần cài Python), `Ds4nWDA-Runner-unsigned.ipa` và `Ds4nCompanion-unsigned.ipa` (gắn logo Ds4n, cài bằng Sideloadly).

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
