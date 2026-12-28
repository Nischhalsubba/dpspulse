//! DPSPULSE GUI — single exe, Windows subsystem (NO console/cmd flash).
//! Embedded companion: tailer + localhost WS/dashboard server in-process threads.
//! Folder picker (native dialog), remembered config, Start/Stop live,
//! Dashboard is native in-exe. Browser opens ONLY on explicit Open Web Sync click.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use eframe::egui;
mod dashboard;
mod icons;
use nw_companion::{gen_pairing_code, newest_log, serve_ws, tail_file_mode, tail_folder_mode, Shared, StartMode, WsConfig};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

// OpenUI tokens via dashboard::th_* (light default, dark toggle; overlay stays dark)
const ACCENT: egui::Color32 = egui::Color32::from_rgb(79, 70, 229);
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
    let t = s.lines().next().unwrap_or("").trim();
    if t.is_empty() { return None; }
    if let Some(p) = t.strip_prefix("file\t") { return Some(LogChoice::File(PathBuf::from(p.trim()))); }
    if let Some(p) = t.strip_prefix("folder\t") { return Some(LogChoice::Folder(PathBuf::from(p.trim()))); }
    // Legacy plain path: folder if it is a directory, else a log file.
    let p = PathBuf::from(t);
    if p.is_dir() { Some(LogChoice::Folder(p)) } else { Some(LogChoice::File(p)) }
}
/// Startup mode. Default (and one-time migration for old configs without
/// `config-v2`): Parse existing + continue live, so History is never a
/// confusing empty 0 on first open. Explicit choice after v2 is respected.
pub fn parse_config_mode(s: &str) -> StartMode {
    if !s.lines().any(|l| l.trim() == "config-v2") {
        return StartMode::ParseExistingThenLive;
    }
    for line in s.lines() {
        if let Some(m) = line.strip_prefix("mode\t") { return StartMode::from_str(m); }
    }
    StartMode::ParseExistingThenLive
}
fn load_config() -> (Option<LogChoice>, StartMode) {
    let Ok(text) = std::fs::read_to_string(config_dir().join("config.txt")) else {
        return (None, StartMode::ParseExistingThenLive);
    };
    let mode = parse_config_mode(&text);
    let Some(c) = parse_config(&text) else { return (None, mode) };
    match &c {
        LogChoice::Folder(p) if p.is_dir() => (Some(c), mode),
        LogChoice::File(p) if p.is_file() => (Some(c), mode),
        _ => (None, mode),
    }
}
fn save_config(c: &LogChoice, mode: StartMode) {
    let d = config_dir();
    let _ = std::fs::create_dir_all(&d);
    let v = match c {
        LogChoice::Folder(p) => format!("folder\t{}", p.display()),
        LogChoice::File(p) => format!("file\t{}", p.display()),
    };
    let _ = std::fs::write(d.join("config.txt"), format!("{v}\nmode\t{}\nconfig-v2", mode.as_str()));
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
pub fn web_url(port: u16, code: &str) -> String {
    format!("https://dpspulse.vercel.app/?live=ws://127.0.0.1:{port}/?code={code}")
}
pub fn truncate_middle(s: &str, max: usize) -> String {
    let c: Vec<char> = s.chars().collect();
    if c.len() <= max { return s.to_string(); }
    let keep = max.saturating_sub(1) / 2;
    format!("{}…{}", c[..keep].iter().collect::<String>(), c[c.len()-keep..].iter().collect::<String>())
}
pub fn decode_b64(s: &str) -> Vec<u8> {
    let mut table = [255u8; 256];
    for (i, c) in b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".iter().enumerate() { table[*c as usize] = i as u8; }
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut acc: u32 = 0; let mut nbits = 0;
    for &c in s.as_bytes() {
        if c == b'=' { break; }
        let v = table[c as usize]; if v == 255 { continue; }
        acc = (acc << 6) | v as u32; nbits += 6;
        if nbits >= 8 { nbits -= 8; out.push((acc >> nbits) as u8); }
    }
    out
}
fn wrap_label(ui: &mut egui::Ui, text: egui::RichText) {
    ui.add(egui::Label::new(text).wrap());
}
/// Single instance: if another DPSPULSE is running, ask ITS WINDOW to focus
/// and return its port. Never opens a browser / local dashboard URL.
fn existing_instance_port() -> Option<u16> {
    use std::io::{Read, Write};
    // Probe all candidate ports in parallel: total wait is one timeout,
    // not 21 sequential ones. Clicking the app must feel instant.
    let (tx, rx) = mpsc::channel::<u16>();
    for port in PORT..=PORT + 20 {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let Ok(addr) = format!("127.0.0.1:{port}").parse() else { return };
            if let Ok(mut s) = std::net::TcpStream::connect_timeout(
                &addr, Duration::from_millis(120)) {
                let _ = s.set_read_timeout(Some(Duration::from_millis(200)));
                if s.write_all(b"GET /dpspulse-focus HTTP/1.0\r\n\r\n").is_ok() {
                    let mut b = [0u8; 512];
                    if let Ok(n) = s.read(&mut b) {
                        if String::from_utf8_lossy(&b[..n]).contains("\"DPSPULSE\"") {
                            let _ = tx.send(port);
                        }
                    }
                }
            }
        });
    }
    drop(tx);
    rx.recv_timeout(Duration::from_millis(350)).ok()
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

/// Bring the already-running DPSPULSE window to front (Windows), no browser.
/// Returns true only if a window was actually found + shown. A running
/// process with NO findable window is stale/hidden — caller must NOT exit
/// silently then (user screenshot: exe in Task Manager, no GUI anywhere).
#[cfg(target_os = "windows")]
fn focus_existing_window() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut std::ffi::c_void;
        fn ShowWindow(hwnd: *mut std::ffi::c_void, cmd: i32) -> i32;
        fn SetForegroundWindow(hwnd: *mut std::ffi::c_void) -> i32;
        fn BringWindowToTop(hwnd: *mut std::ffi::c_void) -> i32;
        fn IsWindowVisible(hwnd: *mut std::ffi::c_void) -> i32;
    }
    for title_str in ["DPSPULSE \u{2014} Live combat, exact numbers", "DPSPULSE"] {
        let title: Vec<u16> = title_str.encode_utf16().chain([0]).collect();
        unsafe {
            let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, 5); // SW_SHOW (un-hide)
                ShowWindow(hwnd, 9); // SW_RESTORE (un-minimize)
                BringWindowToTop(hwnd);
                SetForegroundWindow(hwnd);
                if IsWindowVisible(hwnd) != 0 { return true; }
            }
        }
    }
    false
}
#[cfg(not(target_os = "windows"))]
fn focus_existing_window() -> bool { false }

