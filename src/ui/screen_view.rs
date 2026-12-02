// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.

use crate::input_engine::{
    egui_key_to_name, save_profile_to_disk, InputEngine, TouchTarget, QUICK_KEY_PRESETS,
};
use crate::models::{
    ConnectionMode, KeyMappingNode, KeymapProfile, MacroStep, NodeKind, PerformanceSettings,
    ScreenOrientation,
};
use crate::theme::{
    badge, card_frame, ACCENT_AMBER, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_RED, ACCENT_VIOLET,
    BG_CARD_ALT, BG_PRIMARY, BG_SURFACE, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::wda_client::{render_simulation_canvas, MjpegStreamHandle};
use eframe::egui::{
    self, Align2, Color32, epaint, FontId, Pos2, Rect, RichText, Rounding, Sense, Stroke,
    TextureHandle, Vec2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightDrawer {
    None,
    Controls,
    Settings,
    Telemetry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCaptureTarget {
    None,
    ToggleAimKey,
    SelectedNodeBind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayRotation {
    Auto,
    Landscape270,
    Landscape90,
    Portrait0,
}

impl DisplayRotation {
    pub fn short_label(&self) -> &'static str {
        match self {
            DisplayRotation::Auto => "Tự động",
            DisplayRotation::Landscape270 => "Ngang 90° CCW",
            DisplayRotation::Landscape90 => "Ngang 90° CW",
            DisplayRotation::Portrait0 => "Dọc 0°",
        }
    }

    pub fn next(&self, raw_is_portrait: bool) -> Self {
        match self {
            DisplayRotation::Auto => {
                if raw_is_portrait {
                    DisplayRotation::Landscape270
                } else {
                    DisplayRotation::Portrait0
                }
            }
            DisplayRotation::Landscape270 => DisplayRotation::Landscape90,
            DisplayRotation::Landscape90 => DisplayRotation::Portrait0,
            DisplayRotation::Portrait0 => DisplayRotation::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceTool {
    Tap,
    Wasd,
    Aim,
    Fire,
    Macro,
}

impl PlaceTool {
    pub fn label(&self) -> &'static str {
        match self {
            PlaceTool::Tap => "◎ Tap Spot",
            PlaceTool::Wasd => "🕹 WASD",
            PlaceTool::Aim => "🎯 Xoay Tâm",
            PlaceTool::Fire => "🔫 Bắn LMB",
            PlaceTool::Macro => "⚡ Macro",
        }
    }
}

pub struct ScreenViewState {
    pub drawer: RightDrawer,
    pub show_overlay: bool,
    pub overlay_opacity: f32,
    pub show_grid: bool,
    pub selected_node_idx: Option<usize>,
    pub dragging_node: bool,
    pub place_tool: PlaceTool,
    pub capturing_key: KeyCaptureTarget,
    pub rotation_mode: DisplayRotation,
    pub new_profile_name: String,
    pub save_status: String,
    pub stream_texture: Option<TextureHandle>,
    pub last_uploaded_frame_count: u64,
    pub stream_fps: f32,
    pub stream_dims: (usize, usize),
}

impl Default for ScreenViewState {
    fn default() -> Self {
        Self {
            drawer: RightDrawer::None,
            show_overlay: true,
            overlay_opacity: 0.78,
            show_grid: false,
            selected_node_idx: Some(0),
            dragging_node: false,
            place_tool: PlaceTool::Tap,
            capturing_key: KeyCaptureTarget::None,
            rotation_mode: DisplayRotation::Auto,
            new_profile_name: String::new(),
            save_status: String::new(),
            stream_texture: None,
            last_uploaded_frame_count: 0,
            stream_fps: 0.0,
            stream_dims: (0, 0),
        }
    }
}

impl ScreenViewState {
    /// Returns `(visual_rotate_deg, raw_stream_portrait)` used to both render rotated UVs
    /// and convert screen clicks/keymaps back to WDA coordinates.
    pub fn effective_rotation(&self, mode: ConnectionMode) -> (u16, Option<bool>) {
        let raw_portrait = if mode == ConnectionMode::UsbWda && self.stream_dims.0 > 0 {
            Some(self.stream_dims.0 <= self.stream_dims.1)
        } else {
            None
        };

        let deg = match (raw_portrait, self.rotation_mode) {
            (_, DisplayRotation::Auto) => 0,
            (Some(true), DisplayRotation::Landscape270) => 270,
            (Some(true), DisplayRotation::Landscape90) => 90,
            (Some(true), DisplayRotation::Portrait0) => 0,
            (Some(false), DisplayRotation::Portrait0) => 90,
            (Some(false), DisplayRotation::Landscape270) => 0,
            (Some(false), DisplayRotation::Landscape90) => 180,
            (None, _) => 0,
        };
        (deg, raw_portrait)
    }
}

pub enum ScreenViewAction {
    None,
    CreateProfile(String),
    ResetPreset,
    ApplyPerformanceSettings,
    TakeScreenshot,
}

#[allow(clippy::too_many_arguments)]
pub fn render_screen_view(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    state: &mut ScreenViewState,
    profiles: &mut [KeymapProfile],
    active_profile_idx: usize,
    mode: ConnectionMode,
    input_engine: &mut InputEngine,
    mjpeg_stream: Option<&MjpegStreamHandle>,
    perf: &mut PerformanceSettings,
    ui_fps: f32,
    wda_port: u16,
    now_sec: f64,
    win_center: (i32, i32),
) -> ScreenViewAction {
    let mut action = ScreenViewAction::None;
    let profile = &mut profiles[active_profile_idx];

    // Interactive key-capture handler (supports Keyboard keys, modifiers, RMB, MB4, MB5; ESC cancels)
    if state.capturing_key != KeyCaptureTarget::None {
        let mut captured: Option<String> = None;
        let mut cancel = false;
        ctx.input(|i| {
            if i.key_pressed(egui::Key::Escape) {
                cancel = true;
                return;
            }
            for ev in &i.events {
                if let egui::Event::Key {
                    key, pressed: true, ..
                } = ev
                {
                    if let Some(name) = egui_key_to_name(*key) {
                        captured = Some(name.to_string());
                        break;
                    }
                }
            }
            if captured.is_none() && state.capturing_key == KeyCaptureTarget::SelectedNodeBind {
                if i.pointer.button_pressed(egui::PointerButton::Secondary) {
                    captured = Some("RMB".to_string());
                } else if i.pointer.button_pressed(egui::PointerButton::Extra1) {
                    captured = Some("MB4".to_string());
                } else if i.pointer.button_pressed(egui::PointerButton::Extra2) {
                    captured = Some("MB5".to_string());
                }
            }
            if captured.is_none() {
                if i.modifiers.shift {
                    captured = Some("SHIFT".to_string());
                } else if i.modifiers.ctrl {
                    captured = Some("CTRL".to_string());
                } else if i.modifiers.alt {
                    captured = Some("ALT".to_string());
                }
            }
        });
        if cancel {
            state.capturing_key = KeyCaptureTarget::None;
        } else if let Some(key_name) = captured {
            match state.capturing_key {
                KeyCaptureTarget::ToggleAimKey => profile.toggle_aim_key = key_name,
                KeyCaptureTarget::SelectedNodeBind => {
                    if let Some(sel) = state.selected_node_idx {
                        if let Some(n) = profile.nodes.get_mut(sel) {
                            n.key_bind = key_name;
                        }
                    }
                }
                KeyCaptureTarget::None => {}
            }
            state.capturing_key = KeyCaptureTarget::None;
        }
    }

    // Delete selected node via Delete key when editing and not typing/capturing
    if state.drawer == RightDrawer::Controls
        && state.capturing_key == KeyCaptureTarget::None
        && !ctx.wants_keyboard_input()
        && ctx.input(|i| i.key_pressed(egui::Key::Delete))
    {
        if let Some(sel) = state.selected_node_idx {
            if sel < profile.nodes.len() {
                profile.nodes.remove(sel);
                state.selected_node_idx = if profile.nodes.is_empty() {
                    None
                } else {
                    Some(sel.min(profile.nodes.len() - 1))
                };
            }
        }
    }

    // Sync GPU texture ONLY when new MJPEG frame arrives (never clobbers manual rotation!)
    let stream_stats = if mode == ConnectionMode::UsbWda {
        mjpeg_stream.map(|s| {
            s.sync_texture_and_stats(
                ctx,
                &mut state.stream_texture,
                &mut state.last_uploaded_frame_count,
            )
        })
    } else {
        None
    };

    if let Some((fw, fh, fps, count, _)) = &stream_stats {
        if *count > 0 && *fw > 0 && *fh > 0 {
            state.stream_fps = *fps;
            state.stream_dims = (*fw, *fh);
            if state.rotation_mode == DisplayRotation::Auto {
                profile.orientation = if fw > fh {
                    ScreenOrientation::Landscape
                } else {
                    ScreenOrientation::Portrait
                };
            }
        }
    }

    let (visual_deg, raw_portrait) = state.effective_rotation(mode);
    let edit_nodes_active = state.drawer == RightDrawer::Controls;

    // BlueStacks Layout: Full-bleed dark viewport + optional side editor/settings drawer + 38px flush right rail
    let avail = ui.available_size();
    let rail_w = 38.0_f32;
    let drawer_w = if state.drawer != RightDrawer::None {
        296.0_f32.min(avail.x * 0.34)
    } else {
        0.0
    };
    let viewport_w = (avail.x - rail_w - drawer_w).max(320.0);

    ui.spacing_mut().item_spacing = Vec2::ZERO;

    ui.horizontal_top(|ui| {
        // 1. EDGE-TO-EDGE BLUESTACKS BLACK CANVAS VIEWPORT
        ui.allocate_ui(Vec2::new(viewport_w, avail.y), |ui| {
            let vp_rect = ui.available_rect_before_wrap();
            ui.painter().rect_filled(vp_rect, 0.0, BG_PRIMARY);

            let aspect = match &stream_stats {
                Some((fw, fh, _, count, _)) if *count > 0 && *fw > 0 && *fh > 0 => {
                    if visual_deg == 90 || visual_deg == 270 {
                        *fh as f32 / *fw as f32
                    } else {
                        *fw as f32 / *fh as f32
                    }
                }
                _ => match state.rotation_mode {
                    DisplayRotation::Landscape90 | DisplayRotation::Landscape270 => 19.5 / 9.0,
                    DisplayRotation::Portrait0 => 9.0 / 19.5,
                    DisplayRotation::Auto => match profile.orientation {
                        ScreenOrientation::Landscape => 19.5 / 9.0,
                        ScreenOrientation::Portrait => 9.0 / 19.5,
                    },
                },
            };

            let pad = 4.0_f32;
            let max_w = (vp_rect.width() - pad * 2.0).max(200.0);
            let max_h = (vp_rect.height() - pad * 2.0).max(200.0);
            let mut view_w = max_w;
            let mut view_h = view_w / aspect;
            if view_h > max_h {
                view_h = max_h;
                view_w = view_h * aspect;
            }

            let screen_rect = Rect::from_center_size(vp_rect.center(), Vec2::new(view_w, view_h));
            let resp = ui.allocate_rect(screen_rect, Sense::click_and_drag());
            let painter = ui.painter_at(screen_rect);

            painter.rect_filled(screen_rect, 2.0, Color32::BLACK);

            // Render Live MJPEG Frame (with GPU UV rotation!) OR Sandbox Game Canvas
            let has_live_frame = matches!(stream_stats, Some((_, _, _, count, _)) if count > 0);
            if mode == ConnectionMode::UsbWda && has_live_frame {
                if let Some(ref tex) = state.stream_texture {
                    draw_rotated_texture(&painter, tex.id(), screen_rect, visual_deg);
                }
            } else {
                render_simulation_canvas(
                    &painter,
                    screen_rect,
                    now_sec,
                    input_engine.cam_yaw,
                    input_engine.cam_pitch,
                    input_engine.joy_vec,
                    &input_engine.ripples,
                );
            }

            // Alignment grid (Controls Editor optional)
            if state.show_grid {
                let gcol = Color32::from_rgba_unmultiplied(255, 255, 255, 22);
                for i in 1..4 {
                    let t = i as f32 / 4.0;
                    let gx = screen_rect.min.x + screen_rect.width() * t;
                    let gy = screen_rect.min.y + screen_rect.height() * t;
                    painter.line_segment(
                        [Pos2::new(gx, screen_rect.min.y), Pos2::new(gx, screen_rect.max.y)],
                        Stroke::new(1.0_f32, gcol),
                    );
                    painter.line_segment(
                        [Pos2::new(screen_rect.min.x, gy), Pos2::new(screen_rect.max.x, gy)],
                        Stroke::new(1.0_f32, gcol),
                    );
                }
            }

            // INTERACTION ON VIEWPORT
            if edit_nodes_active {
                handle_keymap_editor_pointer(
                    ctx,
                    &resp,
                    screen_rect,
                    state,
                    profile,
                );
            } else if !input_engine.cursor_locked {
                handle_mouse_as_finger_pointer(
                    ctx,
                    &resp,
                    screen_rect,
                    now_sec,
                    profile,
                    mode,
                    wda_port,
                    visual_deg,
                    raw_portrait,
                    input_engine,
                );
            }

            // Draw live Mouse-as-Finger drag path while holding LMB to swipe
            if !edit_nodes_active && input_engine.finger_active {
                let p1 = Pos2::new(
                    screen_rect.min.x + input_engine.finger_start_norm.0 * screen_rect.width(),
                    screen_rect.min.y + input_engine.finger_start_norm.1 * screen_rect.height(),
                );
                let p2 = Pos2::new(
                    screen_rect.min.x + input_engine.last_finger_norm.0 * screen_rect.width(),
                    screen_rect.min.y + input_engine.last_finger_norm.1 * screen_rect.height(),
                );
                painter.line_segment([p1, p2], Stroke::new(2.5_f32, ACCENT_CYAN));
                painter.circle_filled(p2, 9.0, Color32::from_rgba_unmultiplied(56, 189, 248, 120));
                painter.circle_stroke(p2, 9.0, Stroke::new(1.5_f32, Color32::WHITE));
            }

            // Render Keymap Overlay Nodes + Canvas Delete Handles when editing
            if state.show_overlay || edit_nodes_active {
                draw_keymap_overlay(
                    &painter,
                    screen_rect,
                    profile,
                    input_engine,
                    state,
                    edit_nodes_active,
                );
            }

            // BlueStacks-style bottom-left FPS pill
            if perf.show_fps_overlay {
                let fps_line = if mode == ConnectionMode::UsbWda && state.stream_fps > 0.1 {
                    format!("FPS: {:.0}  |  iOS: {:.0}", ui_fps, state.stream_fps)
                } else {
                    format!("FPS: {:.0}", ui_fps)
                };
                let badge_w = if mode == ConnectionMode::UsbWda && state.stream_fps > 0.1 {
                    132.0
                } else {
                    68.0
                };
                let fps_rect = Rect::from_min_size(
                    Pos2::new(screen_rect.min.x + 8.0, screen_rect.max.y - 26.0),
                    Vec2::new(badge_w, 19.0),
                );
                painter.rect_filled(
                    fps_rect,
                    3.0,
                    Color32::from_rgba_unmultiplied(8, 10, 15, 195),
                );
                painter.text(
                    fps_rect.center(),
                    Align2::CENTER_CENTER,
                    fps_line,
                    FontId::proportional(11.0),
                    ACCENT_EMERALD,
                );
            }

            // Subtle rotation/hint/error indicators on viewport top edge
            if state.rotation_mode != DisplayRotation::Auto {
                let rot_rect = Rect::from_min_size(
                    Pos2::new(screen_rect.min.x + 8.0, screen_rect.min.y + 8.0),
                    Vec2::new(112.0, 19.0),
                );
                painter.rect_filled(rot_rect, 3.0, Color32::from_rgba_unmultiplied(8, 10, 15, 190));
                painter.text(
                    rot_rect.center(),
                    Align2::CENTER_CENTER,
                    state.rotation_mode.short_label(),
                    FontId::proportional(10.5),
                    ACCENT_CYAN,
                );
            }

            if edit_nodes_active {
                let tip_txt = if state.capturing_key == KeyCaptureTarget::SelectedNodeBind {
                    "Nhấn phím bất kỳ (hoặc Chuột phải/MB4/MB5) để gán • ESC hủy"
                } else {
                    "Kéo nút để di chuyển • Click chỗ trống để đặt phím mới • Del/× để xóa"
                };
                let tip_rect = Rect::from_center_size(
                    Pos2::new(screen_rect.center().x, screen_rect.min.y + 16.0),
                    Vec2::new(410.0_f32.min(screen_rect.width() - 20.0), 22.0),
                );
                painter.rect_filled(tip_rect, 4.0, Color32::from_rgba_unmultiplied(15, 23, 42, 220));
                painter.rect_stroke(tip_rect, 4.0, Stroke::new(1.0_f32, ACCENT_CYAN));
                painter.text(
                    tip_rect.center(),
                    Align2::CENTER_CENTER,
                    tip_txt,
                    FontId::proportional(11.0),
                    Color32::WHITE,
                );
            } else if let Some(err) = input_engine.last_wda_error.lock().unwrap().as_ref() {
                let err_rect = Rect::from_center_size(
                    Pos2::new(screen_rect.center().x, screen_rect.min.y + 16.0),
                    Vec2::new(420.0_f32.min(screen_rect.width() - 20.0), 22.0),
                );
                painter.rect_filled(err_rect, 4.0, Color32::from_rgba_unmultiplied(69, 10, 10, 225));
                painter.rect_stroke(err_rect, 4.0, Stroke::new(1.0_f32, ACCENT_RED));
                painter.text(
                    err_rect.center(),
                    Align2::CENTER_CENTER,
                    format!("WDA: {err}"),
                    FontId::proportional(10.5),
                    Color32::WHITE,
                );
            }
        });

        // 2. OPTIONAL BLUESTACKS DRAWER (Controls / Settings / Telemetry)
        if state.drawer != RightDrawer::None {
            ui.allocate_ui(Vec2::new(drawer_w, avail.y), |ui| {
                egui::Frame::none()
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .inner_margin(egui::Margin::same(8.0))
                    .show(ui, |ui| {
                        ui.set_min_height((avail.y - 16.0).max(200.0));
                        egui::ScrollArea::vertical().show(ui, |ui| match state.drawer {
                            RightDrawer::Controls => {
                                render_controls_drawer(ui, state, profile, &mut action);
                            }
                            RightDrawer::Settings => {
                                render_settings_drawer(ui, state, profile, perf, &mut action);
                            }
                            RightDrawer::Telemetry => {
                                render_telemetry_drawer(ui, input_engine);
                            }
                            RightDrawer::None => {}
                        });
                    });
            });
        }

        // 3. FLUSH BLUESTACKS RIGHT VERTICAL SIDEBAR (38px)
        ui.allocate_ui(Vec2::new(rail_w, avail.y), |ui| {
            egui::Frame::none()
                .fill(Color32::from_rgb(29, 33, 46))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .inner_margin(egui::Margin::symmetric(2.0, 6.0))
                .show(ui, |ui| {
                    ui.set_min_height((avail.y - 12.0).max(200.0));
                    ui.vertical_centered(|ui| {
                        if rail_btn(
                            ui,
                            "🎯",
                            &format!("Khóa / Ẩn chuột FPS ({})", profile.toggle_aim_key),
                            input_engine.cursor_locked,
                        ) {
                            let next = !input_engine.cursor_locked;
                            if next {
                                state.drawer = RightDrawer::None;
                            }
                            input_engine.set_cursor_locked(next, mode, profile, win_center);
                        }
                        if rail_btn(
                            ui,
                            "⌨",
                            "Controls Editor (Tự do kéo thả & chạm đặt phím)",
                            state.drawer == RightDrawer::Controls,
                        ) {
                            state.drawer = if state.drawer == RightDrawer::Controls {
                                RightDrawer::None
                            } else {
                                input_engine.set_cursor_locked(false, mode, profile, win_center);
                                RightDrawer::Controls
                            };
                        }
                        if rail_btn(ui, "👁", "Hiện / Ẩn phím trên màn", state.show_overlay) {
                            state.show_overlay = !state.show_overlay;
                        }
                        if rail_btn(
                            ui,
                            "⟳",
                            &format!(
                                "Xoay màn hình ({}) — bấm để đổi Ngang/Dọc",
                                state.rotation_mode.short_label()
                            ),
                            state.rotation_mode != DisplayRotation::Auto,
                        ) {
                            let raw_is_portrait = if mode == ConnectionMode::UsbWda && state.stream_dims.0 > 0 {
                                state.stream_dims.0 <= state.stream_dims.1
                            } else {
                                profile.orientation == ScreenOrientation::Portrait
                            };
                            state.rotation_mode = state.rotation_mode.next(raw_is_portrait);
                            let want_landscape = matches!(
                                state.rotation_mode,
                                DisplayRotation::Landscape270 | DisplayRotation::Landscape90
                            );
                            profile.orientation = if want_landscape {
                                ScreenOrientation::Landscape
                            } else if state.rotation_mode == DisplayRotation::Portrait0 {
                                ScreenOrientation::Portrait
                            } else {
                                profile.orientation
                            };
                            input_engine.set_wda_orientation(want_landscape, mode, wda_port);
                        }

                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);

                        if rail_btn(ui, "📷", "Chụp màn hình PNG", false) {
                            action = ScreenViewAction::TakeScreenshot;
                        }
                        if rail_btn(ui, "⌂", "Nút Home iPhone", false) {
                            input_engine.press_home(mode, wda_port);
                        }
                        if rail_btn(
                            ui,
                            "📊",
                            "Nhật ký chạm & kiểm tra WDA",
                            state.drawer == RightDrawer::Telemetry,
                        ) {
                            state.drawer = if state.drawer == RightDrawer::Telemetry {
                                RightDrawer::None
                            } else {
                                RightDrawer::Telemetry
                            };
                        }
                        if rail_btn(
                            ui,
                            "⚙",
                            "Cài đặt FPS, Scale %, Chất lượng & Phím tắt",
                            state.drawer == RightDrawer::Settings,
                        ) {
                            state.drawer = if state.drawer == RightDrawer::Settings {
                                RightDrawer::None
                            } else {
                                RightDrawer::Settings
                            };
                        }
                    });
                });
        });
    });

    action
}

fn draw_rotated_texture(
    painter: &egui::Painter,
    tex_id: egui::TextureId,
    rect: Rect,
    deg: u16,
) {
    let (uv_tl, uv_tr, uv_br, uv_bl) = match deg % 360 {
        90 => (
            Pos2::new(0.0, 1.0),
            Pos2::new(0.0, 0.0),
            Pos2::new(1.0, 0.0),
            Pos2::new(1.0, 1.0),
        ),
        180 => (
            Pos2::new(1.0, 1.0),
            Pos2::new(0.0, 1.0),
            Pos2::new(0.0, 0.0),
            Pos2::new(1.0, 0.0),
        ),
        270 => (
            Pos2::new(1.0, 0.0),
            Pos2::new(1.0, 1.0),
            Pos2::new(0.0, 1.0),
            Pos2::new(0.0, 0.0),
        ),
        _ => (
            Pos2::new(0.0, 0.0),
            Pos2::new(1.0, 0.0),
            Pos2::new(1.0, 1.0),
            Pos2::new(0.0, 1.0),
        ),
    };
    let mut mesh = epaint::Mesh::with_texture(tex_id);
    mesh.vertices = vec![
        egui::epaint::Vertex { pos: rect.left_top(), uv: uv_tl, color: Color32::WHITE },
        egui::epaint::Vertex { pos: rect.right_top(), uv: uv_tr, color: Color32::WHITE },
        egui::epaint::Vertex { pos: rect.right_bottom(), uv: uv_br, color: Color32::WHITE },
        egui::epaint::Vertex { pos: rect.left_bottom(), uv: uv_bl, color: Color32::WHITE },
    ];
    mesh.indices = vec![0, 1, 2, 0, 2, 3];
    painter.add(egui::Shape::mesh(mesh));
}

#[allow(clippy::too_many_arguments)]
fn handle_mouse_as_finger_pointer(
    ctx: &egui::Context,
    resp: &egui::Response,
    screen_rect: Rect,
    now_sec: f64,
    profile: &KeymapProfile,
    mode: ConnectionMode,
    wda_port: u16,
    visual_deg: u16,
    raw_portrait: Option<bool>,
    input_engine: &mut InputEngine,
) {
    let target = TouchTarget {
        profile,
        mode,
        wda_port,
        view_rot: (visual_deg, raw_portrait),
    };
    let pointer_pos = ctx.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()));

    if resp.hovered() && ctx.input(|i| i.pointer.primary_pressed()) {
        if let Some(pos) = pointer_pos {
            if screen_rect.contains(pos) {
                let nx = ((pos.x - screen_rect.min.x) / screen_rect.width()).clamp(0.01, 0.99);
                let ny = ((pos.y - screen_rect.min.y) / screen_rect.height()).clamp(0.01, 0.99);
                input_engine.finger_down(now_sec, nx, ny);
            }
        }
    }

    if input_engine.finger_active {
        if let Some(pos) = pointer_pos {
            let nx = ((pos.x - screen_rect.min.x) / screen_rect.width()).clamp(0.01, 0.99);
            let ny = ((pos.y - screen_rect.min.y) / screen_rect.height()).clamp(0.01, 0.99);
            if ctx.input(|i| i.pointer.primary_down()) {
                input_engine.finger_move(nx, ny);
            } else {
                input_engine.finger_up(now_sec, (nx, ny), target);
            }
        } else if !ctx.input(|i| i.pointer.primary_down()) {
            let (nx, ny) = input_engine.last_finger_norm;
            input_engine.finger_up(now_sec, (nx, ny), target);
        }
    }

    if resp.hovered() {
        let scroll_y = ctx.input(|i| i.raw_scroll_delta.y);
        if scroll_y.abs() > 2.0 {
            if let Some(pos) = pointer_pos {
                let nx = ((pos.x - screen_rect.min.x) / screen_rect.width()).clamp(0.01, 0.99);
                let ny = ((pos.y - screen_rect.min.y) / screen_rect.height()).clamp(0.01, 0.99);
                input_engine.finger_scroll_swipe(now_sec, (nx, ny), scroll_y, target);
            }
        }
    }
}

fn handle_keymap_editor_pointer(
    ctx: &egui::Context,
    resp: &egui::Response,
    screen_rect: Rect,
    state: &mut ScreenViewState,
    profile: &mut KeymapProfile,
) {
    let pointer_pos = ctx.input(|i| i.pointer.interact_pos());
    let primary_pressed = resp.hovered() && ctx.input(|i| i.pointer.primary_pressed());
    let primary_down = ctx.input(|i| i.pointer.primary_down());

    if primary_pressed {
        if let Some(pos) = pointer_pos {
            if screen_rect.contains(pos) {
                // 1. Check delete 'x' badge on selected node first
                if let Some(sel) = state.selected_node_idx {
                    if let Some(n) = profile.nodes.get(sel) {
                        let node_p = Pos2::new(
                            screen_rect.min.x + n.x * screen_rect.width(),
                            screen_rect.min.y + n.y * screen_rect.height(),
                        );
                        let r_hit = node_visual_radius(n, screen_rect);
                        let del_p = node_p + Vec2::new(r_hit * 0.85, -r_hit * 0.85);
                        if pos.distance(del_p) <= 13.0 {
                            profile.nodes.remove(sel);
                            state.selected_node_idx = if profile.nodes.is_empty() {
                                None
                            } else {
                                Some(sel.min(profile.nodes.len() - 1))
                            };
                            state.dragging_node = false;
                            return;
                        }
                    }
                }

                // 2. Hit test existing nodes using full visual radius
                let mut closest: Option<(usize, f32)> = None;
                for (i, n) in profile.nodes.iter().enumerate() {
                    let np = Pos2::new(
                        screen_rect.min.x + n.x * screen_rect.width(),
                        screen_rect.min.y + n.y * screen_rect.height(),
                    );
                    let r_hit = node_visual_radius(n, screen_rect).max(26.0);
                    let d = np.distance(pos);
                    if d <= r_hit && closest.is_none_or(|(_, best)| d < best) {
                        closest = Some((i, d));
                    }
                }

                if let Some((idx, _)) = closest {
                    state.selected_node_idx = Some(idx);
                    state.capturing_key = KeyCaptureTarget::None;
                    state.dragging_node = true;
                } else {
                    // 3. Free-place a new control right where user clicked on empty space!
                    let nx = ((pos.x - screen_rect.min.x) / screen_rect.width()).clamp(0.03, 0.97);
                    let ny = ((pos.y - screen_rect.min.y) / screen_rect.height()).clamp(0.04, 0.96);
                    place_new_node_at(state, profile, nx, ny);
                    state.dragging_node = true;
                }
            }
        }
    }

    if state.dragging_node && primary_down {
        if let Some(pos) = pointer_pos {
            if let Some(sel) = state.selected_node_idx {
                if let Some(node) = profile.nodes.get_mut(sel) {
                    node.x = ((pos.x - screen_rect.min.x) / screen_rect.width()).clamp(0.03, 0.97);
                    node.y = ((pos.y - screen_rect.min.y) / screen_rect.height()).clamp(0.04, 0.96);
                }
            }
        }
    } else if !primary_down {
        state.dragging_node = false;
    }
}

fn node_visual_radius(node: &KeyMappingNode, screen_rect: Rect) -> f32 {
    match node.kind {
        NodeKind::WasdJoystick => (node.radius * screen_rect.height()).max(34.0),
        NodeKind::MouseLook => (node.radius * screen_rect.height() * 0.72).max(28.0),
        _ => 18.0,
    }
}

fn place_new_node_at(state: &mut ScreenViewState, profile: &mut KeymapProfile, nx: f32, ny: f32) {
    let idx = profile.nodes.len() + 1;
    let new_node = match state.place_tool {
        PlaceTool::Tap => {
            state.capturing_key = KeyCaptureTarget::SelectedNodeBind;
            KeyMappingNode {
                id: format!("tap_{idx}"),
                label: "Tap".into(),
                kind: NodeKind::TapKey,
                key_bind: "?".into(),
                x: nx,
                y: ny,
                radius: 0.04,
                sensitivity: 1.0,
                sensitivity_x: 1.0,
                sensitivity_y: 1.0,
                hold_while_pressed: false,
                macro_steps: vec![],
            }
        }
        PlaceTool::Wasd => {
            if let Some(pos) = profile.nodes.iter().position(|n| n.kind == NodeKind::WasdJoystick) {
                profile.nodes[pos].x = nx;
                profile.nodes[pos].y = ny;
                state.selected_node_idx = Some(pos);
                return;
            }
            KeyMappingNode {
                id: "wasd".into(),
                label: "Di chuyển".into(),
                kind: NodeKind::WasdJoystick,
                key_bind: "WASD".into(),
                x: nx,
                y: ny,
                radius: 0.11,
                sensitivity: 1.0,
                sensitivity_x: 1.0,
                sensitivity_y: 1.0,
                hold_while_pressed: true,
                macro_steps: vec![],
            }
        }
        PlaceTool::Aim => {
            if let Some(pos) = profile.nodes.iter().position(|n| n.kind == NodeKind::MouseLook) {
                profile.nodes[pos].x = nx;
                profile.nodes[pos].y = ny;
                state.selected_node_idx = Some(pos);
                return;
            }
            KeyMappingNode {
                id: "aim".into(),
                label: "Xoay Tâm".into(),
                kind: NodeKind::MouseLook,
                key_bind: "MOUSE".into(),
                x: nx,
                y: ny,
                radius: 0.18,
                sensitivity: 1.25,
                sensitivity_x: 1.25,
                sensitivity_y: 0.95,
                hold_while_pressed: true,
                macro_steps: vec![],
            }
        }
        PlaceTool::Fire => KeyMappingNode {
            id: format!("fire_{idx}"),
            label: "Bắn".into(),
            kind: NodeKind::FireClick,
            key_bind: "LMB".into(),
            x: nx,
            y: ny,
            radius: 0.05,
            sensitivity: 1.0,
            sensitivity_x: 1.0,
            sensitivity_y: 1.0,
            hold_while_pressed: true,
            macro_steps: vec![],
        },
        PlaceTool::Macro => {
            state.capturing_key = KeyCaptureTarget::SelectedNodeBind;
            KeyMappingNode {
                id: format!("macro_{idx}"),
                label: "Combo".into(),
                kind: NodeKind::MacroSequence,
                key_bind: "?".into(),
                x: nx,
                y: ny,
                radius: 0.04,
                sensitivity: 1.0,
                sensitivity_x: 1.0,
                sensitivity_y: 1.0,
                hold_while_pressed: false,
                macro_steps: vec![
                    MacroStep { x: nx, y: ny, delay_ms: 60 },
                    MacroStep { x: (nx + 0.08).min(0.95), y: ny, delay_ms: 60 },
                ],
            }
        }
    };
    profile.nodes.push(new_node);
    state.selected_node_idx = Some(profile.nodes.len() - 1);
}

fn draw_keymap_overlay(
    painter: &egui::Painter,
    screen_rect: Rect,
    profile: &KeymapProfile,
    input_engine: &InputEngine,
    state: &ScreenViewState,
    edit_nodes_active: bool,
) {
    let alpha = (state.overlay_opacity * 235.0) as u8;
    for (i, node) in profile.nodes.iter().enumerate() {
        let pos = Pos2::new(
            screen_rect.min.x + node.x * screen_rect.width(),
            screen_rect.min.y + node.y * screen_rect.height(),
        );
        let is_selected = state.selected_node_idx == Some(i) && edit_nodes_active;
        let is_waiting_key =
            is_selected && state.capturing_key == KeyCaptureTarget::SelectedNodeBind;
        let base_col = match node.kind {
            NodeKind::WasdJoystick => ACCENT_CYAN,
            NodeKind::MouseLook => ACCENT_VIOLET,
            NodeKind::FireClick => ACCENT_RED,
            NodeKind::MacroSequence => ACCENT_AMBER,
            NodeKind::TapKey => ACCENT_EMERALD,
        };
        let fill_col = Color32::from_rgba_unmultiplied(
            base_col.r(),
            base_col.g(),
            base_col.b(),
            (alpha as f32 * 0.24) as u8,
        );
        let stroke_col = if is_waiting_key {
            ACCENT_AMBER
        } else if is_selected {
            Color32::WHITE
        } else {
            Color32::from_rgba_unmultiplied(base_col.r(), base_col.g(), base_col.b(), alpha)
        };

        let r_hit = node_visual_radius(node, screen_rect);
        match node.kind {
            NodeKind::WasdJoystick => {
                painter.circle_filled(pos, r_hit, fill_col);
                painter.circle_stroke(pos, r_hit, Stroke::new(1.8_f32, stroke_col));
                let thumb = pos
                    + Vec2::new(
                        input_engine.joy_vec.0 * r_hit * 0.65,
                        input_engine.joy_vec.1 * r_hit * 0.65,
                    );
                painter.circle_filled(thumb, 10.0, stroke_col);
                painter.text(
                    pos - Vec2::new(0.0, r_hit + 4.0),
                    Align2::CENTER_BOTTOM,
                    "WASD",
                    FontId::proportional(10.5),
                    stroke_col,
                );
            }
            NodeKind::MouseLook => {
                let side = r_hit * 1.8;
                painter.rect_stroke(
                    Rect::from_center_size(pos, Vec2::splat(side)),
                    Rounding::same(6.0),
                    Stroke::new(1.6_f32, stroke_col),
                );
                painter.text(
                    pos,
                    Align2::CENTER_CENTER,
                    format!(
                        "{}\nX {:.2} | Y {:.2}",
                        profile.toggle_aim_key, node.sensitivity_x, node.sensitivity_y
                    ),
                    FontId::proportional(10.0),
                    stroke_col,
                );
            }
            _ => {
                painter.circle_filled(pos, r_hit, fill_col);
                painter.circle_stroke(pos, r_hit, Stroke::new(1.8_f32, stroke_col));
                let txt = if is_waiting_key {
                    "..."
                } else {
                    node.key_bind.as_str()
                };
                painter.text(
                    pos,
                    Align2::CENTER_CENTER,
                    txt,
                    FontId::proportional(11.0),
                    Color32::WHITE,
                );
                painter.text(
                    pos + Vec2::new(0.0, r_hit + 2.0),
                    Align2::CENTER_TOP,
                    &node.label,
                    FontId::proportional(9.5),
                    stroke_col,
                );
            }
        }

        // Corner delete button ('x') right on canvas when node is selected in Controls Editor
        if is_selected {
            let del_p = pos + Vec2::new(r_hit * 0.85, -r_hit * 0.85);
            painter.circle_filled(del_p, 8.5, ACCENT_RED);
            painter.text(
                del_p,
                Align2::CENTER_CENTER,
                "×",
                FontId::proportional(11.0),
                Color32::WHITE,
            );
        }
    }
}

fn rail_btn(ui: &mut egui::Ui, icon: &str, tooltip: &str, active: bool) -> bool {
    let btn = egui::Button::new(
        RichText::new(icon)
            .size(16.0)
            .color(if active { Color32::WHITE } else { TEXT_PRIMARY }),
    )
    .fill(if active {
        Color32::from_rgb(37, 99, 235)
    } else {
        Color32::TRANSPARENT
    })
    .stroke(Stroke::NONE)
    .rounding(Rounding::same(5.0))
    .min_size(Vec2::new(32.0, 32.0));
    let resp = ui.add(btn).on_hover_text(tooltip);
    ui.add_space(4.0);
    resp.clicked()
}

fn render_controls_drawer(
    ui: &mut egui::Ui,
    state: &mut ScreenViewState,
    profile: &mut KeymapProfile,
    action: &mut ScreenViewAction,
) {
    card_frame().show(ui, |ui| {
        ui.label(
            RichText::new("Bộ Công Cụ Map Phím Tự Do")
                .size(13.5)
                .strong()
                .color(ACCENT_CYAN),
        );
        ui.label(
            RichText::new("Chọn loại rồi click bất kỳ đâu trên màn hình để đặt.")
                .size(10.5)
                .color(TEXT_MUTED),
        );
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            for tool in [
                PlaceTool::Tap,
                PlaceTool::Wasd,
                PlaceTool::Aim,
                PlaceTool::Fire,
                PlaceTool::Macro,
            ] {
                if ui
                    .selectable_label(state.place_tool == tool, tool.label())
                    .clicked()
                {
                    state.place_tool = tool;
                }
            }
        });
    });

    ui.add_space(6.0);

    // Independent X / Y Mouse Sensitivity (BlueStacks style)
    if let Some(aim_node) = profile
        .nodes
        .iter_mut()
        .find(|n| n.kind == NodeKind::MouseLook)
    {
        card_frame().show(ui, |ui| {
            ui.label(
                RichText::new("Độ Nhạy Chuột X / Y (FPS)")
                    .size(13.0)
                    .strong()
                    .color(ACCENT_VIOLET),
            );
            ui.add(
                egui::Slider::new(&mut aim_node.sensitivity_x, 0.15..=5.0)
                    .text("Độ nhạy X (Ngang)"),
            );
            ui.add(
                egui::Slider::new(&mut aim_node.sensitivity_y, 0.15..=5.0).text("Độ nhạy Y (Dọc)"),
            );
        });
        ui.add_space(6.0);
    }

    // Selected Node Inspector
    card_frame().show(ui, |ui| {
        ui.label(
            RichText::new("Thuộc Tính Nút Đang Chọn")
                .size(13.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        if let Some(sel) = state.selected_node_idx {
            if sel < profile.nodes.len() {
                let mut delete_me = false;
                {
                    let node = &mut profile.nodes[sel];
                    ui.horizontal(|ui| {
                        badge(ui, node.kind.badge(), ACCENT_CYAN);
                        ui.label(RichText::new(node.kind.label()).size(11.0).color(TEXT_MUTED));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Tên:");
                        ui.text_edit_singleline(&mut node.label);
                    });
                    if node.kind != NodeKind::WasdJoystick && node.kind != NodeKind::MouseLook {
                        ui.horizontal(|ui| {
                            ui.label("Phím:");
                            ui.text_edit_singleline(&mut node.key_bind);
                            let cap_txt =
                                if state.capturing_key == KeyCaptureTarget::SelectedNodeBind {
                                    "Nhấn phím..."
                                } else {
                                    "Gán phím"
                                };
                            if ui.button(cap_txt).clicked() {
                                state.capturing_key = KeyCaptureTarget::SelectedNodeBind;
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::splat(3.0);
                            for q in QUICK_KEY_PRESETS.iter().take(12) {
                                if ui.small_button(*q).clicked() {
                                    node.key_bind = (*q).to_string();
                                }
                            }
                        });
                    }
                    ui.add(egui::Slider::new(&mut node.x, 0.02..=0.98).text("X"));
                    ui.add(egui::Slider::new(&mut node.y, 0.02..=0.98).text("Y"));
                    if node.kind == NodeKind::WasdJoystick || node.kind == NodeKind::MouseLook {
                        ui.add(egui::Slider::new(&mut node.radius, 0.05..=0.35).text("Vùng"));
                    }
                    if node.kind == NodeKind::TapKey || node.kind == NodeKind::FireClick {
                        ui.checkbox(&mut node.hold_while_pressed, "Giữ chạm liên tục khi đè");
                    }
                    if ui.button(RichText::new("Xóa nút này").color(ACCENT_RED)).clicked() {
                        delete_me = true;
                    }
                }
                if delete_me {
                    profile.nodes.remove(sel);
                    state.selected_node_idx = if profile.nodes.is_empty() {
                        None
                    } else {
                        Some(sel.min(profile.nodes.len() - 1))
                    };
                }
            }
        }
    });

    ui.add_space(6.0);

    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            if ui.button("Lưu Profile").clicked() {
                match save_profile_to_disk(profile) {
                    Ok(p) => state.save_status = format!("Đã lưu {}", p.display()),
                    Err(e) => state.save_status = e,
                }
            }
            if ui.button("Khôi phục mặc định").clicked() {
                *action = ScreenViewAction::ResetPreset;
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut state.new_profile_name);
            if ui.button("+ Profile").clicked() && !state.new_profile_name.trim().is_empty() {
                *action = ScreenViewAction::CreateProfile(state.new_profile_name.trim().to_string());
                state.new_profile_name.clear();
            }
        });
        if !state.save_status.is_empty() {
            ui.label(RichText::new(&state.save_status).size(10.5).color(ACCENT_EMERALD));
        }
    });
}

