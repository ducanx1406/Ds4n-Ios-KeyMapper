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

use crate::input_engine::{
    load_all_profiles, save_profile_to_disk, InputEngine, WindowInputState,
};
use crate::models::{
    AppPage, ConnectionMode, KeymapProfile, PerformanceSettings, PrereqReport, APP_AUTHOR,
    APP_NAME, APP_VERSION,
};
use crate::prereq::run_full_prerequisite_check;
use crate::theme::{
    apply_ds4n_theme, badge, ACCENT_AMBER, ACCENT_CYAN, ACCENT_EMERALD, BG_CARD_ALT, BG_PRIMARY,
    BG_SURFACE, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::ui::guide_view::{render_about_license, render_guide_and_docs};
use crate::ui::screen_view::{
    render_screen_view, KeyCaptureTarget, RightDrawer, ScreenViewAction, ScreenViewState,
};
use crate::ui::setup_gate::{render_setup_gate, SetupAction};
use crate::ui::transition::TransitionAnim;
use crate::usbmux::PortForwarderHandle;
use crate::wda_bridge::WdaBridgeHandle;
use crate::wda_client::{MjpegStreamHandle, WdaClient};
use eframe::egui::{
    self, Color32, ColorImage, CursorGrab, FontData, FontDefinitions, FontFamily, RichText,
    Stroke, TextureHandle, TextureOptions, Vec2, ViewportCommand,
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

    // Keymapper, performance settings & screen view state
    profiles: Vec<KeymapProfile>,
    active_profile_idx: usize,
    screen_state: ScreenViewState,
    input_engine: InputEngine,
    perf_settings: PerformanceSettings,
    window_size_rx: Option<Receiver<(u32, u32)>>,

    // Smooth FPS meter & cursor grab sync
    last_frame_instant: std::time::Instant,
    last_auto_scan_instant: std::time::Instant,
    ui_fps_smoothed: f32,
    applied_cursor_lock: bool,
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
            perf_settings: PerformanceSettings::default(),
            window_size_rx: None,
            last_frame_instant: std::time::Instant::now(),
            last_auto_scan_instant: std::time::Instant::now(),
            ui_fps_smoothed: 60.0,
            applied_cursor_lock: false,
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
                        "Forward thiết bị #{dev_id}: :{LOCAL_WDA_PORT}->8100 & :{LOCAL_MJPEG_PORT}->9100."
                    );
                    self.trigger_prereq_scan();
                }
                (Err(e), _) | (_, Err(e)) => {
                    self.action_feedback = format!("Lỗi mở cổng USB forward: {e}");
                }
            }
        } else {
            self.action_feedback = "Chưa thấy iPhone qua USB.".to_string();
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
            // Non-blocking background sync for WDA window size & 60FPS performance tuning
            let perf_clone = self.perf_settings.clone();
            let (tx, rx) = mpsc::channel();
            self.window_size_rx = Some(rx);
            thread::spawn(move || {
                let client = WdaClient::new(LOCAL_WDA_PORT);
                if let Some(sz) = client.fetch_window_size() {
                    let _ = tx.send(sz);
                }
                let _ = client.apply_performance_settings(&perf_clone);
            });
            self.input_engine
                .apply_wda_performance(&self.perf_settings, self.mode, LOCAL_WDA_PORT);
        }
        self.mjpeg_stream = Some(MjpegStreamHandle::start(LOCAL_MJPEG_PORT, self.mode));
        self.transition.start(self.mode);
    }

    fn sync_cursor_visibility(&mut self, ctx: &egui::Context) {
        let should_lock = self.page == AppPage::ScreenView && self.input_engine.cursor_locked;
        if should_lock != self.applied_cursor_lock {
            self.applied_cursor_lock = should_lock;
            ctx.send_viewport_cmd(ViewportCommand::CursorVisible(!should_lock));
            ctx.send_viewport_cmd(ViewportCommand::CursorGrab(if should_lock {
                CursorGrab::Locked
            } else {
                CursorGrab::None
            }));
        }
    }

    fn save_screenshot(&mut self) {
        if let Some(ref stream) = self.mjpeg_stream {
            let guard = stream.latest_frame.lock().unwrap();
            if guard.frame_count > 0 && !guard.pixels.is_empty() {
                let dir = dirs::picture_dir()
                    .unwrap_or_else(|| std::path::PathBuf::from("."))
                    .join("Ds4n-Screenshots");
                let _ = std::fs::create_dir_all(&dir);
                let filename = format!(
                    "ds4n_{}.png",
                    chrono::Local::now().format("%Y%m%d_%H%M%S")
                );
                let path = dir.join(filename);
                if let Some(img_buf) = image::RgbaImage::from_raw(
                    guard.width as u32,
                    guard.height as u32,
                    guard.pixels.clone(),
                ) {
                    match img_buf.save(&path) {
                        Ok(_) => {
                            self.screen_state.save_status =
                                format!("Đã lưu ảnh: {}", path.display());
                        }
                        Err(e) => {
                            self.screen_state.save_status = format!("Lỗi lưu ảnh: {e}");
                        }
                    }
                }
                return;
            }
        }
        self.screen_state.save_status = "Chưa có khung hình iOS để chụp.".to_string();
    }
}

