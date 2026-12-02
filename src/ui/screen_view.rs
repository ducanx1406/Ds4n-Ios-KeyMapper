// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.

use crate::input_engine::{save_profile_to_disk, InputEngine};
use crate::models::{
    ConnectionMode, KeyMappingNode, KeymapProfile, MacroStep, NodeKind, ScreenOrientation,
};
use crate::theme::{
    badge, card_frame, ACCENT_AMBER, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_RED, ACCENT_VIOLET,
    BG_CARD_ALT, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::wda_client::{render_simulation_canvas, MjpegStreamHandle};
use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, RichText, Rounding, Sense, Stroke, TextureHandle,
    Vec2,
};

pub struct ScreenViewState {
    pub edit_mode: bool,
    pub overlay_opacity: f32,
    pub show_grid: bool,
    pub selected_node_idx: Option<usize>,
    pub new_profile_name: String,
    pub save_status: String,
    pub stream_texture: Option<TextureHandle>,
    pub last_uploaded_frame_count: u64,
}

impl Default for ScreenViewState {
    fn default() -> Self {
        Self {
            edit_mode: true,
            overlay_opacity: 0.85,
            show_grid: true,
            selected_node_idx: Some(0),
            new_profile_name: String::new(),
            save_status: String::new(),
            stream_texture: None,
            last_uploaded_frame_count: 0,
        }
    }
}