fn render_settings_drawer(
    ui: &mut egui::Ui,
    state: &mut ScreenViewState,
    profile: &mut KeymapProfile,
    perf: &mut PerformanceSettings,
    action: &mut ScreenViewAction,
) {
    card_frame().show(ui, |ui| {
        ui.label(
            RichText::new("Hiệu Năng & FPS (BlueStacks Settings)")
                .size(13.5)
                .strong()
                .color(ACCENT_CYAN),
        );
        ui.add_space(6.0);

        ui.label("Tốc độ khung hình iOS (WDA Target FPS):");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            for fps in [15u32, 30, 60] {
                if ui
                    .selectable_label(perf.target_fps == fps, format!("{fps} FPS"))
                    .clicked()
                {
                    perf.target_fps = fps;
                }
            }
        });

        ui.add(
            egui::Slider::new(&mut perf.mjpeg_scale_pct, 30..=100).text("Scale ảnh %"),
        );
        ui.add(
            egui::Slider::new(&mut perf.mjpeg_quality, 15..=85).text("Chất lượng JPEG %"),
        );
        ui.checkbox(&mut perf.show_fps_overlay, "Hiện bộ đếm FPS khi chơi");

        ui.add_space(4.0);
        if ui
            .button(
                RichText::new("Áp dụng lên iPhone (WDA)")
                    .strong()
                    .color(ACCENT_EMERALD),
            )
            .clicked()
        {
            *action = ScreenViewAction::ApplyPerformanceSettings;
        }
    });

    ui.add_space(6.0);

    card_frame().show(ui, |ui| {
        ui.label(
            RichText::new("Phím Khóa Chuột & Lớp Phủ")
                .size(13.0)
                .strong()
                .color(ACCENT_VIOLET),
        );
        ui.horizontal(|ui| {
            ui.label("Phím khóa chuột:");
            ui.text_edit_singleline(&mut profile.toggle_aim_key);
            let txt = if state.capturing_key == KeyCaptureTarget::ToggleAimKey {
                "Bấm phím..."
            } else {
                "Đổi"
            };
            if ui.button(txt).clicked() {
                state.capturing_key = KeyCaptureTarget::ToggleAimKey;
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(3.0);
            for k in ["F1", "~", "ALT", "TAB", "CTRL", "CAPSLOCK"] {
                if ui.small_button(k).clicked() {
                    profile.toggle_aim_key = k.to_string();
                }
            }
        });
        ui.add_space(4.0);
        ui.checkbox(&mut state.show_grid, "Lưới căn chỉnh");
        ui.add(egui::Slider::new(&mut state.overlay_opacity, 0.15..=1.0).text("Độ mờ phím ảo"));
    });
}

fn render_telemetry_drawer(ui: &mut egui::Ui, input_engine: &mut InputEngine) {
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Nhật Ký Tín Hiệu WDA")
                    .size(13.5)
                    .strong()
                    .color(ACCENT_EMERALD),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Xóa").clicked() {
                    input_engine.telemetry.clear();
                    *input_engine.last_wda_error.lock().unwrap() = None;
                }
            });
        });
        if let Some(err) = input_engine.last_wda_error.lock().unwrap().as_ref() {
            ui.label(RichText::new(format!("Lỗi WDA gần nhất: {err}")).size(10.5).color(ACCENT_RED));
        }
        for ev in input_engine.telemetry.iter().take(20) {
            egui::Frame::none()
                .fill(BG_CARD_ALT)
                .rounding(Rounding::same(4.0))
                .inner_margin(egui::Margin::symmetric(6.0, 3.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("[{}] {}", ev.timestamp, ev.action))
                                .size(10.5)
                                .color(TEXT_PRIMARY),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{} · {}", ev.coords, ev.backend))
                                    .size(10.0)
                                    .color(ACCENT_CYAN),
                            );
                        });
                    });
                });
        }
    });
}
