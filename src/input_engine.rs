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
use std::sync::{Arc, Mutex};
use std::thread;

#[cfg(windows)]
use windows_sys::Win32::Foundation::POINT;
#[cfg(windows)]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_F1, VK_F10, VK_F11,
    VK_F12, VK_F2, VK_F3, VK_F4, VK_F5, VK_F6, VK_F7, VK_F8, VK_F9, VK_LBUTTON, VK_LEFT,
    VK_MENU, VK_OEM_3, VK_RBUTTON, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
    VK_XBUTTON1, VK_XBUTTON2,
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
            "ENTER" => VK_RETURN as i32,
            "BACKSPACE" => VK_BACK as i32,
            "UP" => VK_UP as i32,
            "DOWN" => VK_DOWN as i32,
            "LEFT" => VK_LEFT as i32,
            "RIGHT" => VK_RIGHT as i32,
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
        Key::Enter => "ENTER",
        Key::Backspace => "BACKSPACE",
        Key::ArrowUp => "UP",
        Key::ArrowDown => "DOWN",
        Key::ArrowLeft => "LEFT",
        Key::ArrowRight => "RIGHT",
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

/// Converts a normalized viewport position `(sx, sy)` into WDA point coordinates, accounting
/// for manual 90/180/270 viewport rotation relative to the raw MJPEG stream orientation.
pub fn viewport_norm_to_ios_pt(
    sx: f32,
    sy: f32,
    profile: &KeymapProfile,
    visual_rotate_deg: u16,
    raw_stream_portrait: Option<bool>,
) -> (f32, f32) {
    let sx = sx.clamp(0.0, 1.0);
    let sy = sy.clamp(0.0, 1.0);
    let (raw_u, raw_v) = match visual_rotate_deg % 360 {
        90 => (sy, 1.0 - sx),
        180 => (1.0 - sx, 1.0 - sy),
        270 => (1.0 - sy, sx),
        _ => (sx, sy),
    };
    let short_pt = profile.ios_width_pt.min(profile.ios_height_pt) as f32;
    let long_pt = profile.ios_width_pt.max(profile.ios_height_pt) as f32;
    match raw_stream_portrait {
        Some(true) => (raw_u * short_pt, raw_v * long_pt),
        Some(false) => (raw_u * long_pt, raw_v * short_pt),
        None => normalized_to_ios_pt(sx, sy, profile),
    }
}

#[derive(Debug, Clone, Copy)]
/// Target profile, connection mode, WDA port, and rotation state for direct finger gestures.
pub struct TouchTarget<'a> {
    pub profile: &'a KeymapProfile,
    pub mode: ConnectionMode,
    pub wda_port: u16,
    pub view_rot: (u16, Option<bool>),
}

#[derive(Debug, Clone, Copy)]
/// Window focus, anchor center, rotation, and hotkey gating passed into `InputEngine::tick`.
pub struct WindowInputState {
    pub center_screen_px: (i32, i32),
    pub focused: bool,
    pub allow_toggle_hotkey: bool,
    pub visual_rotate_deg: u16,
    pub raw_stream_portrait: Option<bool>,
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

    // Mouse-as-Finger direct touch state (exposed for live finger trail rendering)
    pub finger_active: bool,
    pub finger_start_norm: (f32, f32),
    pub last_finger_norm: (f32, f32),
    pub last_wda_error: Arc<Mutex<Option<String>>>,

