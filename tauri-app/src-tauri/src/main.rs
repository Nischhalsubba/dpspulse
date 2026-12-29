//! DPSPULSE Tauri v2 shell — single exe, Windows subsystem (NO console).
//! Embedded companion in-process: nw-companion tailer (auto-scanned
//! source every launch — log folder/file is NEVER remembered; manual
//! picks are session-only, only the startup mode persists). The exe UI gets ALL data over direct Tauri IPC
//! (`snapshot` command polling + `dpspulse://changed` events + picker
//! commands returning snapshot data) — NO WebSocket dependency in the
//! exe at all (WS origin/CSP/port failures killed Live+Past on Windows).
//! The localhost WS server starts ONLY on explicit `open_web_sync`
//! (optional browser sync). No popups: failures go to the UI error
//! banner + %APPDATA%/DPSPULSE/dpspulse.log.
//!
//! Companion semantics relied on here (companion/src/lib.rs):
//! - Live ALWAYS records from EOF (starts at 0, dummy-safe); existing log
//!   content goes to the History/Past Log session per StartMode, never
//!   into Live totals.
//! - ParseExistingThenLive also watches that file: appended lines feed
//!   History live (pause_past / resume catch-up) while Live counts new
//!   lines only.
//! - One Shared for the whole process lifetime: restarting the tailer
//!   (choose_folder / open_past_log / set_mode) preserves Live totals.
//!   Sessions are NEVER deleted: start_new_session / reset_live / a
//!   NEW combatlog_*.log in folder mode archive the previous Live
//!   session in memory (viewable via view_session) and record into a
//!   fresh one (companion behaviour).

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use nw_companion::{
    auto_scan_log_folder, gen_pairing_code, serve_ws, snapshot_detailed_live_json_past_opts,
    snapshot_ipc_json, tail_file_mode,
    folder_has_logs, resolve_log_folder, tail_folder_mode, ScanResult, Shared, StartMode,
    WsConfig,
};
use serde::Serialize;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

const PORT: u16 = 17321;
const MAIN_TITLE: &str = "DPSPULSE \u{2014} Live combat, exact numbers";

// ---------- config + logging (same format/helpers as gui/src/main.rs) ----------
pub fn config_dir_from(appdata: Option<String>, temp: PathBuf) -> PathBuf {
    appdata.map(PathBuf::from).unwrap_or(temp).join("DPSPULSE")
}
fn config_dir() -> PathBuf {
    config_dir_from(std::env::var("APPDATA").ok(), std::env::temp_dir())
}
#[derive(Clone, PartialEq, Debug)]
pub enum LogChoice {
    Folder(PathBuf),
    File(PathBuf),
}
impl LogChoice {
    pub fn path(&self) -> &PathBuf {
        match self {
            Self::Folder(p) | Self::File(p) => p,
        }
    }
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Folder(_) => "folder",
            Self::File(_) => "file",
        }
    }
    pub fn label(&self) -> String {
        match self {
            Self::Folder(p) => format!("Folder: {}", p.display()),
            Self::File(p) => format!("File: {}", p.display()),
        }
    }
}
/// config.txt persists ONLY the startup mode. The log folder/file is
/// auto-scanned on every launch and manual picks are session-only —
/// never written to disk (legacy folder/file lines are ignored on
/// read and scrubbed on the next save).
pub fn config_text(mode: StartMode) -> String {
    format!("mode\t{}\nconfig-v2", mode.as_str())
}
/// Startup mode. Default (and one-time migration for old configs without
/// `config-v2`): Parse existing + continue live, so History is never a
/// confusing empty 0 on first open. Explicit choice after v2 is respected.
pub fn parse_config_mode(s: &str) -> StartMode {
    if !s.lines().any(|l| l.trim() == "config-v2") {
        return StartMode::ParseExistingThenLive;
    }
    for line in s.lines() {
        if let Some(m) = line.strip_prefix("mode\t") {
            return StartMode::from_str(m);
        }
    }
    StartMode::ParseExistingThenLive
}
/// Startup mode only — any legacy folder/file line in config.txt is
/// deliberately ignored: the source is auto-scanned, not remembered.
fn load_mode() -> StartMode {
    match std::fs::read_to_string(config_dir().join("config.txt")) {
        Ok(text) => parse_config_mode(&text),
        Err(_) => StartMode::ParseExistingThenLive,
    }
}
/// Persist ONLY the mode (also scrubs any legacy folder/file line).
fn save_config(mode: StartMode) {
    let d = config_dir();
    let _ = std::fs::create_dir_all(&d);
    let _ = std::fs::write(d.join("config.txt"), config_text(mode));
}
fn write_log(msg: &str) {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    eprintln!("[{ts}] {msg}");
    let d = config_dir();
    let _ = std::fs::create_dir_all(&d);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(d.join("dpspulse.log"))
    {
        let _ = writeln!(f, "[{ts}] {msg}");
    }
}
pub fn web_url(port: u16, code: &str) -> String {
    format!("https://dpspulse.vercel.app/?live=ws://127.0.0.1:{port}/?code={code}")
}
fn open_browser(url: &str) -> Result<(), String> {
    // rundll32 avoids cmd.exe splitting URL at '&'; no console window either way.
    #[cfg(target_os = "windows")]
    let r = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    r.map(|_| ())
        .map_err(|e| format!("Could not open browser ({e}). Open manually: {url}"))
}


