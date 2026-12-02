// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.
//
// Windows key/mouse polling + Keymap-to-iOS Touch coordinate engine + JSON Profile storage.

use crate::models::{
    ConnectionMode, KeyMappingNode, KeymapProfile, NodeKind, ScreenOrientation, TelemetryEvent,
    TouchFeedbackRipple,
};
use crate::prereq::get_profile_dir;
use crate::wda_client::{TouchCommand, WdaClient};
use chrono::Local;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;

#[cfg(windows)]
use windows_sys::Win32::Foundation::POINT;
#[cfg(windows)]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_ESCAPE, VK_F1, VK_F10, VK_F11, VK_F12, VK_F2, VK_F3, VK_F4,
    VK_F5, VK_F6, VK_F7, VK_F8, VK_F9, VK_LBUTTON, VK_MENU, VK_OEM_3, VK_RBUTTON, VK_SHIFT,
    VK_SPACE, VK_TAB,
};
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

pub fn key_name_to_vk(name: &str) -> Option<i32> {
    let up = name.trim().to_ascii_uppercase();
    #[cfg(windows)]
    {
        let code = match up.as_str() {
            "LMB" => VK_LBUTTON as i32,
            "RMB" => VK_RBUTTON as i32,
            "SPACE" => VK_SPACE as i32,
            "SHIFT" => VK_SHIFT as i32,
            "CTRL" => VK_CONTROL as i32,
            "ALT" => VK_MENU as i32,
            "TAB" => VK_TAB as i32,
            "ESC" => VK_ESCAPE as i32,
            "`" | "~" => VK_OEM_3 as i32,
            "F1" => VK_F1 as i32,
            "F2" => VK_F2 as i32,
            "F3" => VK_F3 as i32,
            "F4" => VK_F4 as i32,
            "F5" => VK_F5 as i32,
            "F6" => VK_F6 as i32,
            "F7" => VK_F7 as i32,
            "F8" => VK_F8 as i32,
            "F9" => VK_F9 as i32,
            "F10" => VK_F10 as i32,
            "F11" => VK_F11 as i32,
            "F12" => VK_F12 as i32,
            _ => {
                let bytes = up.as_bytes();
                if bytes.len() == 1 && (bytes[0].is_ascii_alphanumeric()) {
                    bytes[0] as i32
                } else {
                    return None;
                }
            }
        };
        Some(code)
    }
    #[cfg(not(windows))]
    {
        let _ = up;
        None
    }
}

pub fn is_vk_down(vk: i32) -> bool {
    #[cfg(windows)]
    unsafe {
        (GetAsyncKeyState(vk) as u16 & 0x8000) != 0
    }
    #[cfg(not(windows))]
    {
        let _ = vk;
        false
    }
}

pub fn normalized_to_ios_pt(norm_x: f32, norm_y: f32, profile: &KeymapProfile) -> (f32, f32) {
    let (w, h) = match profile.orientation {
        ScreenOrientation::Landscape => (
            profile.ios_width_pt.max(profile.ios_height_pt) as f32,
            profile.ios_width_pt.min(profile.ios_height_pt) as f32,
        ),
        ScreenOrientation::Portrait => (
            profile.ios_width_pt.min(profile.ios_height_pt) as f32,
            profile.ios_width_pt.max(profile.ios_height_pt) as f32,
        ),
    };
    (norm_x.clamp(0.0, 1.0) * w, norm_y.clamp(0.0, 1.0) * h)
}

pub struct InputEngine {
    pub active_play_mode: bool,
    pub cursor_locked: bool,
    pub cam_yaw: f32,
    pub cam_pitch: f32,
    pub joy_vec: (f32, f32),
    pub ripples: Vec<TouchFeedbackRipple>,
    pub telemetry: VecDeque<TelemetryEvent>,

    prev_down: HashSet<String>,
    prev_wasd_active: bool,
    prev_toggle_down: bool,
    lock_anchor_px: Option<(i32, i32)>,
    aim_touch_active: bool,
    aim_current_norm: (f32, f32),
    last_joy_send: std::time::Instant,
    last_aim_send: std::time::Instant,
    wda_tx: Option<Sender<TouchCommand>>,
}

impl Default for InputEngine {
    fn default() -> Self {
        let past = std::time::Instant::now() - std::time::Duration::from_secs(1);
        Self {
            active_play_mode: false,
            cursor_locked: false,
            cam_yaw: 0.0,
            cam_pitch: 0.0,
            joy_vec: (0.0, 0.0),
            ripples: Vec::new(),
            telemetry: VecDeque::with_capacity(60),
            prev_down: HashSet::new(),
            prev_wasd_active: false,
            prev_toggle_down: false,
            lock_anchor_px: None,
            aim_touch_active: false,
            aim_current_norm: (0.68, 0.45),
            last_joy_send: past,
            last_aim_send: past,
            wda_tx: None,
        }
    }
}

