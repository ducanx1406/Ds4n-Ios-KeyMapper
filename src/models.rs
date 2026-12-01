// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.

use serde::{Deserialize, Serialize};

pub const APP_NAME: &str = "Ds4n iOS Keymapper";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_AUTHOR: &str = "Ds4n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppPage {
    SetupGate,
    ScreenView,
    GuideAndDocs,
    AboutLicense,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionMode {
    /// USB cable -> Apple Mobile Device Service (usbmuxd) -> WebDriverAgent (8100 / 9100)
    UsbWda,
    /// Interactive offline virtual iPhone canvas to test Setup Gate -> Screen View -> Keymapping
    SimulationDemo,
}

impl ConnectionMode {
    pub fn label(&self) -> &'static str {
        match self {
            ConnectionMode::UsbWda => "iOS Thật qua Cáp USB (usbmuxd + WDA)",
            ConnectionMode::SimulationDemo => "Chế độ Mô Phỏng / Test Offline (Sandbox)",
        }
    }

    pub fn short_badge(&self) -> &'static str {
        match self {
            ConnectionMode::UsbWda => "LIVE USB + WDA",
            ConnectionMode::SimulationDemo => "SANDBOX DEMO",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
    Passed,
    Warning,
    Failed,
}

#[derive(Debug, Clone)]
pub struct PrereqItem {
    pub title: String,
    pub detail: String,
    pub state: CheckState,
    pub required_for_live: bool,
    pub required_for_demo: bool,
    pub fix_hint: String,
}

#[derive(Debug, Clone)]
pub struct UsbDeviceInfo {
    pub device_id: i64,
    pub udid: String,
    pub connection_type: String,
}

#[derive(Debug, Clone)]
pub struct PrereqReport {
    pub devices: Vec<UsbDeviceInfo>,
    pub items: Vec<PrereqItem>,
    pub last_checked_at: String,
    pub status_message: String,
}

impl Default for PrereqReport {
    fn default() -> Self {
        Self {
            devices: Vec::new(),
            items: Vec::new(),
            last_checked_at: "Chưa kiểm tra".to_string(),
            status_message: "Nhấn 'Quét lại hệ thống' để xác minh các thành phần cần thiết."
                .to_string(),
        }
    }
}

impl PrereqReport {
    pub fn is_ready_for(&self, mode: ConnectionMode) -> bool {
        if self.items.is_empty() {
            return false;
        }
        self.items.iter().all(|item| {
            let required = match mode {
                ConnectionMode::UsbWda => item.required_for_live,
                ConnectionMode::SimulationDemo => item.required_for_demo,
            };
            !required || item.state == CheckState::Passed
        })
    }