/// User log proved window EXISTS (inner 668,321-1908,1181, minimized=false)
/// but focused=false — it opens BEHIND other windows. Steal foreground +
/// flash taskbar button so it cannot be missed.
#[cfg(target_os = "windows")]
fn foreground_own_window() {
    #[repr(C)]
    struct FlashInfo { cb_size: u32, hwnd: *mut std::ffi::c_void, flags: u32, count: u32, timeout: u32 }
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut std::ffi::c_void;
        fn ShowWindow(hwnd: *mut std::ffi::c_void, cmd: i32) -> i32;
        fn SetForegroundWindow(hwnd: *mut std::ffi::c_void) -> i32;
        fn BringWindowToTop(hwnd: *mut std::ffi::c_void) -> i32;
        fn FlashWindowEx(info: *const FlashInfo) -> i32;
    }
    let title: Vec<u16> = "DPSPULSE \u{2014} Live combat, exact numbers".encode_utf16().chain([0]).collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if !hwnd.is_null() {
            ShowWindow(hwnd, 5);
            BringWindowToTop(hwnd);
            SetForegroundWindow(hwnd);
            // FLASHW_ALL | FLASHW_TIMERNOFG = 3 | 12
            let info = FlashInfo { cb_size: std::mem::size_of::<FlashInfo>() as u32, hwnd, flags: 15, count: 5, timeout: 0 };
            FlashWindowEx(&info);
        }
    }
}
#[cfg(not(target_os = "windows"))]
fn foreground_own_window() {}

#[derive(Debug, PartialEq)]
pub enum SingleInstance { Launch, FocusExisting, LaunchDespiteStale }
/// Pure decision, tested: only exit for an existing instance whose window
/// was actually shown. Existing process + no visible window = stale/hidden
/// instance; launch a fresh GUI anyway (sync port falls back automatically).
pub fn single_instance_action(existing_port: Option<u16>, window_shown: bool) -> SingleInstance {
    match existing_port {
        None => SingleInstance::Launch,
        Some(_) if window_shown => SingleInstance::FocusExisting,
        Some(_) => SingleInstance::LaunchDespiteStale,
    }
}
/// Idle repaint cadence: live = 2Hz status, idle = 1Hz. Animations request
/// their own frames only while moving (dashboard), never a busy loop.
pub fn repaint_interval_ms(running: bool) -> u64 { if running { 700 } else { 1000 } }

/// Renderer: glow (OpenGL) ONLY. wgpu attempt removed 2026-12-28: user
/// panic "No wgpu backend feature enabled" (eframe wgpu feature without
/// backend). Glow already proved window creation on user PC (log: window
/// created, focused=false = behind). --renderer=anything still glow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RendererChoice { Glow }
impl RendererChoice {
    pub fn label(self) -> &'static str { "glow (OpenGL)" }
}
pub fn renderer_attempts(_args: &[String]) -> Vec<RendererChoice> { vec![RendererChoice::Glow] }
fn checkpoint(n: u8, msg: &str) { write_log(&format!("STARTUP[{n}] {msg}")); }

// ---------- app ----------
/// Events from background start/snapshot workers -> UI (UI never blocks).
enum StartEvent { Log(String), Error(String), Port(u16) }

struct App {
    choice: Option<LogChoice>,
    code: String,
    running: bool,
    shared: Option<Arc<Shared>>,
    stop: Option<Arc<AtomicBool>>,
    error: Option<String>,
    status_log: Vec<String>,
    show_overlay: bool,
    start_mode: StartMode,
    session_history: bool, // false = Live tab, true = History tab
    snap_history: Option<dashboard::Snap>,
    history_label: String,
    self_name: String,
    auto_started: bool,
    port: u16,
    dash: dashboard::DashState,
    snap: Option<dashboard::Snap>,
    show_setup: bool,
    show_log: bool,
    frames: u64,
    born: std::time::Instant,
    topmost_released: bool,
    frame_seen: Arc<AtomicBool>,
    config_rx: Option<mpsc::Receiver<(Option<LogChoice>, StartMode)>>,
    config_loaded: bool,
    font_rx: Option<mpsc::Receiver<Vec<u8>>>,
    snap_rx: Option<mpsc::Receiver<(dashboard::Snap, Option<dashboard::Snap>, String)>>,
    start_rx: Option<mpsc::Receiver<StartEvent>>,
    want_bundle: Arc<AtomicBool>,
    styled_dark: Option<bool>,
    foreground_spawned: bool,
    show_help: bool,
    tour_step: Option<usize>,
    remembered: bool,
    paused: bool,
}

