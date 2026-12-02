# Changelog — Ds4n iOS Player (trước đây: Ds4n iOS Keymapper)

Tất cả các thay đổi đáng chú ý của dự án **Ds4n iOS Player** được ghi nhận tại đây theo chuẩn [Semantic Versioning](https://semver.org/):
- `PATCH` (`1.0.0` -> `1.0.1`): Sửa lỗi nhỏ, tối ưu kết nối, cải thiện hiệu năng.
- `MINOR` (`1.0.1` -> `1.2.0`): Thêm tính năng mới nhưng vẫn tương thích ngược.
- `MAJOR` (`1.x.x` -> `2.0.0-beta`): Kiến trúc giao diện mới & tối ưu truyền phát/điều khiển như BlueStacks + GG Mouse.

---

## [2.0.1-beta] - 2026-12-02
### Fixed & Redesigned (BlueStacks Full Redesign + Real WDA Touch + Rotate Fix + Free Keymap)
- **Chuột Vuốt & Ấn Màn Hình Hoạt Động Thực Tế Trên iOS WDA**: Khắc phục lỗi WDA từ chối các lệnh `PointerDown`/`PointerMove`/`PointerUp` gửi rời rạc qua HTTP; toàn bộ thao tác chạm, vuốt ngón tay, cuộn con lăn, `WASD` và `MouseLook` nay được đóng gói thành chuỗi W3C `/session/{id}/actions` hoàn chỉnh (`pointerMove -> pointerDown -> pause -> pointerUp`, `origin: viewport`) kèm fallback `/wda/tap/0` và hiển thị lỗi WDA rõ ràng nếu có.
- **Sửa Triệt Để Lỗi Không Xoay Ngang Màn Hình**: Loại bỏ tình trạng stream MJPEG tự ghi đè lại `Portrait` mỗi khung hình; thêm nút xoay **`⟳`** hỗ trợ **Ngang 90° CCW / Ngang 90° CW / Dọc 0° / Tự động** kết hợp xoay trực tiếp texture GPU (`epaint::Mesh` UVs) + gửi `/session/{id}/orientation` + tự quy đổi ngược tọa độ chạm/map phím khớp từng pixel.
- **Tự Do Map Phím Kiểu BlueStacks**: Khi mở **Controls Editor (`⌨`)**, chọn loại (`Tap Spot`, `WASD`, `Xoay Tâm`, `Bắn LMB`, `Macro`) rồi **click bất kỳ đâu trên màn hình iPhone để đặt phím ngay lập tức** và bấm phím bất kỳ để gán, kéo thả toàn bộ nút theo bán kính thực, hoặc bấm **`×`** / phím **`Del`** để xóa tức thì.
- **Giao Diện BlueStacks Thật Sự**: Gộp thanh điều hướng trên cùng thành 1 dải siêu gọn ~32px, vùng xem iPhone full-bleed nền tối không bo viền dư thừa, thanh công cụ dọc bên phải `38px` sát mép phải, và pill FPS tối giản góc dưới trái.

---

## [2.0.0-beta] - 2026-12-02
### Added & Changed (BlueStacks-Style PC-to-iOS Player)
- **Mouse-as-Finger (Chuột như Ngón Tay)**: Khi con trỏ chuột hiển thị trên màn hình iPhone, bấm/giữ/kéo chuột trái hoặc cuộn con lăn chuột sẽ chạm, vuốt chuyển trang, mở app và cuộn danh sách trực tiếp trên iPhone tương tự GG Mouse.
- **BlueStacks `F1` Cursor Hide/Lock & X/Y Aim**: Bấm `F1` (hoặc phím tắt tùy chỉnh) để **ẩn & khóa con trỏ chuột** mượt mà, điều khiển camera bằng chuột theo **độ nhạy X / Y tách riêng** (`sensitivity_x` / `sensitivity_y`), và tự động mở khóa nếu alt-tab ra ngoài.
- **Tối ưu FPS WDA & Chống Treo "Not Responding"**: Gửi cấu hình `/appium/settings` tới WDA (`mjpegServerFramerate`, `mjpegScalingFactor`, `mjpegServerScreenshotQuality`, tắt `shouldWaitForQuiescence`, đặt `waitForIdleTimeout: 0`) cho phép chỉnh trực tiếp **15 / 30 / 60 FPS**, **Scale %**, **Chất lượng %** và hiển thị **Live FPS Overlay** góc dưới trái giống BlueStacks. Đưa các tác vụ kiểm tra Python/PMD3 và truy vấn kích thước WDA ra luồng nền (`OnceLock` + `mpsc`) để giao diện không bao giờ bị đứng.
- **Giao diện BlueStacks Gọn Nhẹ (1 IPA Duy Nhất)**: Thanh điều hướng trên cùng tối giản, thanh công cụ dọc bên phải (46px) với 3 ngăn kéo gập mở (**Map Phím**, **Hiệu Năng / FPS**, **Nhật Ký**), phần hướng dẫn ngắn gọn, chỉ yêu cầu cài 1 file **`Ds4nWDA-Runner-unsigned.ipa`** duy nhất (`Ds4nCompanion` không còn bắt buộc).
- **Custom Key Capture & Backwards-Compatible Profiles**: Cho phép bấm trực tiếp nút trên giao diện để gán lại phím bất kỳ (`F1..F12`, `A..Z`, `0..9`, `Space`, `Tab`, `~`, `LMB`, `RMB`, `MB4`, `MB5`, `CapsLock`, `Shift`, `Ctrl`, `Alt`) và vẫn tương thích ngược với JSON profile cũ.

---

## [1.1.1] - 2026-12-02
### Fixed
- **Live iOS MJPEG Stream Fix (WinSock2)**: Khắc phục lỗi Windows kế thừa non-blocking socket từ `TcpListener` khiến kết nối forward `18100` / `19100` bị đóng ngay lập tức (`0 bytes`) và làm màn hình View Màn hiện Sandbox thay vì màn hình iPhone thật.
- **Auto-Fit Live Frame Aspect Ratio & Inspector Layout**: Tự động co giãn khung hiển thị theo đúng tỉ lệ dọc/ngang thực tế của iPhone từ luồng MJPEG, và sửa lỗi bảng Inspector bên phải bị cắt mép.
- **Auto Re-bind on Device ID Change**: Tự động khởi tạo lại forwarder nếu rút/cắm lại cáp đổi `DeviceID`.

---

## [1.1.0] - 2026-12-02
### Added & Improved
- **Zero-CLI Auto-Connect (`ds4n-wda-bridge`)**: Không còn phải mở CMD gõ nhiều lệnh (`tunneld`, `apps list`, `mounter`, `xcuitest`)! Ứng dụng Windows tự tìm WDA trên iPhone, tự mount DDI và tự bật Userspace Tunnel (không cần quyền Admin trên iOS 17.4+/18/26+) ngay khi cắm cáp USB.
- **Standalone Bridge EXE in Release ZIP**: GitHub Release đóng gói sẵn `ds4n-wda-bridge.exe` đi kèm `ds4n-ios-keymapper.exe` để người dùng cuối không cần cài Python vẫn chạy được.
- **Ready-to-Sideload `Ds4nWDA-Runner-unsigned.ipa`**: Đóng gói sẵn luôn cả `Ds4nWDA-Runner-unsigned.ipa` (kèm tên hiển thị `Ds4n WDA` và logo Ds4n) bên cạnh `Ds4nCompanion-unsigned.ipa` trên GitHub Releases.
- **Smooth Performance**: Khắc phục sao chép buffer 6 MB/frame ở vòng lặp UI MJPEG và bổ sung gộp/lọc tần số `PointerMove` để thao tác kéo chuột xoay tâm & `WASD` mượt không bị dồn hàng đợi HTTP.

---

## [1.0.2] - 2026-12-01
### Fixed & Improved
- **Auto USB Forward & Direct usbmuxd WDA Probe**: Tự động bật USB Port Forward (`18100 -> 8100`, `19100 -> 9100`) ngay khi phát hiện iPhone, tự động quét lại mỗi 2 giây ở Setup Gate, và kiểm tra trực tiếp WDA/MJPEG qua `usbmuxd` (giải quyết tình trạng WDA đã chạy trên iPhone nhưng Setup Gate chưa tự chuyển xanh).
- **Clean Window Launch**: Ẩn cửa sổ console đen phía sau GUI Windows ở bản Release (`windows_subsystem = "windows"`).
- **1-Click WDA Launcher Helper**: Thêm nút `Chạy WDA trên iPhone` tự tìm Bundle ID WDA và khởi chạy `xcuitest`, đồng thời đồng bộ kích thước màn hình từ WDA `/window/size`.

---

## [1.0.1] - 2026-12-01
### Fixed & Improved
- **Sideloadly IPA Fix**: Loại bỏ `Ds4nBroadcastExtension.appex` gây lỗi `IXErrorDomain Code=17` khi cài bằng Sideloadly; đóng gói `Ds4nCompanion-unsigned.ipa` thành single-bundle `.app` sạch với `Info.plist` chuẩn và kiểm tra WDA cổng `8100` trực tiếp trong app iPhone.
- **Custom Ds4n Logo**: Nhúng logo chính thức của Ds4n vào cả icon file `.exe` (Windows Resource), icon cửa sổ/thanh tiêu đề GUI Windows, và bộ `AppIcon.appiconset` + `Ds4nLogo` của file `.ipa` iPhone.

---

## [1.0.0] - 2026-12-01
### Added
- **Ds4n Setup & Prerequisite Gate**: Kiểm tra tự động các thành phần bắt buộc trên Windows (`Apple Mobile Device Service` / `usbmuxd` tại `127.0.0.1:27015`, phát hiện iPhone qua USB, kiểm tra cổng WDA `8100` & luồng màn hình MJPEG `9100`, quyền ghi cấu hình & Win32 Input Engine).
- **Animated Unlock Transition**: Hiệu ứng chuyển cảnh mượt mà từ màn hình Cài đặt & Xác thực sang màn hình **View Màn & Map Phím** ngay khi các điều kiện được xác nhận.
- **Pure Rust `usbmuxd` Client & Port Forwarder**: Giao tiếp trực tiếp với Apple `usbmuxd` tại `127.0.0.1:27015`, tự động chuyển tiếp cổng `18100 -> iOS:8100` (WDA) và `19100 -> iOS:9100` (MJPEG Screen Stream) mà không cần `iproxy.exe`.
- **Live Screen View & Keymap Overlay Editor**:
  - Xem trực tiếp luồng màn hình MJPEG từ iOS hoặc chạy trên màn hình mô phỏng 60 FPS (Demo Sandbox) để test thao tác map phím.
  - Hỗ trợ kéo-thả các node map phím: `WASD Joystick`, `Tap Key`, `Fire Click`, `Aim / Mouse Look` (khóa con trỏ FPS), và `Macro Sequence`.
  - Bộ preset có sẵn cho **PUBG Mobile**, **Liên Quân Mobile**, **Free Fire**, **Genshin Impact** và lưu/xuất/nhập JSON.
- **In-App Guides & Ds4n Companion iOS Source**: Hướng dẫn A-Z ngay trong GUI (kết nối iOS, cài Sideloadly + WDA, Developer Mode, AssistiveTouch, Visual Studio, GitHub Release) kèm mã nguồn SwiftUI `Ds4nCompanion` (hỗ trợ build `.ipa` qua GitHub Actions macOS).
- **Open Source License**: Phát hành dưới giấy phép MIT với thông báo bản quyền `Copyright (c) 2026 Ds4n`.

---

## [Mẫu cho các bản cập nhật tương lai]
### [1.0.1] - Patch Update (Ví dụ)
- Sửa lỗi reconnect `usbmuxd` khi rút/cắm lại cáp Lightning/USB-C.
- Tối ưu tốc độ giải mã khung hình JPEG.

### [1.2.0] - Feature Update (Ví dụ)
- Thêm hỗ trợ cầu nối phần cứng ESP32-S3 BLE HID qua cổng Serial COM.
- Thêm trình ghi Macro theo thời gian thực và chia sẻ profile cộng đồng.