    prev_down: HashSet<String>,
    prev_hold_pulse: std::time::Instant,
    prev_wasd_active: bool,
    prev_wasd_dir: (f32, f32),
    prev_toggle_down: bool,
    lock_anchor_px: Option<(i32, i32)>,
    pending_aim_dx: f32,
    pending_aim_dy: f32,
    last_joy_send: std::time::Instant,
    last_aim_send: std::time::Instant,
    finger_pressed_at: f64,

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
            finger_active: false,
            finger_start_norm: (0.5, 0.5),
            last_finger_norm: (0.5, 0.5),
            last_wda_error: Arc::new(Mutex::new(None)),
            prev_down: HashSet::new(),
            prev_hold_pulse: past,
            prev_wasd_active: false,
            prev_wasd_dir: (0.0, 0.0),
            prev_toggle_down: false,
            lock_anchor_px: None,
            pending_aim_dx: 0.0,
            pending_aim_dy: 0.0,
            last_joy_send: past,
            last_aim_send: past,
            finger_pressed_at: 0.0,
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
            self.pending_aim_dx = 0.0;
            self.pending_aim_dy = 0.0;
            self.finger_active = false;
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
        let err_arc = Arc::clone(&self.last_wda_error);
        thread::spawn(move || {
            while let Ok(cmd) = rx.recv() {
                let mut latest = cmd;
                // Coalesce rapid repeated Swipes (e.g. continuous aim/WASD) without dropping Tap/Settings/Orient
                while let Ok(next_cmd) = rx.try_recv() {
                    if matches!(next_cmd, TouchCommand::Swipe { .. })
                        && matches!(latest, TouchCommand::Swipe { .. })
                    {
                        latest = next_cmd;
                    } else {
                        match client.dispatch(&latest) {
                            Ok(()) => *err_arc.lock().unwrap() = None,
                            Err(e) => *err_arc.lock().unwrap() = Some(e),
                        }
                        latest = next_cmd;
                    }
                }
                match client.dispatch(&latest) {
                    Ok(()) => *err_arc.lock().unwrap() = None,
                    Err(e) => *err_arc.lock().unwrap() = Some(e),
                }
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

    pub fn set_wda_orientation(&mut self, landscape: bool, mode: ConnectionMode, wda_port: u16) {
        if mode == ConnectionMode::UsbWda {
            self.ensure_wda_worker(wda_port);
            self.send_cmd(mode, TouchCommand::SetOrientation { landscape });
        }
        self.push_telemetry(
            if landscape {
                "Xoay Ngang WDA".into()
            } else {
                "Xoay Dọc WDA".into()
            },
            "orientation".into(),
            mode.short_badge(),
        );
    }

    pub fn press_home(&mut self, mode: ConnectionMode, wda_port: u16) {
        if mode == ConnectionMode::UsbWda {
            self.ensure_wda_worker(wda_port);
            self.send_cmd(mode, TouchCommand::HomeButton);
        }
        self.push_telemetry("iPhone Home".into(), "home".into(), mode.short_badge());
    }

    /// Mouse-as-Finger press: begins local drag tracking & live preview (atomic WDA Tap/Swipe sent on release).
    pub fn finger_down(&mut self, now_sec: f64, norm_x: f32, norm_y: f32) {
        self.finger_active = true;
        self.finger_start_norm = (norm_x, norm_y);
        self.last_finger_norm = (norm_x, norm_y);
        self.finger_pressed_at = now_sec;
        self.ripples.push(TouchFeedbackRipple {
            x: norm_x,
            y: norm_y,
            label: "Ngón tay".into(),
            created_at: now_sec,
        });
    }

    pub fn finger_move(&mut self, norm_x: f32, norm_y: f32) {
        if !self.finger_active {
            return;
        }
        let dx = norm_x - self.last_finger_norm.0;
        let dy = norm_y - self.last_finger_norm.1;
        if (dx * dx + dy * dy) < 0.00001 {
            return;
        }
        self.last_finger_norm = (norm_x, norm_y);
        self.cam_yaw += dx * 2.0;
        self.cam_pitch = (self.cam_pitch + dy * 2.0).clamp(-1.0, 1.0);
    }

    pub fn finger_up(
        &mut self,
        now_sec: f64,
        pos: (f32, f32),
        target: TouchTarget<'_>,
    ) {
        let TouchTarget {
            profile,
            mode,
            wda_port,
            view_rot,
        } = target;
        if !self.finger_active {
            return;
        }
        self.finger_active = false;
        if mode == ConnectionMode::UsbWda {
            self.ensure_wda_worker(wda_port);
        }
        let (norm_x, norm_y) = pos;
        let (visual_rotate_deg, raw_stream_portrait) = view_rot;
        let (sx, sy) = self.finger_start_norm;
        let dx = norm_x - sx;
        let dy = norm_y - sy;
        let dist = (dx * dx + dy * dy).sqrt();

        if dist < 0.014 {
            let (x_pt, y_pt) = viewport_norm_to_ios_pt(
                norm_x,
                norm_y,
                profile,
                visual_rotate_deg,
                raw_stream_portrait,
            );
            self.send_cmd(mode, TouchCommand::Tap { x_pt, y_pt });
            self.ripples.push(TouchFeedbackRipple {
                x: norm_x,
                y: norm_y,
                label: "Chạm".into(),
                created_at: now_sec,
            });
            self.push_telemetry(
                "Chạm Chuột".into(),
                format!("({:.0}, {:.0})", x_pt, y_pt),
                mode.short_badge(),
            );
        } else {
            let (x1_pt, y1_pt) = viewport_norm_to_ios_pt(
                sx,
                sy,
                profile,
                visual_rotate_deg,
                raw_stream_portrait,
            );
            let (x2_pt, y2_pt) = viewport_norm_to_ios_pt(
                norm_x,
                norm_y,
                profile,
                visual_rotate_deg,
                raw_stream_portrait,
            );
            let held_ms = ((now_sec - self.finger_pressed_at) * 1000.0) as u32;
            let duration_ms = held_ms.clamp(95, 360);
            self.send_cmd(
                mode,
                TouchCommand::Swipe {
                    x1_pt,
                    y1_pt,
                    x2_pt,
                    y2_pt,
                    hold_ms: 10,
                    duration_ms,
                },
            );
            self.ripples.push(TouchFeedbackRipple {
                x: norm_x,
                y: norm_y,
                label: "Vuốt".into(),
                created_at: now_sec,
            });
            self.push_telemetry(
                "Vuốt Chuột".into(),
                format!("({:.0},{:.0})→({:.0},{:.0})", x1_pt, y1_pt, x2_pt, y2_pt),
                mode.short_badge(),
            );
        }
    }

    pub fn finger_scroll_swipe(
        &mut self,
        now_sec: f64,
        pos: (f32, f32),
        scroll_delta_y: f32,
        target: TouchTarget<'_>,
    ) {
        let TouchTarget {
            profile,
            mode,
            wda_port,
            view_rot,
        } = target;
        let (norm_x, norm_y) = pos;
        let (visual_rotate_deg, raw_stream_portrait) = view_rot;
        if mode == ConnectionMode::UsbWda {
            self.ensure_wda_worker(wda_port);
        }
        let dy_norm = (scroll_delta_y.signum() * 0.22).clamp(-0.35, 0.35);
        let y2 = (norm_y + dy_norm).clamp(0.08, 0.92);
        let (x1_pt, y1_pt) = viewport_norm_to_ios_pt(
            norm_x,
            norm_y,
            profile,
            visual_rotate_deg,
            raw_stream_portrait,
        );
        let (x2_pt, y2_pt) = viewport_norm_to_ios_pt(
            norm_x,
            y2,
            profile,
            visual_rotate_deg,
            raw_stream_portrait,
        );
        self.send_cmd(
            mode,
            TouchCommand::Swipe {
                x1_pt,
                y1_pt,
                x2_pt,
                y2_pt,
                hold_ms: 8,
                duration_ms: 150,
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

        let rot = window.visual_rotate_deg;
        let raw_p = window.raw_stream_portrait;

        // 1. Handle WASD Joystick node (atomic center->direction Swipe pulse on WDA)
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

                let (jx_pt, jy_pt) =
                    viewport_norm_to_ios_pt(joy.x, joy.y, profile, rot, raw_p);
                let target_x = (joy.x + dx * joy.radius).clamp(0.02, 0.98);
                let target_y = (joy.y + dy * joy.radius).clamp(0.02, 0.98);
                let (tx_pt, ty_pt) =
                    viewport_norm_to_ios_pt(target_x, target_y, profile, rot, raw_p);

                let dir_changed = (dx - self.prev_wasd_dir.0).abs() > 0.25
                    || (dy - self.prev_wasd_dir.1).abs() > 0.25;
                if !self.prev_wasd_active
                    || (dir_changed
                        && self.last_joy_send.elapsed() >= std::time::Duration::from_millis(60))
                    || self.last_joy_send.elapsed() >= std::time::Duration::from_millis(160)
                {
                    self.send_cmd(
                        mode,
                        TouchCommand::Swipe {
                            x1_pt: jx_pt,
                            y1_pt: jy_pt,
                            x2_pt: tx_pt,
                            y2_pt: ty_pt,
                            hold_ms: 120,
                            duration_ms: 25,
                        },
                    );
                    if !self.prev_wasd_active {
                        self.push_telemetry(
                            "WASD Di chuyển".into(),
                            format!("({:.0}, {:.0})", tx_pt, ty_pt),
                            backend_tag,
                        );
                    }
                    self.prev_wasd_dir = (dx, dy);
                    self.last_joy_send = std::time::Instant::now();
                }
                self.prev_wasd_active = true;
            } else if self.prev_wasd_active {
                self.joy_vec = (0.0, 0.0);
                self.prev_wasd_dir = (0.0, 0.0);
                self.push_telemetry("WASD Thả".into(), "center".into(), backend_tag);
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
                                self.pending_aim_dx += (dx_px as f32) * aim.sensitivity_x;
                                self.pending_aim_dy += (dy_px as f32) * aim.sensitivity_y;
                                self.cam_yaw += (dx_px as f32) * 0.0012 * aim.sensitivity_x;
                                self.cam_pitch = (self.cam_pitch
                                    + (dy_px as f32) * 0.0012 * aim.sensitivity_y)
                                    .clamp(-1.0, 1.0);
                            }
                        }
                    }
                    if (self.pending_aim_dx.abs() > 1.5 || self.pending_aim_dy.abs() > 1.5)
                        && self.last_aim_send.elapsed() >= std::time::Duration::from_millis(40)
                    {
                        let step_x =
                            (self.pending_aim_dx * 0.00065).clamp(-aim.radius, aim.radius);
                        let step_y =
                            (self.pending_aim_dy * 0.00065).clamp(-aim.radius, aim.radius);
                        self.pending_aim_dx = 0.0;
                        self.pending_aim_dy = 0.0;

                        let (x1_pt, y1_pt) =
                            viewport_norm_to_ios_pt(aim.x, aim.y, profile, rot, raw_p);
                        let (x2_pt, y2_pt) = viewport_norm_to_ios_pt(
                            (aim.x + step_x).clamp(0.05, 0.95),
                            (aim.y + step_y).clamp(0.05, 0.95),
                            profile,
                            rot,
                            raw_p,
                        );
                        self.send_cmd(
                            mode,
                            TouchCommand::Swipe {
                                x1_pt,
                                y1_pt,
                                x2_pt,
                                y2_pt,
                                hold_ms: 8,
                                duration_ms: 35,
                            },
                        );
                        self.last_aim_send = std::time::Instant::now();
                    }
                }
            }
        }

