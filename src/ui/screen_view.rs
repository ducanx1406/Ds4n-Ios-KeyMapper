// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.

use crate::input_engine::{egui_key_to_name, save_profile_to_disk, InputEngine, QUICK_KEY_PRESETS};
use crate::models::{
    ConnectionMode, KeyMappingNode, KeymapProfile, MacroStep, NodeKind, PerformanceSettings,
    ScreenOrientation,
};
use crate::theme::{
    badge, card_frame, ACCENT_AMBER, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_RED, ACCENT_VIOLET,
    BG_CARD_ALT, BG_SURFACE, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::wda_client::{render_simulation_canvas, MjpegStreamHandle};
use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, RichText, Rounding, Sense, Stroke, TextureHandle,
    Vec2,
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

pub struct ScreenViewState {
    pub drawer: RightDrawer,
    pub show_overlay: bool,
    pub overlay_opacity: f32,
    pub show_grid: bool,
    pub selected_node_idx: Option<usize>,
    pub capturing_key: KeyCaptureTarget,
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
            capturing_key: KeyCaptureTarget::None,
            new_profile_name: String::new(),
            save_status: String::new(),
            stream_texture: None,
            last_uploaded_frame_count: 0,
            stream_fps: 0.0,
            stream_dims: (0, 0),
        }
    }
}

pub enum ScreenViewAction {
    None,
    BackToSetupGate,
    SelectProfile(usize),
    CreateProfile(String),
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
    let profile_names: Vec<String> = profiles.iter().map(|p| p.name.clone()).collect();
    let profile = &mut profiles[active_profile_idx];

    // Interactive key-capture handler (when user clicks "Nhấn phím bất kỳ...")
    if state.capturing_key != KeyCaptureTarget::None {
        let mut captured: Option<String> = None;
        ctx.input(|i| {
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
        });
        if let Some(key_name) = captured {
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

    // Sync GPU texture ONLY when new MJPEG frame arrives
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
            profile.orientation = if fw > fh {
                ScreenOrientation::Landscape
            } else {
                ScreenOrientation::Portrait
            };
        }
    }

