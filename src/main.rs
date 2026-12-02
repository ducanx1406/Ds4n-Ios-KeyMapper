// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod input_engine;
mod models;
mod prereq;
mod theme;
mod ui;
mod usbmux;
mod wda_bridge;
mod wda_client;

use crate::input_engine::{load_all_profiles, InputEngine};
use crate::models::{
    AppPage, ConnectionMode, KeymapProfile, PrereqReport, APP_AUTHOR, APP_NAME, APP_VERSION,
};
use crate::prereq::run_full_prerequisite_check;
use crate::theme::{
    apply_ds4n_theme, badge, ACCENT_AMBER, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_VIOLET, BG_SURFACE,
    TEXT_MUTED, TEXT_PRIMARY,
};
use crate::ui::guide_view::{render_about_license, render_guide_and_docs};
use crate::ui::screen_view::{render_screen_view, ScreenViewAction, ScreenViewState};
use crate::ui::setup_gate::{render_setup_gate, SetupAction};
use crate::ui::transition::TransitionAnim;
use crate::usbmux::PortForwarderHandle;
use crate::wda_bridge::WdaBridgeHandle;
use crate::wda_client::MjpegStreamHandle;
use eframe::egui::{
    self, ColorImage, FontData, FontDefinitions, FontFamily, RichText, TextureHandle,
    TextureOptions, Vec2,
};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;

const LOCAL_WDA_PORT: u16 = 18100;
const LOCAL_MJPEG_PORT: u16 = 19100;
const LOGO_PNG_BYTES: &[u8] = include_bytes!("../assets/ds4n-logo.png");

struct Ds4nApp {
    page: AppPage,
    mode: ConnectionMode,
    prereq_report: PrereqReport,
    checking_prereq: bool,
    prereq_rx: Option<Receiver<PrereqReport>>,
    setup_unlocked: bool,
    locked_warning_msg: Option<String>,
    action_feedback: String,
    logo_texture: Option<TextureHandle>,

    transition: TransitionAnim,

    // USB port forwarders + MJPEG stream + Zero-CLI WDA bridge
    wda_forwarder: Option<PortForwarderHandle>,
    mjpeg_forwarder: Option<PortForwarderHandle>,
    mjpeg_stream: Option<MjpegStreamHandle>,
    wda_bridge: WdaBridgeHandle,
    auto_start_wda: bool,
    auto_wda_attempted: bool,

    // Keymapper & screen view state
    profiles: Vec<KeymapProfile>,
    active_profile_idx: usize,
    screen_state: ScreenViewState,
    input_engine: InputEngine,

    last_frame_instant: std::time::Instant,
    last_auto_scan_instant: std::time::Instant,
}

