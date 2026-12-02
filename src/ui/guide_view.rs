// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.

use crate::models::{APP_AUTHOR, APP_NAME, APP_VERSION};
use crate::prereq::open_url_in_browser;
use crate::theme::{
    badge, card_frame, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_VIOLET, BG_CARD_ALT, TEXT_MUTED,
    TEXT_PRIMARY,
};
use eframe::egui::{self, RichText};

pub fn render_guide_and_docs(ui: &mut egui::Ui) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        card_frame().show(ui, |ui| {
            ui.label(
                RichText::new(format!("Hướng Dẫn Gọn — {APP_NAME} ({APP_VERSION})"))
                    .size(18.0)
                    .strong()
                    .color(ACCENT_CYAN),
            );
            ui.label(
                RichText::new("Ngắn gọn, dễ làm, tối ưu FPS và thao tác giống BlueStacks + GG Mouse.")
                    .size(12.5)
                    .color(TEXT_MUTED),
            );
        });

        ui.add_space(8.0);

        section_card(
            ui,
            "1. Cài đặt 1 lần duy nhất (Không cần gõ lệnh)",
            ACCENT_EMERALD,
            "• iPhone: Tải Ds4nWDA-Runner.ipa từ Releases -> cài bằng Sideloadly (Apple ID cá nhân) -> Bật Developer Mode & Tin cậy.\n\
             • Windows: Giải nén file zip -> cắm cáp USB -> mở Ds4n iOS Player (app tự mở USB Forward & WDA).",
        );

        section_card(
            ui,
            "2. Cách điều khiển giống BlueStacks + GG Mouse",
            ACCENT_CYAN,
            "• Khi hiện chuột: Chuột trái = Ngón tay (click mở app, giữ kéo vuốt trang, lăn cuộn trang).\n\
             • Nút ⟳ trên thanh phải: Xoay Ngang 90° CCW / CW hoặc Dọc 0° ngay cả khi iPhone chưa xoay luồng.\n\
             • Nút ⌨ Controls Editor: Click vào bất kỳ chỗ trống nào trên màn để đặt phím tự do, kéo thả vị trí, ×/Del để xóa.\n\
             • Nhấn F1 (hoặc phím bạn chọn): Ẩn & khóa chuột vào màn hình để xoay tâm FPS bằng độ nhạy X/Y + WASD + Bắn (Chuột trái).\n\
             • Nút ⚙ bên thanh phải: Chỉnh Target FPS (30/60), Scale % (55% rất mượt) và bấm Áp dụng ngay vào iPhone.",
        );

        section_card(
            ui,
            "3. Build trong Visual Studio & Gửi bạn bè / GitHub",
            ACCENT_VIOLET,
            "• Mở thư mục code trong Visual Studio -> Terminal -> cargo run hoặc .\\build_release.ps1.\n\
             • Gửi bạn bè: nén thư mục dist\\Ds4n-iOS-Keymapper-... (gồm ds4n-ios-keymapper.exe + ds4n-wda-bridge.exe + LICENSE).\n\
             • Up GitHub Release: git tag vX.Y.Z && git push origin vX.Y.Z -> GitHub Actions tự tạo file .exe & .ipa.",
        );

        ui.horizontal(|ui| {
            if ui.button("Tải Sideloadly").clicked() {
                open_url_in_browser("https://sideloadly.io/");
            }
            if ui.button("GitHub Releases").clicked() {
                open_url_in_browser("https://github.com/ducanx1406/Ds4n-Ios-KeyMapper/releases");
            }
        });
    });
}

pub fn render_about_license(ui: &mut egui::Ui) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                badge(ui, &format!("v{APP_VERSION}"), ACCENT_EMERALD);
                ui.label(
                    RichText::new(format!("{APP_NAME} — Tác giả: {APP_AUTHOR}"))
                        .size(18.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Phần mềm mã nguồn mở miễn phí (MIT License). Mọi bản sao hoặc sửa đổi đều phải giữ nguyên bản quyền Ds4n.",
                )
                .size(12.5)
                .color(TEXT_MUTED),
            );
        });

        ui.add_space(8.0);

        card_frame().show(ui, |ui| {
            egui::Frame::none()
                .fill(BG_CARD_ALT)
                .rounding(egui::Rounding::same(8.0))
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(include_str!("../../LICENSE"))
                            .monospace()
                            .size(11.5)
                            .color(TEXT_PRIMARY),
                    );
                });
        });
    });
}

fn section_card(ui: &mut egui::Ui, title: &str, color: egui::Color32, body: &str) {
    card_frame().show(ui, |ui| {
        ui.label(RichText::new(title).size(14.5).strong().color(color));
        ui.add_space(4.0);
        ui.label(RichText::new(body).size(12.2).color(TEXT_PRIMARY));
    });
    ui.add_space(6.0);
}