    // 1. SLIM BLUESTACKS-STYLE TOP CONTROL BAR
    egui::Frame::none()
        .fill(BG_SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .rounding(Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                badge(ui, mode.short_badge(), ACCENT_EMERALD);

                egui::ComboBox::from_id_salt("profile_selector")
                    .selected_text(&profile.name)
                    .show_ui(ui, |ui| {
                        for (idx, pname) in profile_names.iter().enumerate() {
                            if ui
                                .selectable_label(idx == active_profile_idx, pname)
                                .clicked()
                            {
                                action = ScreenViewAction::SelectProfile(idx);
                            }
                        }
                    });

                if ui.small_button("Lưu").clicked() {
                    match save_profile_to_disk(profile) {
                        Ok(p) => state.save_status = format!("Đã lưu {}", p.display()),
                        Err(e) => state.save_status = e,
                    }
                }

                ui.separator();

                // Cursor Lock Status Pill (BlueStacks F1 style)
                let lock_txt = if input_engine.cursor_locked {
                    format!("🎯 ĐANG KHÓA CHUỘT FPS [{}] (Nhấn để mở chuột)", profile.toggle_aim_key)
                } else {
                    format!("👆 CHUỘT NGÓN TAY (Kéo/Chạm) • [{}] Ẩn chuột FPS", profile.toggle_aim_key)
                };
                let lock_btn = egui::Button::new(
                    RichText::new(lock_txt)
                        .size(12.0)
                        .strong()
                        .color(if input_engine.cursor_locked {
                            Color32::BLACK
                        } else {
                            ACCENT_CYAN
                        }),
                )
                .fill(if input_engine.cursor_locked {
                    ACCENT_EMERALD
                } else {
                    BG_CARD_ALT
                });
                if ui.add(lock_btn).clicked() {
                    let next = !input_engine.cursor_locked;
                    if next {
                        state.drawer = RightDrawer::None;
                    }
                    input_engine.set_cursor_locked(next, mode, profile, win_center);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Setup").clicked() {
                        input_engine.set_cursor_locked(false, mode, profile, win_center);
                        action = ScreenViewAction::BackToSetupGate;
                    }
                    if perf.show_fps_overlay {
                        let fps_txt = if mode == ConnectionMode::UsbWda && state.stream_fps > 0.1 {
                            format!("⚡ {:.0} FPS (iOS {:.0})", ui_fps, state.stream_fps)
                        } else {
                            format!("⚡ {:.0} FPS", ui_fps)
                        };
                        badge(ui, &fps_txt, ACCENT_EMERALD);
                    }
                });
            });
        });

    ui.add_space(6.0);

    // 2. MAIN WORKSPACE: LEFT/CENTER = MAX VIEWPORT, OPTIONAL DRAWER, RIGHTMOST = 46PX BLUESTACKS RAIL
    let avail = ui.available_size();
    let rail_w = 46.0_f32;
    let drawer_w = if state.drawer != RightDrawer::None {
        320.0_f32.min(avail.x * 0.34)
    } else {
        0.0
    };
    let viewport_w = (avail.x - rail_w - drawer_w - 16.0).max(320.0);

    ui.horizontal_top(|ui| {
        // VIEWPORT CONTAINER
        ui.allocate_ui(Vec2::new(viewport_w, avail.y), |ui| {
            let vp_rect = ui.available_rect_before_wrap();
            let aspect = match &stream_stats {
                Some((fw, fh, _, count, _)) if *count > 0 && *fw > 0 && *fh > 0 => {
                    *fw as f32 / *fh as f32
                }
                _ => match profile.orientation {
                    ScreenOrientation::Landscape => 19.5 / 9.0,
                    ScreenOrientation::Portrait => 9.0 / 19.5,
                },
            };
            let max_h = (vp_rect.height() - 16.0).max(200.0);
            let mut view_w = (vp_rect.width() - 16.0).max(200.0);
            let mut view_h = view_w / aspect;
            if view_h > max_h {
                view_h = max_h;
                view_w = view_h * aspect;
            }

            let screen_rect = Rect::from_center_size(vp_rect.center(), Vec2::new(view_w, view_h));
            let bezel_rect = screen_rect.expand(6.0);
            let resp = ui.allocate_rect(bezel_rect, Sense::click_and_drag());
            let painter = ui.painter_at(bezel_rect);

            painter.rect_filled(bezel_rect, 16.0, Color32::from_rgb(7, 9, 14));
            painter.rect_stroke(bezel_rect, 16.0, Stroke::new(1.5_f32, BORDER_SUBTLE));

            // Render Live iOS MJPEG Frame OR Sandbox Game Canvas
            let has_live_frame = matches!(stream_stats, Some((_, _, _, count, _)) if count > 0);
            if mode == ConnectionMode::UsbWda && has_live_frame {
                if let Some(ref tex) = state.stream_texture {
                    painter.image(
                        tex.id(),
                        screen_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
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

            // Alignment grid (only in Controls Edit Drawer if toggled)
            if state.show_grid {
                let gcol = Color32::from_rgba_unmultiplied(255, 255, 255, 24);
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

            // INTERACTION ON VIEWPORT:
            // Case A: Controls Drawer is open -> Drag & drop keymap nodes
            // Case B: Controls Drawer is closed AND cursor is visible -> Mouse acts as finger (tap/swipe/scroll)!
            let edit_nodes_active = state.drawer == RightDrawer::Controls;
            if edit_nodes_active {
                if let Some(pointer_pos) = resp.interact_pointer_pos() {
                    if resp.clicked() || resp.drag_started() {
                        let mut closest: Option<(usize, f32)> = None;
                        for (i, n) in profile.nodes.iter().enumerate() {
                            let np = Pos2::new(
                                screen_rect.min.x + n.x * screen_rect.width(),
                                screen_rect.min.y + n.y * screen_rect.height(),
                            );
                            let d = np.distance(pointer_pos);
                            if d <= 42.0 && closest.is_none_or(|(_, best)| d < best) {
                                closest = Some((i, d));
                            }
                        }
                        if let Some((idx, _)) = closest {
                            state.selected_node_idx = Some(idx);
                        }
                    }

                    if resp.dragged() {
                        if let Some(sel) = state.selected_node_idx {
                            if let Some(node) = profile.nodes.get_mut(sel) {
                                node.x = ((pointer_pos.x - screen_rect.min.x)
                                    / screen_rect.width())
                                .clamp(0.03, 0.97);
                                node.y = ((pointer_pos.y - screen_rect.min.y)
                                    / screen_rect.height())
                                .clamp(0.04, 0.96);
                            }
                        }
                    }
                }
            } else if !input_engine.cursor_locked {
                // MOUSE-AS-FINGER DIRECT TOUCH & SWIPE!
                if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                    if screen_rect.contains(pos) {
                        let nx = ((pos.x - screen_rect.min.x) / screen_rect.width()).clamp(0.01, 0.99);
                        let ny = ((pos.y - screen_rect.min.y) / screen_rect.height()).clamp(0.01, 0.99);

                        if resp.drag_started() || ctx.input(|i| i.pointer.primary_pressed()) {
                            input_engine.finger_down(now_sec, nx, ny, profile, mode, wda_port);
                        } else if resp.dragged() || ctx.input(|i| i.pointer.primary_down()) {
                            input_engine.finger_move(nx, ny, profile, mode);
                        }

                        let scroll_y = ctx.input(|i| i.raw_scroll_delta.y);
                        if scroll_y.abs() > 2.0 {
                            input_engine.finger_scroll_swipe(
                                now_sec,
                                (nx, ny),
                                scroll_y,
                                profile,
                                mode,
                                wda_port,
                            );
                        }
                    }
                }
                if resp.drag_stopped() || ctx.input(|i| i.pointer.primary_released()) {
                    input_engine.finger_up(mode);
                }
            }

            // Render Keymap Overlay Nodes (if show_overlay or editing)
            if state.show_overlay || edit_nodes_active {
                let alpha = (state.overlay_opacity * 235.0) as u8;
                for (i, node) in profile.nodes.iter().enumerate() {
                    let pos = Pos2::new(
                        screen_rect.min.x + node.x * screen_rect.width(),
                        screen_rect.min.y + node.y * screen_rect.height(),
                    );
                    let is_selected = state.selected_node_idx == Some(i) && edit_nodes_active;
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
                        (alpha as f32 * 0.22) as u8,
                    );
                    let stroke_col = if is_selected {
                        Color32::WHITE
                    } else {
                        Color32::from_rgba_unmultiplied(
                            base_col.r(),
                            base_col.g(),
                            base_col.b(),
                            alpha,
                        )
                    };

                    match node.kind {
                        NodeKind::WasdJoystick => {
                            let r_px = (node.radius * screen_rect.height()).max(34.0);
                            painter.circle_filled(pos, r_px, fill_col);
                            painter.circle_stroke(pos, r_px, Stroke::new(1.8_f32, stroke_col));
                            let thumb = pos
                                + Vec2::new(
                                    input_engine.joy_vec.0 * r_px * 0.65,
                                    input_engine.joy_vec.1 * r_px * 0.65,
                                );
                            painter.circle_filled(thumb, 11.0, stroke_col);
                            painter.text(
                                pos - Vec2::new(0.0, r_px + 5.0),
                                Align2::CENTER_BOTTOM,
                                "WASD",
                                FontId::proportional(11.0),
                                stroke_col,
                            );
                        }
                        NodeKind::MouseLook => {
                            let r_px = (node.radius * screen_rect.height()).max(30.0);
                            painter.rect_stroke(
                                Rect::from_center_size(pos, Vec2::splat(r_px * 1.3)),
                                Rounding::same(8.0),
                                Stroke::new(1.5_f32, stroke_col),
                            );
                            painter.text(
                                pos,
                                Align2::CENTER_CENTER,
                                format!("X {:.2} / Y {:.2}", node.sensitivity_x, node.sensitivity_y),
                                FontId::proportional(10.5),
                                stroke_col,
                            );
                        }
                        _ => {
                            let r_px = 18.0;
                            painter.circle_filled(pos, r_px, fill_col);
                            painter.circle_stroke(pos, r_px, Stroke::new(1.8_f32, stroke_col));
                            painter.text(
                                pos,
                                Align2::CENTER_CENTER,
                                &node.key_bind,
                                FontId::proportional(11.5),
                                Color32::WHITE,
                            );
                            painter.text(
                                pos + Vec2::new(0.0, r_px + 3.0),
                                Align2::CENTER_TOP,
                                &node.label,
                                FontId::proportional(10.0),
                                stroke_col,
                            );
                        }
                    }
                }
            }

            // BlueStacks-style bottom-left live FPS pill inside viewport
            if perf.show_fps_overlay {
                let fps_badge_rect = Rect::from_min_size(
                    Pos2::new(screen_rect.min.x + 10.0, screen_rect.max.y - 28.0),
                    Vec2::new(138.0, 20.0),
                );
                painter.rect_filled(
                    fps_badge_rect,
                    5.0,
                    Color32::from_rgba_unmultiplied(8, 12, 20, 205),
                );
                let fps_line = if mode == ConnectionMode::UsbWda && state.stream_fps > 0.1 {
                    format!("FPS: {:.0}  |  iOS: {:.0}", ui_fps, state.stream_fps)
                } else {
                    format!("FPS: {:.0}", ui_fps)
                };
                painter.text(
                    fps_badge_rect.center(),
                    Align2::CENTER_CENTER,
                    fps_line,
                    FontId::proportional(11.5),
                    ACCENT_EMERALD,
                );
            }
        });

        // COLLAPSIBLE INSPECTOR / SETTINGS DRAWER (only visible when toggled!)
        if state.drawer != RightDrawer::None {
            ui.allocate_ui(Vec2::new(drawer_w, avail.y), |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match state.drawer {
                    RightDrawer::Controls => {
                        render_controls_drawer(ctx, ui, state, profile, &mut action);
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
        }

        // SLIM BLUESTACKS RIGHT ACTION RAIL (46px)
        ui.allocate_ui(Vec2::new(rail_w, avail.y), |ui| {
            egui::Frame::none()
                .fill(BG_SURFACE)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .rounding(Rounding::same(8.0))
                .inner_margin(egui::Margin::symmetric(5.0, 8.0))
                .show(ui, |ui| {
                    ui.set_min_height((avail.y - 16.0).max(200.0));
                    ui.vertical_centered(|ui| {
                        let lock_active = input_engine.cursor_locked;
                        if rail_btn(
                            ui,
                            "🎯",
                            &format!("Ẩn/Khóa chuột FPS ({})", profile.toggle_aim_key),
                            lock_active,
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
                            "Chỉnh phím & Độ nhạy X/Y (BlueStacks Controls)",
                            state.drawer == RightDrawer::Controls,
                        ) {
                            state.drawer = if state.drawer == RightDrawer::Controls {
                                RightDrawer::None
                            } else {
                                input_engine.set_cursor_locked(false, mode, profile, win_center);
                                RightDrawer::Controls
                            };
                        }
                        if rail_btn(ui, "👁", "Hiện / Ẩn lớp phủ phím", state.show_overlay) {
                            state.show_overlay = !state.show_overlay;
                        }
                        if rail_btn(ui, "⟳", "Xoay Ngang / Dọc", false) {
                            profile.orientation = match profile.orientation {
                                ScreenOrientation::Landscape => ScreenOrientation::Portrait,
                                ScreenOrientation::Portrait => ScreenOrientation::Landscape,
                            };
                        }
                        if rail_btn(ui, "⌂", "Nút Home iPhone", false) {
                            input_engine.press_home(mode, wda_port);
                        }
                        if rail_btn(ui, "📷", "Chụp màn hình PNG", false) {
                            action = ScreenViewAction::TakeScreenshot;
                        }
                        if rail_btn(
                            ui,
                            "📊",
                            "Nhật ký tín hiệu chạm",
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
                            "Cài đặt FPS, Chất lượng & Phím tắt",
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

fn rail_btn(ui: &mut egui::Ui, icon: &str, tooltip: &str, active: bool) -> bool {
    let btn = egui::Button::new(
        RichText::new(icon)
            .size(16.0)
            .color(if active { Color32::BLACK } else { TEXT_PRIMARY }),
    )
    .fill(if active { ACCENT_CYAN } else { BG_CARD_ALT })
    .min_size(Vec2::new(34.0, 34.0));
    let resp = ui.add(btn).on_hover_text(tooltip);
    ui.add_space(4.0);
    resp.clicked()
}

fn render_controls_drawer(
    _ctx: &egui::Context,
    ui: &mut egui::Ui,
    state: &mut ScreenViewState,
    profile: &mut KeymapProfile,
    action: &mut ScreenViewAction,
) {
    card_frame().show(ui, |ui| {
        ui.label(
            RichText::new("Chỉnh Phím & Độ Nhạy X/Y")
                .size(14.5)
                .strong()
                .color(ACCENT_CYAN),
        );
        ui.label(
            RichText::new("Kéo thả các nút trực tiếp trên màn hình iPhone.")
                .size(11.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            if ui.small_button("+ Tap").clicked() {
                profile.nodes.push(KeyMappingNode {
                    id: format!("key_{}", profile.nodes.len() + 1),
                    label: "Phím".into(),
                    kind: NodeKind::TapKey,
                    key_bind: "T".into(),
                    x: 0.5,
                    y: 0.5,
                    radius: 0.04,
                    sensitivity: 1.0,
                    sensitivity_x: 1.0,
                    sensitivity_y: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![],
                });
                state.selected_node_idx = Some(profile.nodes.len() - 1);
            }
            if ui.small_button("+ Aim X/Y").clicked() {
                profile.nodes.push(KeyMappingNode {
                    id: format!("aim_{}", profile.nodes.len() + 1),
                    label: "Xoay Tâm".into(),
                    kind: NodeKind::MouseLook,
                    key_bind: "MOUSE".into(),
                    x: 0.68,
                    y: 0.45,
                    radius: 0.18,
                    sensitivity: 1.3,
                    sensitivity_x: 1.4,
                    sensitivity_y: 1.0,
                    hold_while_pressed: true,
                    macro_steps: vec![],
                });
                state.selected_node_idx = Some(profile.nodes.len() - 1);
            }
            if ui.small_button("+ Bắn LMB").clicked() {
                profile.nodes.push(KeyMappingNode {
                    id: format!("fire_{}", profile.nodes.len() + 1),
                    label: "Bắn".into(),
                    kind: NodeKind::FireClick,
                    key_bind: "LMB".into(),
                    x: 0.85,
                    y: 0.72,
                    radius: 0.05,
                    sensitivity: 1.0,
                    sensitivity_x: 1.0,
                    sensitivity_y: 1.0,
                    hold_while_pressed: true,
                    macro_steps: vec![],
                });
                state.selected_node_idx = Some(profile.nodes.len() - 1);
            }
            if ui.small_button("+ Macro").clicked() {
                profile.nodes.push(KeyMappingNode {
                    id: format!("macro_{}", profile.nodes.len() + 1),
                    label: "Combo".into(),
                    kind: NodeKind::MacroSequence,
                    key_bind: "2".into(),
                    x: 0.72,
                    y: 0.60,
                    radius: 0.04,
                    sensitivity: 1.0,
                    sensitivity_x: 1.0,
                    sensitivity_y: 1.0,
                    hold_while_pressed: false,
                    macro_steps: vec![
                        MacroStep { x: 0.76, y: 0.80, delay_ms: 80 },
                        MacroStep { x: 0.86, y: 0.70, delay_ms: 80 },
                    ],
                });
                state.selected_node_idx = Some(profile.nodes.len() - 1);
            }
        });
    });

    ui.add_space(6.0);

    // Quick X/Y Sensitivity Card (always easy to reach like BlueStacks!)
    if let Some(aim_node) = profile
        .nodes
        .iter_mut()
        .find(|n| n.kind == NodeKind::MouseLook)
    {
        card_frame().show(ui, |ui| {
            ui.label(
                RichText::new("Độ Nhạy Chuột X / Y (FPS)")
                    .size(13.5)
                    .strong()
                    .color(ACCENT_VIOLET),
            );
            ui.add(egui::Slider::new(&mut aim_node.sensitivity_x, 0.15..=5.0).text("Độ nhạy X (Ngang)"));
            ui.add(egui::Slider::new(&mut aim_node.sensitivity_y, 0.15..=5.0).text("Độ nhạy Y (Dọc)"));
        });
        ui.add_space(6.0);
    }

    // Selected Node Inspector
    card_frame().show(ui, |ui| {
        ui.label(
            RichText::new("Nút Đang Chọn")
                .size(13.5)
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
                        ui.label(RichText::new(node.kind.label()).size(11.5).color(TEXT_MUTED));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Tên:");
                        ui.text_edit_singleline(&mut node.label);
                    });
                    if node.kind != NodeKind::WasdJoystick && node.kind != NodeKind::MouseLook {
                        ui.horizontal(|ui| {
                            ui.label("Phím:");
                            ui.text_edit_singleline(&mut node.key_bind);
                            let cap_txt = if state.capturing_key == KeyCaptureTarget::SelectedNodeBind {
                                "Đang chờ phím..."
                            } else {
                                "Bấm phím"
                            };
                            if ui.button(cap_txt).clicked() {
                                state.capturing_key = KeyCaptureTarget::SelectedNodeBind;
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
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
                        ui.checkbox(&mut node.hold_while_pressed, "Giữ chạm khi đè");
                    }
                    if ui.button(RichText::new("Xóa nút").color(ACCENT_RED)).clicked() {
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
            ui.text_edit_singleline(&mut state.new_profile_name);
            if ui.button("+ Profile").clicked() && !state.new_profile_name.trim().is_empty() {
                *action = ScreenViewAction::CreateProfile(state.new_profile_name.trim().to_string());
                state.new_profile_name.clear();
            }
        });
        if !state.save_status.is_empty() {
            ui.label(RichText::new(&state.save_status).size(11.0).color(ACCENT_EMERALD));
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
            RichText::new("Cài Đặt Hiệu Năng & FPS (BlueStacks Style)")
                .size(14.5)
                .strong()
                .color(ACCENT_CYAN),
        );
        ui.add_space(6.0);

        ui.label("Tốc độ khung hình iOS (WDA Target FPS):");
        ui.horizontal(|ui| {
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
            egui::Slider::new(&mut perf.mjpeg_scale_pct, 30..=100)
                .text("Độ phân giải Scale %"),
        );
        ui.label(
            RichText::new("Mẹo: 50%–65% giúp xuất màn iPhone mượt 30–60 FPS nhất.")
                .size(11.0)
                .color(TEXT_MUTED),
        );
        ui.add(
            egui::Slider::new(&mut perf.mjpeg_quality, 15..=85)
                .text("Chất lượng JPEG %"),
        );
        ui.checkbox(&mut perf.show_fps_overlay, "Hiện bộ đếm FPS khi chơi game");

        ui.add_space(6.0);
        if ui
            .button(
                RichText::new("Áp dụng ngay vào iPhone (WDA)")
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
            RichText::new("Phím Ẩn/Hiện Chuột & Hiển Thị")
                .size(13.5)
                .strong()
                .color(ACCENT_VIOLET),
        );
        ui.horizontal(|ui| {
            ui.label("Phím tắt khóa/ẩn chuột:");
            ui.text_edit_singleline(&mut profile.toggle_aim_key);
            let txt = if state.capturing_key == KeyCaptureTarget::ToggleAimKey {
                "Bấm phím..."
            } else {
                "Đổi phím"
            };
            if ui.button(txt).clicked() {
                state.capturing_key = KeyCaptureTarget::ToggleAimKey;
            }
        });
        ui.horizontal_wrapped(|ui| {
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
                RichText::new("Nhật Ký Chạm")
                    .size(14.0)
                    .strong()
                    .color(ACCENT_EMERALD),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Xóa").clicked() {
                    input_engine.telemetry.clear();
                }
            });
        });
        for ev in input_engine.telemetry.iter().take(18) {
            egui::Frame::none()
                .fill(BG_CARD_ALT)
                .rounding(Rounding::same(5.0))
                .inner_margin(egui::Margin::symmetric(7.0, 3.0))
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
