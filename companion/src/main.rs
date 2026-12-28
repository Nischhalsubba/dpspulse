use nw_companion::*;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;


// ---------- bulletproof logging / visibility ----------
fn log_paths() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() { v.push(d.join("dpspulse.log")); }
    }
    let base = std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
    v.push(base.join("DPSPULSE").join("dpspulse.log"));
    v
}
fn log(msg: &str) {
    println!("{msg}");
    let _ = std::io::stdout().flush();
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    for path in log_paths() {
        if let Some(d) = path.parent() { let _ = std::fs::create_dir_all(d); }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = writeln!(f, "[{ts}] {msg}");
        }
    }
}
#[cfg(target_os = "windows")]
fn message_box(title: &str, text: &str) {
    #[link(name = "user32")]
    extern "system" { fn MessageBoxW(h: *mut std::ffi::c_void, t: *const u16, c: *const u16, ty: u32) -> i32; }
    let t: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let c: Vec<u16> = title.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), 0x10); } // MB_ICONERROR
}
#[cfg(not(target_os = "windows"))]
fn message_box(_t: &str, _x: &str) {}
static FATAL: AtomicBool = AtomicBool::new(false);
fn fatal(msg: &str) { FATAL.store(true, Ordering::SeqCst);
    log(&format!("ERROR: {msg}"));
    log("If this keeps happening, send dpspulse.log (next to DPSPULSE.exe) as a screenshot/file.");
    message_box("DPSPULSE error", &format!("{msg}\n\nDetails written to dpspulse.log next to DPSPULSE.exe — please send that file/screenshot."));
    pause("DPSPULSE stopped. See error above.");
}

fn pause(msg: &str) {
    println!("\n{msg}");
    print!("\nPress Enter to close...");
    let _ = std::io::stdout().flush();
    let mut l = String::new();
    let _ = std::io::stdin().read_line(&mut l);
}
fn config_path() -> PathBuf {
    let base = std::env::var("APPDATA").map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("DPSPULSE").join("config.txt")
}
fn load_config() -> Option<PathBuf> {
    let s = std::fs::read_to_string(config_path()).ok()?;
    let p = PathBuf::from(s.trim());
    if p.is_dir() { Some(p) } else { None }
}
fn save_config(p: &PathBuf) {
    let c = config_path();
    if let Some(d) = c.parent() { let _ = std::fs::create_dir_all(d); }
    let _ = std::fs::write(&c, p.display().to_string());
}
/// Native folder picker (Windows: PowerShell FolderBrowserDialog, no deps).
fn pick_folder() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let script = "Add-Type -AssemblyName System.Windows.Forms; \
            $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
            $d.Description = 'Choose your Neverwinter log folder: Neverwinter\\Live\\logs\\GameClient (the folder containing combatlog_*.log files)'; \
            $d.ShowNewFolderButton = $false; \
            if ($d.ShowDialog() -eq 'OK') { Write-Output $d.SelectedPath }";
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile","-ExecutionPolicy","Bypass","-STA","-Command", script]).output().map_err(|e|{log(&format!("picker failed to start powershell: {e}"));e}).ok()?;
        log(&format!("picker exit={:?} stdout={:?} stderr={:?}", out.status.code(), String::from_utf8_lossy(&out.stdout).trim(), String::from_utf8_lossy(&out.stderr).trim())); let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if s.is_empty() { None } else { Some(PathBuf::from(s)) }
    }
    #[cfg(not(target_os = "windows"))]
    { None }
}
fn open_browser(url: &str) {
    // rundll32 avoids cmd.exe splitting the URL at '&' (old bug: ?live=...&code= broke)
    #[cfg(target_os = "windows")]
    { match std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn() {
        Ok(c) => log(&format!("browser open spawned pid={} url={url}", c.id())),
        Err(e) => log(&format!("browser open FAILED {e} — open manually: {url}")),
      } }
    #[cfg(target_os = "macos")]
    { let _ = std::process::Command::new("open").arg(url).spawn(); }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    { let _ = std::process::Command::new("xdg-open").arg(url).spawn(); }
}

