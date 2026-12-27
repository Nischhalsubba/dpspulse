use nw_companion::*;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

fn candidate_folders() -> Vec<PathBuf> {
    let mut v = Vec::new();
    let suffixes = [
        r"Games\Cryptic Studios\Neverwinter\Live\logs\GameClient",
        r"Cryptic Studios\Neverwinter\Live\logs\GameClient",
        r"Neverwinter\Live\logs\GameClient",
        r"Arc\Neverwinter\Live\logs\GameClient",
        r"Steam\steamapps\common\Neverwinter\Live\logs\GameClient",
    ];
    for drive in ["C:", "D:", "E:"] {
        for base in [format!(r"{}\Users\Public", drive), format!(r"{}\Program Files", drive),
                     format!(r"{}\Program Files (x86)", drive), drive.to_string()] {
            for s in suffixes { v.push(PathBuf::from(format!(r"{}\{}", base, s))); }
        }
    }
    if let Ok(home) = std::env::var("USERPROFILE") {
        for s in suffixes { v.push(PathBuf::from(format!(r"{}\{}", home, s))); }
    }
    v
}
fn detect_folder() -> Option<PathBuf> {
    // Prefer folder containing a combatlog, else existing folder
    let cands = candidate_folders();
    for c in &cands {
        if let Ok(rd) = std::fs::read_dir(c) {
            if rd.flatten().any(|e| e.file_name().to_string_lossy().starts_with("combatlog_")) { return Some(c.clone()); }
        }
    }
    cands.into_iter().find(|c| c.is_dir())
}
fn open_browser(url: &str) {
    #[cfg(target_os = "windows")]
    { let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn(); }
    #[cfg(target_os = "macos")]
    { let _ = std::process::Command::new("open").arg(url).spawn(); }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    { let _ = std::process::Command::new("xdg-open").arg(url).spawn(); }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let get = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let port: u16 = get("--port").and_then(|v| v.parse().ok()).unwrap_or(17321);
    let code = get("--code").unwrap_or_else(gen_pairing_code);
    let mut origins: Vec<String> = vec!["https://dpspulse.vercel.app".into()];
    if let Some(o) = get("--origin") { origins.push(o); }
    let sh = Shared::new();
    let stop = Arc::new(AtomicBool::new(false));
    let bound = serve_ws(WsConfig { port, pairing_code: code.clone(), allowed_origins: origins }, sh.clone(), stop.clone())
        .expect("bind 127.0.0.1 — is DPSPULSE already running?");
    let live_url = format!("https://dpspulse.vercel.app/?live=ws://127.0.0.1:{}/?code={}", bound, code);
    println!("========================================");
    println!("  DPSPULSE — Live combat, exact numbers");
    println!("========================================");

    if let Some(file) = get("--replay") {
        let speed: f64 = get("--speed").and_then(|v| v.parse().ok()).unwrap_or(10.0);
        println!("Replaying {} at {}x", file, speed);
        let sh2 = sh.clone();
        std::thread::spawn(move || { let _ = replay(std::path::Path::new(&file), speed, &sh2); });
    } else {
        let folder = get("--folder").map(PathBuf::from).or_else(detect_folder);
        match folder {
            Some(f) => {
                println!("✓ Log folder found: {}", f.display());
                println!("  In game type /combatlog 1 if logging is not on yet.");
                let sh2 = sh.clone(); let stop2 = stop.clone(); let f2 = f.clone();
                std::thread::spawn(move || tail_folder(f2, sh2, stop2));
                if has("--overlay") {
                    if let Ok(exe) = std::env::current_exe() {
                        let overlay = exe.with_file_name(if cfg!(windows) { "overlay.exe" } else { "overlay" });
                        if overlay.exists() {
                            let _ = std::process::Command::new(&overlay).arg("--folder").arg(&f).spawn();
                            println!("✓ Overlay started");
                        } else { println!("! overlay.exe not found next to companion — skipping overlay"); }
                    }
                }
            }
            None => {
                println!("! Neverwinter log folder not found automatically.");
                println!("  1. In game type /combatlog 1, play a minute, /combatlog 0");
                println!("  2. Find combatlog_*.log under Neverwinter\\Live\\logs\\GameClient");
                println!("  3. Re-run: companion.exe --folder \"C:\\path\\to\\GameClient\"");
                println!("  Opening web upload mode meanwhile — drop your .log there.");
            }
        }
    }
    println!("✓ Live sync ready (pairing code {})", code);
    if !has("--no-open") {
        println!("✓ Opening {} …", live_url);
        println!("  Browser may ask Local Network permission — click Allow. Then you're synced.");
        open_browser(&live_url);
    } else {
        println!("Open: {}", live_url);
    }
    println!("Keep this window open while playing. Close it to stop.");
    loop { std::thread::sleep(std::time::Duration::from_secs(3600)); }
}
