use nw_companion::*;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

fn log_path() -> Option<String> { std::env::var("DPSPULSE_GOLDEN_LOG").ok().filter(|p| std::path::Path::new(p).exists()) }

fn ws_connect(port: u16, path: &str, origin: Option<&str>) -> TcpStream {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let origin_hdr = origin.map(|o| format!("Origin: {}\r\n", o)).unwrap_or_default();
    s.write_all(format!("GET {} HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n{}\r\n", path, origin_hdr).as_bytes()).unwrap();
    s
}
fn read_until(s: &mut TcpStream, needle: &str) -> String {
    let mut acc = String::new(); let mut buf = [0u8; 65536];
    for _ in 0..50 {
        match s.read(&mut buf) { Ok(0) => break, Ok(n) => { acc.push_str(&String::from_utf8_lossy(&buf[..n])); if acc.contains(needle) { break; } } Err(_) => break }
    }
    acc
}

#[test]
fn ws_accept_rfc6455_vector() {
    assert_eq!(ws_accept("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
}

#[test]
fn replay_golden_and_ws_snapshots() {
    let Some(LOG) = log_path() else { return };
    let sh = Shared::new();
    let stop = Arc::new(AtomicBool::new(false));
    let port = serve_ws(WsConfig { port: 0, pairing_code: "123456".into(), allowed_origins: vec!["https://tracker.example".into()] }, sh.clone(), stop.clone()).unwrap();
    // wrong pairing code rejected
    let mut bad = ws_connect(port, "/?code=999999", None);
    assert!(read_until(&mut bad, "403").contains("403"), "bad code must 403");
    // bad origin rejected even with right code
    let mut bad2 = ws_connect(port, "/?code=123456", Some("https://evil.example"));
    assert!(read_until(&mut bad2, "403").contains("403"), "bad origin must 403");
    // good client
    let mut good = ws_connect(port, "/?code=123456", Some("https://tracker.example"));
    let hello = read_until(&mut good, "hello");
    assert!(hello.contains("101") && hello.contains("\"paired\":true"), "hello: {}", &hello[..hello.len().min(300)]);
    // replay at very high speed (API accepts any f64; CLI exposes 1/10/100)
    let n = replay(std::path::Path::new(&LOG), 1_000_000.0, &sh).unwrap();
    assert_eq!(n, 155_220);
    // snapshot totals match golden
    let snap = snapshot_json(&sh);
    assert!(snap.contains("\"parsed\":155198"), "parsed in snap");
    assert!(snap.contains("\"dropped\":22"), "dropped in snap");
    
    // extract PlayerOne damage
    let agg = sh.agg.lock().unwrap();
    let ar = agg.sorted_players()[0];
    assert!((ar.damage - 5_085_000_000.0).abs() < 5_000_000.0, "PlayerOne damage {}", ar.damage);
    assert_eq!(ar.hits, 13_548);
    drop(agg);
    // WS client receives live snapshots with totals
    let got = read_until(&mut good, "snapshot");
    assert!(got.contains("\"type\":\"snapshot\"") , "ws snapshot received");
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
}

#[test]
fn tail_partial_lines_and_rotation() {
    let dir = std::env::temp_dir().join(format!("nw-tail-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f1 = dir.join("combatlog_2026-01-01_00-00-00.log");
    std::fs::write(&f1, "26:11:22:10:37:11.6::PlayerTen,P[1 PlayerTen@x],,*,Boss,C[3 Boss],Lashing Blade,Pn.a,Physical,Critical,1000,2000\n26:11:22:10:37:12.6::PlayerTen,P[1 PlayerTen@x],,*,Boss,C[3 Boss],Lashing Blade,Pn.a,Physical,,500").unwrap(); // partial, no newline
    let sh = Shared::new();
    let stop = Arc::new(AtomicBool::new(false));
    let (d, s2, st) = (dir.clone(), sh.clone(), stop.clone());
    let h = std::thread::spawn(move || tail_folder(d, s2, st, true));
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(sh.agg.lock().unwrap().parsed, 1, "partial line held");
    // complete partial line via append
    let mut f = std::fs::OpenOptions::new().append(true).open(&f1).unwrap();
    f.write_all(b",2000\n").unwrap(); drop(f);
    std::thread::sleep(Duration::from_millis(600));
    {
        let agg = sh.agg.lock().unwrap();
        assert_eq!(agg.parsed, 2);
        assert_eq!(agg.players["PlayerTen"].damage, 1500.0);
    }
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    h.join().unwrap();
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn tail_folder_auto_switches_to_new_live_log() {
    let dir = std::env::temp_dir().join(format!("nw-live-switch-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let line = |dmg: u32| format!("26:11:22:10:37:11.6::Gal,P[1 Gal@x],,*,Boss,C[3 Boss],Lashing Blade,Pn.a,Physical,,{dmg},2000\n");
    std::fs::write(dir.join("combatlog_2026-01-01_00-00-00.log"), line(1000)).unwrap();
    let sh = Shared::new();
    let stop = Arc::new(AtomicBool::new(false));
    let (d, s2, st) = (dir.clone(), sh.clone(), stop.clone());
    let h = std::thread::spawn(move || tail_folder(d, s2, st, true));
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(sh.agg.lock().unwrap().players["Gal"].damage, 1000.0, "existing latest caught up");
    assert!(sh.status().contains("Recording live"), "status: {}", sh.status());
    // /combatlog 1 creates a NEW file: must reset + record from its first line
    let f2 = dir.join("combatlog_2026-01-01_01-00-00.log");
    std::fs::write(&f2, line(700)).unwrap();
    std::thread::sleep(Duration::from_millis(600));
    assert!(sh.log_file.lock().unwrap().contains("01-00-00"), "switched to new log");
    assert_eq!(sh.agg.lock().unwrap().players["Gal"].damage, 700.0, "fresh session, first line counted");
    // appended lines tail live
    let mut f = std::fs::OpenOptions::new().append(true).open(&f2).unwrap();
    f.write_all(line(300).as_bytes()).unwrap(); drop(f);
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(sh.agg.lock().unwrap().players["Gal"].damage, 1000.0, "appended line tailed live");
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    h.join().unwrap();
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn live_from_now_dummy_starts_zero() {
    // Regression: dummy fight showed 2.1M from OLD log catch-up.
    let dir = std::env::temp_dir().join(format!("nw-live-now-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let line = |dmg: u32| format!("26:11:22:10:37:11.6::Gal,P[1 Gal@x],,*,Target Dummy,C[3 Targetdummy],Lashing Blade,Pn.a,Physical,,{dmg},2000\n");
    let f1 = dir.join("combatlog_2026-01-01_00-00-00.log");
    std::fs::write(&f1, line(2_100_000)).unwrap(); // old damage in existing log
    let sh = Shared::new();
    let stop = Arc::new(AtomicBool::new(false));
    let (d, s2, st) = (dir.clone(), sh.clone(), stop.clone());
    let h = std::thread::spawn(move || tail_folder(d, s2, st, false)); // default live-from-now
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(sh.agg.lock().unwrap().parsed, 0, "old log must not count");
    assert!(sh.agg.lock().unwrap().players.is_empty(), "starts at zero");
    let mut f = std::fs::OpenOptions::new().append(true).open(&f1).unwrap();
    f.write_all(line(5000).as_bytes()).unwrap(); drop(f);
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(sh.agg.lock().unwrap().players["Gal"].damage, 5000.0, "only new dummy hit counts");
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    h.join().unwrap();
    std::fs::remove_dir_all(&dir).ok();
}
