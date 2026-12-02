// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.
//
// Windows key/mouse polling + BlueStacks-style X/Y Aim + Mouse-as-Finger Touch Engine + JSON Profiles.

use crate::models::{
    ConnectionMode, KeyMappingNode, KeymapProfile, NodeKind, PerformanceSettings,
    ScreenOrientation, TelemetryEvent, TouchFeedbackRipple,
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
    GetAsyncKeyState, VK_CAPITAL, VK_CONTROL, VK_ESCAPE, VK_F1, VK_F10, VK_F11, VK_F12, VK_F2,
    VK_F3, VK_F4, VK_F5, VK_F6, VK_F7, VK_F8, VK_F9, VK_LBUTTON, VK_MENU, VK_OEM_3, VK_RBUTTON,
    VK_SHIFT, VK_SPACE, VK_TAB, VK_XBUTTON1, VK_XBUTTON2,
};
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

pub const QUICK_KEY_PRESETS: &[&str] = &[
    "SPACE", "SHIFT", "CTRL", "ALT", "TAB", "~", "F1", "LMB", "RMB", "MB4", "MB5", "Q", "E", "R",
    "F", "G", "C", "V", "1", "2", "3", "4",
];

pub fn key_name_to_vk(name: &str) -> Option<i32> {
    let up = name.trim().to_ascii_uppercase();
    #[cfg(windows)]
    {
        let code = match up.as_str() {
            "LMB" => VK_LBUTTON as i32,
            "RMB" => VK_RBUTTON as i32,
            "MB4" => VK_XBUTTON1 as i32,
            "MB5" => VK_XBUTTON2 as i32,
            "SPACE" => VK_SPACE as i32,
            "SHIFT" => VK_SHIFT as i32,
            "CTRL" => VK_CONTROL as i32,
            "ALT" => VK_MENU as i32,
            "TAB" => VK_TAB as i32,
            "ESC" => VK_ESCAPE as i32,
            "CAPSLOCK" => VK_CAPITAL as i32,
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
                if bytes.len() == 1 && bytes[0].is_ascii_alphanumeric() {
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

/// Maps `egui::Key` (and pointer buttons) when user captures a custom bind interactively.
pub fn egui_key_to_name(key: eframe::egui::Key) -> Option<&'static str> {
    use eframe::egui::Key;
    Some(match key {
        Key::Space => "SPACE",
        Key::Tab => "TAB",
        Key::Backtick => "~",
        Key::F1 => "F1",
        Key::F2 => "F2",
        Key::F3 => "F3",
        Key::F4 => "F4",
        Key::F5 => "F5",
        Key::F6 => "F6",
        Key::F7 => "F7",
        Key::F8 => "F8",
        Key::F9 => "F9",
        Key::F10 => "F10",
        Key::F11 => "F11",
        Key::F12 => "F12",
        Key::A => "A",
        Key::B => "B",
        Key::C => "C",
        Key::D => "D",
        Key::E => "E",
        Key::F => "F",
        Key::G => "G",
        Key::H => "H",
        Key::I => "I",
        Key::J => "J",
        Key::K => "K",
        Key::L => "L",
        Key::M => "M",
        Key::N => "N",
        Key::O => "O",
        Key::P => "P",
        Key::Q => "Q",
        Key::R => "R",
        Key::S => "S",
        Key::T => "T",
        Key::U => "U",
        Key::V => "V",
        Key::W => "W",
        Key::X => "X",
        Key::Y => "Y",
        Key::Z => "Z",
        Key::Num0 => "0",
        Key::Num1 => "1",
        Key::Num2 => "2",
        Key::Num3 => "3",
        Key::Num4 => "4",
        Key::Num5 => "5",
        Key::Num6 => "6",
        Key::Num7 => "7",
        Key::Num8 => "8",
        Key::Num9 => "9",
        _ => return None,
    })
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

#[derive(Debug, Clone, Copy)]
/// Window focus, anchor center, and hotkey gating passed into `InputEngine::tick`.
pub struct WindowInputState {
    pub center_screen_px: (i32, i32),
    pub focused: bool,
    pub allow_toggle_hotkey: bool,
}

pub struct InputEngine {
    /// Whether keyboard shortcuts (WASD / Tap / Macro) are active.
    pub keymap_enabled: bool,
    /// Whether FPS cursor lock + hidden cursor mode is engaged (F1 toggle like BlueStacks).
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

    // Mouse-as-Finger direct touch state
    finger_active: bool,
    last_finger_send: std::time::Instant,
    last_finger_norm: (f32, f32),

    wda_tx: Option<Sender<TouchCommand>>,
}

impl Default for InputEngine {
    fn default() -> Self {
        let past = std::time::Instant::now() - std::time::Duration::from_secs(1);
        Self {
            keymap_enabled: true,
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
            finger_active: false,
            last_finger_send: past,
            last_finger_norm: (0.5, 0.5),
            wda_tx: None,
        }
    }
}

impl InputEngine {
    pub fn set_cursor_locked(
        &mut self,
        locked: bool,
        mode: ConnectionMode,
        profile: &KeymapProfile,
        window_center_screen_px: (i32, i32),
    ) {
        self.cursor_locked = locked;
        if locked {
            self.keymap_enabled = true;
            self.lock_anchor_px = Some(window_center_screen_px);
            // Release any active direct mouse-finger touch before entering FPS lock
            if self.finger_active {
                self.finger_active = false;
                self.send_cmd(mode, TouchCommand::PointerUp { pointer_id: 4 });
            }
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

    pub fn apply_wda_performance(
        &mut self,
        perf: &PerformanceSettings,
        mode: ConnectionMode,
        wda_port: u16,
    ) {
        if mode != ConnectionMode::UsbWda {
            return;
        }
        self.ensure_wda_worker(wda_port);
        self.send_cmd(mode, TouchCommand::ApplyPerformance(perf.clone()));
    }

    pub fn press_home(&mut self, mode: ConnectionMode, wda_port: u16) {
        if mode == ConnectionMode::UsbWda {
            self.ensure_wda_worker(wda_port);
            self.send_cmd(mode, TouchCommand::HomeButton);
        }
        self.push_telemetry("iPhone Home".into(), "home".into(), mode.short_badge());
    }

    /// Mouse-as-Finger handlers when cursor is visible (not locked in FPS mode).
    pub fn finger_down(
        &mut self,
        now_sec: f64,
        norm_x: f32,
        norm_y: f32,
        profile: &KeymapProfile,
        mode: ConnectionMode,
        wda_port: u16,
    ) {
        if mode == ConnectionMode::UsbWda {
            self.ensure_wda_worker(wda_port);
        }
        self.finger_active = true;
        self.last_finger_norm = (norm_x, norm_y);
        self.last_finger_send = std::time::Instant::now();
        let (x_pt, y_pt) = normalized_to_ios_pt(norm_x, norm_y, profile);
        self.send_cmd(
            mode,
            TouchCommand::PointerDown {
                pointer_id: 4,
                x_pt,
                y_pt,
            },
        );
        self.ripples.push(TouchFeedbackRipple {
            x: norm_x,
            y: norm_y,
            label: "Chạm".into(),
            created_at: now_sec,
        });
        self.push_telemetry(
            "Chuột Ngón Tay".into(),
            format!("({:.0}, {:.0})", x_pt, y_pt),
            mode.short_badge(),
        );
    }

    pub fn finger_move(
        &mut self,
        norm_x: f32,
        norm_y: f32,
        profile: &KeymapProfile,
        mode: ConnectionMode,
    ) {
        if !self.finger_active {
            return;
        }
        let dx = norm_x - self.last_finger_norm.0;
        let dy = norm_y - self.last_finger_norm.1;
        if (dx * dx + dy * dy) < 0.00001 {
            return;
        }
        if self.last_finger_send.elapsed() < std::time::Duration::from_millis(16) {
            return;
        }
        self.last_finger_norm = (norm_x, norm_y);
        self.last_finger_send = std::time::Instant::now();
        let (x_pt, y_pt) = normalized_to_ios_pt(norm_x, norm_y, profile);
        self.cam_yaw += dx * 2.0;
        self.cam_pitch = (self.cam_pitch + dy * 2.0).clamp(-1.0, 1.0);
        self.send_cmd(
            mode,
            TouchCommand::PointerMove {
                pointer_id: 4,
                x_pt,
                y_pt,
            },
        );
    }

    pub fn finger_up(&mut self, mode: ConnectionMode) {
        if !self.finger_active {
            return;
        }
        self.finger_active = false;
        self.send_cmd(mode, TouchCommand::PointerUp { pointer_id: 4 });
    }

    pub fn finger_scroll_swipe(
        &mut self,
        now_sec: f64,
        pos: (f32, f32),
        scroll_delta_y: f32,
        profile: &KeymapProfile,
        mode: ConnectionMode,
        wda_port: u16,
    ) {
        let (norm_x, norm_y) = pos;
        if mode == ConnectionMode::UsbWda {
            self.ensure_wda_worker(wda_port);
        }
        let dy_norm = (scroll_delta_y.signum() * 0.22).clamp(-0.35, 0.35);
        let y2 = (norm_y + dy_norm).clamp(0.08, 0.92);
        let (x1_pt, y1_pt) = normalized_to_ios_pt(norm_x, norm_y, profile);
        let (x2_pt, y2_pt) = normalized_to_ios_pt(norm_x, y2, profile);
        self.send_cmd(
            mode,
            TouchCommand::Swipe {
                x1_pt,
                y1_pt,
                x2_pt,
                y2_pt,
                duration_ms: 140,
            },
        );
        self.ripples.push(TouchFeedbackRipple {
            x: norm_x,
            y: y2,
            label: if scroll_delta_y > 0.0 {
                "Cuộn Lên".into()
            } else {
                "Cuộn Xuống".into()
            },
            created_at: now_sec,
        });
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
        window: WindowInputState,
    ) {
        // Expire old touch ripples
        self.ripples.retain(|r| now_sec - r.created_at < 0.65);

        // Safety: unlock & unhide cursor automatically if window loses focus
        if !window.focused && self.cursor_locked {
            self.set_cursor_locked(false, mode, profile, window.center_screen_px);
            return;
        }

        // Toggle FPS cursor lock/hide mode using profile's toggle key (e.g. F1)
        if window.allow_toggle_hotkey && window.focused {
            if let Some(toggle_vk) = key_name_to_vk(&profile.toggle_aim_key) {
                let down = is_vk_down(toggle_vk);
                if down && !self.prev_toggle_down {
                    self.set_cursor_locked(
                        !self.cursor_locked,
                        mode,
                        profile,
                        window.center_screen_px,
                    );
                }
                self.prev_toggle_down = down;
            }
        }

        if !self.keymap_enabled || !window.focused {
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
                if self.last_joy_send.elapsed() >= std::time::Duration::from_millis(24)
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
                self.push_telemetry("WASD Release".into(), "center".into(), backend_tag);
                self.prev_wasd_active = false;
            }
        }

        // 2. Handle Mouse Look (BlueStacks-style X/Y independent FPS camera pan) when cursor locked
        if let Some(aim) = profile.nodes.iter().find(|n| n.kind == NodeKind::MouseLook) {
            if self.cursor_locked {
                #[cfg(windows)]
                {
                    let anchor = self.lock_anchor_px.unwrap_or(window.center_screen_px);
                    let mut pt = POINT { x: 0, y: 0 };
                    unsafe {
                        if GetCursorPos(&mut pt) != 0 {
                            let dx_px = pt.x - anchor.0;
                            let dy_px = pt.y - anchor.1;
                            if dx_px != 0 || dy_px != 0 {
                                let _ = SetCursorPos(anchor.0, anchor.1);
                                let step_x = (dx_px as f32) * 0.00055 * aim.sensitivity_x;
                                let step_y = (dy_px as f32) * 0.00055 * aim.sensitivity_y;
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
                                        >= std::time::Duration::from_millis(18)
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
        // Note: LMB & RMB only trigger mapped game buttons while cursor is LOCKED (FPS mode);
        // when cursor is visible, LMB acts as direct finger touch/swipe on the iPhone screen!
        for node in &profile.nodes {
            if matches!(node.kind, NodeKind::WasdJoystick | NodeKind::MouseLook) {
                continue;
            }
            let bind_up = node.key_bind.trim().to_ascii_uppercase();
            if (bind_up == "LMB" || bind_up == "RMB") && !self.cursor_locked {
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
        if self.finger_active {
            self.send_cmd(mode, TouchCommand::PointerUp { pointer_id: 4 });
            self.finger_active = false;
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
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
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
        assert!(key_name_to_vk("RMB").is_some());
        assert!(key_name_to_vk("MB4").is_some());
        assert!(key_name_to_vk("MB5").is_some());
        assert!(key_name_to_vk("CAPSLOCK").is_some());
        assert!(key_name_to_vk("~").is_some());
        assert!(key_name_to_vk("F1").is_some());
        assert!(key_name_to_vk("UNKNOWN_KEY_XYZ").is_none());
    }

    #[test]
    fn test_egui_key_to_name_roundtrip() {
        use eframe::egui::Key;
        for (k, expected) in [
            (Key::F1, "F1"),
            (Key::Space, "SPACE"),
            (Key::Backtick, "~"),
            (Key::G, "G"),
            (Key::Num1, "1"),
        ] {
            let mapped = egui_key_to_name(k).expect("expected key mapping");
            assert_eq!(mapped, expected);
            assert!(
                key_name_to_vk(mapped).is_some(),
                "egui key {expected} must map to VK"
            );
        }
    }

    #[test]
    fn test_legacy_keymap_node_deserialization_defaults() {
        let legacy_json = r#"{
            "id": "aim",
            "label": "Aim",
            "kind": "MouseLook",
            "key_bind": "MOUSE",
            "x": 0.65,
            "y": 0.45,
            "radius": 0.2,
            "sensitivity": 1.5,
            "hold_while_pressed": true,
            "macro_steps": []
        }"#;
        let node: KeyMappingNode =
            serde_json::from_str(legacy_json).expect("legacy node JSON should deserialize");
        assert!((node.sensitivity_x - 1.25).abs() < 0.001);
        assert!((node.sensitivity_y - 0.95).abs() < 0.001);
    }

    #[test]
    fn test_performance_settings_and_presets_defaults() {
        let perf = PerformanceSettings::default();
        assert_eq!(perf.target_fps, 60);
        assert_eq!(perf.mjpeg_scale_pct, 55);
        assert_eq!(perf.mjpeg_quality, 28);
        assert!(perf.show_fps_overlay);

        let presets = KeymapProfile::presets();
        assert!(!presets.is_empty());
        assert!(presets[0].name.contains("Free Fire"));
    }

    #[test]
    fn test_mouse_as_finger_and_scroll_telemetry() {
        let mut engine = InputEngine::default();
        let prof = KeymapProfile::free_fire_preset();
        assert!(!engine.cursor_locked);

        engine.finger_down(1.0, 0.5, 0.5, &prof, ConnectionMode::SimulationDemo, 8100);
        assert!(engine.finger_active);
        assert_eq!(engine.ripples.len(), 1);
        assert_eq!(engine.telemetry.front().unwrap().action, "Chuột Ngón Tay");

        engine.finger_move(0.6, 0.5, &prof, ConnectionMode::SimulationDemo);
        engine.finger_up(ConnectionMode::SimulationDemo);
        assert!(!engine.finger_active);

        engine.finger_scroll_swipe(
            2.0,
            (0.5, 0.5),
            12.0,
            &prof,
            ConnectionMode::SimulationDemo,
            8100,
        );
        assert_eq!(engine.ripples.len(), 2);
        assert_eq!(engine.ripples[1].label, "Cuộn Lên");
    }
}
