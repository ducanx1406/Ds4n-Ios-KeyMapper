// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.

use crate::models::{CheckState, ConnectionMode, PrereqReport};
use crate::prereq::{
    install_apple_devices_via_winget, install_pymobiledevice3_via_pip, launch_wda_helper_terminal,
    open_url_in_browser,
};
use crate::theme::{
    badge, card_frame, ACCENT_AMBER, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_RED, ACCENT_VIOLET,
    BG_CARD_ALT, TEXT_MUTED, TEXT_PRIMARY,
};
use eframe::egui::{self, Color32, RichText, Vec2};

pub enum SetupAction {
    None,
    RecheckSystem,
    StartUsbForwarding,
    StopUsbForwarding,
    EnterScreenView,
    OpenFullGuide,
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
    action_feedback: &mut String,
    locked_shake_msg: Option<&str>,
) -> SetupAction {
    let mut action = SetupAction::None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        // Hero Header
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Cổng Kiểm Tra & Cài Đặt Thành Phần Hỗ Trợ (Ds4n Setup Gate)")
                            .size(20.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Để đảm bảo View Màn hình iOS & Map Phím hoạt động ổn định, hệ thống yêu cầu kiểm tra và xác nhận đầy đủ các thành phần cần thiết trước khi mở khóa giao diện chơi game.",
                        )
                        .size(13.0)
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

        ui.add_space(10.0);

        if let Some(msg) = locked_shake_msg {
            egui::Frame::none()
                .fill(Color32::from_rgba_unmultiplied(255, 86, 102, 28))
                .stroke(egui::Stroke::new(1.2_f32, ACCENT_RED))
                .rounding(egui::Rounding::same(10.0))
                .inner_margin(egui::Margin::same(10.0))
                .show(ui, |ui| {
                    ui.label(RichText::new(msg).color(ACCENT_RED).strong());
                });
            ui.add_space(8.0);
        }

        // Two-column layout: Left = Diagnostics & Actions, Right = Direct Connection & Sideloadly Guide
        ui.columns(2, |cols| {
            // LEFT COLUMN: Mode selector + Live Check List + Unlock Button
            cols[0].vertical(|ui| {
                card_frame().show(ui, |ui| {
                    ui.label(
                        RichText::new("1. Chọn Chế Độ Kết Nối")
                            .size(15.5)
                            .strong()
                            .color(ACCENT_CYAN),
                    );
                    ui.add_space(6.0);
                    ui.radio_value(
                        mode,
                        ConnectionMode::UsbWda,
                        ConnectionMode::UsbWda.label(),
                    );
                    ui.label(
                        RichText::new(
                            "   Dùng cáp Lightning/USB-C thật với iPhone + WebDriverAgent (Sideloadly).",
                        )
                        .size(12.0)
                        .color(TEXT_MUTED),
                    );
                    ui.add_space(4.0);
                    ui.radio_value(
                        mode,
                        ConnectionMode::SimulationDemo,
                        ConnectionMode::SimulationDemo.label(),
                    );
                    ui.label(
                        RichText::new(
                            "   Chỉ yêu cầu thành phần Windows Runtime để test hiệu ứng mở khóa, view màn ảo 60 FPS & map phím.",
                        )
                        .size(12.0)
                        .color(TEXT_MUTED),
                    );
                });

                ui.add_space(10.0);

                card_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("2. Kiểm Tra Thành Phần Bắt Buộc")
                                .size(15.5)
                                .strong()
                                .color(ACCENT_CYAN),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let btn_label = if is_checking {
                                "Đang quét..."
                            } else {
                                "Quét lại hệ thống"
                            };
                            if ui
                                .add_enabled(!is_checking, egui::Button::new(btn_label))
                                .clicked()
                            {
                                action = SetupAction::RecheckSystem;
                            }
                        });
                    });

                    ui.label(
                        RichText::new(format!(
                            "Lần kiểm tra cuối: {} — {}",
                            report.last_checked_at, report.status_message
                        ))
                        .size(11.5)
                        .color(TEXT_MUTED),
                    );
                    ui.add_space(8.0);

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
                                if required { "THIẾU" } else { "BỎ QUA (DEMO)" },
                            ),
                        };

                        egui::Frame::none()
                            .fill(BG_CARD_ALT)
                            .rounding(egui::Rounding::same(8.0))
                            .inner_margin(egui::Margin::same(10.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("●").color(dot_color).size(14.0));
                                    ui.label(
                                        RichText::new(&item.title)
                                            .strong()
                                            .size(13.0)
                                            .color(TEXT_PRIMARY),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            badge(ui, tag, dot_color);
                                        },
                                    );
                                });
                                ui.label(RichText::new(&item.detail).size(12.0).color(TEXT_MUTED));
                                if item.state != CheckState::Passed && required {
                                    ui.label(
                                        RichText::new(format!("Cách xử lý: {}", item.fix_hint))
                                            .size(11.5)
                                            .color(ACCENT_AMBER),
                                    );
                                }
                            });
                        ui.add_space(6.0);
                    }

                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Công cụ cài nhanh trên Windows:")
                            .size(12.5)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Cài Apple Devices (winget)").clicked() {
                            *action_feedback = install_apple_devices_via_winget();
                        }
                        if ui.button("Cài pymobiledevice3 (pip)").clicked() {
                            *action_feedback = install_pymobiledevice3_via_pip();
                        }
                        if ui.button("Chạy WDA trên iPhone").clicked() {
                            *action_feedback = launch_wda_helper_terminal();
                        }
                        if !forwarding_active {
                            if ui
                                .add_enabled(
                                    !report.devices.is_empty(),
                                    egui::Button::new(format!(
                                        "Bật USB Forward ({wda_port} & {mjpeg_port})"
                                    )),
                                )
                                .clicked()
                            {
                                action = SetupAction::StartUsbForwarding;
                            }
                        } else if ui
                            .button(
                                RichText::new(format!(
                                    "USB Forward Đang Bật (:{wda_port} & :{mjpeg_port}) — Tắt"
                                ))
                                .color(ACCENT_EMERALD),
                            )
                            .clicked()
                        {
                            action = SetupAction::StopUsbForwarding;
                        }
                    });

                    if !action_feedback.is_empty() {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(action_feedback.as_str())
                                .size(12.0)
                                .color(ACCENT_CYAN),
                        );
                    }
                });

                ui.add_space(12.0);

                // UNLOCK CTA BUTTON
                let unlocked = report.is_ready_for(*mode);
                let cta_text = if unlocked {
                    "XÁC NHẬN ĐỦ ĐIỀU KIỆN — MỞ KHÓA VIEW MÀN & MAP PHÍM ▶"
                } else {
                    "CHƯA ĐỦ THÀNH PHẦN — HOÀN TẤT CHECKLIST ĐỂ MỞ KHÓA"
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
                .min_size(Vec2::new(ui.available_width(), 48.0));

                if ui.add_enabled(unlocked, btn).clicked() {
                    action = SetupAction::EnterScreenView;
                }
            });

            // RIGHT COLUMN: Step-by-Step Direct Connection & Sideloadly Guide inside GUI
            cols[1].vertical(|ui| {
                card_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("3. Hướng Dẫn Kết Nối Trực Tiếp (Windows + iPhone)")
                                .size(15.5)
                                .strong()
                                .color(ACCENT_VIOLET),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Mở Hướng Dẫn A-Z").clicked() {
                                action = SetupAction::OpenFullGuide;
                            }
                        });
                    });
                    ui.add_space(6.0);

                    guide_step(
                        ui,
                        "Bước 1 (Windows)",
                        "Cài driver Apple USB",
                        "Cài 'Apple Devices' từ Microsoft Store (hoặc iTunes bản .exe từ Apple). Khi xong, dịch vụ Apple Mobile Device Service (usbmuxd :27015) sẽ tự chạy.",
                    );
                    guide_step(
                        ui,
                        "Bước 2 (iPhone IPA)",
                        "Cài App hỗ trợ bằng Sideloadly",
                        "Trên iOS không jailbreak, một app thông thường không thể tự chạm hộ vào game khác (sandbox Apple). Bạn dùng Sideloadly trên Windows để cài:\n• WebDriverAgent.ipa (nhận lệnh map phím & phát luồng view màn MJPEG).\n• Ds4nCompanion.ipa (app đồng hành mang thương hiệu Ds4n có sẵn hướng dẫn & ReplayKit trong thư mục ios-companion/).",
                    );
                    guide_step(
                        ui,
                        "Bước 3 (Cài đặt iPhone)",
                        "Bật Developer Mode & Tin cậy",
                        "• Vào Cài đặt > Quyền riêng tư & Bảo mật > Chế độ nhà phát triển (Developer Mode) -> BẬT.\n• Vào Cài đặt > Cài đặt chung > Quản lý VPN & Thiết bị -> Tin cậy Apple ID vừa ký bằng Sideloadly.\n• Nên bật AssistiveTouch nếu kết hợp chuột phụ trợ.",
                    );
                    guide_step(
                        ui,
                        "Bước 4 (Kết nối)",
                        "Cắm cáp USB & Bật Forward cổng",
                        "Cắm cáp USB vào PC -> bấm 'Tin cậy máy tính này' trên iPhone -> mở WebDriverAgent trên iPhone -> nhấn 'Bật USB Forward' ở cột trái -> Nhấn 'Quét lại hệ thống'.",
                    );

                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Trang chủ Sideloadly").clicked() {
                            open_url_in_browser("https://sideloadly.io/");
                        }
                        if ui.button("Tải Apple iTunes / Devices").clicked() {
                            open_url_in_browser("https://apps.microsoft.com/detail/9np83lwlpz9k");
                        }
                        if ui.button("WebDriverAgent Releases").clicked() {
                            open_url_in_browser("https://github.com/appium/WebDriverAgent/releases");
                        }
                    });
                });
            });
        });
    });

    action
}

fn guide_step(ui: &mut egui::Ui, step: &str, title: &str, body: &str) {
    egui::Frame::none()
        .fill(BG_CARD_ALT)
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::same(10.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                badge(ui, step, ACCENT_CYAN);
                ui.label(RichText::new(title).strong().size(13.5).color(TEXT_PRIMARY));
            });
            ui.add_space(4.0);
            ui.label(RichText::new(body).size(12.2).color(TEXT_MUTED));
        });
    ui.add_space(6.0);
}
