// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.
//
// WebDriverAgent (WDA) HTTP touch dispatcher + MJPEG live frame decoder +
// Interactive Virtual iOS Game Canvas renderer for Sandbox/Simulation testing.

use crate::models::{ConnectionMode, PerformanceSettings, TouchFeedbackRipple};
use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct FrameBuffer {
    pub width: usize,
    pub height: usize,
    /// RGBA8 pixels
    pub pixels: Vec<u8>,
    pub frame_count: u64,
    pub fps: f32,
    pub source_label: String,
    pub last_error: Option<String>,
}

impl Default for FrameBuffer {
    fn default() -> Self {
        Self {
            width: 844,
            height: 390,
            pixels: vec![0; 844 * 390 * 4],
            frame_count: 0,
            fps: 0.0,
            source_label: "Chưa khởi tạo luồng".to_string(),
            last_error: None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum TouchCommand {
    /// Complete atomic tap (`pointerMove -> pointerDown -> pause(30ms) -> pointerUp`)
    Tap {
        x_pt: f32,
        y_pt: f32,
    },
    /// Complete atomic hold-tap (`pointerMove -> pointerDown -> pause(duration_ms) -> pointerUp`)
    HoldTap {
        x_pt: f32,
        y_pt: f32,
        duration_ms: u32,
    },
    /// Complete atomic swipe/drag (`pointerMove(x1,y1) -> pointerDown -> pause -> pointerMove(x2,y2) -> pointerUp`)
    Swipe {
        x1_pt: f32,
        y1_pt: f32,
        x2_pt: f32,
        y2_pt: f32,
        hold_ms: u32,
        duration_ms: u32,
    },
    SetOrientation {
        landscape: bool,
    },
    ApplyPerformance(PerformanceSettings),
    HomeButton,
}

pub struct WdaClient {
    base_url: String,
    session_id: Mutex<Option<String>>,
    agent: ureq::Agent,
}

impl WdaClient {
    pub fn new(wda_port: u16) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_millis(600))
            .timeout(Duration::from_millis(2000))
            .build();
        Self {
            base_url: format!("http://127.0.0.1:{wda_port}"),
            session_id: Mutex::new(None),
            agent,
        }
    }

    pub fn ensure_session(&self) -> Result<String, String> {
        {
            let guard = self.session_id.lock().unwrap();
            if let Some(ref sid) = *guard {
                return Ok(sid.clone());
            }
        }

        // First try /status to see if WDA already has an active sessionId
        if let Ok(resp) = self
            .agent
            .get(&format!("{}/status", self.base_url))
            .call()
        {
            if let Ok(json) = resp.into_json::<serde_json::Value>() {
                if let Some(sid) = json.get("sessionId").and_then(|v| v.as_str()) {
                    if !sid.is_empty() {
                        *self.session_id.lock().unwrap() = Some(sid.to_string());
                        return Ok(sid.to_string());
                    }
                }
            }
        }

        // Otherwise create a lightweight SpringBoard/current session
        let body = serde_json::json!({
            "capabilities": {
                "alwaysMatch": {
                    "platformName": "iOS"
                }
            }
        });
        let resp = self
            .agent
            .post(&format!("{}/session", self.base_url))
            .send_json(body)
            .map_err(|e| format!("WDA /session error: {e}"))?;
        let json = resp
            .into_json::<serde_json::Value>()
            .map_err(|e| format!("WDA /session json error: {e}"))?;

        let sid = json
            .get("sessionId")
            .and_then(|v| v.as_str())
            .or_else(|| {
                json.get("value")
                    .and_then(|v| v.get("sessionId"))
                    .and_then(|v| v.as_str())
            })
            .ok_or_else(|| "WDA không trả về sessionId".to_string())?
            .to_string();

        *self.session_id.lock().unwrap() = Some(sid.clone());
        Ok(sid)
    }

    pub fn apply_performance_settings(&self, perf: &PerformanceSettings) -> Result<(), String> {
        let sid = self.ensure_session()?;
        let url = format!("{}/session/{sid}/appium/settings", self.base_url);
        let body = serde_json::json!({
            "settings": {
                "mjpegServerFramerate": perf.target_fps.clamp(1, 60),
                "mjpegScalingFactor": perf.mjpeg_scale_pct.clamp(25, 100),
                "mjpegServerScreenshotQuality": perf.mjpeg_quality.clamp(10, 95),
                "waitForIdleTimeout": 0,
                "animationCoolOffTimeout": 0,
                "shouldWaitForQuiescence": false,
                "shouldUseCompactResponses": true
            }
        });
        self.agent
            .post(&url)
            .send_json(body)
            .map_err(|e| format!("WDA /appium/settings error: {e}"))?;
        Ok(())
    }

    fn classify_wda_error_body(prefix: &str, code: u16, body: &str) -> String {
        if body.contains("Not authorized for performing UI testing actions")
            || body.contains("point.x != INFINITY")
        {
            return "iPhone chặn chạm (Code=41): Cài Ds4nWDA-Runner.ipa bằng Sideloadly (Apple ID cá nhân, KHÔNG dùng cert Distribution) + bật Developer > UI Automation.".to_string();
        }
        format!("{prefix} (HTTP {code})")
    }

    fn format_ureq_error(prefix: &str, err: ureq::Error) -> String {
        match err {
            ureq::Error::Status(code, resp) => {
                let body = resp.into_string().unwrap_or_default();
                Self::classify_wda_error_body(prefix, code, &body)
            }
            other => format!("{prefix}: {other}"),
        }
    }

    pub fn press_home(&self) -> Result<(), String> {
        let url = format!("{}/wda/homescreen", self.base_url);
        self.agent
            .post(&url)
            .send_json(serde_json::json!({}))
            .map_err(|e| Self::format_ureq_error("WDA homescreen error", e))?;
        Ok(())
    }

    pub fn set_orientation(&self, landscape: bool) -> Result<(), String> {
        let sid = self.ensure_session()?;
        let url = format!("{}/session/{sid}/orientation", self.base_url);
        let orient = if landscape { "LANDSCAPE" } else { "PORTRAIT" };
        self.agent
            .post(&url)
            .send_json(serde_json::json!({ "orientation": orient }))
            .map_err(|e| Self::format_ureq_error("WDA orientation error", e))?;
        Ok(())
    }

    pub fn fetch_window_size(&self) -> Option<(u32, u32)> {
        let sid = self.ensure_session().ok()?;
        // WDA 16+ returns `screenSize` cleanly via /wda/screen (avoids 404 on /window/size)
        if let Ok(resp) = self
            .agent
            .get(&format!("{}/session/{sid}/wda/screen", self.base_url))
            .call()
        {
            if let Ok(json) = resp.into_json::<serde_json::Value>() {
                let sz = json.pointer("/value/screenSize");
                if let (Some(w), Some(h)) = (
                    sz.and_then(|s| s.get("width")).and_then(|v| v.as_f64()),
                    sz.and_then(|s| s.get("height")).and_then(|v| v.as_f64()),
                ) {
                    if w > 0.0 && h > 0.0 {
                        return Some((w as u32, h as u32));
                    }
                }
            }
        }
        let resp = self
            .agent
            .get(&format!("{}/session/{sid}/window/size", self.base_url))
            .call()
            .ok()?;
        let json = resp.into_json::<serde_json::Value>().ok()?;
        let val = json.get("value").unwrap_or(&json);
        let w = val.get("width")?.as_f64()? as u32;
        let h = val.get("height")?.as_f64()? as u32;
        if w > 0 && h > 0 {
            Some((w, h))
        } else {
            None
        }
    }

    fn build_w3c_actions_payload(cmd: &TouchCommand) -> serde_json::Value {
        match cmd {
            TouchCommand::Tap { x_pt, y_pt } => serde_json::json!({
                "actions": [{
                    "type": "pointer",
                    "id": "finger1",
                    "parameters": { "pointerType": "touch" },
                    "actions": [
                        { "type": "pointerMove", "duration": 0, "origin": "viewport", "x": x_pt.round() as i32, "y": y_pt.round() as i32 },
                        { "type": "pointerDown", "button": 0 },
                        { "type": "pause", "duration": 30 },
                        { "type": "pointerUp", "button": 0 }
                    ]
                }]
            }),
            TouchCommand::HoldTap {
                x_pt,
                y_pt,
                duration_ms,
            } => serde_json::json!({
                "actions": [{
                    "type": "pointer",
                    "id": "finger1",
                    "parameters": { "pointerType": "touch" },
                    "actions": [
                        { "type": "pointerMove", "duration": 0, "origin": "viewport", "x": x_pt.round() as i32, "y": y_pt.round() as i32 },
                        { "type": "pointerDown", "button": 0 },
                        { "type": "pause", "duration": (*duration_ms).max(30) },
                        { "type": "pointerUp", "button": 0 }
                    ]
                }]
            }),
            TouchCommand::Swipe {
                x1_pt,
                y1_pt,
                x2_pt,
                y2_pt,
                hold_ms,
                duration_ms,
            } => serde_json::json!({
                "actions": [{
                    "type": "pointer",
                    "id": "finger1",
                    "parameters": { "pointerType": "touch" },
                    "actions": [
                        { "type": "pointerMove", "duration": 0, "origin": "viewport", "x": x1_pt.round() as i32, "y": y1_pt.round() as i32 },
                        { "type": "pointerDown", "button": 0 },
                        { "type": "pause", "duration": (*hold_ms).max(8) },
                        { "type": "pointerMove", "duration": (*duration_ms).max(20), "origin": "viewport", "x": x2_pt.round() as i32, "y": y2_pt.round() as i32 },
                        { "type": "pointerUp", "button": 0 }
                    ]
                }]
            }),
            TouchCommand::SetOrientation { .. }
            | TouchCommand::ApplyPerformance(_)
            | TouchCommand::HomeButton => serde_json::json!({}),
        }
    }

    pub fn dispatch(&self, cmd: &TouchCommand) -> Result<(), String> {
        match cmd {
            TouchCommand::ApplyPerformance(perf) => return self.apply_performance_settings(perf),
            TouchCommand::HomeButton => return self.press_home(),
            TouchCommand::SetOrientation { landscape } => return self.set_orientation(*landscape),
            _ => {}
        }

        let payload = Self::build_w3c_actions_payload(cmd);

        // Retry once ONLY if cached WDA sessionId became stale (404 / transport), not on 500 Code=41
        for attempt in 0..2 {
            let sid = self.ensure_session()?;
            let url = format!("{}/session/{sid}/actions", self.base_url);
            match self.agent.post(&url).send_json(payload.clone()) {
                Ok(_) => return Ok(()),
                Err(e) => {
                    let is_status_500 = matches!(&e, ureq::Error::Status(500, _));
                    let formatted = Self::format_ureq_error("WDA touch error", e);
                    if is_status_500 {
                        return Err(formatted);
                    }
                    *self.session_id.lock().unwrap() = None;
                    if attempt == 0 {
                        continue;
                    }
                    return Err(formatted);
                }
            }
        }
        Ok(())
    }
}

/// Background MJPEG stream receiver connecting to WDA's MJPEG server (e.g. http://127.0.0.1:19100).
pub struct MjpegStreamHandle {
    running: Arc<AtomicBool>,
    pub latest_frame: Arc<Mutex<FrameBuffer>>,
}

impl MjpegStreamHandle {
    pub fn start(mjpeg_port: u16, mode: ConnectionMode) -> Self {
        let running = Arc::new(AtomicBool::new(true));
        let latest_frame = Arc::new(Mutex::new(FrameBuffer::default()));

        if mode == ConnectionMode::UsbWda {
            let run_flag = Arc::clone(&running);
            let frame_arc = Arc::clone(&latest_frame);
            thread::spawn(move || {
                mjpeg_worker_loop(mjpeg_port, run_flag, frame_arc);
            });
        }

        Self {
            running,
            latest_frame,
        }
    }