impl InputEngine {
    pub fn set_play_mode(
        &mut self,
        enabled: bool,
        mode: ConnectionMode,
        profile: &KeymapProfile,
        window_center_screen_px: (i32, i32),
    ) {
        self.active_play_mode = enabled;
        self.cursor_locked = enabled;
        if enabled {
            self.lock_anchor_px = Some(window_center_screen_px);
            #[cfg(windows)]
            unsafe {
                let _ = SetCursorPos(window_center_screen_px.0, window_center_screen_px.1);
            }
        } else {
            self.release_active_holds(mode, profile);
        }
    }

    pub fn ensure_wda_worker(&mut self, wda_port: u16) {
        if self.wda_tx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel::<TouchCommand>();
        let client = Arc::new(WdaClient::new(wda_port));
        thread::spawn(move || {
            while let Ok(cmd) = rx.recv() {
                let mut latest = cmd;
                // Drain stale PointerMove commands queued behind to eliminate touch lag
                while let Ok(next_cmd) = rx.try_recv() {
                    if matches!(next_cmd, TouchCommand::PointerMove { .. })
                        && matches!(latest, TouchCommand::PointerMove { .. })
                    {
                        latest = next_cmd;
                    } else {
                        let _ = client.dispatch(&latest);
                        latest = next_cmd;
                    }
                }
                let _ = client.dispatch(&latest);
            }
        });
        self.wda_tx = Some(tx);
    }

    pub fn push_telemetry(&mut self, action: String, coords: String, backend: &str) {
        if self.telemetry.len() >= 45 {
            self.telemetry.pop_back();
        }
        self.telemetry.push_front(TelemetryEvent {
            timestamp: Local::now().format("%H:%M:%S%.3f").to_string(),
            action,
            coords,
            backend: backend.to_string(),
        });
    }