impl Ds4nApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_ds4n_theme(&cc.egui_ctx);
        configure_vietnamese_fonts(&cc.egui_ctx);
        let logo_texture = load_logo_texture(&cc.egui_ctx);

        let mut app = Self {
            page: AppPage::SetupGate,
            mode: ConnectionMode::UsbWda,
            prereq_report: PrereqReport::default(),
            checking_prereq: false,
            prereq_rx: None,
            setup_unlocked: false,
            locked_warning_msg: None,
            action_feedback: String::new(),
            logo_texture,
            transition: TransitionAnim::default(),
            wda_forwarder: None,
            mjpeg_forwarder: None,
            mjpeg_stream: None,
            wda_bridge: WdaBridgeHandle::default(),
            auto_start_wda: true,
            auto_wda_attempted: false,
            profiles: load_all_profiles(),
            active_profile_idx: 0,
            screen_state: ScreenViewState::default(),
            input_engine: InputEngine::default(),
            last_frame_instant: std::time::Instant::now(),
            last_auto_scan_instant: std::time::Instant::now(),
        };
        app.trigger_prereq_scan();
        app
    }

    fn trigger_prereq_scan(&mut self) {
        if self.checking_prereq {
            return;
        }
        self.checking_prereq = true;
        let (tx, rx) = mpsc::channel();
        self.prereq_rx = Some(rx);
        thread::spawn(move || {
            let report = run_full_prerequisite_check(LOCAL_WDA_PORT, LOCAL_MJPEG_PORT);
            let _ = tx.send(report);
        });
    }

    fn start_usb_forwarding(&mut self) {
        if let Some(dev) = self.prereq_report.devices.first() {
            let dev_id = dev.device_id;
            match (
                PortForwarderHandle::start(dev_id, LOCAL_WDA_PORT, 8100),
                PortForwarderHandle::start(dev_id, LOCAL_MJPEG_PORT, 9100),
            ) {
                (Ok(f1), Ok(f2)) => {
                    self.wda_forwarder = Some(f1);
                    self.mjpeg_forwarder = Some(f2);
                    self.action_feedback = format!(
                        "Đã bật USB Forward tới thiết bị #{dev_id}: :{LOCAL_WDA_PORT}->8100 & :{LOCAL_MJPEG_PORT}->9100. Đang quét lại..."
                    );
                    self.trigger_prereq_scan();
                }
                (Err(e), _) | (_, Err(e)) => {
                    self.action_feedback = format!("Không thể mở cổng USB forward: {e}");
                }
            }
        } else {
            self.action_feedback = "Chưa phát hiện iPhone qua USB để forward cổng.".to_string();
        }
    }

    fn stop_usb_forwarding(&mut self) {
        self.wda_forwarder = None;
        self.mjpeg_forwarder = None;
        self.action_feedback = "Đã tắt USB port forwarder.".to_string();
        self.trigger_prereq_scan();
    }

    fn begin_unlock_transition(&mut self) {
        self.setup_unlocked = true;
        self.locked_warning_msg = None;
        if self.mode == ConnectionMode::UsbWda {
            if self.wda_forwarder.is_none() && !self.prereq_report.devices.is_empty() {
                self.start_usb_forwarding();
            }
            if let Some((w, h)) = crate::wda_client::WdaClient::new(LOCAL_WDA_PORT).fetch_window_size() {
                let prof = &mut self.profiles[self.active_profile_idx];
                prof.ios_width_pt = w;
                prof.ios_height_pt = h;
            }
        }
        self.mjpeg_stream = Some(MjpegStreamHandle::start(LOCAL_MJPEG_PORT, self.mode));
        self.transition.start(self.mode);
    }
}