// ---------- log collector (shareable diagnostics, redacted) ----------
/// Redact anything private from a line before it can be shared:
/// Windows/Unix paths (keep only file basename), @handles, emails,
/// pairing codes in URLs, and user-profile segments. Combat-log
/// contents are never collected at all.
pub fn redact(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for token in input.split_inclusive(|c: char| c.is_whitespace()) {
        let (word, ws) = match token.strip_suffix(|c: char| c.is_whitespace()) {
            Some(w) => (w, &token[w.len()..]),
            None => (token, ""),
        };
        let mut w = word.to_string();
        if w.contains("code=") {
            if let Some(i) = w.find("code=") { w.truncate(i + 5); w.push_str("<redacted>"); }
        }
        // Paths: C:\...\file.log or /home/user/.../file -> <path>/file
        let is_path = (w.len() > 3 && w.as_bytes()[1] == b':' && (w.contains('\\') || w.contains('/')))
            || w.starts_with("/home/") || w.starts_with("/Users/") || w.contains(":\\");
        if is_path {
            let base = w.rsplit(|c| c == '\\' || c == '/').next().unwrap_or("");
            w = format!("<path>/{base}");
        }
        // Emails and @handles (incl. name@handle#1234)
        if w.contains('@') {
            let (pre, _) = w.split_once('@').unwrap();
            w = format!("{}@<redacted>", if pre.is_empty() { "" } else { "<name>" });
        }
        out.push_str(&w); out.push_str(ws);
    }
    out
}
fn tail_redacted(path: &std::path::Path, max_lines: usize) -> String {
    let Ok(text) = std::fs::read_to_string(path) else { return "(none)".into() };
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].iter().map(|l| redact(l)).collect::<Vec<_>>().join("\n")
}
fn agg_health(name: &str, agg: &nw_core::Aggregator) -> String {
    // Counts only — never player names/handles or log lines.
    let v = agg.verify();
    let markers: u64 = agg.players.values().map(|p| p.cast_markers).sum();
    format!("{name}: parsed={} dropped={} players={} pets={} types={} flags={} archived_encounters={} entities={} cast_markers={} verifier_ok={} verifier_checks={} verifier_mismatches={}",
        agg.parsed, agg.dropped, agg.players.len(), agg.pets.len(), agg.types.len(),
        agg.flags.len(), agg.archived_encounters.len(), agg.entity_counts.len(),
        markers, v.ok, v.checks, v.mismatches.len())
}
fn diagnostics_text(state: &AppState, app_version: &str) -> String {
    let started = std::time::Instant::now();
    let (light, light_ms) = { let t = std::time::Instant::now();
        let j = snapshot_detailed_live_json_past_opts(&state.shared, true, false, false);
        (j.len(), t.elapsed().as_secs_f64() * 1000.0) };
    let choice = state.choice.lock().unwrap().clone();
    let scan = state.scan.lock().unwrap().clone();
    let d = config_dir();
    let mut crashes = String::new();
    if let Ok(rd) = std::fs::read_dir(d.join("crashes")) {
        let mut files: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        files.sort();
        for f in files.iter().rev().take(3) {
            crashes.push_str(&format!("\n--- {} ---\n{}", f.file_name().unwrap_or_default().to_string_lossy(), tail_redacted(f, 60)));
        }
    }
    if crashes.is_empty() { crashes = "(none)".into(); }
    format!("DPSPULSE diagnostics bundle\nShare this file for support. Paths, handles, emails and pairing codes are redacted; combat-log contents and player names are NOT included.\n\napp_version: {app_version}\nshell_version: {}\nos: {} {}\narch: {}\nunix_time: {}\nmode: {}\nsource_kind: {}\nsource_file: {}\nauto_scan: {}\nauto_scan_candidates: {}\ntransport: tauri-ipc (snapshot command + changed events; NO websocket in exe)\nws_port: {} (0 = web-sync server not started; starts only on Open Web Sync)\nipc: polls={} snapshots_sent={} last_snapshot_bytes={} last_snapshot_gen_ms={:.1}\nstatus: {}\nparse: active={} pct={:.1} lines={} bytes={}/{}\npast: watching={} paused={} updates={} file={}\nlive_lines_total: {}\nws_clients: {}\n{}\n{}\nperf: light_snapshot_bytes={} light_snapshot_gen_ms={:.1} bundle_gen_ms={:.1}\nsource_error: {}\n\n--- source/parse/ws events ---\n{}\n\n--- app log (last 300 lines, redacted) ---\n{}\n\n--- crashes (latest 3, redacted) ---\n{}\n",
        env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::FAMILY, std::env::consts::ARCH,
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|x| x.as_secs()).unwrap_or(0),
        state.mode.lock().unwrap().as_str(),
        choice.as_ref().map(|c| c.kind()).unwrap_or("none"),
        choice.as_ref().map(|c| c.path().file_name().unwrap_or_default().to_string_lossy().into_owned()).unwrap_or_else(|| "none".into()),
        redact(&scan.status),
        scan.candidates.iter().map(|c| redact(c)).collect::<Vec<_>>().join(", "),
        *state.port.lock().unwrap(),
        state.ipc_polls.load(Ordering::Relaxed),
        state.ipc_snapshots.load(Ordering::Relaxed),
        state.ipc_last_bytes.load(Ordering::Relaxed),
        state.ipc_last_ms_x10.load(Ordering::Relaxed) as f64 / 10.0,
        redact(&state.shared.status()),
        state.shared.parse_active.load(Ordering::Relaxed), state.shared.parse_pct(),
        state.shared.parse_lines.load(Ordering::Relaxed),
        state.shared.parse_done_bytes.load(Ordering::Relaxed),
        state.shared.parse_total_bytes.load(Ordering::Relaxed),
        state.shared.past_watching.load(Ordering::Relaxed),
        state.shared.past_paused.load(Ordering::Relaxed),
        state.shared.past_updates.load(Ordering::Relaxed),
        state.shared.past_file_name(),
        state.shared.lines_total.load(Ordering::Relaxed),
        state.shared.clients.load(Ordering::Relaxed),
        agg_health("live_health", &state.shared.agg.lock().unwrap()),
        agg_health("past_health", &state.shared.history.lock().unwrap()),
        light, light_ms, started.elapsed().as_secs_f64() * 1000.0,
        redact(&state.shared.error()),
        state.shared.events().iter().map(|e| redact(e)).collect::<Vec<_>>().join("\n"),
        tail_redacted(&d.join("dpspulse.log"), 300), crashes)
}
/// One-click: save a shareable diagnostics .txt wherever the user picks.
#[tauri::command]
async fn export_diagnostics(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let version = app.package_info().version.to_string();
    let text = diagnostics_text(&state, &version);
    match rfd::FileDialog::new().set_title("Save DPSPULSE diagnostics (safe to share)")
        .set_file_name("dpspulse-diagnostics.txt").add_filter("Text", &["txt"]).save_file() {
        Some(p) => { std::fs::write(&p, text).map_err(|e| e.to_string())?;
            write_log("Diagnostics bundle exported by user");
            Ok(format!("Diagnostics saved to {} — safe to share (redacted).", p.file_name().unwrap_or_default().to_string_lossy())) }
        None => Ok("Diagnostics export cancelled.".into()),
    }
}
fn install_crash_handler() {
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("PANIC: {info}\nbacktrace:\n{}", std::backtrace::Backtrace::force_capture());
        write_log(&msg);
        let dir = config_dir().join("crashes");
        let _ = std::fs::create_dir_all(&dir);
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = std::fs::write(dir.join(format!("crash-{ts}.txt")), redact(&msg));
    }));
}

