//! DPSPULSE GUI — single exe, Windows subsystem (NO console/cmd flash).
//! Embedded companion: tailer + localhost WS/dashboard server in-process threads.
//! Folder picker (native dialog), remembered config, Start/Stop live,
//! Open Local Dashboard / Open Web Sync, integrated overlay viewport.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use eframe::egui;
use nw_companion::{gen_pairing_code, newest_log, serve_ws, tail_file, tail_folder, Shared, WsConfig};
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
#[derive(Clone, PartialEq, Debug)]
pub enum LogChoice { Folder(PathBuf), File(PathBuf) }
impl LogChoice {
    pub fn path(&self) -> &PathBuf { match self { Self::Folder(p) | Self::File(p) => p } }
    pub fn label(&self) -> String {
        match self {
            Self::Folder(p) => format!("Folder: {}", p.display()),
            Self::File(p) => format!("File: {}", p.display()),
        }
    }
}
pub fn parse_config(s: &str) -> Option<LogChoice> {
    let t = s.trim();
    if t.is_empty() { return None; }
    if let Some(p) = t.strip_prefix("file\t") { return Some(LogChoice::File(PathBuf::from(p.trim()))); }
    if let Some(p) = t.strip_prefix("folder\t") { return Some(LogChoice::Folder(PathBuf::from(p.trim()))); }
    // Legacy plain path: folder if it is a directory, else a log file.
    let p = PathBuf::from(t);
    if p.is_dir() { Some(LogChoice::Folder(p)) } else { Some(LogChoice::File(p)) }
}
fn load_config() -> Option<LogChoice> {
    let c = parse_config(&std::fs::read_to_string(config_dir().join("config.txt")).ok()?)?;
    match &c {
        LogChoice::Folder(p) if p.is_dir() => Some(c),
        LogChoice::File(p) if p.is_file() => Some(c),
        _ => None,
    }
}
fn save_config(c: &LogChoice) {
    let d = config_dir();
    let _ = std::fs::create_dir_all(&d);
    let v = match c {
        LogChoice::Folder(p) => format!("folder\t{}", p.display()),
        LogChoice::File(p) => format!("file\t{}", p.display()),
    };
    let _ = std::fs::write(d.join("config.txt"), v);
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
    choice: Option<LogChoice>,
    code: String,
    running: bool,
    shared: Option<Arc<Shared>>,
    stop: Option<Arc<AtomicBool>>,
    error: Option<String>,
    status_log: Vec<String>,
    show_overlay: bool,
    include_existing: bool, // default false = LIVE FROM NOW
    self_name: String,
    auto_started: bool,
}