impl eframe::App for Ds4nApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now_inst = std::time::Instant::now();
        let dt = (now_inst - self.last_frame_instant).as_secs_f32().clamp(0.001, 0.1);
        self.last_frame_instant = now_inst;
        let now_sec = ctx.input(|i| i.time);

        // Poll async prerequisite check result
        if let Some(ref rx) = self.prereq_rx {
            if let Ok(report) = rx.try_recv() {
                self.prereq_report = report;
                self.checking_prereq = false;
                self.prereq_rx = None;
                self.last_auto_scan_instant = std::time::Instant::now();

                // Auto-start (or re-bind if iPhone device_id changed) USB port forwarding
                if let Some(dev) = self.prereq_report.devices.first() {
                    let dev_id = dev.device_id;
                    let need_restart = self
                        .wda_forwarder
                        .as_ref()
                        .is_none_or(|f| f.device_id != dev_id);
                    if need_restart {
                        self.wda_forwarder = None;
                        self.mjpeg_forwarder = None;
                        if let (Ok(f1), Ok(f2)) = (
                            PortForwarderHandle::start(dev_id, LOCAL_WDA_PORT, 8100),
                            PortForwarderHandle::start(dev_id, LOCAL_MJPEG_PORT, 9100),
                        ) {
                            self.wda_forwarder = Some(f1);
                            self.mjpeg_forwarder = Some(f2);
                            self.action_feedback = format!(
                                "Tự động bật USB Forward thiết bị #{dev_id} (:{LOCAL_WDA_PORT}->8100 & :{LOCAL_MJPEG_PORT}->9100)."
                            );
                        }
                    }
                } else {
                    self.wda_forwarder = None;
                    self.mjpeg_forwarder = None;
                }

                // Auto-launch WDA silently once when iPhone is plugged in & WDA is not yet running
                if self.auto_start_wda
                    && !self.auto_wda_attempted
                    && self.mode == ConnectionMode::UsbWda
                    && !self.prereq_report.devices.is_empty()
                    && !self.prereq_report.is_ready_for(ConnectionMode::UsbWda)
                {
                    self.auto_wda_attempted = true;
                    self.wda_bridge.start();
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
        } else if self.page == AppPage::SetupGate
            && self.mode == ConnectionMode::UsbWda
            && !self.prereq_report.is_ready_for(self.mode)
            && self.last_auto_scan_instant.elapsed() >= std::time::Duration::from_secs(2)
        {
            self.trigger_prereq_scan();
        }

        // Input engine tick when viewing ScreenView
        if self.page == AppPage::ScreenView && !self.screen_state.edit_mode {
            let win_center = ctx.input(|i| {
                let r = i.viewport().outer_rect.unwrap_or_else(|| ctx.screen_rect());
                (r.center().x as i32, r.center().y as i32)
            });
            let active_profile = &self.profiles[self.active_profile_idx];
            self.input_engine.tick(
                now_sec,
                active_profile,
                self.mode,
                LOCAL_WDA_PORT,
                win_center,
            );
            ctx.request_repaint();
        } else if self.page == AppPage::ScreenView && self.mode == ConnectionMode::SimulationDemo {
            // Keep simulation ripples & drones animating smoothly at 60 FPS
            ctx.request_repaint();
        }

        // Top Navigation Bar
        egui::TopBottomPanel::top("ds4n_top_nav")
            .frame(
                egui::Frame::none()
                    .fill(BG_SURFACE)
                    .inner_margin(egui::Margin::symmetric(14.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(ref tex) = self.logo_texture {
                        ui.add(
                            egui::Image::new((tex.id(), Vec2::splat(26.0)))
                                .rounding(egui::Rounding::same(6.0)),
                        );
                    }
                    ui.label(
                        RichText::new("Ds4n")
                            .size(19.0)
                            .strong()
                            .color(ACCENT_CYAN),
                    );
                    ui.label(
                        RichText::new("iOS Keymapper")
                            .size(17.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    badge(ui, &format!("v{APP_VERSION}"), ACCENT_VIOLET);

                    ui.separator();

                    if ui
                        .selectable_label(
                            self.page == AppPage::SetupGate,
                            "1. Cài đặt & Xác thực",
                        )
                        .clicked()
                    {
                        self.page = AppPage::SetupGate;
                    }

                    let screen_label = if self.setup_unlocked && self.prereq_report.is_ready_for(self.mode) {
                        "2. View Màn & Map Phím (Đã mở)"
                    } else {
                        "2. View Màn & Map Phím (Đang khóa)"
                    };
                    if ui
                        .selectable_label(self.page == AppPage::ScreenView, screen_label)
                        .clicked()
                    {
                        if self.setup_unlocked && self.prereq_report.is_ready_for(self.mode) {
                            self.page = AppPage::ScreenView;
                            self.locked_warning_msg = None;
                        } else {
                            self.page = AppPage::SetupGate;
                            self.locked_warning_msg = Some(
                                "Giao diện View Màn đang bị khóa! Vui lòng xác nhận đủ các thành phần ở bước Cài đặt & Xác thực và nhấn nút Mở Khóa bên dưới.".to_string(),
                            );
                        }
                    }

                    if ui
                        .selectable_label(self.page == AppPage::GuideAndDocs, "3. Hướng dẫn A-Z")
                        .clicked()
                    {
                        self.page = AppPage::GuideAndDocs;
                    }

                    if ui
                        .selectable_label(self.page == AppPage::AboutLicense, "4. Bản quyền Ds4n")
                        .clicked()
                    {
                        self.page = AppPage::AboutLicense;
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("Tác giả: {APP_AUTHOR} | MIT License"))
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                        if self.setup_unlocked {
                            badge(ui, self.mode.short_badge(), ACCENT_EMERALD);
                        } else {
                            badge(ui, "SETUP GATE", ACCENT_AMBER);
                        }
                    });
                });
            });

        // Main Central Panel
        egui::CentralPanel::default().show(ctx, |ui| match self.page {
            AppPage::SetupGate => {
                let forwarding_active =
                    self.wda_forwarder.is_some() || self.mjpeg_forwarder.is_some();
                let bridge_snapshot = self.wda_bridge.snapshot();
                let act = render_setup_gate(
                    ui,
                    &self.prereq_report,
                    self.checking_prereq,
                    &mut self.mode,
                    forwarding_active,
                    LOCAL_WDA_PORT,
                    LOCAL_MJPEG_PORT,
                    &mut self.auto_start_wda,
                    &bridge_snapshot,
                    &mut self.action_feedback,
                    self.locked_warning_msg.as_deref(),
                );
                match act {
                    SetupAction::RecheckSystem => self.trigger_prereq_scan(),
                    SetupAction::StartUsbForwarding => self.start_usb_forwarding(),
                    SetupAction::StopUsbForwarding => self.stop_usb_forwarding(),
                    SetupAction::StartWdaBridge => self.wda_bridge.start(),
                    SetupAction::StopWdaBridge => self.wda_bridge.stop(),
                    SetupAction::EnterScreenView => self.begin_unlock_transition(),
                    SetupAction::OpenFullGuide => self.page = AppPage::GuideAndDocs,
                    SetupAction::None => {}
                }
            }
            AppPage::ScreenView => {
                let win_center = ctx.input(|i| {
                    let r = i.viewport().outer_rect.unwrap_or_else(|| ctx.screen_rect());
                    (r.center().x as i32, r.center().y as i32)
                });
                let act = render_screen_view(
                    ctx,
                    ui,
                    &mut self.screen_state,
                    &mut self.profiles,
                    self.active_profile_idx,
                    self.mode,
                    &mut self.input_engine,
                    self.mjpeg_stream.as_ref(),
                    now_sec,
                    win_center,
                );
                match act {
                    ScreenViewAction::BackToSetupGate => {
                        self.mjpeg_stream = None;
                        self.page = AppPage::SetupGate;
                    }
                    ScreenViewAction::SelectProfile(idx) => {
                        self.active_profile_idx = idx;
                        self.screen_state.selected_node_idx = Some(0);
                    }
                    ScreenViewAction::CreateProfile(name) => {
                        let mut p = KeymapProfile::pubg_preset();
                        p.name = name.clone();
                        p.game_title = name;
                        self.profiles.push(p);
                        self.active_profile_idx = self.profiles.len() - 1;
                        self.screen_state.selected_node_idx = Some(0);
                    }
                    ScreenViewAction::None => {}
                }
            }
            AppPage::GuideAndDocs => render_guide_and_docs(ui),
            AppPage::AboutLicense => render_about_license(ui),
        });

        // Animated Transition Overlay
        if self.transition.update_and_render(ctx, dt) {
            self.page = AppPage::ScreenView;
        }
    }
}

