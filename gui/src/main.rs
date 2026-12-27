//! DPSPULSE GUI — single exe. Console subsystem so CI smoke test can wait for
//! exit code (GUI subsystem leaves PowerShell $LASTEXITCODE null); console is
//! hidden immediately on GUI launch, so user sees no cmd window.
//! Embedded companion: tailer + localhost WS/dashboard server in-process threads.
//! Folder picker (native dialog), remembered config, Start/Stop live,
//! Open Local Dashboard / Open Web Sync, integrated overlay viewport.

use eframe::egui;
use nw_companion::{gen_pairing_code, newest_log, serve_ws, tail_folder, Shared, WsConfig};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

// OpenUI tokens (dark mirror, Inter)
const BG: egui::Color32 = egui::Color32::from_rgb(13, 13, 13);
const SURFACE: egui::Color32 = egui::Color32::from_rgb(23, 23, 23);
const BORDER: egui::Color32 = egui::Color32::from_rgb(38, 38, 38);
const INK: egui::Color32 = egui::Color32::from_rgb(250, 250, 250);
const MUTED: egui::Color32 = egui::Color32::from_rgb(161, 161, 161);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(99, 91, 255);
const EMBER: egui::Color32 = egui::Color32::from_rgb(255, 110, 40);
const GOOD: egui::Color32 = egui::Color32::from_rgb(7, 148, 85);
const BAD: egui::Color32 = egui::Color32::from_rgb(220, 38, 38);
const PORT: u16 = 17321;

// ---------- config + logging (pure helpers, tested) ----------
pub fn config_dir_from(appdata: Option<String>, temp: PathBuf) -> PathBuf {
    appdata.map(PathBuf::from).unwrap_or(temp).join("DPSPULSE")
}
fn config_dir() -> PathBuf {
    config_dir_from(std::env::var("APPDATA").ok(), std::env::temp_dir())
}
pub fn parse_config(s: &str) -> Option<PathBuf> {
    let p = PathBuf::from(s.trim());
    if s.trim().is_empty() { None } else { Some(p) }
}
fn load_config() -> Option<PathBuf> {
    let p = parse_config(&std::fs::read_to_string(config_dir().join("config.txt")).ok()?)?;
    if p.is_dir() { Some(p) } else { None }
}
fn save_config(p: &PathBuf) {
    let d = config_dir();
    let _ = std::fs::create_dir_all(&d);
    let _ = std::fs::write(d.join("config.txt"), p.display().to_string());
}
fn log_file_paths() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() { v.push(d.join("dpspulse.log")); }
    }
    v.push(config_dir().join("dpspulse.log"));
    if let Ok(up)=std::env::var("USERPROFILE"){ v.push(PathBuf::from(up).join("Desktop").join("dpspulse.log")); }
    v
}
fn write_log(msg: &str) {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    for path in log_file_paths() {
        if let Some(d) = path.parent() { let _ = std::fs::create_dir_all(d); }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = writeln!(f, "[{ts}] {msg}");
        }
    }
}
pub fn local_url(port: u16) -> String { format!("http://127.0.0.1:{port}/") }
pub fn web_url(port: u16, code: &str) -> String {
    format!("https://dpspulse.vercel.app/?live=ws://127.0.0.1:{port}/?code={code}")
}
fn open_browser(url: &str) -> Result<(), String> {
    // rundll32 avoids cmd.exe splitting URL at '&'; no console window either way.
    #[cfg(target_os = "windows")]
    let r = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    r.map(|_| ()).map_err(|e| format!("Could not open browser ({e}). Open manually: {url}"))
}

// ---------- app ----------
struct App {
    folder: Option<PathBuf>,
    code: String,
    running: bool,
    shared: Option<Arc<Shared>>,
    stop: Option<Arc<AtomicBool>>,
    error: Option<String>,
    status_log: Vec<String>,
    show_overlay: bool,
    self_name: String,
    auto_started: bool,
}

