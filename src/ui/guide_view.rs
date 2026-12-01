// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.

use crate::models::{APP_AUTHOR, APP_NAME, APP_VERSION};
use crate::prereq::open_url_in_browser;
use crate::theme::{
    badge, card_frame, ACCENT_AMBER, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_VIOLET, BG_CARD_ALT,
    TEXT_MUTED, TEXT_PRIMARY,
};
use eframe::egui::{self, RichText};

pub fn render_guide_and_docs(ui: &mut egui::Ui) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        card_frame().show(ui, |ui| {
            ui.label(
                RichText::new("Hướng Dẫn Từ A-Z — Ds4n iOS Keymapper")
                    .size(20.0)
                    .strong()
                    .color(ACCENT_CYAN),
            );
            ui.label(
                RichText::new(
                    "Tổng hợp đầy đủ cách kết nối iPhone (Sideloadly + WDA + Ds4nCompanion), mở code Rust trong Visual Studio, build file .exe để gửi cho bạn bè, và phát hành GitHub Release v1.0.0 -> v1.0.1 -> v1.2.0.",
                )
                .size(13.0)
                .color(TEXT_MUTED),
            );
        });

        ui.add_space(10.0);

        section_card(
            ui,
            "1. Cơ chế Biến iOS thành PC chơi game & App iPhone (IPA + Sideloadly)",
            ACCENT_EMERALD,
            "• Khác với Android (GG Mouse Pro dùng ADB/Accessibility chạm trực tiếp lên mọi app), iOS khóa chặt sandbox nên một app thông thường không thể tự chạm hộ vào game khác.\n\
             • Vì vậy để map phím và view màn mượt mà trên iPhone chưa jailbreak, hệ thống kết hợp:\n\
               1) Windows chạy Driver Apple (Apple Devices / usbmuxd cổng 27015) + Ds4n iOS Keymapper (Rust).\n\
               2) iPhone cài WebDriverAgent.ipa bằng Sideloadly (nhận chạm đa điểm từ PC qua USB + phát luồng hình ảnh MJPEG).\n\
               3) Thư mục ios-companion/ chứa sẵn mã nguồn SwiftUI app 'Ds4nCompanion' (hỗ trợ ReplayKit & hướng dẫn View Màn / Map Phím). GitHub Actions macOS workflow (.github/workflows/release.yml) sẽ tự build ra file Ds4nCompanion.ipa để bạn kéo thả vào Sideloadly!",
        );

        section_card(
            ui,
            "2. Cách thêm code vào Visual Studio & Build ra file .exe chạy ngay",
            ACCENT_CYAN,
            "Bước A: Cài Rust (rustup-init.exe chọn MSVC) và Visual Studio Community (bật workload 'Desktop development with C++').\n\
             Bước B: Mở Visual Studio -> chọn 'Open a local folder' -> trỏ tới thư mục dự án (chứa file Cargo.toml).\n\
             Bước C: Mở Terminal trong Visual Studio (Ctrl + `) và chạy:\n\
               • Chạy thử: cargo run\n\
               • Đóng gói bản chính thức tối ưu siêu nhẹ: cargo build --release\n\
               • File .exe hoàn chỉnh nằm tại: target\\release\\ds4n-ios-keymapper.exe",
        );

        section_card(
            ui,
            "3. Cách gửi app cho người khác sử dụng",
            ACCENT_VIOLET,
            "• Vì viết hoàn toàn bằng Rust tĩnh (pure Rust + eframe), file target\\release\\ds4n-ios-keymapper.exe chạy độc lập không cần cài Python hay môi trường ngoài!\n\
             • Khi gửi cho người khác, hãy nén thành file .zip gồm 4 tệp:\n\
               1) ds4n-ios-keymapper.exe\n\
               2) LICENSE (giữ nguyên Copyright Ds4n)\n\
               3) NOTICE.md\n\
               4) README.md\n\
             • Người nhận chỉ cần giải nén và double-click ds4n-ios-keymapper.exe là dùng ngay.",
        );

        section_card(
            ui,
            "4. Hướng dẫn Up Source lên GitHub công khai & Chia phiên bản Release (1.0.0 -> 1.0.1 -> 1.2.0)",
            ACCENT_AMBER,
            "Bước 1: Tạo repo công khai trên GitHub (ví dụ: ds4n-ios-keymapper).\n\
             Bước 2: Đẩy mã nguồn lần đầu:\n\
               git init\n\
               git add .\n\
               git commit -m \"chore: initial release Ds4n iOS Keymapper v1.0.0\"\n\
               git branch -M main\n\
               git remote add origin https://github.com/<TEN_BAN>/ds4n-ios-keymapper.git\n\
               git push -u origin main\n\
             Bước 3: Phát hành bản Release tự động kèm file .exe & .ipa (GitHub Actions):\n\
               • Bản đầu tiên (1.0.0): git tag v1.0.0 && git push origin v1.0.0\n\
               • Bản vá lỗi nhỏ (1.0.1): sửa version = \"1.0.1\" trong Cargo.toml -> commit -> git tag v1.0.1 && git push origin v1.0.1\n\
               • Bản cập nhật lớn (1.2.0): sửa version = \"1.2.0\" trong Cargo.toml -> commit -> git tag v1.2.0 && git push origin v1.2.0\n\
             -> Workflow .github/workflows/release.yml sẽ tự động biên dịch file .exe (Windows) và .ipa (macOS) rồi đính kèm vào mục Releases trên GitHub công khai!",
        );

        ui.horizontal(|ui| {
            if ui.button("Tải Sideloadly").clicked() {
                open_url_in_browser("https://sideloadly.io/");
            }
            if ui.button("Mở trang GitHub Docs Releases").clicked() {
                open_url_in_browser("https://docs.github.com/en/repositories/releasing-projects-on-github/managing-releases-in-a-repository");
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
                        .size(20.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Phần mềm mã nguồn mở miễn phí, viết bằng Pure Rust cho cộng đồng và mục đích sử dụng cá nhân. Mọi bản sao hoặc bản chỉnh sửa (fork/modified) đều phải giữ nguyên giấy phép MIT và ghi nhận bản quyền của Ds4n.",
                )
                .size(13.0)
                .color(TEXT_MUTED),
            );
        });

        ui.add_space(10.0);

        card_frame().show(ui, |ui| {
            ui.label(
                RichText::new("Giấy Phép Mã Nguồn Mở — MIT License (Bắt buộc giữ attribution Ds4n)")
                    .size(15.5)
                    .strong()
                    .color(ACCENT_CYAN),
            );
            ui.add_space(6.0);
            egui::Frame::none()
                .fill(BG_CARD_ALT)
                .rounding(egui::Rounding::same(8.0))
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(include_str!("../../LICENSE"))
                            .monospace()
                            .size(12.0)
                            .color(TEXT_PRIMARY),
                    );
                });
        });
    });
}

fn section_card(ui: &mut egui::Ui, title: &str, color: egui::Color32, body: &str) {
    card_frame().show(ui, |ui| {
        ui.label(RichText::new(title).size(15.5).strong().color(color));
        ui.add_space(6.0);
        ui.label(RichText::new(body).size(12.8).color(TEXT_PRIMARY));
    });
    ui.add_space(8.0);
}
