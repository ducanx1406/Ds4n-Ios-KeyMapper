// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.

use crate::models::{CheckState, PrereqItem, PrereqReport};
use crate::usbmux;
use chrono::Local;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn get_profile_dir() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("Ds4n-Keymapper").join("profiles")
}

fn check_windows_amds_service() -> bool {
    #[cfg(windows)]
    {
        let out = Command::new("sc")
            .args(["query", "Apple Mobile Device Service"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        if let Ok(output) = out {
            let text = String::from_utf8_lossy(&output.stdout);
            return text.contains("RUNNING");
        }
        false
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn check_python_and_pmd3() -> (bool, bool) {
    #[cfg(windows)]
    let py = Command::new("python")
        .args(["--version"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    #[cfg(not(windows))]
    let py = Command::new("python").args(["--version"]).output();

    let python_ok = matches!(py, Ok(ref o) if o.status.success());
    if !python_ok {
        return (false, false);
    }

    #[cfg(windows)]
    let pmd = Command::new("python")
        .args(["-m", "pymobiledevice3", "--help"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    #[cfg(not(windows))]
    let pmd = Command::new("python")
        .args(["-m", "pymobiledevice3", "--help"])
        .output();

    let pmd_ok = matches!(pmd, Ok(ref o) if o.status.success());
    (true, pmd_ok)
}

fn probe_wda_http(base_url: &str) -> (bool, Option<String>) {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_millis(450))
        .timeout(Duration::from_millis(800))
        .build();
    let status_url = format!("{}/status", base_url.trim_end_matches('/'));
    match agent.get(&status_url).call() {
        Ok(resp) if resp.status() == 200 => {
            let sid = resp
                .into_json::<serde_json::Value>()
                .ok()
                .and_then(|v| {
                    v.get("sessionId")
                        .and_then(|s| s.as_str())
                        .map(|s| s.to_string())
                });
            (true, sid)
        }
        _ => (false, None),
    }
}

fn probe_wda_direct_usbmux(device_id: i64) -> (bool, Option<String>) {
    use std::io::{Read, Write};
    let Ok(mut stream) = usbmux::connect_device_port(device_id, 8100) else {
        return (false, None);
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(900)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(900)));
    let req = b"GET /status HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
    if stream.write_all(req).is_err() {
        return (false, None);
    }
    let mut buf = [0u8; 2048];
    let n = stream.read(&mut buf).unwrap_or(0);
    if n == 0 {
        return (false, None);
    }
    let text = String::from_utf8_lossy(&buf[..n]);
    let ok = text.contains("200 OK") && (text.contains("WebDriverAgent") || text.contains("sessionId") || text.contains("build"));
    (ok, None)
}

fn probe_mjpeg_direct_usbmux(device_id: i64) -> bool {
    use std::io::{Read, Write};
    let Ok(mut stream) = usbmux::connect_device_port(device_id, 9100) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(900)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(900)));
    if stream
        .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .is_err()
    {
        return false;
    }
    let mut buf = [0u8; 512];
    let n = stream.read(&mut buf).unwrap_or(0);
    let text = String::from_utf8_lossy(&buf[..n]);
    text.contains("200 OK") || text.contains("multipart/x-mixed-replace")
}

fn probe_mjpeg_local(port: u16) -> bool {
    use std::io::{Read, Write};
    let addr = format!("127.0.0.1:{port}");
    let Ok(sock) = addr.parse() else {
        return false;
    };
    let Ok(mut stream) = std::net::TcpStream::connect_timeout(&sock, Duration::from_millis(450)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(900)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(900)));
    if stream
        .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .is_err()
    {
        return false;
    }
    let mut buf = [0u8; 512];
    let n = stream.read(&mut buf).unwrap_or(0);
    let text = String::from_utf8_lossy(&buf[..n]);
    text.contains("200 OK") || text.contains("multipart/x-mixed-replace")
}

pub fn run_full_prerequisite_check(wda_port: u16, mjpeg_port: u16) -> PrereqReport {
    let amds_running = check_windows_amds_service();
    let usbmux_ok = usbmux::is_usbmuxd_reachable();
    let devices = if usbmux_ok {
        usbmux::list_devices().unwrap_or_default()
    } else {
        Vec::new()
    };

    let (python_ok, pmd3_ok) = check_python_and_pmd3();

    let wda_url = format!("http://127.0.0.1:{wda_port}");
    let (mut wda_ok, _wda_sid) = probe_wda_http(&wda_url);
    let mut mjpeg_ok = probe_mjpeg_local(mjpeg_port);

    if let Some(first_dev) = devices.first() {
        if !wda_ok {
            let (direct_ok, _) = probe_wda_direct_usbmux(first_dev.device_id);
            wda_ok = direct_ok;
        }
        if !mjpeg_ok {
            mjpeg_ok = probe_mjpeg_direct_usbmux(first_dev.device_id);
        }
    }

    let profile_dir = get_profile_dir();
    let profile_ok = std::fs::create_dir_all(&profile_dir).is_ok();

    let mut items = Vec::new();

    // 1. Storage & Win32 Input Engine
    items.push(PrereqItem {
        title: "Windows Input Hook & Thư mục Profile Ds4n".to_string(),
        detail: if profile_ok {
            format!("Sẵn sàng tại {}", profile_dir.display())
        } else {
            "Không thể tạo thư mục lưu profile cấu hình".to_string()
        },
        state: if profile_ok {
            CheckState::Passed
        } else {
            CheckState::Failed
        },
        required_for_live: true,
        required_for_demo: true,
        fix_hint: "Chạy app với quyền ghi vào %APPDATA%\\Ds4n-Keymapper.".to_string(),
    });

    // 2. Apple Mobile Device Service / usbmuxd
    items.push(PrereqItem {
        title: "Driver Apple USB (Apple Mobile Device Service / usbmuxd)".to_string(),
        detail: if usbmux_ok && amds_running {
            "Apple Mobile Device Service đang chạy & usbmuxd (127.0.0.1:27015) sẵn sàng".to_string()
        } else if usbmux_ok {
            "usbmuxd (127.0.0.1:27015) đang mở".to_string()
        } else {
            "Chưa tìm thấy iTunes / Apple Devices Driver (127.0.0.1:27015 đóng)".to_string()
        },
        state: if usbmux_ok {
            CheckState::Passed
        } else {
            CheckState::Failed
        },
        required_for_live: true,
        required_for_demo: false,
        fix_hint: "Cài 'Apple Devices' trên Microsoft Store hoặc iTunes (bản exe chính thức từ Apple), sau đó mở lại dịch vụ Apple Mobile Device Service.".to_string(),
    });

    // 3. iPhone / iPad USB Detected
    items.push(PrereqItem {
        title: "Thiết bị iPhone / iPad qua cáp USB".to_string(),
        detail: if let Some(first) = devices.first() {
            format!(
                "Đã nhận {} thiết bị (ID #{}, UDID: {}, {})",
                devices.len(),
                first.device_id,
                first.udid,
                first.connection_type
            )
        } else {
            "Chưa phát hiện iPhone qua USB (hoặc chưa bấm 'Tin cậy máy tính này' trên iPhone)"
                .to_string()
        },
        state: if !devices.is_empty() {
            CheckState::Passed
        } else {
            CheckState::Failed
        },
        required_for_live: true,
        required_for_demo: false,
        fix_hint: "Cắm cáp Lightning/USB-C chất lượng tốt, mở khóa iPhone và chọn 'Tin cậy' (Trust This Computer).".to_string(),
    });

    // 4. WebDriverAgent (WDA) + MJPEG Stream
    items.push(PrereqItem {
        title: "WebDriverAgent (Port 8100) & Luồng View Màn MJPEG (Port 9100)".to_string(),
        detail: match (wda_ok, mjpeg_ok) {
            (true, true) => "WDA HTTP & Luồng màn hình MJPEG đều trực tuyến!".to_string(),
            (true, false) => {
                "WDA đã phản hồi, đang chờ cổng luồng MJPEG (9100/19100).".to_string()
            }
            (false, _) => {
                "Chưa kết nối được WDA. Cần bật Developer Mode & chạy WDA trên iPhone.".to_string()
            }
        },
        state: if wda_ok && mjpeg_ok {
            CheckState::Passed
        } else if wda_ok {
            CheckState::Warning
        } else {
            CheckState::Failed
        },
        required_for_live: true,
        required_for_demo: false,
        fix_hint: "Cắm cáp USB, bật Developer Mode & chạy WDA trên iPhone (dùng nút 'Khởi chạy WDA từ PC' hoặc pymobiledevice3 xcuitest). App sẽ tự động nhận khi WDA mở cổng 8100.".to_string(),
    });

    // 5. Optional helper (pymobiledevice3 for iOS 17+ DDI / tunnel)
    items.push(PrereqItem {
        title: "Công cụ hỗ trợ iOS 17+ (Python + pymobiledevice3)".to_string(),
        detail: if pmd3_ok {
            "Đã cài Python & pymobiledevice3 (hỗ trợ mount DDI / tunneld iOS 17+)".to_string()
        } else if python_ok {
            "Đã có Python, chưa cài pymobiledevice3 (tùy chọn cho iOS 17+)".to_string()
        } else {
            "Chưa cài Python/pymobiledevice3 (chỉ cần nếu dùng iOS 17+ cần khởi chạy WDA từ PC)"
                .to_string()
        },
        state: if pmd3_ok {
            CheckState::Passed
        } else {
            CheckState::Warning
        },
        required_for_live: false,
        required_for_demo: false,
        fix_hint: "Chạy: pip install -U pymobiledevice3".to_string(),
    });

    let now = Local::now().format("%H:%M:%S").to_string();
    let status_message = if wda_ok && !devices.is_empty() {
        "Tất cả thành phần iOS Live đã sẵn sàng! Bạn có thể chuyển vào Màn Hình View & Map Phím."
            .to_string()
    } else if profile_ok {
        "Windows Runtime sẵn sàng. Cắm iPhone + WDA cho Live Mode, hoặc chọn Sandbox Demo để trải nghiệm ngay."
            .to_string()
    } else {
        "Vui lòng xử lý các mục báo đỏ trước khi tiếp tục.".to_string()
    };

    PrereqReport {
        devices,
        items,
        last_checked_at: now,
        status_message,
    }
}

pub fn open_url_in_browser(url: &str) {
    #[cfg(windows)]
    {
        let _ = Command::new("cmd")
            .args(["/C", "start", "", url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
}

pub fn install_apple_devices_via_winget() -> String {
    #[cfg(windows)]
    {
        let res = Command::new("cmd")
            .args([
                "/C",
                "start",
                "powershell",
                "-NoExit",
                "-Command",
                "Write-Host '=== Ds4n Helper: Cai dat Apple Devices Driver / Sideloadly ===' -ForegroundColor Cyan; winget install --id Apple.AppleDevices -e --accept-source-agreements --accept-package-agreements",
            ])
            .spawn();
        match res {
            Ok(_) => "Đã mở cửa sổ PowerShell cài đặt Apple Devices via winget.".to_string(),
            Err(e) => format!("Không thể mở PowerShell: {e}"),
        }
    }
    #[cfg(not(windows))]
    {
        "Chỉ hỗ trợ trên Windows".to_string()
    }
}

pub fn install_pymobiledevice3_via_pip() -> String {
    #[cfg(windows)]
    {
        let res = Command::new("cmd")
            .args([
                "/C",
                "start",
                "powershell",
                "-NoExit",
                "-Command",
                "Write-Host '=== Ds4n Helper: Cai dat pymobiledevice3 ===' -ForegroundColor Cyan; python -m pip install -U pymobiledevice3",
            ])
            .spawn();
        match res {
            Ok(_) => "Đã mở PowerShell cài đặt pymobiledevice3.".to_string(),
            Err(e) => format!("Không thể mở PowerShell: {e}"),
        }
    }
    #[cfg(not(windows))]
    {
        "Chỉ hỗ trợ trên Windows".to_string()
    }
}

pub fn launch_wda_helper_terminal() -> String {
    #[cfg(windows)]
    {
        let script = concat!(
            "Write-Host '=== Ds4n Helper: Tu dong tim va chay WebDriverAgent ===' -ForegroundColor Cyan; ",
            "$appsJson = python -m pymobiledevice3 apps list 2>$null; ",
            "if (-not $appsJson) { Write-Host 'Chua doc duoc danh sach app tu iPhone. Hay cam cap USB va bam Tin cay!' -ForegroundColor Red; return }; ",
            "$bundleId = ($appsJson | python -c \"import sys, json; d=json.load(sys.stdin); ids=[k for k in d if 'webdriver' in k.lower() or 'xctrunner' in k.lower()]; print(ids[0] if ids else '')\"); ",
            "if (-not $bundleId) { Write-Host 'Chua thay WebDriverAgentRunner tren iPhone. Hay cai bang Sideloadly truoc!' -ForegroundColor Red; return }; ",
            "Write-Host \"Tim thay WDA Bundle ID: $bundleId\" -ForegroundColor Green; ",
            "Write-Host 'Luu y: Neu dung iOS 17+, can cua so Admin dang chay: python -m pymobiledevice3 remote tunneld' -ForegroundColor Yellow; ",
            "python -m pymobiledevice3 mounter auto-mount; ",
            "python -m pymobiledevice3 developer dvt xcuitest --tunnel \"\" $bundleId"
        );
        let res = Command::new("cmd")
            .args(["/C", "start", "powershell", "-NoExit", "-Command", script])
            .spawn();
        match res {
            Ok(_) => "Đã mở PowerShell tự tìm & chạy WebDriverAgent trên iPhone.".to_string(),
            Err(e) => format!("Không thể mở PowerShell: {e}"),
        }
    }
    #[cfg(not(windows))]
    {
        "Chỉ hỗ trợ trên Windows".to_string()
    }
}