impl App {
    fn new(frame_seen: Arc<AtomicBool>) -> Self {
        // NOTHING heavy here: config load + Inter decode run on background
        // threads; first frames paint a simple shell immediately.
        let (config_tx, config_rx) = mpsc::channel();
        std::thread::spawn(move || { let _ = config_tx.send(load_config()); });
        let (font_tx, font_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let inter = decode_b64(concat!(include_str!("../assets/inter-0.b64"), include_str!("../assets/inter-1.b64"), include_str!("../assets/inter-2.b64")));
            let _ = font_tx.send(inter);
        });
        Self {
            choice: None, code: gen_pairing_code(), running: false, shared: None, stop: None,
            error: None, status_log: Vec::new(), show_overlay: false,
            start_mode: StartMode::ParseExistingThenLive, session_history: true,
            snap_history: Some(dashboard::Snap::empty()), history_label: String::new(),
            self_name: String::new(), auto_started: false, port: PORT, dash: Default::default(),
            snap: Some(dashboard::Snap::empty()),
            show_setup: true, show_log: false, frames: 0,
            born: std::time::Instant::now(), topmost_released: false,
            frame_seen, config_rx: Some(config_rx), config_loaded: false,
            font_rx: Some(font_rx), snap_rx: None, start_rx: None,
            want_bundle: Arc::new(AtomicBool::new(false)), styled_dark: None,
            foreground_spawned: false, show_help: false, tour_step: None,
            remembered: false, paused: false,
        }
    }
    fn log(&mut self, msg: &str) {
        write_log(msg);
        self.status_log.push(msg.to_string());
        if self.status_log.len() > 60 { self.status_log.drain(..self.status_log.len() - 60); }
    }
    fn fail(&mut self, msg: String) {
        self.show_setup = true;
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
        // UI thread does ZERO filesystem/server work: validation, tailer,
        // WS bind and snapshot building all run on background threads and
        // report back over channels. UI only try_recv()s.
        let sh = Shared::new();
        let stop = Arc::new(AtomicBool::new(false));
        let code = self.code.clone();
        let start_mode = self.start_mode;
        let (start_tx, start_rx) = mpsc::channel::<StartEvent>();
        let (snap_tx, snap_rx) = mpsc::channel::<(dashboard::Snap, Option<dashboard::Snap>, String)>();
        self.shared = Some(sh.clone());
        self.stop = Some(stop.clone());
        self.start_rx = Some(start_rx);
        self.snap_rx = Some(snap_rx);
        self.running = true;
        self.show_setup = false;
        let want_bundle = self.want_bundle.clone();
        std::thread::spawn(move || {
            let log = |m: String| { let _ = start_tx.send(StartEvent::Log(m)); };
            match &choice {
                LogChoice::Folder(folder) => {
                    if !folder.is_dir() {
                        let _ = start_tx.send(StartEvent::Error(format!("Folder not found: {}\nClick Choose Log Folder and pick GameClient again.", folder.display())));
                        return;
                    }
                    match newest_log(folder) {
                        Some(l) => log(format!("Watching folder {} — mode: {} ({}). A new /combatlog 1 file auto-switches within 1s as a fresh Live recording; History is preserved.", folder.display(), start_mode.label(), l.display())),
                        None => log("Watching folder — waiting for new log. In game type /combatlog 1 and DPSPULSE records it live from the first line.".into()),
                    }
                }
                LogChoice::File(file) => {
                    if !file.is_file() {
                        let _ = start_tx.send(StartEvent::Error(format!("Log file not found: {}\nClick Choose Log File again, or Choose Log Folder for auto live recording.", file.display())));
                        return;
                    }
                    log(format!("Recording file {} — mode: {} ({}).", file.display(), start_mode.label(), start_mode.desc()));
                }
            }
            // Tailer (parsing) thread
            {
                let (sh2, stop2) = (sh.clone(), stop.clone());
                std::thread::spawn(move || match choice {
                    LogChoice::Folder(f) => tail_folder_mode(f, sh2, stop2, start_mode),
                    LogChoice::File(f) => tail_file_mode(f, sh2, stop2, start_mode),
                });
            }
            // Snapshot worker: builds owned Snap off-UI at ~1.4Hz, try_lock
            // so it never queues behind a parse burst; UI drains latest.
            {
                let (sh3, stop3) = (sh.clone(), stop.clone());
                std::thread::spawn(move || {
                    let mut last_lines = u64::MAX;
                    let mut last_hist_sent = u64::MAX;
                    let mut last_sent = std::time::Instant::now() - Duration::from_secs(10);
                    while !stop3.load(Ordering::SeqCst) {
                        let lines = sh3.lines_total.load(Ordering::SeqCst);
                        let hist_lines = sh3.history_lines.load(Ordering::SeqCst);
                        if lines != last_lines || hist_lines != last_hist_sent
                            || last_sent.elapsed() > Duration::from_millis(2000) {
                            if let Ok(agg) = sh3.agg.try_lock() {
                                let snap = dashboard::Snap::from_agg_bundle(&agg, want_bundle.load(Ordering::SeqCst));
                                drop(agg);
                                // History snapshot built+sent ONLY when
                                // history changed (cached in UI after).
                                let hist_out = if hist_lines != last_hist_sent {
                                    match sh3.history.try_lock() {
                                        Ok(hagg) => {
                                            last_hist_sent = hist_lines;
                                            Some(dashboard::Snap::from_agg_bundle(
                                                &hagg, want_bundle.load(Ordering::SeqCst)))
                                        }
                                        Err(_) => None,
                                    }
                                } else { None };
                                last_lines = lines;
                                last_sent = std::time::Instant::now();
                                if snap_tx.send((snap, hist_out, sh3.history_label())).is_err() { break; }
                            }
                        }
                        std::thread::sleep(Duration::from_millis(250));
                    }
                });
            }
            // Sync server bind (recording already running; port busy never blocks it)
            let cfg = WsConfig { port: PORT, pairing_code: code.clone(),
                allowed_origins: vec!["https://dpspulse.vercel.app".into()] };
            match serve_ws(cfg, sh, stop) {
                Ok(port) => {
                    let _ = start_tx.send(StartEvent::Port(port));
                    if port != PORT { log(format!("Port {PORT} was busy — sync server moved to {port} automatically")); }
                    log(format!("Live sync STARTED on 127.0.0.1:{port}, pairing code {code}"));
                    log("Dashboard is in this window. Browser opens only if you click Open Web Sync.".into());
                }
                Err(e) => log(format!("Recording live \u{2713} (web sync unavailable: ports {PORT}–{} busy, {e}). Native dashboard + overlay + recording still work.", PORT+20)),
            }
        });
    }
    fn stop_live(&mut self) {
        if let Some(stop) = self.stop.take() { stop.store(true, Ordering::SeqCst); }
        self.running = false;
        self.log("Live sync STOPPED");
    }
    fn set_choice(&mut self, c: LogChoice) {
        { let c2 = c.clone(); let m = self.start_mode; std::thread::spawn(move || save_config(&c2, m)); }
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
    fn open_past_log(&mut self) {
        // Explicit past-log action: parse immediately into History, keep
        // recording new lines live. Never a silent no-op.
        self.start_mode = StartMode::ParseExistingThenLive;
        self.session_history = true;
        self.log("Opening past log — it will parse into History now, and new combat keeps recording in Live.");
        self.pick_file();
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
    egui::Frame::new().fill(fill).corner_radius(255)
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| { ui.label(egui::RichText::new(text).size(12.5).color(egui::Color32::WHITE).strong()); });
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(repaint_interval_ms(self.running)));
        // Text-size setting (A / A+ / A++): scales the whole UI.
        if (ctx.zoom_factor() - self.dash.ui_scale).abs() > 0.001 {
            ctx.set_zoom_factor(self.dash.ui_scale);
        }
        self.frames += 1;
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if let Some(path) = dropped.into_iter().next() {
            self.start_mode = StartMode::ParseExistingThenLive;
            self.session_history = true;
            self.set_choice(LogChoice::File(path));
        }
        self.frame_seen.store(true, Ordering::SeqCst);
        // Poll background workers (non-blocking try_recv only).
        if let Some(rx) = &self.config_rx {
            if let Ok((choice, mode)) = rx.try_recv() {
                self.config_loaded = true;
                self.config_rx = None;
                self.start_mode = mode;
                match choice {
                    Some(c) => {
                        self.remembered = true;
                        self.log(&format!("Welcome back — using the log source YOU chose last time: {}. That is why recording is already on. Pause or Change it any time in the top bar.", c.label()));
                        self.session_history = mode != StartMode::LiveFromNow;
                        { let c2=c.clone(); std::thread::spawn(move || save_config(&c2, mode)); }
                        self.choice = Some(c); self.show_setup = false;
                    }
                    None => { self.show_setup = true; self.log("First run: choose your GameClient folder once. DPSPULSE then parses the old log into History and records new combat live automatically."); }
                }
            }
        }
        if let Some(rx) = &self.font_rx {
            if let Ok(inter) = rx.try_recv() {
                self.font_rx = None;
                let mut fonts = egui::FontDefinitions::default();
                fonts.font_data.insert("Inter".to_owned(), egui::FontData::from_owned(inter).into());
                fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "Inter".to_owned());
                ctx.set_fonts(fonts);
            }
        }
        let start_events: Vec<StartEvent> = match &self.start_rx {
            Some(rx) => rx.try_iter().collect(), None => Vec::new(),
        };
        for ev in start_events {
            match ev {
                StartEvent::Log(m) => self.log(&m),
                StartEvent::Port(port) => self.port = port,
                StartEvent::Error(m) => { self.running = false; self.fail(m); }
            }
        }
        if let Some(rx) = &self.snap_rx {
            while let Ok((snap, hist, label)) = rx.try_recv() {
                self.snap = Some(snap);
                if let Some(hist) = hist { self.snap_history = Some(hist); }
                if !label.is_empty() { self.history_label = label; }
            }
        }
        self.want_bundle.store(self.dash.tab == dashboard::Tab::Diagnostics, Ordering::SeqCst);
        // SHELL FIRST: first 2 frames paint only a simple shell so the
        // window is visibly alive before any dashboard/icon/snapshot work.
        if self.frames <= 2 {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(egui::Color32::from_rgb(250, 250, 250)).inner_margin(egui::Margin::same(28)))
                .show(ctx, |ui| {
                    ui.label(egui::RichText::new("DPSPULSE").size(22.0).strong().color(egui::Color32::from_rgb(23, 23, 23)));
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Loading live dashboard…").size(14.0).color(egui::Color32::from_rgb(115, 115, 115)));
                });
            return;
        }
        if !self.topmost_released {
            if self.born.elapsed() < Duration::from_secs(5) {
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
            } else {
                self.topmost_released = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
            }
        }
        if self.frames == 3 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            // Foreground steal + taskbar flash on a BACKGROUND thread —
            // Win32 focus calls never run on (or block) the UI thread.
            if !self.foreground_spawned {
                self.foreground_spawned = true;
                std::thread::spawn(|| {
                    std::thread::sleep(Duration::from_millis(150));
                    foreground_own_window();
                });
            }
            let vp = ctx.input(|i| i.viewport().clone());
            write_log(&format!("first GUI frame: window created, inner_rect={:?} outer_rect={:?} minimized={:?} focused={:?}",
                vp.inner_rect, vp.outer_rect, vp.minimized, vp.focused));
        }
        if let Some(sh) = &self.shared {
            if sh.focus_requested.swap(false, Ordering::SeqCst) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }
        // Auto-start only after shell painted + config loaded; start()
        // itself is non-blocking (background orchestrator).
        if !self.auto_started && self.config_loaded {
            self.auto_started = true;
            if self.choice.is_some() { self.start(); }
        }
        // OpenUI design system: Inter type scale, 8pt spacing, pill buttons,
        // radius-16 cards, soft shadows, clear hover/active states.
        if self.styled_dark != Some(self.dash.dark) {
        self.styled_dark = Some(self.dash.dark);
        ctx.style_mut(|style| {
            use egui::{FontFamily::Proportional, FontId, TextStyle};
            // Large, readable text for every age (A/A+/A++ in the tab
            // bar scales everything further via zoom).
            style.text_styles = [
                (TextStyle::Heading, FontId::new(22.0, Proportional)),
                (TextStyle::Body, FontId::new(15.0, Proportional)),
                (TextStyle::Button, FontId::new(15.0, Proportional)),
                (TextStyle::Small, FontId::new(13.0, Proportional)),
                (TextStyle::Monospace, FontId::new(13.0, Proportional)),
            ].into();
            // Visible keyboard focus ring (Tab navigation).
            style.visuals.widgets.hovered.bg_stroke =
                egui::Stroke::new(2.0_f32, ACCENT);
            style.spacing.item_spacing = egui::vec2(12.0, 8.0);
            style.spacing.button_padding = egui::vec2(16.0, 8.0);
            style.spacing.window_margin = egui::Margin::same(20);
            style.animation_time = 0.18;
        });
        dashboard::set_dark(self.dash.dark);
        let mut visuals = if self.dash.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        visuals.panel_fill = dashboard::th_bg();
        visuals.window_fill = dashboard::th_surface();
        visuals.extreme_bg_color = dashboard::th_bg();
        visuals.faint_bg_color = dashboard::th_chart_bg();
        visuals.override_text_color = Some(dashboard::th_ink());
        visuals.hyperlink_color = ACCENT;
        visuals.window_corner_radius = egui::CornerRadius::same(16);
        visuals.window_stroke = egui::Stroke::new(1.0_f32, dashboard::th_border());
        visuals.window_shadow = egui::Shadow { offset: [0, 8], blur: 24, spread: 0,
            color: dashboard::th_shadow() };
        visuals.popup_shadow = visuals.window_shadow;
        visuals.widgets.inactive.bg_fill = dashboard::th_surface();
        visuals.widgets.inactive.weak_bg_fill = dashboard::th_surface();
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, dashboard::th_border());
        visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, dashboard::th_ink());
        visuals.widgets.hovered.bg_fill = dashboard::th_hover();
        visuals.widgets.hovered.weak_bg_fill = dashboard::th_hover();
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT);
        visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, dashboard::th_ink());
        visuals.widgets.hovered.expansion = 1.0;
        visuals.widgets.active.bg_fill = dashboard::th_ink();
        visuals.widgets.active.weak_bg_fill = dashboard::th_ink();
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, dashboard::th_ink());
        visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, dashboard::th_on_ink());
        for w in [&mut visuals.widgets.inactive, &mut visuals.widgets.hovered, &mut visuals.widgets.active, &mut visuals.widgets.noninteractive] {
            w.corner_radius = egui::CornerRadius::same(999.min(255) as u8);
        }
        visuals.selection.bg_fill = ACCENT;
        ctx.set_visuals(visuals);
        } // styled_dark cache

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(dashboard::th_bg()).inner_margin(egui::Margin::same(28)))
            .show(ctx, |ui| {
                // Slim top bar: setup is one-time, collapses after live start.
                egui::Frame::new().fill(dashboard::th_surface()).corner_radius(16).stroke(egui::Stroke::new(1.0_f32, dashboard::th_border())).shadow(egui::Shadow { offset: [0, 2], blur: 12, spread: 0, color: dashboard::th_shadow() })
                    .inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new("DPSPULSE").size(18.0).strong().color(dashboard::th_ink()));
                        if self.running { pill(ui, "● LIVE", GOOD); } else { pill(ui, "STOPPED", dashboard::th_muted()); }
                        if let Some(c) = &self.choice {
                            ui.label(egui::RichText::new(truncate_middle(&c.label(), 52)).size(12.0).color(dashboard::th_muted()));
                        }
                        if let Some(sh) = &self.shared {
                            ui.label(egui::RichText::new(format!("{} lines · {:.0}/sec", sh.lines_total.load(Ordering::SeqCst), sh.lines_per_sec())).size(12.0).color(dashboard::th_muted()));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("? Help").on_hover_text("What everything means + guided tour").clicked() { self.show_help = true; }
                            if ui.button("⚙ Settings").clicked() { self.show_setup = !self.show_setup; }
                            ui.checkbox(&mut self.show_overlay, "Overlay");
                            if self.running {
                                if ui.button("↺ Reset").clicked() {
                                    if let Some(sh) = &self.shared { sh.reset_session(); }
                                }
                                if ui.button("⏸ Pause").on_hover_text("Pause recording. Data already parsed stays. Resume any time.").clicked() { self.paused = true; self.stop_live(); }
                            } else if ui.add(egui::Button::new(egui::RichText::new(if self.paused { "▶ Resume" } else { "▶ Start Live" }).strong().color(dashboard::th_on_ink())).fill(dashboard::th_ink()).corner_radius(255)).clicked() { self.paused = false; self.start(); }
                        });
                    });
                });
                ui.add_space(10.0);
                // Plain-language status: why it is already running.
                egui::Frame::new().fill(dashboard::th_chart_bg()).corner_radius(12)
                    .inner_margin(egui::Margin::symmetric(14, 8)).show(ui, |ui| {
                    let lines = self.shared.as_ref().map(|sh| sh.lines_total.load(Ordering::SeqCst)).unwrap_or(0);
                    let msg = if self.paused {
                        "⏸ Paused by you — not recording new lines. Parsed data below stays. Press Resume (top right) to record again.".to_string()
                    } else if self.choice.is_none() {
                        "First run: choose the GameClient folder below once. After that DPSPULSE starts by itself — old fights in History, new combat in Live.".to_string()
                    } else if self.running && lines == 0 {
                        "Already running automatically from your remembered folder — nothing to click. Waiting for new combat: in game type /combatlog 1, then fight. Old fights are in History; use Open Past Log for any older file.".to_string()
                    } else if self.running {
                        format!("● Recording from {} — the source you chose{}.  🕘 Past Log = fights already in that log.  ● Live = new combat from now. Both keep working; switch any time.",
                            self.choice.as_ref().map(|c| truncate_middle(&c.label(), 64)).unwrap_or_default(),
                            if self.remembered { " last time (remembered on this PC)" } else { "" })
                    } else {
                        "Stopped. Press Start Live, or Open Past Log to parse an old fight immediately.".to_string()
                    };
                    wrap_label(ui, egui::RichText::new(msg).size(13.0).color(dashboard::th_ink()));
                });
                ui.add_space(10.0);
                if self.config_loaded && self.choice.is_none() {
                    egui::Frame::new().fill(dashboard::th_surface()).corner_radius(16)
                        .stroke(egui::Stroke::new(2.0_f32, ACCENT))
                        .inner_margin(egui::Margin::same(20)).show(ui, |ui| {
                        ui.label(egui::RichText::new("Welcome to DPSPULSE — 3 steps, one time only").size(20.0).strong().color(dashboard::th_ink()));
                        ui.add_space(10.0);
                        ui.label(egui::RichText::new("Step 1 · Where is your combat log?").size(16.0).strong().color(dashboard::th_ink()));
                        ui.label(egui::RichText::new("In Neverwinter type  /combatlog 1  once. The game writes logs into  Neverwinter\\Live\\logs\\GameClient . Pick that folder and DPSPULSE remembers it on this PC — that is the only reason it can start by itself next time. Nothing is uploaded.").size(14.0).color(dashboard::th_muted()));
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.add(egui::Button::new(egui::RichText::new("📁 Choose GameClient Folder…").strong().color(dashboard::th_on_ink())).fill(ACCENT).corner_radius(255))
                                .on_hover_text("Recommended for live tracking. DPSPULSE watches this folder for each new log.").clicked() { self.pick_folder(); }
                            if ui.button("📂 Just open one past log…")
                                .on_hover_text("Parse one old combatlog_*.log now, no folder needed.").clicked() { self.open_past_log(); }
                        });
                        ui.add_space(12.0);
                        ui.label(egui::RichText::new("Step 2 · Live or Past?  You get both:  🕘 Past Log = fights already in the log ·  ● Live = new combat from now.").size(14.0).color(dashboard::th_ink()));
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("Step 3 · Dashboard.  🏠 Home first, then Players → click a player → Encounters / Compare / Rotation. Diagnostics is advanced — ignore it day-to-day. Press ? Help any time.").size(14.0).color(dashboard::th_ink()));
                    });
                    ui.add_space(12.0);
                }
                // Session tabs: Live recording vs History (old parse).
                ui.horizontal_wrapped(|ui| {
                    let live_n = self.snap.as_ref().map(|s| s.encounters.len()).unwrap_or(0);
                    let hist_n = self.snap_history.as_ref().map(|s| s.encounters.len()).unwrap_or(0);
                    if ui.add(egui::Button::new(egui::RichText::new(
                            format!("● Live — new combat ({live_n} fights)")).strong()
                            .color(if !self.session_history { dashboard::th_on_ink() } else { dashboard::th_ink() }))
                            .fill(if !self.session_history { dashboard::th_ink() } else { dashboard::th_surface() })
                            .corner_radius(255)).clicked() { self.session_history = false; }
                    if ui.add(egui::Button::new(egui::RichText::new(
                            format!("🕘 Past Log — old fights ({hist_n})")).strong()
                            .color(if self.session_history { dashboard::th_on_ink() } else { dashboard::th_ink() }))
                            .fill(if self.session_history { dashboard::th_ink() } else { dashboard::th_surface() })
                            .corner_radius(255)).clicked() { self.session_history = true; }
                    if ui.add(egui::Button::new(egui::RichText::new("📂 Open Past Log…").strong().color(dashboard::th_on_ink())).fill(ACCENT).corner_radius(255))
                        .on_hover_text("Pick any old combatlog_*.log. It parses immediately into History; live recording continues. You can also drag & drop a .log onto this window.")
                        .clicked() { self.open_past_log(); }
                    ui.label(egui::RichText::new(format!("Mode: {}", self.start_mode.label()))
                        .size(12.0).color(dashboard::th_muted()));
                    if self.session_history && !self.history_label.is_empty() {
                        ui.label(egui::RichText::new(truncate_middle(&self.history_label, 72))
                            .size(12.0).color(dashboard::th_muted()));
                    }
                });
                ui.add_space(10.0);
                dashboard::tab_bar(ui, &mut self.dash,
                    if self.session_history { self.snap_history.as_ref() } else { self.snap.as_ref() });
                ui.add_space(14.0);
                if self.show_setup {
                // Folder
                egui::Frame::new().fill(dashboard::th_surface()).corner_radius(16).stroke(egui::Stroke::new(1.0_f32, dashboard::th_border())).shadow(egui::Shadow { offset: [0, 2], blur: 12, spread: 0, color: dashboard::th_shadow() })
                    .inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    ui.label(egui::RichText::new("1 · Record live combat").size(13.0).strong());
                    ui.label(egui::RichText::new("Recommended: choose the folder Neverwinter\\Live\\logs\\GameClient. DPSPULSE watches it — type /combatlog 1 in game and the NEW log is recorded live from its first line. Or choose one log file to tail it live.")
                        .size(12.5).color(dashboard::th_muted()));
                    ui.add_space(6.0);
                    match &self.choice {
                        Some(c) => { wrap_label(ui, egui::RichText::new(truncate_middle(&c.label(), 88)).size(12.0).color(GOOD)); }
                        None => { ui.label(egui::RichText::new("Not chosen yet").size(12.0).color(EMBER)); }
                    }
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui.add(egui::Button::new(egui::RichText::new("Choose Log Folder… (live)").strong().color(dashboard::th_on_ink())).fill(dashboard::th_ink()).corner_radius(255)).clicked() { self.pick_folder(); }
                        if ui.button("📂 Open Past Log…").clicked() { self.open_past_log(); }
                    });
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("Startup mode — old log + live").size(12.0).strong());
                    for mode in StartMode::ALL {
                        let selected = self.start_mode == mode;
                        if ui.radio(selected, format!("{} — {}", mode.label(), mode.desc())).clicked()
                            && !selected {
                            self.start_mode = mode;
                            self.session_history = mode != StartMode::LiveFromNow;
                            if let Some(c) = self.choice.clone() {
                                let (c2, m) = (c, mode);
                                std::thread::spawn(move || save_config(&c2, m));
                            }
                            self.log(&format!("Startup mode: {} — {}", mode.label(), mode.desc()));
                            if self.running {
                                self.stop_live();
                                self.start();
                            }
                        }
                    }
                });
                ui.add_space(10.0);

                // Live controls
                egui::Frame::new().fill(dashboard::th_surface()).corner_radius(16).stroke(egui::Stroke::new(1.0_f32, dashboard::th_border())).shadow(egui::Shadow { offset: [0, 2], blur: 12, spread: 0, color: dashboard::th_shadow() })
                    .inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    ui.label(egui::RichText::new("2 · Live sync (local only, no backend, no internet needed)").size(13.0).strong());
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if !self.running {
                            if ui.add(egui::Button::new(egui::RichText::new("▶  Start Live").strong().color(dashboard::th_on_ink())).fill(dashboard::th_ink()).corner_radius(255)).clicked() { self.start(); }
                        } else if ui.add(egui::Button::new(egui::RichText::new("■  Stop").strong().color(egui::Color32::WHITE)).fill(BAD).corner_radius(255)).clicked() { self.stop_live(); }
                        if self.running && ui.button("↺  Reset session").clicked() {
                            if let Some(sh) = &self.shared { sh.reset_session(); sh.set_status("Session reset — recording live from now"); }
                            self.log("Session reset — fresh recording from now (new /combatlog 1 also auto-resets)");
                        }
                        ui.checkbox(&mut self.show_overlay, "Show Overlay");
                        ui.label(egui::RichText::new(format!("Pairing code: {}", self.code)).size(12.0).color(dashboard::th_muted()));
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Your character (overlay highlight):").size(12.5).color(dashboard::th_muted()));
                        ui.add(egui::TextEdit::singleline(&mut self.self_name).desired_width(160.0));
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Open Web Sync (dpspulse.vercel.app) ↗").clicked() {
                            if !self.running { self.start(); }
                            if self.running {
                                match open_browser(&web_url(self.port, &self.code)) {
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
                    egui::Frame::new().fill(if self.dash.dark { egui::Color32::from_rgb(45, 18, 18) } else { egui::Color32::from_rgb(254, 242, 242) }).corner_radius(16)
                        .stroke(egui::Stroke::new(1.0_f32, BAD)).inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("⚠ Something needs attention").size(13.0).strong().color(dashboard::th_ink()));
                            ui.label(egui::RichText::new(err).size(12.0).color(dashboard::th_ink()));
                            ui.label(egui::RichText::new("Details: dpspulse.log next to DPSPULSE.exe").size(12.5).color(dashboard::th_muted()));
                        });
                    ui.add_space(10.0);
                }

                // Status
                egui::Frame::new().fill(dashboard::th_surface()).corner_radius(16).stroke(egui::Stroke::new(1.0_f32, dashboard::th_border())).shadow(egui::Shadow { offset: [0, 2], blur: 12, spread: 0, color: dashboard::th_shadow() })
                    .inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    ui.label(egui::RichText::new("Status").size(13.0).strong());
                    if let Some(sh) = &self.shared {
                        let log = sh.log_file.lock().unwrap().clone();
                        wrap_label(ui, egui::RichText::new(format!(
                            "Log file: {}", if log.is_empty() { "waiting for combatlog_*.log (/combatlog 1 in game)".into() } else { truncate_middle(&log, 80) }))
                            .size(12.0).color(dashboard::th_muted()));
                        ui.label(egui::RichText::new(sh.status()).size(12.0).color(GOOD).strong());
                        let last = sh.last_line_unix.load(Ordering::SeqCst);
                        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                        let last_txt = if last == 0 { "no lines yet".to_string() }
                            else if now.saturating_sub(last) <= 1 { "just now".to_string() }
                            else { format!("{}s ago", now - last) };
                        ui.label(egui::RichText::new(format!(
                            "Lines read: {}   ·   {:.0} lines/sec   ·   Last line: {}   ·   Web clients: {}",
                            sh.lines_total.load(Ordering::SeqCst), sh.lines_per_sec(), last_txt, sh.clients.load(Ordering::SeqCst)))
                            .size(12.0).color(dashboard::th_muted()));
                    } else {
                        ui.label(egui::RichText::new("Not started yet.").size(12.0).color(dashboard::th_muted()));
                    }
                    ui.add_space(6.0);
                    if ui.button(if self.show_log { "Hide status log" } else { "Show status log" }).clicked() { self.show_log = !self.show_log; }
                    if self.show_log {
                    egui::ScrollArea::vertical().max_height(130.0).stick_to_bottom(true).show(ui, |ui| {
                        for line in &self.status_log {
                            wrap_label(ui, egui::RichText::new(truncate_middle(line, 110)).size(12.5).color(dashboard::th_muted()));
                        }
                    });
                    }
                });
                ui.add_space(8.0);
                } // show_setup
                // Native dashboard — entire breakdown in-exe, no browser.
                let snap = self.snap.take();
                let snap_hist = self.snap_history.take();
                let shown = if self.session_history { &snap_hist } else { &snap };
                if let Some(snap) = shown {
                    let status = if self.session_history {
                        if self.history_label.is_empty() {
                            "History empty — click Open Past Log above and pick an old combatlog_*.log; it parses immediately.".to_string()
                        } else { self.history_label.clone() }
                    } else {
                        self.shared.as_ref().map(|sh| sh.status())
                            .unwrap_or_else(|| "Not started".into())
                    };
                    egui::ScrollArea::vertical().id_salt("dash-scroll").auto_shrink([false, false]).show(ui, |ui| {
                        dashboard::show(ui, &mut self.dash, snap, &status);
                    });
                }
                self.snap = snap;
                self.snap_history = snap_hist;
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Keep this window open while playing. Local mode needs no internet. Nothing is uploaded.")
                    .size(12.5).color(dashboard::th_muted()));
            });

        if self.show_help {
            egui::Window::new("? Help — where is everything?")
                .collapsible(false).resizable(true).default_width(560.0)
                .show(ctx, |ui| {
                    for (t, d) in [
                        ("Why is it already running?", "Because you picked a log folder/file before and DPSPULSE remembered it on this PC (shown in the status bar). Pause top-right, or Settings → choose a different folder. First run never auto-starts."),
                        ("● Live vs 🕘 Past Log", "Past Log = fights already written in the log, parsed instantly. Live = new combat recorded from now. Opening a past log never stops live recording."),
                        ("🏠 Home", "Start here: party totals, top players, latest fight."),
                        ("Players", "Everyone ranked by damage/DPS. Click a player for powers, healing, shielding, deaths, timing."),
                        ("Encounters", "Each fight. Tick fights to filter every other page to those fights."),
                        ("Compare / Party Rotation", "Compare = players side by side. Rotation = when each power was cast."),
                        ("Diagnostics · Advanced", "Parse health, unknown powers, exports. Safe to ignore."),
                        ("Numbers", "DPS = damage ÷ whole fight time. Combat DPS = damage ÷ time that player was in combat. Crit/CA % = share of hits."),
                    ] {
                        ui.label(egui::RichText::new(t).size(15.0).strong().color(dashboard::th_ink()));
                        ui.label(egui::RichText::new(d).size(14.0).color(dashboard::th_muted()));
                        ui.add_space(8.0);
                    }
                    ui.horizontal(|ui| {
                        if ui.button("▶ Start guided tour").clicked() { self.tour_step = Some(0); self.show_help = false; }
                        if ui.button("Close").clicked() { self.show_help = false; }
                    });
                });
        }
        if let Some(step) = self.tour_step {
            const TOUR: [(&str, &str); 5] = [
                ("1/5 · Source bar (top)", "Shows exactly which folder/file DPSPULSE is reading, and Pause/Resume. No mystery auto-run."),
                ("2/5 · Live vs Past Log", "Past Log = old fights parsed now. Live = new combat. Switch freely; both keep working."),
                ("3/5 · 🏠 Home → Players", "Home is the overview. Players ranks everyone — click a name for the full breakdown."),
                ("4/5 · Encounters", "Pick fights here to filter Players/Compare to just those fights (e.g. one boss pull)."),
                ("5/5 · Compare, Rotation, Diagnostics", "Compare players, see cast timelines, or open Diagnostics (advanced) for parse health."),
            ];
            egui::Window::new("Guided tour").collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -24.0))
                .show(ctx, |ui| {
                    ui.label(egui::RichText::new(TOUR[step].0).size(16.0).strong().color(dashboard::th_ink()));
                    ui.label(egui::RichText::new(TOUR[step].1).size(14.0).color(dashboard::th_muted()));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if step > 0 && ui.button("← Back").clicked() { self.tour_step = Some(step - 1); }
                        if step + 1 < TOUR.len() {
                            if ui.button("Next →").clicked() { self.tour_step = Some(step + 1); }
                        } else if ui.button("Finish ✓").clicked() { self.tour_step = None; }
                        if ui.button("Skip tour").clicked() { self.tour_step = None; }
                    });
                });
        }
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
                    ctx.request_repaint_after(Duration::from_millis(700));
                    let m = match &shared {
                        Some(sh) => nw_overlay::model_from_shared(sh, &self_name, &[]),
                        None => nw_overlay::demo_model(),
                    };
                    egui::CentralPanel::default()
                        .frame(egui::Frame::new().fill(egui::Color32::from_rgb(13,13,13)).inner_margin(egui::Margin::same(12)))
                        .show(ctx, |ui| {
                            ui.horizontal(|ui| {
                                let title = match m.state {
                                    nw_overlay::OverlayState::Waiting => "Waiting for log…".to_string(),
                                    nw_overlay::OverlayState::Idle => "Idle — no encounter".to_string(),
                                    _ => m.encounter_name.clone(),
                                };
                                ui.label(egui::RichText::new(title).size(13.0).strong().color(egui::Color32::WHITE));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    match m.state {
                                        nw_overlay::OverlayState::Live => pill(ui, "LIVE", GOOD),
                                        _ => pill(ui, "IDLE", egui::Color32::from_rgb(163, 163, 170)),
                                    }
                                    ui.label(egui::RichText::new(nw_overlay::fmt_timer(m.elapsed_s)).size(12.0).color(egui::Color32::from_rgb(163, 163, 170)));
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
                                ui.label(egui::RichText::new("Waiting for combat…\nIn game: /combatlog 1, then fight.").size(12.5).color(egui::Color32::from_rgb(163, 163, 170)));
                            }
                            for r in &m.rows {
                                let name_color = if r.is_self { EMBER } else { egui::Color32::WHITE }; // dark overlay panel
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(format!("{}", r.rank)).size(12.5).color(egui::Color32::from_rgb(163, 163, 170)));
                                    ui.label(egui::RichText::new(if r.is_self { format!("{} (YOU)", r.name) } else { r.name.clone() })
                                        .size(12.0).color(name_color));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(egui::RichText::new(nw_overlay::fmt_short(r.damage)).size(12.5).color(egui::Color32::from_rgb(163, 163, 170)));
                                        ui.label(egui::RichText::new(nw_overlay::fmt_short(r.combat_dps)).size(12.0).strong().color(egui::Color32::WHITE));
                                    });
                                });
                                let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.0), egui::Sense::hover());
                                let p = ui.painter();
                                p.rect_filled(rect, 2.0, egui::Color32::from_rgb(64, 64, 64));
                                let mut fill = rect;
                                fill.set_width(rect.width() * r.share_of_top.clamp(0.0, 1.0) as f32);
                                p.rect_filled(fill, 2.0, if r.is_self { EMBER } else { ACCENT });
                                ui.add_space(4.0);
                            }
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(format!("Party {}", nw_overlay::fmt_short(m.party_dps))).size(12.5).color(egui::Color32::from_rgb(163, 163, 170)));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(egui::RichText::new(format!("Pair: {code}")).size(12.5).color(egui::Color32::from_rgb(163, 163, 170)));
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