// ---------- app state ----------
struct TailerHandle {
    stop: Arc<AtomicBool>,
    join: std::thread::JoinHandle<()>,
}

/// Last auto-scan outcome (startup or rescan), for Bootstrap +
/// diagnostics. `status` is the companion ScanResult::summary().
#[derive(Clone, Default)]
struct ScanState {
    status: String,
    candidates: Vec<String>,
    auto_found: bool,
}
impl From<&ScanResult> for ScanState {
    fn from(r: &ScanResult) -> Self {
        Self {
            status: r.summary(),
            candidates: r.candidates.iter().map(|c| c.display().to_string()).collect(),
            auto_found: r.found(),
        }
    }
}

struct AppState {
    shared: Arc<Shared>,
    code: String,
    /// Actual bound WS port (17321, or fallback up to +20); 0 = bind failed.
    port: Mutex<u16>,
    choice: Mutex<Option<LogChoice>>,
    mode: Mutex<StartMode>,
    scan: Mutex<ScanState>,
    tailer: Mutex<Option<TailerHandle>>,
    /// Stops only the WS server / focus poller; tailer has its own flag so
    /// restarting the source never drops connected dashboard clients.
    ws_stop: Arc<AtomicBool>,
    overlay_visible: AtomicBool,
    /// IPC transport proof for diagnostics (polls in, snapshots out).
    ipc_polls: AtomicU64,
    ipc_snapshots: AtomicU64,
    ipc_last_bytes: AtomicU64,
    ipc_last_ms_x10: AtomicU64,
}

#[derive(Serialize, Clone)]
struct Bootstrap {
    /// ws://127.0.0.1:{port}/?code={code}; empty when port == 0.
    live_url: String,
    port: u16,
    code: String,
    /// "Folder: C:\..." / "File: C:\..." label, null when the scan
    /// found nothing and no manual pick has been made this session.
    source: Option<String>,
    source_kind: Option<&'static str>, // "folder" | "file"
    source_path: Option<String>,
    /// StartMode::as_str(): "live" | "existing" | "last-fight".
    mode: &'static str,
    /// True when the current folder came from the auto-scan (startup
    /// or rescan_log_folder), false for a manual session-only pick.
    auto_found: bool,
    /// "Auto-found: <folder> (newest log …, via …)" or the not-found
    /// prompt. `status` also carries the Auto-found prefix while
    /// recording; this field keeps the full scan result stable.
    scan_status: String,
    /// All folders the scan found holding combat logs, newest first.
    scan_candidates: Vec<String>,
    // Frontend contract aliases (openui/m4.jsx)
    log_folder: Option<String>,
    past_paused: bool,
    past_file: String,
    overlay: bool,
    startup_mode: &'static str,
    web_sync_url: String,
    status: String,
    parse_active: bool,
    parse_pct: f64,
    parse_file: String,
    error: String,
    /// "tauri-ipc" — exe UI never uses WebSocket.
    transport: &'static str,
    /// Light snapshot JSON (incl. Past when present) so picker/bootstrap
    /// returns DATA immediately, UI never waits on a socket/poll.
    snapshot: String,
}

