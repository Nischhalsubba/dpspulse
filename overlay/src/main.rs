//! M3 egui overlay — dark OpenUI-spec mirror.
//! Tokens: radius 16/12/8, spacing 8/12/16/20/24, Inter embedded.
//! Modes: --demo | --replay <log> [--speed N] | --folder <logs dir>
//!        --self <name> --code <pairing> --screenshot <png>
use eframe::egui;
use nw_companion::Shared;
use nw_overlay::{demo_model, fmt_short, fmt_timer, model_from_shared, Model, OverlayState};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

// OpenUI dark tokens (mirror)
const BG: egui::Color32 = egui::Color32::from_rgb(13, 13, 13);
const SURFACE: egui::Color32 = egui::Color32::from_rgb(23, 23, 23);
const BORDER: egui::Color32 = egui::Color32::from_rgb(38, 38, 38);
const INK: egui::Color32 = egui::Color32::from_rgb(250, 250, 250);
const MUTED: egui::Color32 = egui::Color32::from_rgb(161, 161, 161);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(99, 91, 255); // indigo series1
const EMBER: egui::Color32 = egui::Color32::from_rgb(255, 110, 40);
const GOOD: egui::Color32 = egui::Color32::from_rgb(7, 148, 85);

struct App {
    shared: Option<Arc<Shared>>,
    self_name: String,
    code: String,
    opacity: f32,
    click_through: bool,
    frames: u64,
    screenshot: Option<String>,
    shot_sent: bool,
}

impl App {
    fn model(&self) -> Model {
        match &self.shared {
            Some(sh) => model_from_shared(sh, &self.self_name, &[]),
            None => demo_model(),
        }
    }
}

fn pill(ui: &mut egui::Ui, text: &str, fill: egui::Color32, fg: egui::Color32) {
    egui::Frame::new().fill(fill).corner_radius(8)
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| { ui.label(egui::RichText::new(text).size(10.0).color(fg).strong()); });
}

impl eframe::App for App {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        let a = self.opacity;
        [BG.r() as f32 / 255.0, BG.g() as f32 / 255.0, BG.b() as f32 / 255.0, a]
    }
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        self.frames += 1;
        ctx.request_repaint_after(Duration::from_millis(250)); // 4 Hz snapshots
        // screenshot mode: capture after warm-up frames, save PNG, close
        if let Some(path) = self.screenshot.clone() {
            if self.frames == 30 && !self.shot_sent {
                self.shot_sent = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
            let shot = ctx.input(|i| i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            }));
            if let Some(img) = shot {
                let (w, h) = (img.width() as u32, img.height() as u32);
                let raw: Vec<u8> = img.pixels.iter().flat_map(|p| p.to_array()).collect();
                if let Some(buf) = image::RgbaImage::from_raw(w, h, raw) {
                    let _ = buf.save(&path);
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        let m = self.model();
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BG;
        visuals.window_fill = BG;
        visuals.override_text_color = Some(INK);
        ctx.set_visuals(visuals);

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::same(12)))
            .show(ctx, |ui| {
                // header: encounter + timer + LIVE pill
                ui.horizontal(|ui| {
                    let title = match m.state {
                        OverlayState::Waiting => "Waiting for log…".to_string(),
                        OverlayState::Idle => "Idle — no encounter".to_string(),
                        _ => m.encounter_name.clone(),
                    };
                    ui.label(egui::RichText::new(title).size(13.0).strong().color(INK));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        match m.state {
                            OverlayState::Live => pill(ui, "LIVE", GOOD, INK),
                            OverlayState::Ended => pill(ui, "ENDED", SURFACE, MUTED),
                            OverlayState::Idle => pill(ui, "IDLE", SURFACE, MUTED),
                            OverlayState::Waiting => pill(ui, "WAITING", SURFACE, MUTED),
                        }
                        ui.label(egui::RichText::new(fmt_timer(m.elapsed_s)).size(12.0).color(MUTED));
                    });
                });
                if m.state == OverlayState::Waiting {
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Enable in game:  /combatlog 1\nLog folder: Neverwinter/Live/logs/GameClient/").size(11.0).color(MUTED));
                }
                // artifact-call banner (placeholder trigger, labelled detected)
                if m.artifact_call && m.state == OverlayState::Live {
                    ui.add_space(8.0);
                    egui::Frame::new().fill(EMBER).corner_radius(8)
                        .inner_margin(egui::Margin::symmetric(12, 6))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("⚡ Artifact call detected").size(12.0).strong().color(egui::Color32::WHITE));
                        });
                }
                ui.add_space(8.0);
                // meter rows
                for r in &m.rows {
                    let alpha = if r.dead { 0.45 } else { 1.0 };
                    let name_color = if r.is_self { EMBER } else { INK };
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("{}", r.rank)).size(11.0).color(MUTED));
                        let label = if r.dead { format!("{} ☠", r.name) } else if r.is_self { format!("{} (YOU)", r.name) } else { r.name.clone() };
                        ui.label(egui::RichText::new(label).size(12.0).color(name_color.gamma_multiply(alpha)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(fmt_short(r.damage)).size(11.0).color(MUTED.gamma_multiply(alpha)));
                            ui.label(egui::RichText::new(fmt_short(r.combat_dps)).size(12.0).strong().color(INK.gamma_multiply(alpha)));
                        });
                    });
                    // damage bar, share of top
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.0), egui::Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(rect, 2.0, BORDER);
                    let mut fill = rect;
                    fill.set_width(rect.width() * r.share_of_top.clamp(0.0, 1.0) as f32);
                    let c = if r.is_self { EMBER } else { ACCENT };
                    p.rect_filled(fill, 2.0, c.gamma_multiply(alpha));
                    ui.add_space(4.0);
                }
                ui.add_space(4.0);
                ui.separator();
                // footer
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("Party {}", fmt_short(m.party_dps))).size(11.0).color(MUTED));
                    ui.label(egui::RichText::new(format!("Crit {:.0}%  CA {:.0}%", m.self_crit * 100.0, m.self_ca * 100.0)).size(11.0).color(MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let health = if m.dropped == 0 { GOOD } else { egui::Color32::from_rgb(205, 130, 0) };
                        ui.colored_label(health, "●");
                        ui.label(egui::RichText::new(format!("{:.0}/s", m.lines_per_sec)).size(11.0).color(MUTED));
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("Pair: {}", self.code)).size(11.0).color(MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button(if self.click_through { "Click-through ON" } else { "Click-through" }).clicked() {
                            self.click_through = !self.click_through;
                            // Windows M5: WS_EX_TRANSPARENT|WS_EX_LAYERED via raw window handle;
                            // egui viewport passthrough works on Windows/macOS, X11 best-effort.
                            ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(self.click_through));
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Opacity").size(11.0).color(MUTED));
                    ui.add(egui::Slider::new(&mut self.opacity, 0.4..=1.0).show_value(false));
                });
            });
    }
}