impl App {
    fn new() -> Self {
        let choice = load_config();
        let mut app = Self {
            choice, code: gen_pairing_code(), running: false, shared: None, stop: None,
            error: None, status_log: Vec::new(), show_overlay: false, include_existing: false,
            self_name: String::new(), auto_started: false,
        };
        app.log("DPSPULSE GUI starting (no console build)");
        if let Some(c) = &app.choice {
            app.log(&format!("Remembered {}", c.label()));
        } else {
            app.log("Nothing chosen yet — Choose Log Folder (recommended for live) or Choose Log File");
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
        let Some(choice) = self.choice.clone() else {
            self.fail("Choose Log Folder first (Neverwinter\\Live\\logs\\GameClient) — recommended: DPSPULSE watches it and auto-records each new /combatlog 1 file live. Or Choose Log File for one specific log.".into());
            return;
        };
        match &choice {
            LogChoice::Folder(folder) => {
                if !folder.is_dir() {
                    self.fail(format!("Folder not found: {}\nClick Choose Log Folder and pick GameClient again.", folder.display()));
                    return;
                }
                match newest_log(folder) {
                    Some(l) => self.log(&format!("Watching folder {} — {} {}. A new /combatlog 1 file auto-switches within 1s as a fresh recording.", folder.display(), if self.include_existing {"catching up on existing"} else {"LIVE FROM NOW, ignoring old content of"}, l.display())),
                    None => self.log("Watching folder — waiting for new log. In game type /combatlog 1 and DPSPULSE records it live from the first line."),
                }
            }
            LogChoice::File(file) => {
                if !file.is_file() {
                    self.fail(format!("Log file not found: {}\nClick Choose Log File again, or Choose Log Folder for auto live recording.", file.display()));
                    return;
                }
                self.log(&format!("Recording file {} — {}.", file.display(), if self.include_existing {"catching up on existing lines, then live"} else {"LIVE FROM NOW, only new lines count"}));
            }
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
                let include_existing = self.include_existing;
                std::thread::spawn(move || match choice {
                    LogChoice::Folder(f) => tail_folder(f, sh2, stop2, include_existing),
                    LogChoice::File(f) => tail_file(f, sh2, stop2, include_existing),
                });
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
    fn set_choice(&mut self, c: LogChoice) {
        save_config(&c);
        self.log(&format!("Chosen + remembered: {}", c.label()));
        let was_running = self.running;
        if was_running { self.stop_live(); }
        self.choice = Some(c);
        self.error = None;
        // Seamless: choosing = start recording live right away.
        self.start();
        let _ = was_running;
    }
    fn pick_file(&mut self) {
        self.log("Opening log file picker…");
        match rfd::FileDialog::new()
            .set_title("Choose combat log file (combatlog_*.log)")
            .add_filter("Combat log", &["log", "txt"])
            .pick_file()
        {
            Some(p) => self.set_choice(LogChoice::File(p)),
            None => self.log("File picker cancelled"),
        }
    }
    fn pick_folder(&mut self) {
        self.log("Opening folder picker…");
        match rfd::FileDialog::new()
            .set_title("Choose Neverwinter log folder: Neverwinter\\Live\\logs\\GameClient")
            .pick_folder()
        {
            Some(p) => self.set_choice(LogChoice::Folder(p)),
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
            if self.choice.is_some() { self.start(); } // seamless: remembered folder = auto live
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
                    ui.label(egui::RichText::new("1 · Record live combat").size(13.0).strong());
                    ui.label(egui::RichText::new("Recommended: choose the folder Neverwinter\\Live\\logs\\GameClient. DPSPULSE watches it — type /combatlog 1 in game and the NEW log is recorded live from its first line. Or choose one log file to tail it live.")
                        .size(11.0).color(MUTED));
                    ui.add_space(6.0);
                    match &self.choice {
                        Some(c) => { ui.label(egui::RichText::new(c.label()).size(12.0).color(GOOD)); }
                        None => { ui.label(egui::RichText::new("Not chosen yet").size(12.0).color(EMBER)); }
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(egui::RichText::new("📁  Choose Log Folder… (live)").strong()).fill(ACCENT)).clicked() { self.pick_folder(); }
                        if ui.button("📄  Choose Log File…").clicked() { self.pick_file(); }
                    });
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
                        if self.running && ui.button("↺  Reset session").clicked() {
                            if let Some(sh) = &self.shared { sh.reset_session(); sh.set_status("Session reset — recording live from now"); }
                            self.log("Session reset — fresh recording from now (new /combatlog 1 also auto-resets)");
                        }
                        ui.checkbox(&mut self.show_overlay, "Show Overlay");
                        ui.checkbox(&mut self.include_existing, "Include existing log (off = live from now, starts at 0)");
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
                        ui.label(egui::RichText::new(sh.status()).size(12.0).color(GOOD).strong());
                        let last = sh.last_line_unix.load(Ordering::SeqCst);
                        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                        let last_txt = if last == 0 { "no lines yet".to_string() }
                            else if now.saturating_sub(last) <= 1 { "just now".to_string() }
                            else { format!("{}s ago", now - last) };
                        ui.label(egui::RichText::new(format!(
                            "Lines read: {}   ·   {:.0} lines/sec   ·   Last line: {}   ·   Web clients: {}",
                            sh.lines_total.load(Ordering::SeqCst), sh.lines_per_sec(), last_txt, sh.clients.load(Ordering::SeqCst)))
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

fn main() {
    write_log("=== DPSPULSE GUI launching (MSVC build) ===");
    if std::env::args().any(|a| a=="--smoke") { write_log("smoke ok: early log works, exiting before GUI"); return; }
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
        assert_eq!(parse_config("folder\tC:\\Games\\GameClient"), Some(LogChoice::Folder(PathBuf::from("C:\\Games\\GameClient"))));
        assert_eq!(parse_config("file\tC:\\Games\\combatlog_1.log"), Some(LogChoice::File(PathBuf::from("C:\\Games\\combatlog_1.log"))));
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