    /// Uploads a new egui texture ONLY when frame_count advances, avoiding 6MB/frame clones.
    pub fn sync_texture_and_stats(
        &self,
        ctx: &eframe::egui::Context,
        tex: &mut Option<eframe::egui::TextureHandle>,
        last_uploaded: &mut u64,
    ) -> (usize, usize, f32, u64, String) {
        let guard = self.latest_frame.lock().unwrap();
        if guard.frame_count > 0 && guard.frame_count != *last_uploaded && !guard.pixels.is_empty() {
            let img = eframe::egui::ColorImage::from_rgba_unmultiplied(
                [guard.width, guard.height],
                &guard.pixels,
            );
            let handle = tex.get_or_insert_with(|| {
                ctx.load_texture(
                    "ios_mjpeg_frame",
                    img.clone(),
                    eframe::egui::TextureOptions::LINEAR,
                )
            });
            handle.set(img, eframe::egui::TextureOptions::LINEAR);
            *last_uploaded = guard.frame_count;
        }
        (
            guard.width,
            guard.height,
            guard.fps,
            guard.frame_count,
            guard.source_label.clone(),
        )
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

impl Drop for MjpegStreamHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

fn mjpeg_worker_loop(port: u16, running: Arc<AtomicBool>, frame_arc: Arc<Mutex<FrameBuffer>>) {
    let url = format!("http://127.0.0.1:{port}");
    while running.load(Ordering::Relaxed) {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_millis(800))
            .build();
        match agent.get(&url).call() {
            Ok(resp) => {
                let mut reader = BufReader::new(resp.into_reader());
                let mut fps_timer = Instant::now();
                let mut frames_in_window = 0u32;

                while running.load(Ordering::Relaxed) {
                    match read_next_mjpeg_part(&mut reader) {
                        Ok(Some(jpeg_bytes)) => {
                            if let Ok(img) = image::load_from_memory_with_format(
                                &jpeg_bytes,
                                image::ImageFormat::Jpeg,
                            ) {
                                let rgba = img.to_rgba8();
                                let (w, h) = rgba.dimensions();
                                frames_in_window += 1;
                                let elapsed = fps_timer.elapsed().as_secs_f32();
                                let mut guard = frame_arc.lock().unwrap();
                                guard.width = w as usize;
                                guard.height = h as usize;
                                guard.pixels = rgba.into_raw();
                                guard.frame_count += 1;
                                guard.source_label = format!("WDA MJPEG :{port} ({w}x{h})");
                                guard.last_error = None;
                                if elapsed >= 1.0 {
                                    guard.fps = frames_in_window as f32 / elapsed;
                                    frames_in_window = 0;
                                    fps_timer = Instant::now();
                                }
                            }
                        }
                        Ok(None) => break,
                        Err(err) => {
                            let mut guard = frame_arc.lock().unwrap();
                            guard.last_error = Some(err);
                            break;
                        }
                    }
                }
            }
            Err(e) => {
                {
                    let mut guard = frame_arc.lock().unwrap();
                    guard.source_label = format!("Đang chờ MJPEG :{port}...");
                    guard.last_error = Some(format!("{e}"));
                }
                thread::sleep(Duration::from_millis(700));
            }
        }
    }
}

fn read_next_mjpeg_part<R: BufRead>(reader: &mut R) -> Result<Option<Vec<u8>>, String> {
    let mut line = String::new();
    let mut content_length: Option<usize> = None;

    // Read headers until blank line
    loop {
        line.clear();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| format!("MJPEG read header error: {e}"))?;
        if n == 0 {
            return Ok(None);
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if content_length.is_some() {
                break;
            }
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if let Some(val) = lower.strip_prefix("content-length:") {
            if let Ok(len) = val.trim().parse::<usize>() {
                content_length = Some(len);
            }
        }
    }

    let len = content_length.unwrap_or(0);
    if len == 0 || len > 16 * 1024 * 1024 {
        return Err(format!("Invalid MJPEG frame size: {len}"));
    }
    let mut buf = vec![0u8; len];
    reader
        .read_exact(&mut buf)
        .map_err(|e| format!("MJPEG read body error: {e}"))?;
    Ok(Some(buf))
}

/// Renders an interactive 60fps virtual iOS game screen in Simulation Mode so users can test
/// WASD joystick, Mouse Look camera pan, Fire/Skill taps, and overlay alignment without a device.
pub fn render_simulation_canvas(
    painter: &eframe::egui::Painter,
    rect: eframe::egui::Rect,
    time_sec: f64,
    cam_yaw: f32,
    cam_pitch: f32,
    joy_vec: (f32, f32),
    ripples: &[TouchFeedbackRipple],
) {
    use eframe::egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, Vec2};

