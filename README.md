# Ds4n iOS Player (`v2.0.0-beta`)

> **Ngôn ngữ**: Pure Rust (`eframe` / `egui`) + Zero-CLI WDA Bridge (`ds4n-wda-bridge`) + Single IPA (`Ds4nWDA-Runner-unsigned.ipa`)
> **Giấy phép**: [MIT License](./LICENSE) — **Copyright (c) 2026 Ds4n** (Bắt buộc giữ thông báo bản quyền `Ds4n` trong mọi bản sửa đổi/phân phối lại, xem [NOTICE.md](./NOTICE.md)).

**Ds4n iOS Player 2.0.0 Beta** mang trải nghiệm chơi game iPhone/iPad trên PC mượt mà theo phong cách **BlueStacks + GG Mouse**, hoạt động trên USB `usbmuxd` (`127.0.0.1:27015`) không làm hỏng Apple Devices / Sideloadly driver:
1. **Chuột như Ngón Tay (Mouse-as-Finger)**: Khi hiện chuột, click/kéo trái hay lăn chuột trên khung màn hình iPhone sẽ chạm, vuốt và cuộn hệt như ngón tay trực tiếp trên iOS.
2. **Ẩn/Khóa Chuột kiểu BlueStacks (`F1`) + Độ nhạy X/Y riêng**: Nhấn `F1` (hoặc đổi phím tùy ý) để ẩn & khóa con trỏ vào tâm, xoay góc nhìn với **Độ nhạy X / Y** tùy chỉnh độc lập và nút `LMB`/`RMB`/`WASD`/`MB4`/`MB5`.
3. **Tối ưu 60 FPS & Không Treo Màn Hình**: Điều chỉnh trực tiếp **Target FPS (15 / 30 / 60)**, **Scale %**, **JPEG Quality %** gửi xuống WebDriverAgent (`waitForIdleTimeout=0`, tắt chờ animation) kèm bộ đếm **FPS trực tiếp** trên màn hình.
4. **Cài Đặt Tối Giản — Chỉ 1 IPA Duy Nhất**: Chỉ cần cài **`Ds4nWDA-Runner-unsigned.ipa`** qua Sideloadly trên iPhone (`Ds4nCompanion` không còn bắt buộc) và giải nén `ds4n-ios-keymapper-v2.0.0-beta-windows-portable.zip` (đã kẹp sẵn `ds4n-wda-bridge.exe` — không cần gõ CMD hay cài Python).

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
