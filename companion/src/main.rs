use nw_companion::*;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let get = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let port: u16 = get("--port").and_then(|v| v.parse().ok()).unwrap_or(17321);
    let code = get("--code").unwrap_or_else(gen_pairing_code);
    let origins: Vec<String> = get("--origin").map(|o| vec![o]).unwrap_or_default();
    let sh = Shared::new();
    let stop = Arc::new(AtomicBool::new(false));
    let bound = serve_ws(WsConfig { port, pairing_code: code.clone(), allowed_origins: origins }, sh.clone(), stop.clone())
        .expect("bind 127.0.0.1");
    println!("nw-companion ws://127.0.0.1:{}/?code={}  pairing code: {}", bound, code, code);
    if let Some(file) = get("--replay") {
        let speed: f64 = get("--speed").and_then(|v| v.parse().ok()).unwrap_or(10.0);
        println!("replaying {} at {}x", file, speed);
        let sh2 = sh.clone();
        std::thread::spawn(move || {
            match replay(std::path::Path::new(&file), speed, &sh2) {
                Ok(n) => println!("replay done: {} lines", n),
                Err(e) => eprintln!("replay error: {}", e),
            }
        });
    } else {
        let folder = PathBuf::from(get("--folder").unwrap_or_else(|| ".".into()));
        println!("tailing newest combatlog_*.log in {}", folder.display());
        let sh2 = sh.clone(); let stop2 = stop.clone();
        std::thread::spawn(move || tail_folder(folder, sh2, stop2));
    }
    loop { std::thread::sleep(std::time::Duration::from_secs(3600)); }
}
