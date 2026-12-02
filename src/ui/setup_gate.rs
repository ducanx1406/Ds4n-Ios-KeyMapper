// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.

use crate::models::{CheckState, ConnectionMode, PrereqReport};
use crate::prereq::{
    install_apple_devices_via_winget, install_pymobiledevice3_via_pip, open_url_in_browser,
};
use crate::theme::{
    badge, card_frame, ACCENT_AMBER, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_RED, ACCENT_VIOLET,
    BG_CARD_ALT, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::wda_bridge::{launch_admin_tunneld_fallback, WdaBridgeState};
use eframe::egui::{self, Color32, RichText, Vec2};

pub enum SetupAction {
    None,
    RecheckSystem,
    StartUsbForwarding,
    StopUsbForwarding,
    StartWdaBridge,
    StopWdaBridge,
    EnterScreenView,
}

#[allow(clippy::too_many_arguments)]
pub fn render_setup_gate(
    ui: &mut egui::Ui,
    report: &PrereqReport,
    is_checking: bool,
    mode: &mut ConnectionMode,
    forwarding_active: bool,
    wda_port: u16,
    mjpeg_port: u16,
    auto_start_wda: &mut bool,
    bridge_state: &WdaBridgeState,
    action_feedback: &mut String,
    locked_shake_msg: Option<&str>,
) -> SetupAction {
    let mut action = SetupAction::None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Kết Nối & Kiểm Tra Thành Phần — Ds4n iOS Player")
                            .size(18.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new(&report.status_message)
                            .size(12.5)
                            .color(TEXT_MUTED),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (passed, total) = report.passed_count(*mode);
                    let ready = report.is_ready_for(*mode);
                    if ready {
                        badge(ui, &format!("SẴN SÀNG ({passed}/{total})"), ACCENT_EMERALD);
                    } else {
                        badge(ui, &format!("ĐANG KHÓA ({passed}/{total})"), ACCENT_AMBER);
                    }
                });
            });
        });

        ui.add_space(8.0);

        if let Some(msg) = locked_shake_msg {
            egui::Frame::none()
                .fill(Color32::from_rgba_unmultiplied(255, 86, 102, 28))
                .stroke(egui::Stroke::new(1.2_f32, ACCENT_RED))
                .rounding(egui::Rounding::same(8.0))
                .inner_margin(egui::Margin::same(9.0))
                .show(ui, |ui| {
                    ui.label(RichText::new(msg).color(ACCENT_RED).strong());
                });
            ui.add_space(6.0);
        }

        ui.columns(2, |cols| {
            // LEFT: Mode + Live Checklist + CTA
            cols[0].vertical(|ui| {
                card_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Chế độ:")
                                .size(14.0)
                                .strong()
                                .color(ACCENT_CYAN),
                        );
                        ui.radio_value(mode, ConnectionMode::UsbWda, ConnectionMode::UsbWda.label());
                        ui.radio_value(
                            mode,
                            ConnectionMode::SimulationDemo,
                            ConnectionMode::SimulationDemo.label(),
                        );
                    });

                    ui.separator();

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Kiểm tra ({})", report.last_checked_at))
                                .size(13.5)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_enabled(
                                    !is_checking,
                                    egui::Button::new(if is_checking { "Đang quét..." } else { "Quét lại" }),
                                )
                                .clicked()
                            {
                                action = SetupAction::RecheckSystem;
                            }
                        });
                    });

                    ui.add_space(6.0);

                    for item in &report.items {
                        let required = match *mode {
                            ConnectionMode::UsbWda => item.required_for_live,
                            ConnectionMode::SimulationDemo => item.required_for_demo,
                        };
                        let (dot_color, tag) = match item.state {
                            CheckState::Passed => (ACCENT_EMERALD, "ĐẠT"),
                            CheckState::Warning => (ACCENT_AMBER, "TÙY CHỌN"),
                            CheckState::Failed => (
                                if required { ACCENT_RED } else { TEXT_MUTED },
                                if required { "THIẾU" } else { "BỎ QUA" },
                            ),
                        };

                        egui::Frame::none()
                            .fill(BG_CARD_ALT)
                            .rounding(egui::Rounding::same(6.0))
                            .inner_margin(egui::Margin::symmetric(10.0, 7.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("●").color(dot_color).size(13.0));
                                    ui.label(
                                        RichText::new(&item.title)
                                            .strong()
                                            .size(12.5)
                                            .color(TEXT_PRIMARY),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            badge(ui, tag, dot_color);
                                        },
                                    );
                                });
                                ui.label(RichText::new(&item.detail).size(11.5).color(TEXT_MUTED));
                                if item.state != CheckState::Passed && required {
                                    ui.label(
                                        RichText::new(&item.fix_hint)
                                            .size(11.0)
                                            .color(ACCENT_AMBER),
                                    );
                                }
                            });
                        ui.add_space(4.0);
                    }

                    if *mode == ConnectionMode::UsbWda {
                        ui.add_space(4.0);
                        ui.checkbox(
                            auto_start_wda,
                            "Tự động bật WDA khi cắm iPhone (Zero-CLI)",
                        );

                        let st_color = if bridge_state.wda_started_by_bridge {
                            ACCENT_EMERALD
                        } else if bridge_state.needs_wda_install || bridge_state.needs_admin_tunneld
                        {
                            ACCENT_RED
                        } else if bridge_state.running {
                            ACCENT_CYAN
                        } else {
                            TEXT_MUTED
                        };
                        egui::Frame::none()
                            .fill(BG_CARD_ALT)
                            .rounding(egui::Rounding::same(6.0))
                            .inner_margin(egui::Margin::same(8.0))
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    badge(
                                        ui,
                                        if bridge_state.running {
                                            "AUTO BRIDGE ON"
                                        } else {
                                            "AUTO BRIDGE"
                                        },
                                        st_color,
                                    );
                                    ui.label(
                                        RichText::new(&bridge_state.stage_label)
                                            .size(12.0)
                                            .color(st_color),
                                    );
                                });
                                if bridge_state.needs_wda_install {
                                    ui.horizontal_wrapped(|ui| {
                                        if ui.button("Tải Ds4nWDA-Runner.ipa").clicked() {
                                            open_url_in_browser("https://github.com/ducanx1406/Ds4n-Ios-KeyMapper/releases");
                                        }
                                        if ui.button("Tải Sideloadly").clicked() {
                                            open_url_in_browser("https://sideloadly.io/");
                                        }
                                    });
                                }
                                if bridge_state.needs_admin_tunneld
                                    && ui.button("Mở tunneld Admin (iOS 17.0-17.3)").clicked()
                                {
                                    *action_feedback = launch_admin_tunneld_fallback();
                                }
                            });
                    }

                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if !bridge_state.running {
                            if ui
                                .add_enabled(
                                    !report.devices.is_empty(),
                                    egui::Button::new("Chạy WDA"),
                                )
                                .clicked()
                            {
                                action = SetupAction::StartWdaBridge;
                            }
                        } else if ui.button("Dừng Bridge").clicked() {
                            action = SetupAction::StopWdaBridge;
                        }
                        if ui.button("Cài Apple Driver").clicked() {
                            *action_feedback = install_apple_devices_via_winget();
                        }
                        if ui.button("Cài pymobiledevice3").clicked() {
                            *action_feedback = install_pymobiledevice3_via_pip();
                        }
                        if !forwarding_active {
                            if ui
                                .add_enabled(
                                    !report.devices.is_empty(),
                                    egui::Button::new(format!("Forward ({wda_port}/{mjpeg_port})")),
                                )
                                .clicked()
                            {
                                action = SetupAction::StartUsbForwarding;
                            }
                        } else if ui
                            .button(RichText::new("Forward: BẬT").color(ACCENT_EMERALD))
                            .clicked()
                        {
                            action = SetupAction::StopUsbForwarding;
                        }
                    });

                    if !action_feedback.is_empty() {
                        ui.label(
                            RichText::new(action_feedback.as_str())
                                .size(11.5)
                                .color(ACCENT_CYAN),
                        );
                    }
                });

                ui.add_space(10.0);

                let unlocked = report.is_ready_for(*mode);
                let cta_text = if unlocked {
                    "MỞ KHÓA & VÀO MÀN HÌNH CHƠI GAME ▶"
                } else {
                    "HOÀN TẤT CHECKLIST ĐỂ MỞ KHÓA"
                };
                let btn = egui::Button::new(
                    RichText::new(cta_text)
                        .size(14.5)
                        .strong()
                        .color(if unlocked { Color32::BLACK } else { TEXT_MUTED }),
                )
                .fill(if unlocked {
                    ACCENT_EMERALD
                } else {
                    Color32::from_rgb(30, 41, 59)
                })
                .min_size(Vec2::new(ui.available_width(), 44.0));

                if ui.add_enabled(unlocked, btn).clicked() {
                    action = SetupAction::EnterScreenView;
                }
            });

            // RIGHT: Ultra-concise Quick Start (minimal text)
            cols[1].vertical(|ui| {
                card_frame().show(ui, |ui| {
                    ui.label(
                        RichText::new("Thiết Lập Nhanh (3 Bước Gọn)")
                            .size(15.0)
                            .strong()
                            .color(ACCENT_VIOLET),
                    );
                    ui.add_space(6.0);

                    quick_step(
                        ui,
                        "1",
                        "Trên Windows",
                        "Cài Apple Devices (Microsoft Store) hoặc iTunes để nhận cáp USB iPhone.",
                    );
                    quick_step(
                        ui,
                        "2",
                        "Trên iPhone (chỉ làm 1 lần)",
                        "Dùng Sideloadly cài 1 file duy nhất: Ds4nWDA-Runner.ipa (ký bằng Apple ID cá nhân). Vào Cài đặt bật Developer Mode & Tin cậy chứng chỉ.",
                    );
                    quick_step(
                        ui,
                        "3",
                        "Chơi ngay như BlueStacks + GG Mouse",
                        "Cắm cáp USB -> bấm Tin cậy -> Ds4n tự bật WDA -> Vào View Màn:\n• Chuột thường = Ngón tay (click mở app, giữ kéo vuốt qua lại, lăn cuộn trang).\n• Nhấn [F1] = Ẩn & khóa chuột xoay tâm FPS + dùng phím WASD/Bắn.",
                    );

                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Tải Sideloadly").clicked() {
                            open_url_in_browser("https://sideloadly.io/");
                        }
                        if ui.button("Tải Ds4nWDA-Runner.ipa").clicked() {
                            open_url_in_browser(
                                "https://github.com/ducanx1406/Ds4n-Ios-KeyMapper/releases",
                            );
                        }
                        if ui.button("Apple Devices").clicked() {
                            open_url_in_browser(
                                "https://apps.microsoft.com/detail/9np83lwlpz9k",
                            );
                        }
                    });
                });
            });
        });
    });

    action
}

fn quick_step(ui: &mut egui::Ui, num: &str, title: &str, body: &str) {
    egui::Frame::none()
        .fill(BG_CARD_ALT)
        .rounding(egui::Rounding::same(7.0))
        .inner_margin(egui::Margin::same(9.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                badge(ui, &format!("Bước {num}"), ACCENT_CYAN);
                ui.label(RichText::new(title).strong().size(13.0).color(TEXT_PRIMARY));
            });
            ui.add_space(3.0);
            ui.label(RichText::new(body).size(12.0).color(TEXT_MUTED));
        });
    ui.add_space(5.0);
}