fn bootstrap_of(state: &AppState) -> Bootstrap {
    let port = *state.port.lock().unwrap();
    let choice = state.choice.lock().unwrap().clone();
    let scan = state.scan.lock().unwrap().clone();
    Bootstrap {
        // Empty on purpose: exe UI uses Tauri IPC, never WebSocket.
        live_url: String::new(),
        port,
        code: state.code.clone(),
        source: choice.as_ref().map(|c| c.label()),
        source_kind: choice.as_ref().map(|c| c.kind()),
        source_path: choice.as_ref().map(|c| c.path().display().to_string()),
        mode: state.mode.lock().unwrap().as_str(),
        auto_found: scan.auto_found,
        scan_status: scan.status,
        scan_candidates: scan.candidates,
        log_folder: choice.as_ref().map(|c| c.path().display().to_string()),
        past_paused: state.shared.past_paused.load(Ordering::Relaxed),
        past_file: state.shared.past_file_name(),
        overlay: state.overlay_visible.load(Ordering::Relaxed),
        startup_mode: state.mode.lock().unwrap().as_str(),
        web_sync_url: if port > 0 { web_url(port, &state.code) } else { String::new() },
        status: state.shared.status(),
        parse_active: state.shared.parse_active.load(Ordering::Relaxed),
        parse_pct: state.shared.parse_pct(),
        parse_file: state.shared.parse_file.lock().unwrap().clone(),
        error: state.shared.error(),
        transport: "tauri-ipc",
        snapshot: snapshot_detailed_live_json_past_opts(&state.shared, true, false, false),
    }
}

/// Frontend polls this (500ms) + on every `dpspulse://changed` event.
/// Direct IPC: no port, no origin, no CSP, no pairing — cannot be
/// blocked the way the localhost WebSocket was on Windows.
#[tauri::command]
async fn snapshot(state: State<'_, AppState>, detail: Option<String>,
                  include_past: Option<bool>, since: Option<String>)
    -> Result<String, String> {
    state.ipc_polls.fetch_add(1, Ordering::Relaxed);
    let t = std::time::Instant::now();
    let j = snapshot_ipc_json(&state.shared, detail.as_deref().unwrap_or("none"),
        include_past.unwrap_or(false), since.as_deref().unwrap_or(""));
    if !j.is_empty() {
        let n = state.ipc_snapshots.fetch_add(1, Ordering::Relaxed) + 1;
        state.ipc_last_bytes.store(j.len() as u64, Ordering::Relaxed);
        state.ipc_last_ms_x10.store(
            (t.elapsed().as_secs_f64() * 10000.0) as u64, Ordering::Relaxed);
        if n == 1 {
            state.shared.log_event(format!(
                "First IPC snapshot delivered to exe UI ({} bytes, tauri-ipc, no websocket)", j.len()));
            write_log("First IPC snapshot delivered to exe UI (tauri-ipc)");
        }
    }
    Ok(j)
}

/// Stop the current tailer (joining it, so two history parses can never
/// interleave) and start a fresh one for the current choice + mode.
/// Live totals in Shared are preserved; only the drain offset moves to
/// the new source's EOF / parse limit. No choice = no tailer (first run,
/// frontend prompts choose_folder).
fn restart_tailer(state: &AppState) {
    let mut slot = state.tailer.lock().unwrap();
    if let Some(old) = slot.take() {
        // Cancel any in-flight Past Log parse first: it checks every
        // chunk, so join below returns in ms instead of freezing UI
        // for the whole large-file parse.
        state.shared.cancel_parse();
        old.stop.store(true, Ordering::SeqCst);
        // Tailer polls every 100ms; join only waits longer if a history
        // parse is mid-flight, which must finish before the next parse
        // resets History.
        let _ = old.join.join();
    }
    let Some(choice) = state.choice.lock().unwrap().clone() else {
        // Scan found nothing and no manual pick yet: prompt, no error.
        state.shared.clear_error();
        state.shared.set_status(
            "No Neverwinter combat log folder auto-found — choose your GameClient folder              (Neverwinter\\Live\\logs\\GameClient), or start Neverwinter, type /combatlog 1              in game, then Rescan",
        );
        return;
    };
    let mode = *state.mode.lock().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let (sh, stop2) = (state.shared.clone(), stop.clone());
    write_log(&format!(
        "Tailer start: {} · mode {} ({})",
        choice.label(),
        mode.as_str(),
        mode.label()
    ));
    let join = std::thread::spawn(move || match choice {
        LogChoice::Folder(f) => tail_folder_mode(f, sh, stop2, mode),
        LogChoice::File(f) => tail_file_mode(f, sh, stop2, mode),
    });
    *slot = Some(TailerHandle { stop, join });
}