fn run() {
    let args: Vec<String> = std::env::args().collect();
    let get = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    println!("========================================");
    println!("  DPSPULSE — Live combat, exact numbers");
    println!("========================================");
    println!("Neverwinter stores combat logs in:");
    println!("  Neverwinter\\Live\\logs\\GameClient\\combatlog_YYYY-MM-DD_HH-MM-SS.log");
    println!("In game type /combatlog 1 to start logging (file grows live).");
    println!();

    // 1) Folder: --folder > remembered config > YOU pick (no PC-wide search)
    let folder: Option<PathBuf> = if let Some(f) = get("--folder") {
        Some(PathBuf::from(f))
    } else if has("--replay") {
        None
    } else if !has("--pick") && load_config().is_some() {
        let f = load_config().unwrap();
        println!("Using remembered log folder: {}", f.display());
        println!("(run with --pick to choose a different folder)");
        Some(f)
    } else {
        println!("Choose your GameClient log folder in the picker window...");
        match pick_folder() {
            Some(f) => { save_config(&f); println!("✓ Folder saved: {}", f.display()); Some(f) }
            None => None,
        }
    };
    if !has("--replay") && folder.is_none() {
        fatal("No folder chosen, so DPSPULSE cannot read live logs yet.\n\
               Run DPSPULSE again and pick: Neverwinter\\Live\\logs\\GameClient\n\
               (the folder that contains combatlog_*.log files).\n\
               Tip: in game type /combatlog 1 first so the folder/file exists.");
        return;
    }
    if let Some(f) = &folder {
        if !f.is_dir() {
            fatal(&format!("Folder not found: {}\nCheck the path and run again with --pick.", f.display()));
            return;
        }
        match newest_log(f) {
            Some(l) => println!("✓ Newest log: {}", l.display()),
            None => println!("! No combatlog_*.log in that folder yet — in game type /combatlog 1. DPSPULSE will pick it up automatically."),
        }
    }

    // 2) WebSocket server (error = stay open with plain message, never flash-close)
    let port: u16 = get("--port").and_then(|v| v.parse().ok()).unwrap_or(17321);
    let code = get("--code").unwrap_or_else(gen_pairing_code);
    let mut origins: Vec<String> = vec!["https://dpspulse.vercel.app".into()];
    if let Some(o) = get("--origin") { origins.push(o); }
    let sh = Shared::new();
    let stop = Arc::new(AtomicBool::new(false));
    let bound = match serve_ws(WsConfig { port, pairing_code: code.clone(), allowed_origins: origins }, sh.clone(), stop.clone()) {
        Ok(p) => p,
        Err(e) => {
            fatal(&format!("Could not start live sync on 127.0.0.1:{port} ({e}).\n\
                            DPSPULSE is probably already running — close the other DPSPULSE window first."));
            return;
        }
    };
    let live_url = format!("http://127.0.0.1:{}/", bound);
    let web_url = format!("https://dpspulse.vercel.app/?live=ws://127.0.0.1:{}/?code={}", bound, code);

    // 3) Tail / replay
    if let Some(file) = get("--replay") {
        let speed: f64 = get("--speed").and_then(|v| v.parse().ok()).unwrap_or(10.0);
        println!("Replaying {file} at {speed}x");
        let sh2 = sh.clone();
        std::thread::spawn(move || { let _ = replay(std::path::Path::new(&file), speed, &sh2); });
    } else if let Some(f) = folder.clone() {
        let sh2 = sh.clone(); let stop2 = stop.clone();
        std::thread::spawn(move || tail_folder(f, sh2, stop2, std::env::args().any(|a| a=="--include-existing")));
    }

    // 4) Overlay (default ON for DPSPULSE launcher; --no-overlay to skip)
    if !has("--no-overlay") {
        if let Ok(exe) = std::env::current_exe() {
            let overlay = exe.with_file_name(if cfg!(windows) { "overlay.exe" } else { "overlay" });
            if overlay.exists() {
                let mut cmd = std::process::Command::new(&overlay);
                if let Some(f) = &folder { cmd.arg("--folder").arg(f); }
                cmd.arg("--code").arg(&code);
                match cmd.spawn() {
                    Ok(mut child) => { log(&format!("✓ Overlay started pid={}", child.id()));
                        std::thread::spawn(move || match child.wait() {
                            Ok(st) => log(&format!("! Overlay exited code={:?} — web sync still works. Check dpspulse-overlay.log", st.code())),
                            Err(e) => log(&format!("! Overlay wait failed: {e}")),
                        }); }
                    Err(e) => log(&format!("! Overlay failed to start: {e}")),
                }
            } else { println!("! overlay.exe not found next to DPSPULSE — web sync still works"); }
        }
    }

    // 5) Open web paired
    println!("\n✓ Live sync ready. Pairing code: {code}");
    println!("  Local dashboard: {live_url}");
    println!("  DPSPULSE Web (optional sync): {web_url}");
    if !has("--no-open") {
        println!("✓ Opening local dashboard...");
        open_browser(&live_url);
    }
    println!("\nKeep this window open while playing. Close it to stop DPSPULSE.");
    println!("Status updates every 5 seconds:\n");

    // 6) Stay open with live status
    loop {
        std::thread::sleep(std::time::Duration::from_secs(5));
        let clients = sh.clients.load(Ordering::SeqCst);
        let lines = sh.lines_total.load(Ordering::SeqCst);
        let log = sh.log_file.lock().unwrap().clone();
        println!("[status] web clients connected: {clients} | log lines read: {lines} | log: {}",
            if log.is_empty() { "waiting for combatlog_*.log (/combatlog 1 in game)".into() } else { log });
        if clients == 0 {
            println!("         No web client yet — open: {live_url}");
        }
    }
}

fn main() {
    log("=== DPSPULSE starting ===");
    if let Ok(exe) = std::env::current_exe() { log(&format!("exe: {}", exe.display())); }
    log(&format!("args: {:?}", std::env::args().collect::<Vec<_>>()));
    std::panic::set_hook(Box::new(|info| {
        log(&format!("PANIC: {info}"));
    }));
    match std::panic::catch_unwind(run) {
        Ok(()) => { log("DPSPULSE exited normally."); if !FATAL.load(Ordering::SeqCst) { pause("DPSPULSE finished."); } }
        Err(e) => {
            let m = if let Some(s) = e.downcast_ref::<&str>() { s.to_string() }
                    else if let Some(s) = e.downcast_ref::<String>() { s.clone() }
                    else { "unknown panic".into() };
            fatal(&format!("DPSPULSE crashed: {m}"));
        }
    }
}
