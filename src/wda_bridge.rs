// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.
//
// Zero-CLI WDA bridge manager: spawns ds4n-wda-bridge.exe (or embedded ds4n_wda_bridge.py
// via system python) silently without console windows so end users never run CMD commands.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

const EMBEDDED_BRIDGE_PY: &str = include_str!("../helper/ds4n_wda_bridge.py");

#[derive(Debug, Clone)]
pub struct WdaBridgeState {
    pub running: bool,
    pub wda_started_by_bridge: bool,
    pub needs_wda_install: bool,
    pub needs_admin_tunneld: bool,
    pub stage_label: String,
    pub logs: VecDeque<String>,
}

impl Default for WdaBridgeState {
    fn default() -> Self {
        Self {
            running: false,
            wda_started_by_bridge: false,
            needs_wda_install: false,
            needs_admin_tunneld: false,
            stage_label: "Chưa khởi chạy cầu nối WDA tự động.".to_string(),
            logs: VecDeque::with_capacity(40),
        }
    }
}

pub struct WdaBridgeHandle {
    child: Arc<Mutex<Option<Child>>>,
    pub state: Arc<Mutex<WdaBridgeState>>,
}

impl Default for WdaBridgeHandle {
    fn default() -> Self {
        Self {
            child: Arc::new(Mutex::new(None)),
            state: Arc::new(Mutex::new(WdaBridgeState::default())),
        }
    }
}

impl Drop for WdaBridgeHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

impl WdaBridgeHandle {
    pub fn snapshot(&self) -> WdaBridgeState {
        self.state.lock().unwrap().clone()
    }

    pub fn stop(&self) {
        if let Some(mut c) = self.child.lock().unwrap().take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        let mut st = self.state.lock().unwrap();
        st.running = false;
    }

    pub fn start(&self) {
        // Do not start a second instance if already running
        {
            let mut guard = self.child.lock().unwrap();
            if let Some(ref mut c) = *guard {
                if matches!(c.try_wait(), Ok(None)) {
                    return;
                }
            }
            *guard = None;
        }

        {
            let mut st = self.state.lock().unwrap();
            st.running = true;
            st.wda_started_by_bridge = false;
            st.needs_wda_install = false;
            st.needs_admin_tunneld = false;
            st.stage_label = "Đang khởi tạo Ds4n WDA Bridge...".to_string();
            push_log(
                &mut st.logs,
                "Khởi động cầu nối WDA tự động (không cần gõ lệnh)...".to_string(),
            );
        }

        let cmd_res = build_bridge_command();
        let mut child = match cmd_res {
            Ok(mut cmd) => {
                cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);
                match cmd.spawn() {
                    Ok(c) => c,
                    Err(e) => {
                        let mut st = self.state.lock().unwrap();
                        st.running = false;
                        st.stage_label = format!("Không thể chạy bridge: {e}");
                        push_log(&mut st.logs, format!("Lỗi spawn bridge: {e}"));
                        return;
                    }
                }
            }
            Err(err) => {
                let mut st = self.state.lock().unwrap();
                st.running = false;
                st.stage_label = err.clone();
                push_log(&mut st.logs, err);
                return;
            }
        };

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        *self.child.lock().unwrap() = Some(child);

        if let Some(out) = stdout {
            let st_arc = Arc::clone(&self.state);
            thread::spawn(move || {
                let reader = BufReader::new(out);
                for line in reader.lines().map_while(Result::ok) {
                    parse_bridge_line(&st_arc, &line);
                }
                let mut st = st_arc.lock().unwrap();
                st.running = false;
            });
        }

        if let Some(err) = stderr {
            let st_arc = Arc::clone(&self.state);
            thread::spawn(move || {
                let reader = BufReader::new(err);
                for line in reader.lines().map_while(Result::ok) {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        let mut st = st_arc.lock().unwrap();
                        push_log(&mut st.logs, trimmed.to_string());
                    }
                }
            });
        }
    }
}

fn push_log(logs: &mut VecDeque<String>, line: String) {
    if logs.len() >= 30 {
        logs.pop_front();
    }
    logs.push_back(line);
}