    pub fn tick(
        &mut self,
        now_sec: f64,
        profile: &KeymapProfile,
        mode: ConnectionMode,
        wda_port: u16,
        window_center_screen_px: (i32, i32),
    ) {
        // Expire old touch ripples
        self.ripples.retain(|r| now_sec - r.created_at < 0.70);

        // Toggle cursor lock / play mode using profile's toggle key (e.g. F1)
        if let Some(toggle_vk) = key_name_to_vk(&profile.toggle_aim_key) {
            let down = is_vk_down(toggle_vk);
            if down && !self.prev_toggle_down {
                self.set_play_mode(!self.active_play_mode, mode, profile, window_center_screen_px);
            }
            self.prev_toggle_down = down;
        }

        if !self.active_play_mode {
            return;
        }

        if mode == ConnectionMode::UsbWda {
            self.ensure_wda_worker(wda_port);
        }

        let backend_tag = mode.short_badge();

        // 1. Handle WASD Joystick node
        if let Some(joy) = profile
            .nodes
            .iter()
            .find(|n| n.kind == NodeKind::WasdJoystick)
        {
            let mut dx = 0.0f32;
            let mut dy = 0.0f32;
            if key_name_to_vk("W").is_some_and(is_vk_down) {
                dy -= 1.0;
            }
            if key_name_to_vk("S").is_some_and(is_vk_down) {
                dy += 1.0;
            }
            if key_name_to_vk("A").is_some_and(is_vk_down) {
                dx -= 1.0;
            }
            if key_name_to_vk("D").is_some_and(is_vk_down) {
                dx += 1.0;
            }
            let mag = (dx * dx + dy * dy).sqrt();
            if mag > 0.001 {
                dx /= mag;
                dy /= mag;
                self.joy_vec = (dx, dy);
                let target_x = (joy.x + dx * joy.radius).clamp(0.02, 0.98);
                let target_y = (joy.y + dy * joy.radius).clamp(0.02, 0.98);
                let (cx_pt, cy_pt) = normalized_to_ios_pt(joy.x, joy.y, profile);
                let (tx_pt, ty_pt) = normalized_to_ios_pt(target_x, target_y, profile);

                if !self.prev_wasd_active {
                    self.send_cmd(
                        mode,
                        TouchCommand::PointerDown {
                            pointer_id: 1,
                            x_pt: cx_pt,
                            y_pt: cy_pt,
                        },
                    );
                    self.push_telemetry(
                        "WASD Stick Down".into(),
                        format!("({:.0}, {:.0})", cx_pt, cy_pt),
                        backend_tag,
                    );
                    self.last_joy_send = std::time::Instant::now();
                }
                if self.last_joy_send.elapsed() >= std::time::Duration::from_millis(28)
                    || !self.prev_wasd_active
                {
                    self.send_cmd(
                        mode,
                        TouchCommand::PointerMove {
                            pointer_id: 1,
                            x_pt: tx_pt,
                            y_pt: ty_pt,
                        },
                    );
                    self.last_joy_send = std::time::Instant::now();
                }
                self.prev_wasd_active = true;
            } else if self.prev_wasd_active {
                self.joy_vec = (0.0, 0.0);
                self.send_cmd(mode, TouchCommand::PointerUp { pointer_id: 1 });
                self.push_telemetry("WASD Stick Release".into(), "center".into(), backend_tag);
                self.prev_wasd_active = false;
            }
        }

        // 2. Handle Mouse Look (FPS camera pan)
        if let Some(aim) = profile.nodes.iter().find(|n| n.kind == NodeKind::MouseLook) {
            if self.cursor_locked {
                #[cfg(windows)]
                {
                    let anchor = self.lock_anchor_px.unwrap_or(window_center_screen_px);
                    let mut pt = POINT { x: 0, y: 0 };
                    unsafe {
                        if GetCursorPos(&mut pt) != 0 {
                            let dx_px = pt.x - anchor.0;
                            let dy_px = pt.y - anchor.1;
                            if dx_px != 0 || dy_px != 0 {
                                let _ = SetCursorPos(anchor.0, anchor.1);
                                let step_x = (dx_px as f32) * 0.00055 * aim.sensitivity;
                                let step_y = (dy_px as f32) * 0.00055 * aim.sensitivity;
                                self.cam_yaw += step_x * 2.2;
                                self.cam_pitch = (self.cam_pitch + step_y * 2.2).clamp(-1.0, 1.0);

                                if !self.aim_touch_active {
                                    self.aim_current_norm = (aim.x, aim.y);
                                    let (ax, ay) = normalized_to_ios_pt(aim.x, aim.y, profile);
                                    self.send_cmd(
                                        mode,
                                        TouchCommand::PointerDown {
                                            pointer_id: 2,
                                            x_pt: ax,
                                            y_pt: ay,
                                        },
                                    );
                                    self.aim_touch_active = true;
                                }

                                let next_x = self.aim_current_norm.0 + step_x;
                                let next_y = self.aim_current_norm.1 + step_y;
                                // Re-center virtual drag finger if it reaches aim zone edge
                                if (next_x - aim.x).abs() > aim.radius
                                    || (next_y - aim.y).abs() > aim.radius
                                {
                                    self.send_cmd(mode, TouchCommand::PointerUp { pointer_id: 2 });
                                    self.aim_current_norm = (aim.x, aim.y);
                                    let (ax, ay) = normalized_to_ios_pt(aim.x, aim.y, profile);
                                    self.send_cmd(
                                        mode,
                                        TouchCommand::PointerDown {
                                            pointer_id: 2,
                                            x_pt: ax,
                                            y_pt: ay,
                                        },
                                    );
                                } else {
                                    self.aim_current_norm =
                                        (next_x.clamp(0.05, 0.95), next_y.clamp(0.05, 0.95));
                                    if self.last_aim_send.elapsed()
                                        >= std::time::Duration::from_millis(24)
                                    {
                                        let (nx, ny) = normalized_to_ios_pt(
                                            self.aim_current_norm.0,
                                            self.aim_current_norm.1,
                                            profile,
                                        );
                                        self.send_cmd(
                                            mode,
                                            TouchCommand::PointerMove {
                                                pointer_id: 2,
                                                x_pt: nx,
                                                y_pt: ny,
                                            },
                                        );
                                        self.last_aim_send = std::time::Instant::now();
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // 3. Handle TapKey, FireClick, MacroSequence
        for node in &profile.nodes {
            if matches!(node.kind, NodeKind::WasdJoystick | NodeKind::MouseLook) {
                continue;
            }
            let Some(vk) = key_name_to_vk(&node.key_bind) else {
                continue;
            };
            let down = is_vk_down(vk);
            let was_down = self.prev_down.contains(&node.id);

            if down && !was_down {
                self.prev_down.insert(node.id.clone());
                self.trigger_node_down(now_sec, node, profile, mode, backend_tag);
            } else if !down && was_down {
                self.prev_down.remove(&node.id);
                if node.hold_while_pressed {
                    self.send_cmd(mode, TouchCommand::PointerUp { pointer_id: 3 });
                }
            }
        }
    }

    fn trigger_node_down(
        &mut self,
        now_sec: f64,
        node: &KeyMappingNode,
        profile: &KeymapProfile,
        mode: ConnectionMode,
        backend_tag: &str,
    ) {
        self.ripples.push(TouchFeedbackRipple {
            x: node.x,
            y: node.y,
            label: format!("{} [{}]", node.label, node.key_bind),
            created_at: now_sec,
        });

        let (x_pt, y_pt) = normalized_to_ios_pt(node.x, node.y, profile);
        match node.kind {
            NodeKind::MacroSequence if !node.macro_steps.is_empty() => {
                for (i, step) in node.macro_steps.iter().enumerate() {
                    let (sx, sy) = normalized_to_ios_pt(step.x, step.y, profile);
                    self.ripples.push(TouchFeedbackRipple {
                        x: step.x,
                        y: step.y,
                        label: format!("Macro #{}", i + 1),
                        created_at: now_sec + (i as f64) * 0.08,
                    });
                    self.send_cmd(mode, TouchCommand::Tap { x_pt: sx, y_pt: sy });
                }
                self.push_telemetry(
                    format!("Macro [{}] ({} bước)", node.key_bind, node.macro_steps.len()),
                    format!("({:.0}, {:.0})", x_pt, y_pt),
                    backend_tag,
                );
            }
            _ => {
                if node.hold_while_pressed {
                    self.send_cmd(
                        mode,
                        TouchCommand::PointerDown {
                            pointer_id: 3,
                            x_pt,
                            y_pt,
                        },
                    );
                } else {
                    self.send_cmd(mode, TouchCommand::Tap { x_pt, y_pt });
                }
                self.push_telemetry(
                    format!("{} [{}]", node.label, node.key_bind),
                    format!("({:.0}, {:.0})", x_pt, y_pt),
                    backend_tag,
                );
            }
        }
    }

    pub fn release_active_holds(&mut self, mode: ConnectionMode, _profile: &KeymapProfile) {
        if self.prev_wasd_active {
            self.send_cmd(mode, TouchCommand::PointerUp { pointer_id: 1 });
            self.prev_wasd_active = false;
            self.joy_vec = (0.0, 0.0);
        }
        if self.aim_touch_active {
            self.send_cmd(mode, TouchCommand::PointerUp { pointer_id: 2 });
            self.aim_touch_active = false;
        }
        if !self.prev_down.is_empty() {
            self.send_cmd(mode, TouchCommand::PointerUp { pointer_id: 3 });
            self.prev_down.clear();
        }
    }

    fn send_cmd(&self, mode: ConnectionMode, cmd: TouchCommand) {
        if mode == ConnectionMode::UsbWda {
            if let Some(ref tx) = self.wda_tx {
                let _ = tx.send(cmd);
            }
        }
    }
}

pub fn profile_file_path(profile_name: &str) -> PathBuf {
    let safe_name: String = profile_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    get_profile_dir().join(format!("{safe_name}.json"))
}

pub fn save_profile_to_disk(profile: &KeymapProfile) -> Result<PathBuf, String> {
    let dir = get_profile_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Không tạo được thư mục profile: {e}"))?;
    let path = profile_file_path(&profile.name);
    let json = serde_json::to_string_pretty(profile)
        .map_err(|e| format!("Lỗi serialize JSON: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Lỗi ghi file {}: {e}", path.display()))?;
    Ok(path)
}

pub fn load_all_profiles() -> Vec<KeymapProfile> {
    let mut profiles = KeymapProfile::presets();
    let dir = get_profile_dir();
    if let Ok(entries) = fs::read_dir(&dir) {
        let mut custom_map: HashMap<String, KeymapProfile> = HashMap::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                if let Ok(raw) = fs::read_to_string(&path) {
                    if let Ok(prof) = serde_json::from_str::<KeymapProfile>(&raw) {
                        custom_map.insert(prof.name.clone(), prof);
                    }
                }
            }
        }
        for prof in &mut profiles {
            if let Some(saved) = custom_map.remove(&prof.name) {
                *prof = saved;
            }
        }
        for (_, extra) in custom_map {
            profiles.push(extra);
        }
    }
    profiles
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalized_to_ios_pt_landscape_and_portrait() {
        let mut prof = KeymapProfile::pubg_preset();
        prof.ios_width_pt = 844;
        prof.ios_height_pt = 390;
        prof.orientation = ScreenOrientation::Landscape;
        let (x, y) = normalized_to_ios_pt(0.5, 0.5, &prof);
        assert!((x - 422.0).abs() < 0.01);
        assert!((y - 195.0).abs() < 0.01);

        prof.orientation = ScreenOrientation::Portrait;
        let (px, py) = normalized_to_ios_pt(0.5, 0.5, &prof);
        assert!((px - 195.0).abs() < 0.01);
        assert!((py - 422.0).abs() < 0.01);
    }

    #[test]
    fn test_key_name_to_vk_known_keys() {
        assert!(key_name_to_vk("W").is_some());
        assert!(key_name_to_vk("Space").is_some());
        assert!(key_name_to_vk("LMB").is_some());
        assert!(key_name_to_vk("F1").is_some());
        assert!(key_name_to_vk("UNKNOWN_KEY_XYZ").is_none());
    }
}