/// Apply a source for THIS SESSION ONLY (manual pick or auto-scan
/// result) and restart the tailer. The folder/file is never saved;
/// only the startup mode persists.
fn apply_choice_and_restart(state: &AppState, choice: LogChoice, mode: StartMode) -> Bootstrap {
    // Synchronous, user-visible validation: never silent nothing.
    match &choice {
        LogChoice::File(p) if !p.is_file() => state.shared.set_error(format!(
            "Combat log file not found: {} — choose it again.", p.display())),
        LogChoice::Folder(p) if !p.is_dir() => state.shared.set_error(format!(
            "Log folder not found: {} — choose Neverwinter\\Live\\logs\\GameClient.", p.display())),
        LogChoice::Folder(p) if !folder_has_logs(p) => state.shared.set_error(format!(
            "No combatlog_*.log in {} (or its GameClient subfolder) — choose Neverwinter\\Live\\logs\\GameClient, or type /combatlog 1 in game; DPSPULSE keeps watching this folder.", p.display())),
        LogChoice::Folder(p) => { state.shared.clear_error();
            state.shared.log_event(format!("Folder resolved to {}", resolve_log_folder(p).display())); }
        LogChoice::File(_) => state.shared.clear_error(),
    }
    // Manual pick: no longer "auto-found" (rescan re-sets this).
    state.shared.set_source_note("");
    state.scan.lock().unwrap().auto_found = false;
    save_config(mode);
    *state.choice.lock().unwrap() = Some(choice);
    *state.mode.lock().unwrap() = mode;
    restart_tailer(state);
    bootstrap_of(state)
}

/// Run the auto-scan and, when a folder is found, make it the
/// session source and restart the tailer. Not found: keep any
/// current source recording; with no source, prompt (error-free).
fn apply_scan(state: &AppState, result: ScanResult) -> Bootstrap {
    state.shared.log_event(result.summary());
    if !result.candidates.is_empty() {
        state.shared.log_event(format!(
            "Auto-scan candidates (newest log first): {}",
            result.candidates.iter().map(|c| c.display().to_string())
                .collect::<Vec<_>>().join(" | ")));
    }
    write_log(&result.summary());
    let found = result.folder.clone();
    *state.scan.lock().unwrap() = ScanState::from(&result);
    match found {
        Some(folder) => {
            state.shared.clear_error();
            state.shared.set_source_note(format!("Auto-found: {}", folder.display()));
            let mode = *state.mode.lock().unwrap();
            *state.choice.lock().unwrap() = Some(LogChoice::Folder(folder));
            save_config(mode); // mode only — folder stays session-only
            restart_tailer(state);
        }
        None => {
            if state.choice.lock().unwrap().is_none() {
                state.shared.clear_error();
                state.shared.set_status(result.summary());
            }
        }
    }
    bootstrap_of(state)
}

/// Rescan for the Neverwinter combat log folder (running process ->
/// registry -> common install paths, newest combat log wins) and
/// restart the tailer on the winner. Async: scan is bounded <~3s
/// and runs off the webview main thread.
#[tauri::command]
async fn rescan_log_folder(state: State<'_, AppState>) -> Result<Bootstrap, String> {
    Ok(apply_scan(&state, auto_scan_log_folder()))
}

fn focus_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

// ---------- commands (frontend: window.__TAURI__.core.invoke) ----------
#[tauri::command]
async fn bootstrap(state: State<'_, AppState>) -> Result<Bootstrap, String> {
    // Async: never block the webview main thread on state locks while a
    // history parse / snapshot generation is in flight.
    Ok(bootstrap_of(&state))
}

/// Native folder picker (GameClient). Async command: picker + tailer
/// restart run off the webview main thread, UI never freezes. Choosing is a
/// session-only fallback (never saved; next launch auto-scans again) and
/// recording starts immediately. Cancelled picker returns unchanged bootstrap.
#[tauri::command]
async fn choose_folder(state: State<'_, AppState>) -> Result<Bootstrap, String> {
    match rfd::FileDialog::new()
        .set_title("Choose Neverwinter log folder: Neverwinter\\Live\\logs\\GameClient")
        .pick_folder()
    {
        Some(p) => {
            let mode = *state.mode.lock().unwrap();
            write_log(&format!("Folder chosen: {}", p.display()));
            Ok(apply_choice_and_restart(&state, LogChoice::Folder(p), mode))
        }
        None => {
            write_log("Folder picker cancelled");
            Ok(bootstrap_of(&state))
        }
    }
}