impl App {
    fn new() -> Self {
        let folder = load_config();
        let mut app = Self {
            folder, code: gen_pairing_code(), running: false, shared: None, stop: None,
            error: None, status_log: Vec::new(), show_overlay: false,
            self_name: String::new(), auto_started: false,
        };
        app.log("DPSPULSE GUI starting (no console build)");
        if app.folder.is_some() {
            app.log(&format!("Remembered folder: {}", app.folder.as_ref().unwrap().display()));
        } else {
            app.log("No folder remembered yet — click Choose Log Folder");
        }
        app
    }
    fn log(&mut self, msg: &str) {
        write_log(msg);
        self.status_log.push(msg.to_string());
        if self.status_log.len() > 60 { self.status_log.drain(..self.status_log.len() - 60); }
    }
    fn fail(&mut self, msg: String) {
        self.log(&format!("ERROR: {msg}"));
        self.error = Some(msg);
    }
    fn start(&mut self) {
        if self.running { return; }
        self.error = None;
        let Some(folder) = self.folder.clone() else {
            self.fail("Choose your log folder first: Neverwinter\\Live\\logs\\GameClient (contains combatlog_*.log).".into());
            return;
        };
        if !folder.is_dir() {
            self.fail(format!("Folder not found: {}\nClick Choose Log Folder and pick GameClient again.", folder.display()));
            return;
        }
        match newest_log(&folder) {
            Some(l) => self.log(&format!("Newest log: {}", l.display())),
            None => self.log("No combatlog_*.log yet — in game type /combatlog 1, DPSPULSE picks it up automatically."),
        }
        let sh = Shared::new();
        let stop = Arc::new(AtomicBool::new(false));
        let cfg = WsConfig {
            port: PORT, pairing_code: self.code.clone(),
            allowed_origins: vec!["https://dpspulse.vercel.app".into()],
        };
        match serve_ws(cfg, sh.clone(), stop.clone()) {
            Ok(port) => {
                let (sh2, stop2) = (sh.clone(), stop.clone());
                std::thread::spawn(move || tail_folder(folder, sh2, stop2));
                self.shared = Some(sh);
                self.stop = Some(stop);
                self.running = true;
                self.log(&format!("Live sync STARTED on 127.0.0.1:{port}, pairing code {}", self.code));
                self.log(&format!("Local dashboard: {}", local_url(port)));
            }
            Err(e) => self.fail(format!(
                "Could not start live sync on 127.0.0.1:{PORT} ({e}).\nDPSPULSE may already be running — close the other DPSPULSE window, then press Start Live again.")),
        }
    }
    fn stop_live(&mut self) {
        if let Some(stop) = self.stop.take() { stop.store(true, Ordering::SeqCst); }
        self.running = false;
        self.log("Live sync STOPPED");
    }
    fn pick_folder(&mut self) {
        self.log("Opening folder picker…");
        match rfd::FileDialog::new()
            .set_title("Choose Neverwinter log folder: Neverwinter\\Live\\logs\\GameClient")
            .pick_folder()
        {
            Some(p) => {
                save_config(&p);
                self.log(&format!("Folder chosen + remembered: {}", p.display()));
                let was_running = self.running;
                if was_running { self.stop_live(); }
                self.folder = Some(p);
                self.error = None;
                if was_running { self.start(); }
            }
            None => self.log("Folder picker cancelled"),
        }
    }
}