    let horizon_offset = (cam_pitch * 90.0).clamp(-rect.height() * 0.35, rect.height() * 0.35);
    let horizon_y = rect.center().y + horizon_offset;

    // Sky gradient bands
    let sky_top = Color32::from_rgb(13, 25, 48);
    let sky_bot = Color32::from_rgb(28, 62, 102);
    let ground_top = Color32::from_rgb(20, 34, 28);
    let ground_bot = Color32::from_rgb(11, 18, 16);

    let sky_rect = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, horizon_y.max(rect.min.y)));
    painter.rect_filled(sky_rect, 0.0, sky_top);
    let glow_band = Rect::from_min_max(
        Pos2::new(rect.min.x, (horizon_y - 46.0).max(rect.min.y)),
        Pos2::new(rect.max.x, horizon_y.max(rect.min.y)),
    );
    painter.rect_filled(glow_band, 0.0, sky_bot);

    let ground_rect =
        Rect::from_min_max(Pos2::new(rect.min.x, horizon_y.min(rect.max.y)), rect.max);
    painter.rect_filled(ground_rect, 0.0, ground_bot);
    let ground_band = Rect::from_min_max(
        Pos2::new(rect.min.x, horizon_y.min(rect.max.y)),
        Pos2::new(rect.max.x, (horizon_y + 42.0).min(rect.max.y)),
    );
    painter.rect_filled(ground_band, 0.0, ground_top);

    // Perspective grid lines driven by cam_yaw + joy_vec
    let grid_color = Color32::from_rgba_unmultiplied(0, 229, 255, 32);
    let yaw_shift = (cam_yaw * 240.0) % 80.0;
    for i in -8..=8 {
        let x_top = rect.center().x + i as f32 * 40.0 - yaw_shift;
        let x_bot = rect.center().x + i as f32 * 130.0 - yaw_shift * 2.5;
        if x_top >= rect.min.x - 150.0 && x_top <= rect.max.x + 150.0 {
            painter.line_segment(
                [
                    Pos2::new(x_top.clamp(rect.min.x, rect.max.x), horizon_y),
                    Pos2::new(x_bot.clamp(rect.min.x, rect.max.x), rect.max.y),
                ],
                Stroke::new(1.0_f32, grid_color),
            );
        }
    }

    // Moving target drones in world space so Mouse Look feels responsive
    for idx in 0..3 {
        let base_angle = idx as f32 * 2.1 + (time_sec as f32) * 0.35;
        let rel_x = ((base_angle.sin() * 0.45 - cam_yaw * 0.35).rem_euclid(1.4)) - 0.2;
        if rel_x > 0.05 && rel_x < 0.95 {
            let tx = rect.min.x + rel_x * rect.width();
            let ty = horizon_y - 24.0 + (idx as f32 - 1.0) * 14.0;
            if rect.contains(Pos2::new(tx, ty)) {
                painter.circle_filled(
                    Pos2::new(tx, ty),
                    11.0,
                    Color32::from_rgba_unmultiplied(255, 82, 82, 180),
                );
                painter.circle_stroke(
                    Pos2::new(tx, ty),
                    16.0,
                    Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 190, 92, 160)),
                );
            }
        }
    }

    // Center FPS crosshair
    let c = rect.center();
    let cross = Color32::from_rgba_unmultiplied(0, 245, 212, 210);
    painter.line_segment([c - Vec2::new(12.0, 0.0), c - Vec2::new(4.0, 0.0)], Stroke::new(2.0_f32, cross));
    painter.line_segment([c + Vec2::new(4.0, 0.0), c + Vec2::new(12.0, 0.0)], Stroke::new(2.0_f32, cross));
    painter.line_segment([c - Vec2::new(0.0, 12.0), c - Vec2::new(0.0, 4.0)], Stroke::new(2.0_f32, cross));
    painter.line_segment([c + Vec2::new(0.0, 4.0), c + Vec2::new(0.0, 12.0)], Stroke::new(2.0_f32, cross));

    // Top-right mini-map HUD
    let map_rect = Rect::from_min_size(
        Pos2::new(rect.max.x - 108.0, rect.min.y + 14.0),
        Vec2::new(92.0, 92.0),
    );
    painter.rect_filled(map_rect, 8.0, Color32::from_rgba_unmultiplied(10, 16, 28, 190));
    painter.rect_stroke(map_rect, 8.0, Stroke::new(1.2_f32, Color32::from_rgb(0, 200, 255)));
    let player_dot = map_rect.center() + Vec2::new(joy_vec.0 * 14.0, joy_vec.1 * 14.0);
    painter.circle_filled(player_dot, 4.5, Color32::from_rgb(16, 225, 145));

    // Top-left Sandbox watermark & live vector readout
    painter.text(
        Pos2::new(rect.min.x + 14.0, rect.min.y + 12.0),
        Align2::LEFT_TOP,
        format!(
            "Ds4n SANDBOX iOS VIEW  |  Stick ({:+.2}, {:+.2})  |  Yaw {:+.2}",
            joy_vec.0, joy_vec.1, cam_yaw
        ),
        FontId::proportional(12.0),
        Color32::from_rgba_unmultiplied(210, 235, 255, 200),
    );

    // Touch ripples triggered by key presses
    for ripple in ripples {
        let age = (time_sec - ripple.created_at) as f32;
        if (0.0..0.65).contains(&age) {
            let t = age / 0.65;
            let pos = Pos2::new(
                rect.min.x + ripple.x * rect.width(),
                rect.min.y + ripple.y * rect.height(),
            );
            let alpha = ((1.0 - t) * 230.0) as u8;
            let r = 10.0 + t * 28.0;
            painter.circle_stroke(
                pos,
                r,
                Stroke::new(2.2_f32, Color32::from_rgba_unmultiplied(0, 229, 255, alpha)),
            );
            painter.circle_filled(
                pos,
                5.0 * (1.0 - t * 0.5),
                Color32::from_rgba_unmultiplied(16, 225, 145, alpha),
            );
            painter.text(
                pos - Vec2::new(0.0, 18.0 + t * 10.0),
                Align2::CENTER_BOTTOM,
                &ripple.label,
                FontId::proportional(11.5),
                Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_w3c_actions_are_atomic_and_include_viewport_origin() {
        for cmd in [
            TouchCommand::Tap { x_pt: 200.0, y_pt: 400.0 },
            TouchCommand::HoldTap {
                x_pt: 200.0,
                y_pt: 400.0,
                duration_ms: 140,
            },
            TouchCommand::Swipe {
                x1_pt: 100.0,
                y1_pt: 300.0,
                x2_pt: 300.0,
                y2_pt: 300.0,
                hold_ms: 10,
                duration_ms: 180,
            },
        ] {
            let payload = WdaClient::build_w3c_actions_payload(&cmd);
            let seq = payload["actions"][0]["actions"]
                .as_array()
                .expect("actions sequence must be an array");
            let types: Vec<&str> = seq
                .iter()
                .filter_map(|step| step["type"].as_str())
                .collect();
            assert_eq!(types.first(), Some(&"pointerMove"));
            assert!(types.contains(&"pointerDown"));
            assert_eq!(types.last(), Some(&"pointerUp"));
            assert_eq!(seq[0]["origin"].as_str(), Some("viewport"));
        }
    }

    #[test]
    fn test_classify_wda_error_body_code41_and_generic() {
        let msg = WdaClient::classify_wda_error_body(
            "WDA touch error",
            500,
            r#"{"value":{"message":"XCTDaemonErrorDomain Code=41 \"Not authorized for performing UI testing actions.\""}}"#,
        );
        assert!(msg.contains("Code=41"));
        assert!(msg.contains("Sideloadly"));

        let inf_msg = WdaClient::classify_wda_error_body(
            "WDA touch error",
            500,
            "Invalid parameter not satisfying: point.x != INFINITY && point.y != INFINITY",
        );
        assert!(inf_msg.contains("Code=41"));

        let other = WdaClient::classify_wda_error_body("WDA touch error", 404, "unknown command");
        assert_eq!(other, "WDA touch error (HTTP 404)");
    }
}