fn main() {
    // error log next to exe so failures are never silent
    std::panic::set_hook(Box::new(|info| {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::fs::write(exe.with_file_name("dpspulse-overlay.log"), format!("DPSPULSE Overlay crashed: {info}\n"));
        }
    }));
    if let Err(e) = run() {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::fs::write(exe.with_file_name("dpspulse-overlay.log"), format!("DPSPULSE Overlay failed to start: {e}\nTry updating GPU drivers.\n"));
        }
        eprintln!("DPSPULSE Overlay failed: {e} (see dpspulse-overlay.log)");
        #[cfg(windows)] { let mut l=String::new(); println!("Press Enter to close..."); let _=std::io::stdin().read_line(&mut l); }
    }
}
fn run() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| args.windows(2).find(|w| w[0] == k).map(|w| w[1].clone());
    let self_name = get("--self").unwrap_or_else(|| "You".into());
    let code = get("--code").unwrap_or_else(nw_companion::gen_pairing_code);
    let screenshot = get("--screenshot");

    let mut shared: Option<Arc<Shared>> = None;
    if let Some(log) = get("--replay") {
        let sh = Shared::new();
        let speed: f64 = get("--speed").and_then(|s| s.parse().ok()).unwrap_or(10.0);
        let sh2 = sh.clone();
        std::thread::spawn(move || { let _ = nw_companion::replay(std::path::Path::new(&log), speed, &sh2); });
        shared = Some(sh);
    } else if let Some(folder) = get("--folder") {
        let sh = Shared::new();
        let stop = Arc::new(AtomicBool::new(false));
        let sh2 = sh.clone();
        std::thread::spawn(move || nw_companion::tail_folder(folder.into(), sh2, stop, false));
        shared = Some(sh);
        let _ = Ordering::SeqCst;
    }

    // Visible-by-default: solid decorated window (transparent+borderless rendered
    // invisible on some Windows/GPU combos). Click-through OFF by default.
    let viewport = egui::ViewportBuilder::default()
        .with_inner_size([320.0, 460.0])
        .with_min_inner_size([280.0, 240.0])
        .with_position([20.0, 20.0])
        .with_always_on_top()
        .with_decorations(true)
        .with_transparent(false)
        .with_taskbar(true)
        .with_title("DPSPULSE Overlay");

    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("nw-overlay", options, Box::new(move |cc| {
        // embed Inter (OpenUI font token)
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("Inter".into(), Arc::new(egui::FontData::from_static(
            include_bytes!("../assets/Inter-Regular.ttf"))));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "Inter".into());
        cc.egui_ctx.set_fonts(fonts);
        Ok(Box::new(App {
            shared, self_name, code,
            opacity: 1.0, click_through: false,
            frames: 0, screenshot, shot_sent: false,
        }))
    }))
}