fn pill(ui: &mut egui::Ui, text: &str, fill: egui::Color32) {
    egui::Frame::new().fill(fill).corner_radius(8)
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| { ui.label(egui::RichText::new(text).size(11.0).color(INK).strong()); });
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(500));
        if !self.auto_started {
            self.auto_started = true;
            if self.folder.is_some() { self.start(); } // seamless: remembered folder = auto live
        }
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BG;
        visuals.window_fill = BG;
        visuals.override_text_color = Some(INK);
        ctx.set_visuals(visuals);

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::same(16)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("DPSPULSE").size(22.0).strong().color(INK));
                    ui.label(egui::RichText::new("Live combat, exact numbers").size(12.0).color(MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.running { pill(ui, "● LIVE", GOOD); } else { pill(ui, "STOPPED", SURFACE); }
                    });
                });
                ui.add_space(12.0);

                // Folder
                egui::Frame::new().fill(SURFACE).corner_radius(12).stroke(egui::Stroke::new(1.0_f32, BORDER))
                    .inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    ui.label(egui::RichText::new("1 · Combat log folder").size(13.0).strong());
                    ui.label(egui::RichText::new("Neverwinter\\Live\\logs\\GameClient — the folder containing combatlog_*.log. In game: /combatlog 1")
                        .size(11.0).color(MUTED));
                    ui.add_space(6.0);
                    match &self.folder {
                        Some(f) => { ui.label(egui::RichText::new(f.display().to_string()).size(12.0).color(GOOD)); }
                        None => { ui.label(egui::RichText::new("Not chosen yet").size(12.0).color(EMBER)); }
                    }
                    ui.add_space(6.0);
                    if ui.button("📁  Choose Log Folder…").clicked() { self.pick_folder(); }
                });
                ui.add_space(10.0);

                // Live controls
                egui::Frame::new().fill(SURFACE).corner_radius(12).stroke(egui::Stroke::new(1.0_f32, BORDER))
                    .inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    ui.label(egui::RichText::new("2 · Live sync (local only, no backend, no internet needed)").size(13.0).strong());
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if !self.running {
                            if ui.add(egui::Button::new(egui::RichText::new("▶  Start Live").strong())
                                .fill(ACCENT)).clicked() { self.start(); }
                        } else if ui.add(egui::Button::new(egui::RichText::new("■  Stop").strong())
                            .fill(BAD)).clicked() { self.stop_live(); }
                        ui.checkbox(&mut self.show_overlay, "Show Overlay");
                        ui.label(egui::RichText::new(format!("Pairing code: {}", self.code)).size(12.0).color(MUTED));
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Your character (overlay highlight):").size(11.0).color(MUTED));
                        ui.add(egui::TextEdit::singleline(&mut self.self_name).desired_width(160.0));
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Open Local Dashboard").clicked() {
                            if !self.running { self.start(); }
                            if self.running {
                                match open_browser(&local_url(PORT)) {
                                    Ok(()) => self.log("Opened local dashboard in browser"),
                                    Err(e) => self.fail(e),
                                }
                            }
                        }
                        if ui.button("Open Web Sync (dpspulse.vercel.app) ↗").clicked() {
                            if !self.running { self.start(); }
                            if self.running {
                                match open_browser(&web_url(PORT, &self.code)) {
                                    Ok(()) => self.log("Opened DPSPULSE Web sync (Allow Local Network if browser asks)"),
                                    Err(e) => self.fail(e),
                                }
                            }
                        }
                    });
                });
                ui.add_space(10.0);

                // Error banner (never silent)
                if let Some(err) = self.error.clone() {
                    egui::Frame::new().fill(egui::Color32::from_rgb(69, 10, 10)).corner_radius(12)
                        .stroke(egui::Stroke::new(1.0_f32, BAD)).inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("⚠ Something needs attention").size(13.0).strong().color(INK));
                            ui.label(egui::RichText::new(err).size(12.0).color(INK));
                            ui.label(egui::RichText::new("Details: dpspulse.log next to DPSPULSE.exe").size(11.0).color(MUTED));
                        });
                    ui.add_space(10.0);
                }

                // Status
                egui::Frame::new().fill(SURFACE).corner_radius(12).stroke(egui::Stroke::new(1.0_f32, BORDER))
                    .inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    ui.label(egui::RichText::new("Status").size(13.0).strong());
                    if let Some(sh) = &self.shared {
                        let log = sh.log_file.lock().unwrap().clone();
                        ui.label(egui::RichText::new(format!(
                            "Log file: {}", if log.is_empty() { "waiting for combatlog_*.log (/combatlog 1 in game)".into() } else { log }))
                            .size(12.0).color(MUTED));
                        ui.label(egui::RichText::new(format!(
                            "Lines read: {}   ·   Web clients connected: {}",
                            sh.lines_total.load(Ordering::SeqCst), sh.clients.load(Ordering::SeqCst)))
                            .size(12.0).color(MUTED));
                    } else {
                        ui.label(egui::RichText::new("Not started yet.").size(12.0).color(MUTED));
                    }
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical().max_height(130.0).stick_to_bottom(true).show(ui, |ui| {
                        for line in &self.status_log {
                            ui.label(egui::RichText::new(line).size(11.0).color(MUTED));
                        }
                    });
                });
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Keep this window open while playing. Local mode needs no internet. Nothing is uploaded.")
                    .size(11.0).color(MUTED));
            });

        // Integrated overlay viewport (same process/data, no second exe)
        if self.show_overlay {
            let shared = self.shared.clone();
            let self_name = self.self_name.clone();
            let code = self.code.clone();
            let builder = egui::ViewportBuilder::default()
                .with_title("DPSPULSE Overlay")
                .with_inner_size([320.0, 460.0])
                .with_position([20.0, 20.0])
                .with_always_on_top()
                .with_decorations(true)
                .with_taskbar(true)
        .with_position([120.0, 80.0])
        .with_visible(true);
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("dpspulse-overlay"),
                builder,
                move |ctx, _class| {
                    ctx.request_repaint_after(Duration::from_millis(250));
                    let m = match &shared {
                        Some(sh) => nw_overlay::model_from_shared(sh, &self_name, &[]),
                        None => nw_overlay::demo_model(),
                    };
                    egui::CentralPanel::default()
                        .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::same(12)))
                        .show(ctx, |ui| {
                            ui.horizontal(|ui| {
                                let title = match m.state {
                                    nw_overlay::OverlayState::Waiting => "Waiting for log…".to_string(),
                                    nw_overlay::OverlayState::Idle => "Idle — no encounter".to_string(),
                                    _ => m.encounter_name.clone(),
                                };
                                ui.label(egui::RichText::new(title).size(13.0).strong().color(INK));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    match m.state {
                                        nw_overlay::OverlayState::Live => pill(ui, "LIVE", GOOD),
                                        _ => pill(ui, "IDLE", SURFACE),
                                    }
                                    ui.label(egui::RichText::new(nw_overlay::fmt_timer(m.elapsed_s)).size(12.0).color(MUTED));
                                });
                            });
                            if m.artifact_call && m.state == nw_overlay::OverlayState::Live {
                                ui.add_space(8.0);
                                egui::Frame::new().fill(EMBER).corner_radius(8)
                                    .inner_margin(egui::Margin::symmetric(12, 6))
                                    .show(ui, |ui| {
                                        ui.label(egui::RichText::new("⚡ Artifact call detected").size(12.0).strong().color(egui::Color32::WHITE));
                                    });
                            }
                            ui.add_space(8.0);
                            if m.rows.is_empty() {
                                ui.label(egui::RichText::new("Waiting for combat…\nIn game: /combatlog 1, then fight.").size(11.0).color(MUTED));
                            }
                            for r in &m.rows {
                                let name_color = if r.is_self { EMBER } else { INK };
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(format!("{}", r.rank)).size(11.0).color(MUTED));
                                    ui.label(egui::RichText::new(if r.is_self { format!("{} (YOU)", r.name) } else { r.name.clone() })
                                        .size(12.0).color(name_color));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(egui::RichText::new(nw_overlay::fmt_short(r.damage)).size(11.0).color(MUTED));
                                        ui.label(egui::RichText::new(nw_overlay::fmt_short(r.combat_dps)).size(12.0).strong().color(INK));
                                    });
                                });
                                let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.0), egui::Sense::hover());
                                let p = ui.painter();
                                p.rect_filled(rect, 2.0, BORDER);
                                let mut fill = rect;
                                fill.set_width(rect.width() * r.share_of_top.clamp(0.0, 1.0) as f32);
                                p.rect_filled(fill, 2.0, if r.is_self { EMBER } else { ACCENT });
                                ui.add_space(4.0);
                            }
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(format!("Party {}", nw_overlay::fmt_short(m.party_dps))).size(11.0).color(MUTED));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(egui::RichText::new(format!("Pair: {code}")).size(11.0).color(MUTED));
                                });
                            });
                        });
                    if ctx.input(|i| i.viewport().close_requested()) {
                        // main window checkbox remains source of truth; user unchecks to hide
                    }
                },
            );
        }
    }
}

