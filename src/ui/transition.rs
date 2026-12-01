// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.

use crate::models::ConnectionMode;
use crate::theme::{ACCENT_CYAN, ACCENT_EMERALD, ACCENT_VIOLET, BG_PRIMARY, TEXT_MUTED, TEXT_PRIMARY};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Stroke, Vec2};
use std::f32::consts::TAU;

pub struct TransitionAnim {
    pub active: bool,
    pub progress: f32,
    pub duration_sec: f32,
    pub mode: ConnectionMode,
}

impl Default for TransitionAnim {
    fn default() -> Self {
        Self {
            active: false,
            progress: 0.0,
            duration_sec: 1.25,
            mode: ConnectionMode::SimulationDemo,
        }
    }
}

impl TransitionAnim {
    pub fn start(&mut self, mode: ConnectionMode) {
        self.active = true;
        self.progress = 0.0;
        self.mode = mode;
    }

    /// Advances animation; returns `true` on the frame the transition completes.
    pub fn update_and_render(&mut self, ctx: &egui::Context, dt: f32) -> bool {
        if !self.active {
            return false;
        }
        self.progress = (self.progress + dt / self.duration_sec).min(1.0);
        ctx.request_repaint();

        let eased = 1.0 - (1.0 - self.progress).powi(3);

        egui::Area::new(egui::Id::new("ds4n_transition_overlay"))
            .fixed_pos(Pos2::ZERO)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let screen = ctx.screen_rect();
                let painter = ui.painter_at(screen);

                // Curtain backdrop with subtle fade near end
                let alpha = if self.progress < 0.82 {
                    246
                } else {
                    let fade = (1.0 - (self.progress - 0.82) / 0.18).clamp(0.0, 1.0);
                    (fade * 246.0) as u8
                };
                painter.rect_filled(
                    screen,
                    0.0,
                    Color32::from_rgba_unmultiplied(BG_PRIMARY.r(), BG_PRIMARY.g(), BG_PRIMARY.b(), alpha),
                );

                let center = screen.center();

                // Expanding shockwave ring
                let wave_r = 45.0 + eased * 240.0;
                let wave_alpha = ((1.0 - eased) * 140.0) as u8;
                painter.circle_stroke(
                    center,
                    wave_r,
                    Stroke::new(
                        2.5_f32,
                        Color32::from_rgba_unmultiplied(
                            ACCENT_CYAN.r(),
                            ACCENT_CYAN.g(),
                            ACCENT_CYAN.b(),
                            wave_alpha,
                        ),
                    ),
                );

                // Outer rotating arc
                let base_angle = self.progress * TAU * 1.4;
                let arc_r = 68.0;
                draw_arc(
                    &painter,
                    center,
                    arc_r,
                    base_angle,
                    base_angle + TAU * 0.65,
                    Stroke::new(4.0_f32, ACCENT_CYAN),
                );
                draw_arc(
                    &painter,
                    center,
                    arc_r - 12.0,
                    -base_angle * 1.3,
                    -base_angle * 1.3 + TAU * eased,
                    Stroke::new(4.0_f32, ACCENT_EMERALD),
                );

                // Percentage readout inside ring
                painter.text(
                    center,
                    Align2::CENTER_CENTER,
                    format!("{:.0}%", eased * 100.0),
                    FontId::proportional(24.0),
                    TEXT_PRIMARY,
                );

                // Stage label
                let stage = if self.progress < 0.33 {
                    "Bước 1/3: Xác nhận hoàn tất các thành phần hỗ trợ..."
                } else if self.progress < 0.68 {
                    match self.mode {
                        ConnectionMode::UsbWda => {
                            "Bước 2/3: Kết nối luồng màn hình iOS & WebDriverAgent..."
                        }
                        ConnectionMode::SimulationDemo => {
                            "Bước 2/3: Khởi tạo khung hình iOS Sandbox & HUD..."
                        }
                    }
                } else {
                    "Bước 3/3: Kích hoạt Ds4n Keymap Studio — Sẵn sàng!"
                };

                painter.text(
                    center + Vec2::new(0.0, 108.0),
                    Align2::CENTER_CENTER,
                    "Ds4n iOS Keymapper",
                    FontId::proportional(20.0),
                    ACCENT_VIOLET,
                );
                painter.text(
                    center + Vec2::new(0.0, 138.0),
                    Align2::CENTER_CENTER,
                    stage,
                    FontId::proportional(14.5),
                    TEXT_MUTED,
                );

                // Horizontal progress bar
                let bar_w = 340.0;
                let bar_rect = egui::Rect::from_center_size(
                    center + Vec2::new(0.0, 172.0),
                    Vec2::new(bar_w, 6.0),
                );
                painter.rect_filled(bar_rect, 3.0, Color32::from_rgb(30, 41, 59));
                let fill_rect = egui::Rect::from_min_size(
                    bar_rect.min,
                    Vec2::new(bar_w * eased, 6.0),
                );
                painter.rect_filled(fill_rect, 3.0, ACCENT_EMERALD);
            });

        if self.progress >= 1.0 {
            self.active = false;
            return true;
        }
        false
    }
}

fn draw_arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    start_rad: f32,
    end_rad: f32,
    stroke: Stroke,
) {
    let steps = 40;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = start_rad + (end_rad - start_rad) * t;
        pts.push(Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius));
    }
    painter.add(egui::Shape::line(pts, stroke));
}