        // 3. Handle TapKey, FireClick, MacroSequence
        // Note: LMB & RMB only trigger mapped game buttons while cursor is LOCKED (FPS mode);
        // when cursor is visible, LMB acts as direct finger touch/swipe on the iPhone screen!
        let mut hold_nodes: Vec<(f32, f32)> = Vec::new();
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
                self.trigger_node_down(now_sec, node, profile, mode, backend_tag, rot, raw_p);
                self.prev_hold_pulse = std::time::Instant::now();
            } else if down && was_down && node.hold_while_pressed {
                hold_nodes.push(viewport_norm_to_ios_pt(
                    node.x, node.y, profile, rot, raw_p,
                ));
            } else if !down && was_down {
                self.prev_down.remove(&node.id);
            }
        }

        if !hold_nodes.is_empty()
            && self.prev_hold_pulse.elapsed() >= std::time::Duration::from_millis(140)
        {
            for (x_pt, y_pt) in hold_nodes {
                self.send_cmd(
                    mode,
                    TouchCommand::HoldTap {
                        x_pt,
                        y_pt,
                        duration_ms: 130,
                    },
                );
            }
            self.prev_hold_pulse = std::time::Instant::now();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_node_down(
        &mut self,
        now_sec: f64,
        node: &KeyMappingNode,
        profile: &KeymapProfile,
        mode: ConnectionMode,
        backend_tag: &str,
        rot: u16,
        raw_p: Option<bool>,
    ) {
        self.ripples.push(TouchFeedbackRipple {
            x: node.x,
            y: node.y,
            label: format!("{} [{}]", node.label, node.key_bind),
            created_at: now_sec,
        });

        let (x_pt, y_pt) = viewport_norm_to_ios_pt(node.x, node.y, profile, rot, raw_p);
        match node.kind {
            NodeKind::MacroSequence if !node.macro_steps.is_empty() => {
                for (i, step) in node.macro_steps.iter().enumerate() {
                    let (sx, sy) = viewport_norm_to_ios_pt(step.x, step.y, profile, rot, raw_p);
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
                        TouchCommand::HoldTap {
                            x_pt,
                            y_pt,
                            duration_ms: 130,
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

    pub fn release_active_holds(&mut self, _mode: ConnectionMode, _profile: &KeymapProfile) {
        self.prev_wasd_active = false;
        self.prev_wasd_dir = (0.0, 0.0);
        self.joy_vec = (0.0, 0.0);
        self.pending_aim_dx = 0.0;
        self.pending_aim_dy = 0.0;
        self.finger_active = false;
        self.prev_down.clear();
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
    fn test_viewport_norm_rotation_coords() {
        let mut prof = KeymapProfile::free_fire_preset();
        prof.ios_width_pt = 414;
        prof.ios_height_pt = 896;

        // Raw portrait stream rotated 90° CW on PC:
        // Screen top-right (1, 0) maps to raw portrait top-left (0, 0)
        let (x, y) = viewport_norm_to_ios_pt(1.0, 0.0, &prof, 90, Some(true));
        assert!(x.abs() < 0.01 && y.abs() < 0.01);

        // Raw portrait stream rotated 270° (90° CCW) on PC:
        // Screen bottom-left (0, 1) maps to raw portrait top-left (0, 0)
        let (x2, y2) = viewport_norm_to_ios_pt(0.0, 1.0, &prof, 270, Some(true));
        assert!(x2.abs() < 0.01 && y2.abs() < 0.01);

        // Unrotated landscape stream (Some(false)) -> uses (long_pt, short_pt)
        let (lx, ly) = viewport_norm_to_ios_pt(0.5, 0.5, &prof, 0, Some(false));
        assert!((lx - 448.0).abs() < 0.01);
        assert!((ly - 207.0).abs() < 0.01);
    }

    #[test]
    fn test_mouse_as_finger_click_vs_swipe_and_scroll() {
        let mut engine = InputEngine::default();
        let prof = KeymapProfile::free_fire_preset();
        assert!(!engine.cursor_locked);

        let target = TouchTarget {
            profile: &prof,
            mode: ConnectionMode::SimulationDemo,
            wda_port: 8100,
            view_rot: (0, None),
        };

        // Small click -> "Chạm Chuột"
        engine.finger_down(1.0, 0.5, 0.5);
        assert!(engine.finger_active);
        engine.finger_up(1.05, (0.502, 0.502), target);
        assert!(!engine.finger_active);
        assert_eq!(engine.telemetry.front().unwrap().action, "Chạm Chuột");

        // Swipe -> "Vuốt Chuột"
        engine.finger_down(2.0, 0.2, 0.5);
        engine.finger_move(0.8, 0.5);
        engine.finger_up(2.15, (0.8, 0.5), target);
        assert_eq!(engine.telemetry.front().unwrap().action, "Vuốt Chuột");

        engine.finger_scroll_swipe(3.0, (0.5, 0.5), 12.0, target);
        assert_eq!(engine.ripples.last().unwrap().label, "Cuộn Lên");
    }
}