fn configure_vietnamese_fonts(ctx: &egui::Context) {
    let candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\tahoma.ttf",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = FontDefinitions::default();
            fonts
                .font_data
                .insert("ds4n_ui".to_owned(), FontData::from_owned(bytes));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "ds4n_ui".to_owned());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .push("ds4n_ui".to_owned());
            ctx.set_fonts(fonts);
            break;
        }
    }
}

fn load_logo_texture(ctx: &egui::Context) -> Option<TextureHandle> {
    let img = image::load_from_memory(LOGO_PNG_BYTES).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let color_img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &img.into_raw());
    Some(ctx.load_texture("ds4n_brand_logo", color_img, TextureOptions::LINEAR))
}

fn generate_ds4n_icon() -> egui::IconData {
    if let Ok(img) = image::load_from_memory(LOGO_PNG_BYTES) {
        let resized = img
            .resize_exact(128, 128, image::imageops::FilterType::Lanczos3)
            .to_rgba8();
        let (w, h) = resized.dimensions();
        return egui::IconData {
            rgba: resized.into_raw(),
            width: w,
            height: h,
        };
    }
    egui::IconData {
        rgba: vec![0; 64 * 64 * 4],
        width: 64,
        height: 64,
    }
}

fn main() -> eframe::Result<()> {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("{APP_NAME} v{APP_VERSION} — by {APP_AUTHOR}"))
            .with_inner_size([1240.0, 780.0])
            .with_min_inner_size([960.0, 620.0])
            .with_icon(Arc::new(generate_ds4n_icon())),
        ..Default::default()
    };

    eframe::run_native(
        APP_NAME,
        native_options,
        Box::new(|cc| Ok(Box::new(Ds4nApp::new(cc)))),
    )
}