fn parse_bridge_line(st_arc: &Arc<Mutex<WdaBridgeState>>, line: &str) {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
    }
    let mut st = st_arc.lock().unwrap();
    push_log(&mut st.logs, trimmed.to_string());

    if let Some(rest) = trimmed.strip_prefix("STATUS:") {
        if rest == "CONNECTING_USB" {
            st.stage_label = "Đang kết nối iPhone qua USB...".to_string();
        } else if rest.starts_with("MOUNTING_DDI") {
            st.stage_label = "Đang kiểm tra / gắn Developer Disk Image...".to_string();
        } else if rest == "CREATING_USERSPACE_TUNNEL" {
            st.stage_label = "Đang mở kết nối bảo mật iOS (không cần quyền Admin)...".to_string();
        } else if rest.starts_with("LAUNCHING_WDA|") {
            st.stage_label = "Đang khởi chạy Ds4n WDA trên iPhone...".to_string();
        } else if rest.starts_with("WDA_RUNNING|") || rest.starts_with("WDA_PLAN_STARTED|") {
            st.wda_started_by_bridge = true;
            st.stage_label = "WDA trên iPhone đã chạy! Đang xác thực cổng 8100 & 9100...".to_string();
        } else if rest == "NO_WDA_INSTALLED" {
            st.needs_wda_install = true;
            st.stage_label =
                "Chưa cài Ds4nWDA-Runner.ipa lên iPhone. Vui lòng cài bằng Sideloadly!".to_string();
        } else if rest == "NEED_ADMIN_TUNNELD" {
            st.needs_admin_tunneld = true;
            st.stage_label =
                "iOS 17.0-17.3 cần bật tunneld quyền Administrator (bấm nút 'Mở tunneld Admin')."
                    .to_string();
        } else if let Some(err) = rest.strip_prefix("WDA_ERROR|") {
            st.stage_label = format!("Lỗi khởi chạy WDA: {err}");
        } else if let Some(err) = rest.strip_prefix("BRIDGE_ERROR|") {
            st.stage_label = format!("Lỗi bridge: {err}");
        }
    }
}

fn find_exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(|p| p.to_path_buf())
}

fn build_bridge_command() -> Result<Command, String> {
    // 1. Prefer standalone ds4n-wda-bridge.exe right next to ds4n-ios-keymapper.exe (for end users with NO Python!)
    if let Some(dir) = find_exe_dir() {
        let exe_bridge = dir.join("ds4n-wda-bridge.exe");
        if exe_bridge.exists() {
            let mut cmd = Command::new(exe_bridge);
            cmd.arg("--start-wda");
            return Ok(cmd);
        }
    }

    // 2. Fallback to embedded ds4n_wda_bridge.py executed via system Python + pymobiledevice3
    let app_dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Ds4n-Keymapper");
    let _ = std::fs::create_dir_all(&app_dir);
    let script_path = app_dir.join("ds4n_wda_bridge.py");
    std::fs::write(&script_path, EMBEDDED_BRIDGE_PY)
        .map_err(|e| format!("Không ghi được script bridge: {e}"))?;

    let mut cmd = Command::new("python");
    cmd.arg(script_path).arg("--start-wda");
    Ok(cmd)
}

pub fn launch_admin_tunneld_fallback() -> String {
    #[cfg(windows)]
    {
        let res = Command::new("powershell")
            .args([
                "-Command",
                "Start-Process powershell -Verb RunAs -ArgumentList '-NoExit','-Command','python -m pymobiledevice3 remote tunneld'",
            ])
            .spawn();
        match res {
            Ok(_) => "Đã yêu cầu mở cửa sổ Administrator cho tunneld.".to_string(),
            Err(e) => format!("Không thể mở tunneld Admin: {e}"),
        }
    }
    #[cfg(not(windows))]
    {
        "Chỉ hỗ trợ trên Windows".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_bridge_line_transitions() {
        let state = Arc::new(Mutex::new(WdaBridgeState::default()));
        parse_bridge_line(&state, "STATUS:CONNECTING_USB");
        assert!(state.lock().unwrap().stage_label.contains("USB"));

        parse_bridge_line(&state, "STATUS:CREATING_USERSPACE_TUNNEL");
        assert!(state.lock().unwrap().stage_label.contains("không cần quyền Admin"));

        parse_bridge_line(&state, "STATUS:WDA_RUNNING|com.facebook.WebDriverAgentRunner.xctrunner");
        assert!(state.lock().unwrap().wda_started_by_bridge);

        parse_bridge_line(&state, "STATUS:NO_WDA_INSTALLED");
        assert!(state.lock().unwrap().needs_wda_install);

        parse_bridge_line(&state, "STATUS:NEED_ADMIN_TUNNELD");
        assert!(state.lock().unwrap().needs_admin_tunneld);
    }
}