    pub fn passed_count(&self, mode: ConnectionMode) -> (usize, usize) {
        let mut passed = 0;
        let mut total = 0;
        for item in &self.items {
            let required = match mode {
                ConnectionMode::UsbWda => item.required_for_live,
                ConnectionMode::SimulationDemo => item.required_for_demo,
            };
            if required {
                total += 1;
                if item.state == CheckState::Passed {
                    passed += 1;
                }
            }
        }
        (passed, total)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeKind {
    WasdJoystick,
    TapKey,
    FireClick,
    MouseLook,
    MacroSequence,
}

impl NodeKind {
    pub fn label(&self) -> &'static str {
        match self {
            NodeKind::WasdJoystick => "Joystick WASD",
            NodeKind::TapKey => "Phím Chạm (Tap)",
            NodeKind::FireClick => "Bắn (Chuột Trái)",
            NodeKind::MouseLook => "Xoay Tâm FPS (Mouse Look)",
            NodeKind::MacroSequence => "Macro Chuỗi Lệnh",
        }
    }

    pub fn badge(&self) -> &'static str {
        match self {
            NodeKind::WasdJoystick => "MOVE",
            NodeKind::TapKey => "KEY",
            NodeKind::FireClick => "FIRE",
            NodeKind::MouseLook => "AIM",
            NodeKind::MacroSequence => "MACRO",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MacroStep {
    pub x: f32,
    pub y: f32,
    pub delay_ms: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyMappingNode {
    pub id: String,
    pub label: String,
    pub kind: NodeKind,
    /// Primary key name (e.g. "Space", "R", "E", "1", "LMB", "RMB", "WASD")
    pub key_bind: String,
    /// Normalized screen X in [0.0, 1.0]
    pub x: f32,
    /// Normalized screen Y in [0.0, 1.0]
    pub y: f32,
    /// Normalized radius for joystick or aim zone
    pub radius: f32,
    /// Mouse sensitivity multiplier for MouseLook
    pub sensitivity: f32,
    /// Hold vs Tap behavior for TapKey
    pub hold_while_pressed: bool,
    /// Optional macro steps for MacroSequence
    pub macro_steps: Vec<MacroStep>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenOrientation {
    Landscape,
    Portrait,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeymapProfile {
    pub name: String,
    pub game_title: String,
    pub orientation: ScreenOrientation,
    pub toggle_aim_key: String,
    pub ios_width_pt: u32,
    pub ios_height_pt: u32,
    pub nodes: Vec<KeyMappingNode>,
}

impl KeymapProfile {
    pub fn presets() -> Vec<Self> {
        vec![
            Self::pubg_preset(),
            Self::lien_quan_preset(),
            Self::free_fire_preset(),
            Self::genshin_preset(),
        ]
    }

    pub fn pubg_preset() -> Self {
        Self {
            name: "PUBG Mobile (Ds4n FPS)".to_string(),
            game_title: "PUBG Mobile / BGMI".to_string(),
            orientation: ScreenOrientation::Landscape,
            toggle_aim_key: "F1".to_string(),
            ios_width_pt: 844,
            ios_height_pt: 390,
            nodes: vec![
                KeyMappingNode {
                    id: "wasd".into(),
                    label: "Di chuyển".into(),
                    kind: NodeKind::WasdJoystick,
                    key_bind: "WASD".into(),
                    x: 0.17,
                    y: 0.72,
                    radius: 0.11,
                    sensitivity: 1.0,
                    hold_while_pressed: true,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "aim".into(),
                    label: "Xoay Camera".into(),
                    kind: NodeKind::MouseLook,
                    key_bind: "MOUSE".into(),
                    x: 0.68,
                    y: 0.45,
                    radius: 0.16,
                    sensitivity: 1.35,
                    hold_while_pressed: true,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "fire".into(),
                    label: "Bắn".into(),
                    kind: NodeKind::FireClick,
                    key_bind: "LMB".into(),
                    x: 0.85,
                    y: 0.72,
                    radius: 0.055,
                    sensitivity: 1.0,
                    hold_while_pressed: true,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "scope".into(),
                    label: "Ngắm (ADS)".into(),
                    kind: NodeKind::TapKey,
                    key_bind: "RMB".into(),
                    x: 0.92,
                    y: 0.50,
                    radius: 0.045,
                    sensitivity: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "jump".into(),
                    label: "Nhảy".into(),
                    kind: NodeKind::TapKey,
                    key_bind: "SPACE".into(),
                    x: 0.93,
                    y: 0.66,
                    radius: 0.04,
                    sensitivity: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "crouch".into(),
                    label: "Ngồi".into(),
                    kind: NodeKind::TapKey,
                    key_bind: "C".into(),
                    x: 0.87,
                    y: 0.86,
                    radius: 0.04,
                    sensitivity: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "reload".into(),
                    label: "Nạp đạn".into(),
                    kind: NodeKind::TapKey,
                    key_bind: "R".into(),
                    x: 0.77,
                    y: 0.87,
                    radius: 0.04,
                    sensitivity: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "loot".into(),
                    label: "Nhặt đồ".into(),
                    kind: NodeKind::TapKey,
                    key_bind: "F".into(),
                    x: 0.63,
                    y: 0.63,
                    radius: 0.04,
                    sensitivity: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![],
                },
            ],
        }
    }

    pub fn lien_quan_preset() -> Self {
        Self {
            name: "Liên Quân Mobile (MOBA)".to_string(),
            game_title: "Arena of Valor / Liên Quân".to_string(),
            orientation: ScreenOrientation::Landscape,
            toggle_aim_key: "F1".to_string(),
            ios_width_pt: 844,
            ios_height_pt: 390,
            nodes: vec![
                KeyMappingNode {
                    id: "wasd".into(),
                    label: "Di chuyển".into(),
                    kind: NodeKind::WasdJoystick,
                    key_bind: "WASD".into(),
                    x: 0.16,
                    y: 0.75,
                    radius: 0.11,
                    sensitivity: 1.0,
                    hold_while_pressed: true,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "attack".into(),
                    label: "Đánh thường".into(),
                    kind: NodeKind::TapKey,
                    key_bind: "J".into(),
                    x: 0.89,
                    y: 0.81,
                    radius: 0.05,
                    sensitivity: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "skill1".into(),
                    label: "Chiêu 1".into(),
                    kind: NodeKind::TapKey,
                    key_bind: "Q".into(),
                    x: 0.76,
                    y: 0.83,
                    radius: 0.045,
                    sensitivity: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "skill2".into(),
                    label: "Chiêu 2".into(),
                    kind: NodeKind::TapKey,
                    key_bind: "E".into(),
                    x: 0.81,
                    y: 0.65,
                    radius: 0.045,
                    sensitivity: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "ult".into(),
                    label: "Chiêu Cuối (Ult)".into(),
                    kind: NodeKind::TapKey,
                    key_bind: "R".into(),
                    x: 0.89,
                    y: 0.52,
                    radius: 0.048,
                    sensitivity: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "recall".into(),
                    label: "Biến về".into(),
                    kind: NodeKind::TapKey,
                    key_bind: "B".into(),
                    x: 0.58,
                    y: 0.87,
                    radius: 0.038,
                    sensitivity: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "combo".into(),
                    label: "Combo 1-2-3".into(),
                    kind: NodeKind::MacroSequence,
                    key_bind: "1".into(),
                    x: 0.70,
                    y: 0.72,
                    radius: 0.04,
                    sensitivity: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![
                        MacroStep {
                            x: 0.76,
                            y: 0.83,
                            delay_ms: 80,
                        },
                        MacroStep {
                            x: 0.81,
                            y: 0.65,
                            delay_ms: 110,
                        },
                        MacroStep {
                            x: 0.89,
                            y: 0.81,
                            delay_ms: 60,
                        },
                    ],
                },
            ],
        }
    }

    pub fn free_fire_preset() -> Self {
        Self {
            name: "Free Fire (Ds4n Rapid)".to_string(),
            game_title: "Free Fire MAX".to_string(),
            orientation: ScreenOrientation::Landscape,
            toggle_aim_key: "F1".to_string(),
            ios_width_pt: 844,
            ios_height_pt: 390,
            nodes: vec![
                KeyMappingNode {
                    id: "wasd".into(),
                    label: "Di chuyển".into(),
                    kind: NodeKind::WasdJoystick,
                    key_bind: "WASD".into(),
                    x: 0.16,
                    y: 0.72,
                    radius: 0.105,
                    sensitivity: 1.0,
                    hold_while_pressed: true,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "aim".into(),
                    label: "Xoay Tâm".into(),
                    kind: NodeKind::MouseLook,
                    key_bind: "MOUSE".into(),
                    x: 0.67,
                    y: 0.44,
                    radius: 0.16,
                    sensitivity: 1.45,
                    hold_while_pressed: true,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "fire".into(),
                    label: "Bắn".into(),
                    kind: NodeKind::FireClick,
                    key_bind: "LMB".into(),
                    x: 0.88,
                    y: 0.72,
                    radius: 0.055,
                    sensitivity: 1.0,
                    hold_while_pressed: true,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "gloowall".into(),
                    label: "Bom Keo".into(),
                    kind: NodeKind::TapKey,
                    key_bind: "G".into(),
                    x: 0.28,
                    y: 0.84,
                    radius: 0.04,
                    sensitivity: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "jump".into(),
                    label: "Nhảy".into(),
                    kind: NodeKind::TapKey,
                    key_bind: "SPACE".into(),
                    x: 0.93,
                    y: 0.56,
                    radius: 0.04,
                    sensitivity: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![],
                },
            ],
        }
    }

    pub fn genshin_preset() -> Self {
        Self {
            name: "Genshin Impact (ARPG)".to_string(),
            game_title: "Genshin Impact iOS".to_string(),
            orientation: ScreenOrientation::Landscape,
            toggle_aim_key: "F1".to_string(),
            ios_width_pt: 844,
            ios_height_pt: 390,
            nodes: vec![
                KeyMappingNode {
                    id: "wasd".into(),
                    label: "Di chuyển".into(),
                    kind: NodeKind::WasdJoystick,
                    key_bind: "WASD".into(),
                    x: 0.16,
                    y: 0.72,
                    radius: 0.105,
                    sensitivity: 1.0,
                    hold_while_pressed: true,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "aim".into(),
                    label: "Camera".into(),
                    kind: NodeKind::MouseLook,
                    key_bind: "MOUSE".into(),
                    x: 0.62,
                    y: 0.45,
                    radius: 0.16,
                    sensitivity: 1.25,
                    hold_while_pressed: true,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "atk".into(),
                    label: "Đánh thường".into(),
                    kind: NodeKind::FireClick,
                    key_bind: "LMB".into(),
                    x: 0.89,
                    y: 0.76,
                    radius: 0.05,
                    sensitivity: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "skill".into(),
                    label: "Kỹ năng E".into(),
                    kind: NodeKind::TapKey,
                    key_bind: "E".into(),
                    x: 0.78,
                    y: 0.79,
                    radius: 0.045,
                    sensitivity: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "burst".into(),
                    label: "Nộ Q".into(),
                    kind: NodeKind::TapKey,
                    key_bind: "Q".into(),
                    x: 0.72,
                    y: 0.65,
                    radius: 0.045,
                    sensitivity: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![],
                },
                KeyMappingNode {
                    id: "dash".into(),
                    label: "Lướt (Shift)".into(),
                    kind: NodeKind::TapKey,
                    key_bind: "SHIFT".into(),
                    x: 0.84,
                    y: 0.87,
                    radius: 0.042,
                    sensitivity: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![],
                },
            ],
        }
    }
}

#[derive(Debug, Clone)]
pub struct TouchFeedbackRipple {
    pub x: f32,
    pub y: f32,
    pub label: String,
    pub created_at: f64,
}

#[derive(Debug, Clone)]
pub struct TelemetryEvent {
    pub timestamp: String,
    pub action: String,
    pub coords: String,
    pub backend: String,
}