pub enum ScreenViewAction {
    None,
    BackToSetupGate,
    SelectProfile(usize),
    CreateProfile(String),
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
    now_sec: f64,
    win_center: (i32, i32),
) -> ScreenViewAction {
    let mut action = ScreenViewAction::None;
    let profile_names: Vec<String> = profiles.iter().map(|p| p.name.clone()).collect();
    let profile = &mut profiles[active_profile_idx];

    // 1. TOP TOOLBAR
    card_frame().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            badge(ui, mode.short_badge(), ACCENT_EMERALD);

            ui.label(RichText::new("Profile:").color(TEXT_MUTED));
            let current_name = profile.name.clone();
            egui::ComboBox::from_id_salt("profile_selector")
                .selected_text(current_name)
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

            if ui.button("Lưu Profile").clicked() {
                match save_profile_to_disk(profile) {
                    Ok(path) => {
                        state.save_status = format!("Đã lưu: {}", path.display());
                    }
                    Err(e) => {
                        state.save_status = e;
                    }
                }
            }

            ui.separator();

            // Edit Mode vs Play Mode toggle
            let mode_btn = if state.edit_mode {
                egui::Button::new(
                    RichText::new("Chế độ: Kéo Thả Nút (EDIT)").color(Color32::BLACK).strong(),
                )
                .fill(ACCENT_AMBER)
            } else {
                egui::Button::new(
                    RichText::new("Chế độ: Chơi Game (PLAY)").color(Color32::BLACK).strong(),
                )
                .fill(ACCENT_EMERALD)
            };
            if ui.add(mode_btn).clicked() {
                state.edit_mode = !state.edit_mode;
                if state.edit_mode {
                    input_engine.set_play_mode(false, mode, profile, win_center);
                }
            }

            // Play hook status pill
            let play_txt = if input_engine.active_play_mode {
                format!("MAP PHÍM ĐANG BẬT ({} để tắt)", profile.toggle_aim_key)
            } else {
                format!("Nhấn [{}] để bật Map Phím & Khóa Chuột", profile.toggle_aim_key)
            };
            let play_col = if input_engine.active_play_mode {
                ACCENT_EMERALD
            } else {
                ACCENT_CYAN
            };
            if ui
                .button(RichText::new(play_txt).color(play_col).strong())
                .clicked()
            {
                state.edit_mode = false;
                let next_state = !input_engine.active_play_mode;
                input_engine.set_play_mode(next_state, mode, profile, win_center);
            }

            ui.separator();

            let orient_label = match profile.orientation {
                ScreenOrientation::Landscape => "Màn Ngang (16:9)",
                ScreenOrientation::Portrait => "Màn Dọc (9:19.5)",
            };
            if ui.button(orient_label).clicked() {
                profile.orientation = match profile.orientation {
                    ScreenOrientation::Landscape => ScreenOrientation::Portrait,
                    ScreenOrientation::Portrait => ScreenOrientation::Landscape,
                };
            }

            ui.checkbox(&mut state.show_grid, "Lưới căn chỉnh");
            ui.label(RichText::new("Độ mờ nút:").size(12.0).color(TEXT_MUTED));
            ui.add(egui::Slider::new(&mut state.overlay_opacity, 0.2..=1.0).show_value(false));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Quay lại Setup Gate").clicked() {
                    input_engine.active_play_mode = false;
                    input_engine.cursor_locked = false;
                    input_engine.release_active_holds(mode, profile);
                    action = ScreenViewAction::BackToSetupGate;
                }
            });
        });
    });

    ui.add_space(8.0);

    // 2. MAIN WORKSPACE: LEFT = LIVE VIEWPORT + KEYMAP OVERLAY, RIGHT = NODE INSPECTOR & LOG
    let avail = ui.available_size();
    let inspector_w = (avail.x * 0.30).clamp(290.0, 350.0);
    let viewport_w = (avail.x - inspector_w - 16.0).max(320.0);

    ui.horizontal_top(|ui| {
        // LEFT: iPhone Bezel + Live Stream + Draggable Keymap Overlay
        ui.allocate_ui(Vec2::new(viewport_w, avail.y), |ui| {
            card_frame().show(ui, |ui| {
                // Sync GPU texture only when a new MJPEG frame arrives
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

                // Automatically follow live iPhone frame orientation & aspect ratio so video never stretches
                if let Some((fw, fh, _, count, _)) = &stream_stats {
                    if *count > 0 && *fw > 0 && *fh > 0 {
                        profile.orientation = if fw > fh {
                            ScreenOrientation::Landscape
                        } else {
                            ScreenOrientation::Portrait
                        };
                    }
                }

                let inner_avail = ui.available_size();
                let aspect = match &stream_stats {
                    Some((fw, fh, _, count, _)) if *count > 0 && *fw > 0 && *fh > 0 => {
                        *fw as f32 / *fh as f32
                    }
                    _ => match profile.orientation {
                        ScreenOrientation::Landscape => 19.5 / 9.0,
                        ScreenOrientation::Portrait => 9.0 / 19.5,
                    },
                };
                let max_h = (inner_avail.y - 52.0).max(200.0);
                let mut view_w = (inner_avail.x - 24.0).max(200.0);
                let mut view_h = view_w / aspect;
                if view_h > max_h {
                    view_h = max_h;
                    view_w = view_h * aspect;
                }

                // Header status line above device frame
                ui.horizontal(|ui| {
                    let stream_info = match (mode, &stream_stats) {
                        (ConnectionMode::UsbWda, Some((_, _, fps, count, label))) => {
                            format!("Luồng iOS: {label} | {fps:.1} FPS | Khung #{count}")
                        }
                        _ => "Ds4n Sandbox 60 FPS — Dùng chuột kéo nút (Edit) hoặc bấm F1 (Play)".to_string(),
                    };
                    ui.label(RichText::new(stream_info).size(12.0).color(ACCENT_CYAN));
                    if !state.save_status.is_empty() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(&state.save_status)
                                    .size(11.5)
                                    .color(ACCENT_EMERALD),
                            );
                        });
                    }
                });
                ui.add_space(6.0);

                // Center the iPhone bezel
                let container_rect = ui.available_rect_before_wrap();
                let center_x = container_rect.center().x;
                let top_y = container_rect.min.y;
                let screen_rect = Rect::from_min_size(
                    Pos2::new(center_x - view_w * 0.5, top_y + 4.0),
                    Vec2::new(view_w, view_h),
                );
                let bezel_rect = screen_rect.expand(8.0);

                let resp = ui.allocate_rect(bezel_rect, Sense::click_and_drag());
                let painter = ui.painter_at(bezel_rect);
                painter.rect_filled(bezel_rect, 20.0, Color32::from_rgb(8, 10, 15));
                painter.rect_stroke(bezel_rect, 20.0, Stroke::new(2.0_f32, BORDER_SUBTLE));

                // Draw live video frame OR Sandbox game canvas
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

                // Alignment grid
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

                // Interactive drag-and-drop & click selection for keymap nodes
                if state.edit_mode {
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
                                    let nx = ((pointer_pos.x - screen_rect.min.x)
                                        / screen_rect.width())
                                    .clamp(0.03, 0.97);
                                    let ny = ((pointer_pos.y - screen_rect.min.y)
                                        / screen_rect.height())
                                    .clamp(0.04, 0.96);
                                    node.x = nx;
                                    node.y = ny;
                                }
                            }
                        }
                    }
                }

                // Render keymap overlay nodes
                let alpha = (state.overlay_opacity * 235.0) as u8;
                for (i, node) in profile.nodes.iter().enumerate() {
                    let pos = Pos2::new(
                        screen_rect.min.x + node.x * screen_rect.width(),
                        screen_rect.min.y + node.y * screen_rect.height(),
                    );
                    let is_selected = state.selected_node_idx == Some(i);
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
                        (alpha as f32 * 0.25) as u8,
                    );
                    let stroke_col = if is_selected && state.edit_mode {
                        Color32::WHITE
                    } else {
                        Color32::from_rgba_unmultiplied(base_col.r(), base_col.g(), base_col.b(), alpha)
                    };

                    match node.kind {
                        NodeKind::WasdJoystick => {
                            let r_px = (node.radius * screen_rect.height()).max(36.0);
                            painter.circle_filled(pos, r_px, fill_col);
                            painter.circle_stroke(pos, r_px, Stroke::new(2.0_f32, stroke_col));
                            // Live inner stick thumb indicator
                            let thumb = pos
                                + Vec2::new(
                                    input_engine.joy_vec.0 * r_px * 0.65,
                                    input_engine.joy_vec.1 * r_px * 0.65,
                                );
                            painter.circle_filled(thumb, 12.0, stroke_col);
                            painter.text(
                                pos - Vec2::new(0.0, r_px + 6.0),
                                Align2::CENTER_BOTTOM,
                                "WASD",
                                FontId::proportional(11.5),
                                stroke_col,
                            );
                        }
                        NodeKind::MouseLook => {
                            let r_px = (node.radius * screen_rect.height()).max(32.0);
                            painter.rect_stroke(
                                Rect::from_center_size(pos, Vec2::splat(r_px * 1.4)),
                                Rounding::same(10.0),
                                Stroke::new(1.6_f32, stroke_col),
                            );
                            painter.text(
                                pos,
                                Align2::CENTER_CENTER,
                                format!("AIM\n{:.2}x", node.sensitivity),
                                FontId::proportional(11.0),
                                stroke_col,
                            );
                        }
                        _ => {
                            let r_px = 20.0;
                            painter.circle_filled(pos, r_px, fill_col);
                            painter.circle_stroke(pos, r_px, Stroke::new(2.0_f32, stroke_col));
                            painter.text(
                                pos,
                                Align2::CENTER_CENTER,
                                &node.key_bind,
                                FontId::proportional(12.0),
                                Color32::WHITE,
                            );
                            painter.text(
                                pos + Vec2::new(0.0, r_px + 4.0),
                                Align2::CENTER_TOP,
                                &node.label,
                                FontId::proportional(10.5),
                                stroke_col,
                            );
                        }
                    }
                }
            });
        });

        // RIGHT: INSPECTOR, ADD NODES, PROFILE CREATOR & LIVE TELEMETRY
        ui.allocate_ui(Vec2::new(inspector_w, avail.y), |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                card_frame().show(ui, |ui| {
                    ui.label(
                        RichText::new("Thêm Nút Map Mới")
                            .size(14.5)
                            .strong()
                            .color(ACCENT_CYAN),
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("+ Tap Key").clicked() {
                            profile.nodes.push(KeyMappingNode {
                                id: format!("key_{}", profile.nodes.len() + 1),
                                label: "Phím mới".into(),
                                kind: NodeKind::TapKey,
                                key_bind: "T".into(),
                                x: 0.5,
                                y: 0.5,
                                radius: 0.04,
                                sensitivity: 1.0,
                                hold_while_pressed: false,
                                macro_steps: vec![],
                            });
                            state.selected_node_idx = Some(profile.nodes.len() - 1);
                        }
                        if ui.button("+ Fire LMB").clicked() {
                            profile.nodes.push(KeyMappingNode {
                                id: format!("fire_{}", profile.nodes.len() + 1),
                                label: "Bắn".into(),
                                kind: NodeKind::FireClick,
                                key_bind: "LMB".into(),
                                x: 0.85,
                                y: 0.72,
                                radius: 0.05,
                                sensitivity: 1.0,
                                hold_while_pressed: true,
                                macro_steps: vec![],
                            });
                            state.selected_node_idx = Some(profile.nodes.len() - 1);
                        }
                        if ui.button("+ Macro").clicked() {
                            profile.nodes.push(KeyMappingNode {
                                id: format!("macro_{}", profile.nodes.len() + 1),
                                label: "Combo".into(),
                                kind: NodeKind::MacroSequence,
                                key_bind: "2".into(),
                                x: 0.72,
                                y: 0.60,
                                radius: 0.04,
                                sensitivity: 1.0,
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

                ui.add_space(8.0);

                // Selected node editor
                card_frame().show(ui, |ui| {
                    ui.label(
                        RichText::new("Thuộc Tính Nút Đang Chọn")
                            .size(14.5)
                            .strong()
                            .color(ACCENT_VIOLET),
                    );
                    ui.add_space(6.0);

                    if let Some(sel) = state.selected_node_idx {
                        if sel < profile.nodes.len() {
                            let mut delete_me = false;
                            {
                                let node = &mut profile.nodes[sel];
                                badge(ui, node.kind.badge(), ACCENT_CYAN);
                                ui.label(
                                    RichText::new(node.kind.label())
                                        .size(12.0)
                                        .color(TEXT_MUTED),
                                );
                                ui.add_space(4.0);

                                ui.horizontal(|ui| {
                                    ui.label("Tên nút:");
                                    ui.text_edit_singleline(&mut node.label);
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Phím gán:");
                                    ui.text_edit_singleline(&mut node.key_bind);
                                });
                                ui.horizontal_wrapped(|ui| {
                                    for quick in ["SPACE", "SHIFT", "LMB", "RMB", "Q", "E", "R", "F", "C", "1"] {
                                        if ui.small_button(quick).clicked() {
                                            node.key_bind = quick.to_string();
                                        }
                                    }
                                });
                                ui.add(egui::Slider::new(&mut node.x, 0.02..=0.98).text("Vị trí X"));
                                ui.add(egui::Slider::new(&mut node.y, 0.02..=0.98).text("Vị trí Y"));
                                if node.kind == NodeKind::WasdJoystick
                                    || node.kind == NodeKind::MouseLook
                                {
                                    ui.add(
                                        egui::Slider::new(&mut node.radius, 0.05..=0.30)
                                            .text("Bán kính"),
                                    );
                                }
                                if node.kind == NodeKind::MouseLook {
                                    ui.add(
                                        egui::Slider::new(&mut node.sensitivity, 0.2..=4.0)
                                            .text("Độ nhạy"),
                                    );
                                }
                                if node.kind == NodeKind::TapKey || node.kind == NodeKind::FireClick {
                                    ui.checkbox(&mut node.hold_while_pressed, "Giữ chạm khi đè phím");
                                }

                                ui.add_space(6.0);
                                if ui
                                    .button(RichText::new("Xóa nút này").color(ACCENT_RED))
                                    .clicked()
                                {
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
                    } else {
                        ui.label(
                            RichText::new("Nhấp vào một nút trên màn hình iPhone để chỉnh sửa.")
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                    }
                });

                ui.add_space(8.0);

                // Create custom profile
                card_frame().show(ui, |ui| {
                    ui.label(
                        RichText::new("Tạo Profile Game Mới")
                            .size(14.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.horizontal(|ui| {
                        ui.text_edit_singleline(&mut state.new_profile_name);
                        if ui.button("Tạo").clicked() && !state.new_profile_name.trim().is_empty() {
                            action = ScreenViewAction::CreateProfile(
                                state.new_profile_name.trim().to_string(),
                            );
                            state.new_profile_name.clear();
                        }
                    });
                });

                ui.add_space(8.0);

                // Live Telemetry HUD
                card_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Nhật Ký Tín Hiệu Map Phím")
                                .size(14.0)
                                .strong()
                                .color(ACCENT_EMERALD),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Xóa log").clicked() {
                                input_engine.telemetry.clear();
                            }
                        });
                    });
                    ui.add_space(4.0);
                    if input_engine.telemetry.is_empty() {
                        ui.label(
                            RichText::new("Bật Play Mode (F1) và nhấn W/A/S/D, Space, R, Chuột trái... để xem tọa độ gửi sang iOS.")
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                    } else {
                        for ev in input_engine.telemetry.iter().take(12) {
                            egui::Frame::none()
                                .fill(BG_CARD_ALT)
                                .rounding(Rounding::same(6.0))
                                .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&ev.timestamp)
                                                .size(10.5)
                                                .color(TEXT_MUTED),
                                        );
                                        ui.label(
                                            RichText::new(&ev.action)
                                                .size(11.5)
                                                .strong()
                                                .color(TEXT_PRIMARY),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{} [{}]",
                                                        ev.coords, ev.backend
                                                    ))
                                                    .size(11.0)
                                                    .color(ACCENT_CYAN),
                                                );
                                            },
                                        );
                                    });
                                });
                        }
                    }
                });
            });
        });
    });

    action
}