fn native_options(choice: RendererChoice) -> eframe::NativeOptions {
    // Smaller + centered: user log showed 1240x860 window created at
    // 668,321-1908,1181 but focused=false (behind other windows).
    let viewport = egui::ViewportBuilder::default()
        .with_title("DPSPULSE — Live combat, exact numbers")
        .with_inner_size([1100.0, 760.0])
        .with_min_inner_size([860.0, 560.0])
        .with_decorations(true)
        .with_resizable(true)
        .with_taskbar(true)
        .with_maximized(false)
        .with_active(true)
        .with_visible(true)
        .with_always_on_top(); // released to Normal after 5s in update()
    let mut options = eframe::NativeOptions {
        viewport, centered: true, persist_window: false, ..Default::default()
    };
    let _ = choice;
    options.renderer = eframe::Renderer::Glow;
    options.hardware_acceleration = eframe::HardwareAcceleration::Preferred;
    options
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    write_log("=== DPSPULSE GUI launching (MSVC build) ===");
    checkpoint(1, &format!("exe started, args={args:?}"));
    if args.iter().any(|a| a=="--smoke") { write_log("smoke ok: early log works, exiting before GUI"); return; }
    // NO startup popups: clicking DPSPULSE just runs it. The only dialog
    // left in the app is the fatal "could not start at all" error at the
    // very end of main(). --debug / dpspulse-debug.txt only add log lines.
    let debug = args.iter().any(|a| a=="--debug") || std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("dpspulse-debug.txt").exists())).unwrap_or(false);
    if debug { checkpoint(1, "debug mode (log only, no popup)"); }
    std::panic::set_hook(Box::new(|info| { write_log(&format!("PANIC (caught): {info}")); }));
    checkpoint(2, "panic hook + config paths ready; overlay OFF by default (no auto viewport)");
    // Single instance: second launch focuses existing window, exits quietly
    // ONLY if that window was actually shown.
    if !args.iter().any(|a| a=="--allow-second") {
        let existing = existing_instance_port();
        let shown = existing.is_some() && focus_existing_window();
        match single_instance_action(existing, shown) {
            SingleInstance::FocusExisting => {
                checkpoint(3, &format!("already running on port {} — window focused+flashed, exiting (no browser)", existing.unwrap_or(PORT)));
                return;
            }
            SingleInstance::LaunchDespiteStale => {
                checkpoint(3, &format!("WARNING: process on port {} has NO visible window — launching fresh GUI anyway", existing.unwrap_or(PORT)));
            }
            SingleInstance::Launch => checkpoint(3, "no existing instance — launching GUI"),
        }
    } else {
        checkpoint(3, "--allow-second: skipping single-instance check");
    }
    let attempts = renderer_attempts(&args);
    checkpoint(4, &format!("renderer attempts: {:?}", attempts.iter().map(|c| c.label()).collect::<Vec<_>>()));
    let frame_seen = Arc::new(AtomicBool::new(false));
    // Watchdog: log only, NEVER a popup. If no frame paints, the silent
    // retry below handles it; the log line is for support.
    {
        let frame_seen = frame_seen.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(8));
            if !frame_seen.load(Ordering::SeqCst) {
                // Log only — a modal dialog from the watchdog can itself
                // look like a hang. frame_seen is set in first update().
                write_log("WATCHDOG: no GUI frame after 8s — window/renderer stuck. Report dpspulse.log STARTUP lines.");
            }
        });
    }
    let mut last_err: Option<String> = None;
    let mut retried_no_frame = false;
    // One extra silent attempt slot for the no-frame retry.
    let attempts: Vec<RendererChoice> = attempts.iter().cloned()
        .chain(attempts.iter().cloned()).collect();
    for (i, choice) in attempts.iter().enumerate() {
        checkpoint(5, &format!("attempt {}: calling eframe::run_native with {}", i + 1, choice.label()));
        let frame_seen2 = frame_seen.clone();
        let options = native_options(*choice);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            eframe::run_native("DPSPULSE", options, Box::new(move |_cc| {
                checkpoint(6, "eframe app creator running — window created, shell frame next");
                checkpoint(7, "App constructed (config/fonts/snapshot all background) — first frame next");
                Ok(Box::new(App::new(frame_seen2.clone())))
            }))
        }));
        match result {
            Ok(Ok(())) => {
                checkpoint(10, &format!("run_native({}) returned Ok, frame_seen={}", choice.label(), frame_seen.load(Ordering::SeqCst)));
                if frame_seen.load(Ordering::SeqCst) { return; }
                // Window never appeared: retry silently once — the user
                // clicked once and the app should just run. No popup,
                // no "run again" instruction.
                if i + 1 < attempts.len() + 1 && !retried_no_frame {
                    retried_no_frame = true;
                    write_log("no GUI frame on first attempt — retrying silently");
                    continue;
                }
                write_log("no GUI frame after silent retry — exiting (see dpspulse.log)");
                return;
            }
            Ok(Err(e)) => {
                write_log(&format!("renderer {} failed before/without GUI: {e}", choice.label()));
                last_err = Some(e.to_string());
                if frame_seen.load(Ordering::SeqCst) { break; } // GUI ran; don't relaunch
            }
            Err(_) => {
                write_log(&format!("renderer {} panicked during startup", choice.label()));
                last_err = Some("panic during GUI startup (see dpspulse.log)".into());
                if frame_seen.load(Ordering::SeqCst) { break; }
            }
        }
    }
    if let Some(e) = last_err {
        write_log(&format!("all renderer attempts failed: {e}"));
        rfd::MessageDialog::new()
            .set_title("DPSPULSE could not start")
            .set_description(format!("{e}\n\nTried OpenGL (glow) rendering.\nSend dpspulse.log (next to DPSPULSE.exe, also on Desktop)."))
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
        assert_eq!(parse_config_mode("folder\tC:\\Games\nmode\tlast-fight\nconfig-v2"), StartMode::LastFightOnly);
        assert_eq!(parse_config_mode("folder\tC:\\Games\nmode\tlive"), StartMode::ParseExistingThenLive);
        assert_eq!(parse_config_mode("folder\tC:\\Games"), StartMode::ParseExistingThenLive);
        assert_eq!(parse_config("folder\tC:\\Games\nmode\texisting"),
            Some(LogChoice::Folder(PathBuf::from("C:\\Games"))));
    }
    #[test]
    fn urls() {
        assert!(web_url(17321, "123456").contains("code=123456"));
    }
    #[test]
    fn b64_roundtrip() { assert_eq!(decode_b64("aGVsbG8="), b"hello"); }
    #[test]
    fn truncate_paths() {
        assert_eq!(truncate_middle("short", 88), "short");
        let t = truncate_middle(&"x".repeat(200), 88);
        assert!(t.chars().count() <= 89 && t.contains('…'));
    }
    #[test]
    fn single_instance_stale_launches() {
        assert_eq!(single_instance_action(None, false), SingleInstance::Launch);
        assert_eq!(single_instance_action(Some(17321), true), SingleInstance::FocusExisting);
        // Task-Manager-but-no-GUI case: must launch, never exit silently.
        assert_eq!(single_instance_action(Some(17321), false), SingleInstance::LaunchDespiteStale);
        assert_eq!(repaint_interval_ms(true), 700);
        assert_eq!(repaint_interval_ms(false), 1000);
    }
    #[test]
    fn renderer_attempts_glow_only() {
        assert_eq!(renderer_attempts(&[]), vec![RendererChoice::Glow]);
        assert_eq!(renderer_attempts(&["--renderer=wgpu".into()]), vec![RendererChoice::Glow]);
        assert_eq!(renderer_attempts(&["--renderer=software".into()]), vec![RendererChoice::Glow]);
    }
    #[test]
    fn config_dir_uses_appdata() {
        assert_eq!(config_dir_from(Some("C:\\Users\\x\\AppData\\Roaming".into()), PathBuf::from("/tmp")),
                   PathBuf::from("C:\\Users\\x\\AppData\\Roaming").join("DPSPULSE"));
    }
}