#[cfg(target_os = "windows")]
fn hide_console() {
    extern "system" { fn GetConsoleWindow() -> isize; fn ShowWindow(hwnd: isize, cmd: i32) -> i32; fn FreeConsole() -> i32; }
    unsafe { let h = GetConsoleWindow(); if h != 0 { ShowWindow(h, 0); } FreeConsole(); }
}
fn main() {
    let smoke = std::env::args().any(|a| a=="--smoke");
    #[cfg(target_os = "windows")]
    if !smoke { hide_console(); }
    write_log("=== DPSPULSE GUI launching (MSVC build) ===");
    if smoke { write_log("smoke ok: early log works, exiting before GUI"); println!("DPSPULSE smoke ok"); return; }
    // Debug: create dpspulse-debug.txt beside exe or pass --debug for startup popup
    let debug = std::env::args().any(|a| a=="--debug") || std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("dpspulse-debug.txt").exists())).unwrap_or(false);
    if debug { rfd::MessageDialog::new().set_title("DPSPULSE starting").set_description("Exe started OK. Log: dpspulse.log beside exe + Desktop. Click OK, GUI window should appear.").show(); }
    std::panic::set_hook(Box::new(|info| { write_log(&format!("PANIC: {info}")); let _ = rfd::MessageDialog::new().set_title("DPSPULSE crashed").set_description(format!("{info}\n\nLog: dpspulse.log")).set_level(rfd::MessageLevel::Error).show(); }));
    let viewport = egui::ViewportBuilder::default()
        .with_title("DPSPULSE — Live combat, exact numbers")
        .with_inner_size([560.0, 680.0])
        .with_min_inner_size([480.0, 520.0])
        .with_taskbar(true)
        .with_position([120.0, 80.0])
        .with_visible(true);
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    write_log("calling eframe::run_native (glow)");
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| eframe::run_native("DPSPULSE", options, Box::new(|cc| {
        write_log("eframe app creator running");
        let _ = cc;
        Ok(Box::new(App::new()))
    })))).unwrap_or_else(|_| Err(eframe::Error::AppCreation(Box::new(std::io::Error::new(std::io::ErrorKind::Other, "panic during GUI startup (see dpspulse.log)")))));
    if let Err(e) = result {
        write_log(&format!("GUI failed to start: {e}. Try updating GPU drivers."));
        // No console to print to: native error popup so failure is never silent.
        rfd::MessageDialog::new()
            .set_title("DPSPULSE could not start")
            .set_description(format!("{e}\n\nTry updating GPU drivers.\nDetails: dpspulse.log next to DPSPULSE.exe"))
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn config_parse() {
        assert_eq!(parse_config("  C:\\Games\\GameClient \n"), Some(PathBuf::from("C:\\Games\\GameClient")));
        assert_eq!(parse_config("   "), None);
    }
    #[test]
    fn urls() {
        assert_eq!(local_url(17321), "http://127.0.0.1:17321/");
        assert!(web_url(17321, "123456").contains("code=123456"));
    }
    #[test]
    fn config_dir_uses_appdata() {
        assert_eq!(config_dir_from(Some("C:\\Users\\x\\AppData\\Roaming".into()), PathBuf::from("/tmp")),
                   PathBuf::from("C:\\Users\\x\\AppData\\Roaming").join("DPSPULSE"));
    }
}