impl eframe::App for Ds4nApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now_inst = std::time::Instant::now();
        let dt_raw = (now_inst - self.last_frame_instant).as_secs_f32().max(0.0001);
        let dt = dt_raw.clamp(0.001, 0.1);
        self.last_frame_instant = now_inst;
        let inst_fps = (1.0 / dt_raw).clamp(1.0, 240.0);
        self.ui_fps_smoothed = self.ui_fps_smoothed * 0.90 + inst_fps * 0.10;
        let now_sec = ctx.input(|i| i.time);

        // Apply async WDA window size when received
        if let Some(ref rx) = self.window_size_rx {
            if let Ok((w, h)) = rx.try_recv() {
                let prof = &mut self.profiles[self.active_profile_idx];
                prof.ios_width_pt = w;
                prof.ios_height_pt = h;
                self.window_size_rx = None;
            }
        }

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
                                "Tự bật USB Forward #{dev_id} (:{LOCAL_WDA_PORT}->8100 & :{LOCAL_MJPEG_PORT}->9100)."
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

        // Input engine tick when on ScreenView (and not currently capturing a keybind or editing text)
        if self.page == AppPage::ScreenView {
            let win_center = ctx.input(|i| {
                let r = i.viewport().outer_rect.unwrap_or_else(|| ctx.screen_rect());
                (r.center().x as i32, r.center().y as i32)
            });
            let focused = ctx.input(|i| i.focused);
            let allow_hotkey = self.screen_state.capturing_key == KeyCaptureTarget::None
                && self.screen_state.drawer != RightDrawer::Controls;
            let (visual_rotate_deg, raw_stream_portrait) =
                self.screen_state.effective_rotation(self.mode);
            let active_profile = &self.profiles[self.active_profile_idx];

            self.input_engine.tick(
                now_sec,
                active_profile,
                self.mode,
                LOCAL_WDA_PORT,
                WindowInputState {
                    center_screen_px: win_center,
                    focused,
                    allow_toggle_hotkey: allow_hotkey,
                    visual_rotate_deg,
                    raw_stream_portrait,
                },
            );
            // Keep video stream & FPS counter refreshing smoothly
            ctx.request_repaint();
        }

        self.sync_cursor_visibility(ctx);

        // Single Ultra-Slim BlueStacks-style Top Bar (~32px)
        let profile_names: Vec<String> = self.profiles.iter().map(|p| p.name.clone()).collect();
        egui::TopBottomPanel::top("ds4n_top_nav")
            .frame(
                egui::Frame::none()
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(10.0, 5.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(ref tex) = self.logo_texture {
                        ui.add(
                            egui::Image::new((tex.id(), Vec2::splat(19.0)))
                                .rounding(egui::Rounding::same(4.0)),
                        );
                    }
                    ui.label(
                        RichText::new("Ds4n")
                            .size(14.5)
                            .strong()
                            .color(ACCENT_CYAN),
                    );
                    ui.label(
                        RichText::new(format!("Player {APP_VERSION}"))
                            .size(13.0)
                            .color(TEXT_PRIMARY),
                    );

                    ui.separator();

                    if ui
                        .selectable_label(self.page == AppPage::SetupGate, "Kết nối")
                        .clicked()
                    {
                        self.input_engine.cursor_locked = false;
                        self.page = AppPage::SetupGate;
                    }

                    let unlocked_ok =
                        self.setup_unlocked && self.prereq_report.is_ready_for(self.mode);
                    let screen_label = if unlocked_ok {
                        "View Màn"
                    } else {
                        "View Màn 🔒"
                    };
                    if ui
                        .selectable_label(self.page == AppPage::ScreenView, screen_label)
                        .clicked()
                    {
                        if unlocked_ok {
                            self.page = AppPage::ScreenView;
                            self.locked_warning_msg = None;
                        } else {
                            self.page = AppPage::SetupGate;
                            self.locked_warning_msg = Some(
                                "Chưa mở khóa View Màn! Vui lòng hoàn tất kết nối hoặc chọn Sandbox 60 FPS."
                                    .to_string(),
                            );
                        }
                    }

                    if ui
                        .selectable_label(self.page == AppPage::GuideAndDocs, "Hướng dẫn")
                        .clicked()
                    {
                        self.input_engine.cursor_locked = false;
                        self.page = AppPage::GuideAndDocs;
                    }

                    if ui
                        .selectable_label(self.page == AppPage::AboutLicense, "Bản quyền")
                        .clicked()
                    {
                        self.input_engine.cursor_locked = false;
                        self.page = AppPage::AboutLicense;
                    }

                    if self.page == AppPage::ScreenView {
                        ui.separator();
                        let cur_name = self.profiles[self.active_profile_idx].name.clone();
                        egui::ComboBox::from_id_salt("top_profile_selector")
                            .selected_text(cur_name)
                            .width(145.0)
                            .show_ui(ui, |ui| {
                                for (idx, pname) in profile_names.iter().enumerate() {
                                    if ui
                                        .selectable_label(idx == self.active_profile_idx, pname)
                                        .clicked()
                                    {
                                        self.active_profile_idx = idx;
                                        self.screen_state.selected_node_idx = Some(0);
                                    }
                                }
                            });
                        if ui.small_button("Lưu").clicked() {
                            match save_profile_to_disk(&self.profiles[self.active_profile_idx]) {
                                Ok(p) => {
                                    self.screen_state.save_status =
                                        format!("Đã lưu {}", p.display());
                                }
                                Err(e) => self.screen_state.save_status = e,
                            }
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.page == AppPage::ScreenView {
                            let win_center = ctx.input(|i| {
                                let r =
                                    i.viewport().outer_rect.unwrap_or_else(|| ctx.screen_rect());
                                (r.center().x as i32, r.center().y as i32)
                            });
                            let prof = &self.profiles[self.active_profile_idx];
                            let lock_txt = if self.input_engine.cursor_locked {
                                format!("🎯 KHÓA CHUỘT [{}]", prof.toggle_aim_key)
                            } else {
                                format!("👆 Chuột=Ngón tay | [{}] FPS", prof.toggle_aim_key)
                            };
                            let lock_btn = egui::Button::new(
                                RichText::new(lock_txt).size(11.0).strong().color(
                                    if self.input_engine.cursor_locked {
                                        Color32::BLACK
                                    } else {
                                        ACCENT_CYAN
                                    },
                                ),
                            )
                            .fill(if self.input_engine.cursor_locked {
                                ACCENT_EMERALD
                            } else {
                                BG_CARD_ALT
                            });
                            if ui.add(lock_btn).clicked() {
                                let next = !self.input_engine.cursor_locked;
                                if next {
                                    self.screen_state.drawer = RightDrawer::None;
                                }
                                self.input_engine.set_cursor_locked(
                                    next,
                                    self.mode,
                                    prof,
                                    win_center,
                                );
                            }
                        } else {
                            ui.label(
                                RichText::new(format!("{APP_AUTHOR} • MIT"))
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                        }

                        if self.setup_unlocked {
                            badge(ui, self.mode.short_badge(), ACCENT_EMERALD);
                        } else {
                            badge(ui, "SETUP", ACCENT_AMBER);
                        }
                    });
                });
            });

        // Main Central Panel (Zero-margin edge-to-edge on ScreenView!)
        let central_frame = egui::Frame::none()
            .fill(BG_PRIMARY)
            .inner_margin(if self.page == AppPage::ScreenView {
                egui::Margin::same(0.0)
            } else {
                egui::Margin::same(10.0)
            });

        egui::CentralPanel::default()
            .frame(central_frame)
            .show(ctx, |ui| match self.page {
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
                        &mut self.perf_settings,
                        self.ui_fps_smoothed,
                        LOCAL_WDA_PORT,
                        now_sec,
                        win_center,
                    );
                    match act {
                        ScreenViewAction::CreateProfile(name) => {
                            let mut p = KeymapProfile::free_fire_preset();
                            p.name = name.clone();
                            p.game_title = name;
                            self.profiles.push(p);
                            self.active_profile_idx = self.profiles.len() - 1;
                            self.screen_state.selected_node_idx = Some(0);
                        }
                        ScreenViewAction::ResetPreset => {
                            let cur_name = self.profiles[self.active_profile_idx].name.clone();
                            let replacement = KeymapProfile::presets()
                                .into_iter()
                                .find(|p| p.name == cur_name)
                                .unwrap_or_else(KeymapProfile::free_fire_preset);
                            self.profiles[self.active_profile_idx] = replacement;
                            self.screen_state.selected_node_idx = Some(0);
                            self.screen_state.save_status =
                                "Đã khôi phục bố cục phím mặc định!".to_string();
                        }
                        ScreenViewAction::ApplyPerformanceSettings => {
                            self.input_engine.apply_wda_performance(
                                &self.perf_settings,
                                self.mode,
                                LOCAL_WDA_PORT,
                            );
                            self.screen_state.save_status = format!(
                                "Đã áp dụng {} FPS / Scale {}% / JPEG {}% lên WDA!",
                                self.perf_settings.target_fps,
                                self.perf_settings.mjpeg_scale_pct,
                                self.perf_settings.mjpeg_quality
                            );
                        }
                        ScreenViewAction::TakeScreenshot => self.save_screenshot(),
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
            .with_title(format!("{APP_NAME} {APP_VERSION} — by {APP_AUTHOR}"))
            .with_inner_size([1240.0, 760.0])
            .with_min_inner_size([920.0, 580.0])
            .with_icon(Arc::new(generate_ds4n_icon())),
        ..Default::default()
    };

    eframe::run_native(
        APP_NAME,
        native_options,
        Box::new(|cc| Ok(Box::new(Ds4nApp::new(cc)))),
    )
}