/// Open Past Log: parse the chosen file into History/Past Log and watch
/// it for appended lines, while Live keeps its totals and records new
/// lines from EOF (tail_file_mode + ParseExistingThenLive). Session-only:
/// the file is not saved; next launch auto-scans the folder again.
#[tauri::command]
async fn open_past_log(state: State<'_, AppState>) -> Result<Bootstrap, String> {
    match rfd::FileDialog::new()
        .set_title("Choose combat log file (combatlog_*.log)")
        .add_filter("Combat log", &["log", "txt"])
        .pick_file()
    {
        Some(p) => {
            write_log(&format!("Past Log chosen: {}", p.display()));
            Ok(apply_choice_and_restart(
                &state,
                LogChoice::File(p),
                StartMode::ParseExistingThenLive,
            ))
        }
        None => {
            write_log("Past Log picker cancelled");
            Ok(bootstrap_of(&state))
        }
    }
}

/// Set startup mode ("live" | "existing" | "last-fight"), persist it
/// (the only persisted setting — never the folder/file),
/// and restart the tailer so History reflects it now. Live is preserved;
/// switching to "live" leaves any already-parsed Past Log in place and
/// still watching its file (companion behaviour).
#[tauri::command]
async fn set_mode(state: State<'_, AppState>, mode: String) -> Result<Bootstrap, String> {
    let mode = match mode.trim() {
        "live" => StartMode::LiveFromNow,
        "existing" => StartMode::ParseExistingThenLive,
        "last-fight" => StartMode::LastFightOnly,
        other => return Err(format!("Unknown mode: {other} (use live|existing|last-fight)")),
    };
    *state.mode.lock().unwrap() = mode;
    save_config(mode); // mode is the only thing that persists
    if state.choice.lock().unwrap().is_some() {
        restart_tailer(&state);
    }
    write_log(&format!("Startup mode: {}", mode.as_str()));
    Ok(bootstrap_of(&state))
}

/// Pause/resume Past Log live updates. Resume catches up every line
/// appended while paused (companion reads from the saved byte offset).
#[tauri::command]
async fn pause_past(state: State<'_, AppState>, paused: bool) -> Result<Bootstrap, String> {
    state.shared.set_past_paused(paused);
    write_log(&format!("Past Log updates {}", if paused { "paused" } else { "resumed" }));
    Ok(bootstrap_of(&state))
}

/// Cancel background Past Log parse (checked every chunk).
#[tauri::command]
async fn cancel_parse(state: State<'_, AppState>) -> Result<Bootstrap, String> {
    state.shared.cancel_parse();
    write_log("Past Log parse cancel requested");
    Ok(bootstrap_of(&state))
}

/// Fresh Live recording from now (tailer offset stays at EOF).
/// The previous session is ARCHIVED in memory, never deleted —
/// it stays viewable in the snapshot `sessions` list.
#[tauri::command]
async fn reset_live(state: State<'_, AppState>) -> Result<Bootstrap, String> {
    state.shared.reset_session();
    write_log("Live session reset (previous session archived in memory, nothing deleted)");
    Ok(bootstrap_of(&state))
}

/// Start a new live session anytime: previous session archived in
/// memory (nothing deleted), view switches to the new recording
/// session. Empty current session archives nothing.
#[tauri::command]
async fn start_new_session(state: State<'_, AppState>) -> Result<Bootstrap, String> {
    let archived = state.shared.start_new_session();
    write_log(if archived {
        "New live session started (previous session archived in memory)"
    } else {
        "New live session started (previous session was empty, nothing archived)"
    });
    Ok(bootstrap_of(&state))
}

/// Switch the viewed session. `index` uses the snapshot `sessions`
/// list semantics (archived first, recording last): None/null or
/// the recording index views the recording session, a lower index
/// views that archived session. Recording always continues into
/// the newest session regardless of the view.
#[tauri::command]
async fn view_session(state: State<'_, AppState>, index: Option<usize>)
    -> Result<Bootstrap, String> {
    if state.shared.view_session_list_index(index) {
        write_log(&format!("Viewing session index {index:?} (None/recording = newest)"));
    } else {
        // Stale/invalid index: view unchanged, still return Bootstrap
        // so the UI re-syncs from the snapshot sessions list.
        write_log(&format!(
            "view_session ignored: no session at index {index:?} ({} archived + recording)",
            state.shared.archived_session_count()));
    }
    Ok(bootstrap_of(&state))
}

/// Show/hide the always-on-top transparent overlay window (frontend
/// overlay route: index.html#overlay). Returns new visibility.
/// Async on purpose: creating a WebView2 window from a synchronous
/// (main-thread) command can deadlock on Windows.
#[tauri::command]
async fn toggle_overlay(app: AppHandle) -> Result<bool, String> {
    if let Some(w) = app.get_webview_window("overlay") {
        let visible = w.is_visible().unwrap_or(false);
        if visible {
            w.hide().map_err(|e| e.to_string())?;
            Ok(false)
        } else {
            w.show().map_err(|e| e.to_string())?;
            let _ = w.set_focus();
            Ok(true)
        }
    } else {
        WebviewWindowBuilder::new(&app, "overlay", WebviewUrl::App("index.html#overlay".into()))
            .title("DPSPULSE Overlay")
            .inner_size(360.0, 480.0)
            .min_inner_size(260.0, 200.0)
            .always_on_top(true)
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .skip_taskbar(true)
            .resizable(true)
            .build()
            .map_err(|e| e.to_string())?;
        write_log("Overlay window created");
        Ok(true)
    }
}

/// Open dpspulse.vercel.app pre-paired to this exe's live feed.
/// ONLY ever called from this explicit frontend command.
#[tauri::command]
async fn open_web_sync(state: State<'_, AppState>) -> Result<String, String> {
    // WS server exists ONLY for optional browser sync; start it lazily
    // here so the exe itself never depends on a socket/port/origin.
    let mut port = *state.port.lock().unwrap();
    if port == 0 {
        let cfg = WsConfig {
            port: PORT,
            pairing_code: state.code.clone(),
            allowed_origins: vec!["https://dpspulse.vercel.app".into()],
        };
        match serve_ws(cfg, state.shared.clone(), state.ws_stop.clone()) {
            Ok(p) => { port = p; *state.port.lock().unwrap() = p;
                write_log(&format!("Web-sync WS started on demand 127.0.0.1:{p}")); }
            Err(e) => return Err(format!(
                "Web sync unavailable: ports {PORT}–{} busy ({e}). Recording and this window keep working (Tauri IPC).",
                PORT + 20)),
        }
    }
    let url = web_url(port, &state.code);
    open_browser(&url)?;
    write_log("Opened DPSPULSE Web sync in browser (explicit command)");
    Ok(url)
}

#[tauri::command]
async fn quit(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    write_log("Quit requested");
    state.ws_stop.store(true, Ordering::SeqCst);
    if let Some(old) = state.tailer.lock().unwrap().take() {
        old.stop.store(true, Ordering::SeqCst);
    }
    app.exit(0);
    Ok(())
}

// Frontend contract names (openui/m4.jsx) -> same implementations.
#[tauri::command]
async fn choose_log_folder(state: State<'_, AppState>) -> Result<Bootstrap, String> { choose_folder(state).await }
#[tauri::command]
async fn set_startup_mode(state: State<'_, AppState>, mode: String) -> Result<Bootstrap, String> { set_mode(state, mode).await }
#[tauri::command]
async fn set_past_paused(state: State<'_, AppState>, paused: bool) -> Result<Bootstrap, String> { pause_past(state, paused).await }
#[tauri::command]
async fn set_overlay(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> Result<Bootstrap, String> {
    let visible = app.get_webview_window("overlay").and_then(|w| w.is_visible().ok()).unwrap_or(false);
    if visible != enabled { toggle_overlay(app).await?; }
    state.overlay_visible.store(enabled, Ordering::Relaxed);
    Ok(bootstrap_of(&state))
}

fn main() {
    // Log-only failures: no popup dialog, ever.
    install_crash_handler();
    if std::env::args().any(|a| a == "--smoke") {
        // Production must serve the embedded frontendDist via tauri://
        // (http://tauri.localhost on Windows), never a dev server.
        // is_dev() is true when built without the custom-protocol feature,
        // which is exactly the localhost-refused bug users hit.
        if tauri::is_dev() {
            write_log("SMOKE FAIL: dev-mode build (custom-protocol feature missing); webview would load a localhost devUrl");
            std::process::exit(2);
        }
        write_log("SMOKE ok (production embedded frontend, config dir + log writable, exiting before GUI)");
        return;
    }

    let mode = load_mode();
    // Auto-scan EVERY launch (bounded <~3s): the log folder is never
    // remembered. Manual choose/open_past_log are session-only
    // fallbacks; rescan_log_folder re-runs this scan on demand.
    let scan = auto_scan_log_folder();
    write_log(&format!(
        "DPSPULSE Tauri shell starting ({MAIN_TITLE}); mode: {}; {}",
        mode.as_str(),
        scan.summary()
    ));
    let shared = Shared::new();
    shared.log_event(scan.summary());
    if !scan.candidates.is_empty() {
        shared.log_event(format!(
            "Auto-scan candidates (newest log first): {}",
            scan.candidates.iter().map(|c| c.display().to_string())
                .collect::<Vec<_>>().join(" | ")));
    }
    let choice = scan.folder.clone().map(LogChoice::Folder);
    if let Some(folder) = &scan.folder {
        shared.set_source_note(format!("Auto-found: {}", folder.display()));
    } else {
        shared.set_status(scan.summary());
    }
    let scan_state = ScanState::from(&scan);
    let state = AppState {
        shared,
        code: gen_pairing_code(),
        port: Mutex::new(0),
        choice: Mutex::new(choice),
        mode: Mutex::new(mode),
        scan: Mutex::new(scan_state),
        tailer: Mutex::new(None),
        ws_stop: Arc::new(AtomicBool::new(false)),
        overlay_visible: AtomicBool::new(false),
        ipc_polls: AtomicU64::new(0),
        ipc_snapshots: AtomicU64::new(0),
        ipc_last_bytes: AtomicU64::new(0),
        ipc_last_ms_x10: AtomicU64::new(0),
    };

    let result = tauri::Builder::default()
        // Single instance FIRST: a second launch focuses this window and
        // exits before setup, so it never starts a second tailer/WS.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            write_log("Second launch: focusing existing window (no popup, no browser)");
            focus_main(app);
        }))
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            snapshot,
            choose_folder,
            open_past_log,
            set_mode,
            pause_past,
            cancel_parse,
            reset_live,
            start_new_session,
            view_session,
            toggle_overlay,
            open_web_sync,
            choose_log_folder,
            rescan_log_folder,
            set_startup_mode,
            set_past_paused,
            set_overlay,
            export_diagnostics,
            quit
        ])
        .setup(|app| {
            let state = app.state::<AppState>();
            // Persist mode only; also scrubs any legacy remembered
            // folder/file line from config.txt.
            save_config(*state.mode.lock().unwrap());
            // Auto-start recording from the auto-scanned folder (or
            // prompt for a manual pick when the scan found nothing).
            restart_tailer(&state);
            // NO WebSocket at startup: exe UI = Tauri IPC only. Emit a
            // lightweight changed-event when data moves so the UI polls
            // `snapshot` immediately (500ms poll is the fallback).
            {
                let (shared, stop, handle) = (
                    state.shared.clone(),
                    state.ws_stop.clone(),
                    app.handle().clone(),
                );
                std::thread::spawn(move || {
                    let mut last = u64::MAX;
                    while !stop.load(Ordering::SeqCst) {
                        let fp = shared.change_fingerprint();
                        if fp != last {
                            last = fp;
                            let _ = handle.emit("dpspulse://changed", fp.to_string());
                        }
                        std::thread::sleep(std::time::Duration::from_millis(200));
                    }
                });
            }
            write_log("Transport: tauri-ipc (snapshot command + changed events); websocket OFF until Open Web Sync");
            // Companion /dpspulse-focus probe (old GUI single-instance
            // check) asks this window to focus; poll the flag, log only.
            {
                let (shared, stop, handle) = (
                    state.shared.clone(),
                    state.ws_stop.clone(),
                    app.handle().clone(),
                );
                std::thread::spawn(move || {
                    while !stop.load(Ordering::SeqCst) {
                        if shared.focus_requested.swap(false, Ordering::SeqCst) {
                            write_log("Focus requested via /dpspulse-focus");
                            focus_main(&handle);
                        }
                        std::thread::sleep(std::time::Duration::from_millis(250));
                    }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(e) = result {
        write_log(&format!("Tauri run failed: {e}"));
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_persists_mode_only_never_folder_or_file() {
        // Session-only source: config_text carries no folder/file/path.
        for mode in StartMode::ALL {
            let text = config_text(mode);
            assert_eq!(text, format!("mode\t{}\nconfig-v2", mode.as_str()));
            assert!(!text.contains("folder") && !text.contains("file\t")
                && !text.contains("GameClient") && !text.contains("combatlog"),
                "{text}");
            assert_eq!(parse_config_mode(&text), mode);
        }
        // Legacy config with a remembered folder: mode still read,
        // folder line ignored (load_mode never returns a source).
        assert_eq!(
            parse_config_mode("folder\tC:\\Games\\GameClient\nmode\tlast-fight\nconfig-v2"),
            StartMode::LastFightOnly
        );
        // No config-v2 (or no mode line): default existing, never empty History.
        assert_eq!(
            parse_config_mode("folder\tC:\\Games\nmode\tlive"),
            StartMode::ParseExistingThenLive
        );
        assert_eq!(
            parse_config_mode("folder\tC:\\Games"),
            StartMode::ParseExistingThenLive
        );
        assert_eq!(parse_config_mode(""), StartMode::ParseExistingThenLive);
    }

    #[test]
    fn config_dir_uses_appdata() {
        assert_eq!(
            config_dir_from(
                Some("C:\\Users\\x\\AppData\\Roaming".into()),
                PathBuf::from("/tmp")
            ),
            PathBuf::from("C:\\Users\\x\\AppData\\Roaming").join("DPSPULSE")
        );
    }

    #[test]
    fn web_url_shape() {
        assert_eq!(
            web_url(17321, "123456"),
            "https://dpspulse.vercel.app/?live=ws://127.0.0.1:17321/?code=123456"
        );
    }

    #[test]
    fn redact_paths_handles_codes() {
        let r = redact(r"Folder: C:\Users\bob\GameClient\combatlog_1.log Ar-chew@imortal#9562 a@b.com ws://127.0.0.1:17321/?code=123456 /home/bob/x.log");
        assert!(!r.contains("bob") && !r.contains("imortal") && !r.contains("123456") && !r.contains("a@b"), "{r}");
        assert!(r.contains("combatlog_1.log"), "{r}");
    }

    #[test]
    fn no_dev_url_leak() {
        // Regression: prod exe showed "localhost refused to connect"
        // because cargo build without custom-protocol = dev mode = devUrl.
        let conf = include_str!("../tauri.conf.json");
        assert!(!conf.contains("devUrl"), "devUrl must not leak into prod config");
        assert!(!conf.contains("localhost:1420"));
        assert!(conf.contains("frontendDist"));
        let cargo = include_str!("../Cargo.toml");
        assert!(cargo.contains("default = [\"custom-protocol\"]"));
        assert!(!tauri::is_dev(), "tests/prod must build with custom-protocol");
    }

}
