use nw_companion::*;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

const LOG: &str = "/home/hatch/workspace/user/files/combatlog_2026-11-22_00-00-00_0_bwh8.log";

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
    let n = replay(std::path::Path::new(LOG), 1_000_000.0, &sh).unwrap();
    assert_eq!(n, 155_220);
    // snapshot totals match golden
    let snap = snapshot_json(&sh);
    assert!(snap.contains("\"parsed\":155198"), "parsed in snap");
    assert!(snap.contains("\"dropped\":22"), "dropped in snap");
    assert!(snap.contains("\"name\":\"Ar-chew\""), "Ar-chew in snap");
    // extract Ar-chew damage
    let agg = sh.agg.lock().unwrap();
    let ar = agg.player_by_name("Ar-chew").unwrap();
    assert!((ar.damage - 5_085_000_000.0).abs() < 5_000_000.0, "Ar-chew damage {}", ar.damage);
    assert_eq!(ar.hits, 13_548);
    drop(agg);
    // WS client receives live snapshots with totals
    let got = read_until(&mut good, "Ar-chew");
    assert!(got.contains("\"type\":\"snapshot\"") && got.contains("Ar-chew"), "ws snapshot received");
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
}

#[test]
fn tail_partial_lines_and_rotation() {
    let dir = std::env::temp_dir().join(format!("nw-tail-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f1 = dir.join("combatlog_2026-01-01_00-00-00.log");
    std::fs::write(&f1, "26:11:22:10:37:11.6::Gal,P[1 Gal@x],,*,Boss,C[3 Boss],Lashing Blade,Pn.a,Physical,Critical,1000,2000\n26:11:22:10:37:12.6::Gal,P[1 Gal@x],,*,Boss,C[3 Boss],Lashing Blade,Pn.a,Physical,,500").unwrap(); // partial, no newline
    let sh = Shared::new();
    let stop = Arc::new(AtomicBool::new(false));
    let (d, s2, st) = (dir.clone(), sh.clone(), stop.clone());
    let h = std::thread::spawn(move || tail_folder(d, s2, st, true));
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(sh.history.lock().unwrap().parsed, 1, "existing parsed to History");
    assert_eq!(sh.agg.lock().unwrap().parsed, 0, "Live starts at 0");
    // complete partial line via append
    let mut f = std::fs::OpenOptions::new().append(true).open(&f1).unwrap();
    f.write_all(b",2000\n").unwrap(); drop(f);
    std::thread::sleep(Duration::from_millis(600));
    {
        // Completed partial line was pre-existing: EOF was mid-line, so
        // its remainder is skipped for Live (never double-counted).
        assert_eq!(sh.history.lock().unwrap().player_by_name("Gal").unwrap().damage, 1000.0);
        assert_eq!(sh.agg.lock().unwrap().parsed, 0);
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
    assert_eq!(sh.history.lock().unwrap().player_by_name("Gal").unwrap().damage, 1000.0, "existing latest in History");
    assert!(sh.agg.lock().unwrap().players.is_empty(), "Live clean at start");
    assert!(sh.status().contains("Recording live"), "status: {}", sh.status());
    // /combatlog 1 creates a NEW file: must reset + record from its first line
    let f2 = dir.join("combatlog_2026-01-01_01-00-00.log");
    std::fs::write(&f2, line(700)).unwrap();
    std::thread::sleep(Duration::from_millis(600));
    assert!(sh.log_file.lock().unwrap().contains("01-00-00"), "switched to new log");
    assert_eq!(sh.agg.lock().unwrap().player_by_name("Gal").unwrap().damage, 700.0, "fresh session, first line counted");
    // appended lines tail live
    let mut f = std::fs::OpenOptions::new().append(true).open(&f2).unwrap();
    f.write_all(line(300).as_bytes()).unwrap(); drop(f);
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(sh.agg.lock().unwrap().player_by_name("Gal").unwrap().damage, 1000.0, "appended line tailed live");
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
    assert_eq!(sh.agg.lock().unwrap().player_by_name("Gal").unwrap().damage, 5000.0, "only new dummy hit counts");
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    h.join().unwrap();
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn parse_existing_then_live_both_sessions() {
    // User ask: record live AND parse old log — History + Live at once.
    let dir = std::env::temp_dir().join(format!("nw-both-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let line = |sec: u32, dmg: u32| format!(
        "26:11:22:10:37:{sec:02}.6::Gal,P[1 Gal@x],,*,Boss,C[3 Boss_X],Lashing Blade,Pn.a,Physical,,{dmg},2000\n");
    let f1 = dir.join("combatlog_2026-01-01_00-00-00.log");
    std::fs::write(&f1, format!("{}{}", line(11, 1000), line(12, 500))).unwrap();
    let sh = Shared::new();
    let stop = Arc::new(AtomicBool::new(false));
    let (d, s2, st) = (dir.clone(), sh.clone(), stop.clone());
    let h = std::thread::spawn(move || tail_folder_mode(d, s2, st, StartMode::ParseExistingThenLive));
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(sh.history.lock().unwrap().player_by_name("Gal").unwrap().damage, 1500.0, "old parse in History");
    assert!(sh.agg.lock().unwrap().players.is_empty(), "Live starts 0");
    assert!(sh.history_label().contains("watching this file for updates"), "{}", sh.history_label());
    let mut f = std::fs::OpenOptions::new().append(true).open(&f1).unwrap();
    f.write_all(line(13, 700).as_bytes()).unwrap(); drop(f);
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(sh.agg.lock().unwrap().player_by_name("Gal").unwrap().damage, 700.0, "live records new only");
    // Past Log watches the same file: appended line updates it live too
    // (whole-file total), without polluting Live's from-now total.
    assert_eq!(sh.history.lock().unwrap().player_by_name("Gal").unwrap().damage, 2200.0, "past log updates live on append");
    assert_eq!(sh.past_updates.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert!(sh.past_status().contains("Watching this file for updates"), "{}", sh.past_status());
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    h.join().unwrap();
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn last_fight_only_history() {
    let dir = std::env::temp_dir().join(format!("nw-lastfight-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // Fight 1 (trash, 10:37) then fight 2 (boss, 10:40, >5s gap).
    let f1 = dir.join("combatlog_2026-01-01_00-00-00.log");
    std::fs::write(&f1, concat!(
        "26:11:22:10:37:11.6::Gal,P[1 Gal@x],,*,Wolf,C[3 Wolf],Lashing Blade,Pn.a,Physical,,1000,2000\n",
        "26:11:22:10:37:12.6::Gal,P[1 Gal@x],,*,Wolf,C[3 Wolf],Lashing Blade,Pn.a,Physical,,1000,2000\n",
        "26:11:22:10:40:11.6::Gal,P[1 Gal@x],,*,Herleifr,C[4 Boss_Herleifr],Lashing Blade,Pn.a,Physical,,3000,2000\n",
        "26:11:22:10:40:12.6::Gal,P[1 Gal@x],,*,Frost Giant,C[5 Giant_Frost],Lashing Blade,Pn.a,Physical,,500,2000\n",
    )).unwrap();
    let sh = Shared::new();
    let n = parse_existing_into_history(&f1, &sh, StartMode::LastFightOnly);
    assert_eq!(n, 2, "only last-fight lines fed");
    let hist = sh.history.lock().unwrap();
    assert_eq!(hist.player_by_name("Gal").unwrap().damage, 3500.0);
    let encs = hist.encounters();
    assert_eq!(encs.len(), 1);
    assert_eq!(encs[0].class_label(), "Boss");
    assert_eq!(encs[0].targets.len(), 2, "boss + adds mob breakdown");
    drop(hist);
    assert!(sh.history_label().contains("Last fight: Herleifr"));
    assert_eq!(StartMode::from_str("last-fight"), StartMode::LastFightOnly);
    assert_eq!(StartMode::from_str("bogus"), StartMode::LiveFromNow);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn past_log_pause_resume_catches_up() {
    let dir = std::env::temp_dir().join(format!("nw-past-pause-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let line = |sec: u32, dmg: u32| format!(
        "26:11:22:10:37:{sec:02}.6::Gal,P[1 Gal@x],,*,Boss,C[3 Boss_X],Lashing Blade,Pn.a,Physical,,{dmg},2000\n");
    let f1 = dir.join("combatlog_2026-01-01_00-00-00.log");
    std::fs::write(&f1, line(11, 1000)).unwrap();
    let sh = Shared::new();
    let stop = Arc::new(AtomicBool::new(false));
    let (p, s2, st) = (f1.clone(), sh.clone(), stop.clone());
    let h = std::thread::spawn(move || tail_file_mode(p, s2, st, StartMode::ParseExistingThenLive));
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(sh.history.lock().unwrap().player_by_name("Gal").unwrap().damage, 1000.0);
    // Pause Past Log updates: appends still record Live, Past stays.
    sh.set_past_paused(true);
    assert!(sh.past_status().contains("paused"), "{}", sh.past_status());
    let mut f = std::fs::OpenOptions::new().append(true).open(&f1).unwrap();
    f.write_all(line(12, 500).as_bytes()).unwrap(); drop(f);
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(sh.agg.lock().unwrap().player_by_name("Gal").unwrap().damage, 500.0, "live still records");
    assert_eq!(sh.history.lock().unwrap().player_by_name("Gal").unwrap().damage, 1000.0, "past paused");
    // Resume catches up the paused line — nothing lost, nothing doubled.
    sh.set_past_paused(false);
    assert_eq!(sh.history.lock().unwrap().player_by_name("Gal").unwrap().damage, 1500.0, "resume catches up");
    let mut f = std::fs::OpenOptions::new().append(true).open(&f1).unwrap();
    f.write_all(line(13, 250).as_bytes()).unwrap(); drop(f);
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(sh.history.lock().unwrap().player_by_name("Gal").unwrap().damage, 1750.0, "watching again");
    assert_eq!(sh.past_updates.load(std::sync::atomic::Ordering::Relaxed), 2);
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    h.join().unwrap();
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn folder_newest_past_updates_and_survives_switch() {
    let dir = std::env::temp_dir().join(format!("nw-past-folder-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let line = |sec: u32, dmg: u32| format!(
        "26:11:22:10:37:{sec:02}.6::Gal,P[1 Gal@x],,*,Boss,C[3 Boss_X],Lashing Blade,Pn.a,Physical,,{dmg},2000\n");
    let f1 = dir.join("combatlog_2026-01-01_00-00-00.log");
    std::fs::write(&f1, line(11, 1000)).unwrap();
    let sh = Shared::new();
    let stop = Arc::new(AtomicBool::new(false));
    let (d, s2, st) = (dir.clone(), sh.clone(), stop.clone());
    let h = std::thread::spawn(move || tail_folder_mode(d, s2, st, StartMode::ParseExistingThenLive));
    std::thread::sleep(Duration::from_millis(600));
    // Game keeps appending to the folder's newest file -> Past Log updates.
    let mut f = std::fs::OpenOptions::new().append(true).open(&f1).unwrap();
    f.write_all(line(12, 500).as_bytes()).unwrap(); drop(f);
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(sh.history.lock().unwrap().player_by_name("Gal").unwrap().damage, 1500.0, "newest-file append updates past");
    // /combatlog 1 new file: Live switches; Past Log keeps watching f1.
    std::fs::write(dir.join("combatlog_2026-01-01_01-00-00.log"), line(20, 700)).unwrap();
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(sh.agg.lock().unwrap().player_by_name("Gal").unwrap().damage, 700.0, "live switched");
    let mut f = std::fs::OpenOptions::new().append(true).open(&f1).unwrap();
    f.write_all(line(13, 250).as_bytes()).unwrap(); drop(f);
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(sh.history.lock().unwrap().player_by_name("Gal").unwrap().damage, 1750.0, "past still tails its file after switch");
    assert_eq!(sh.agg.lock().unwrap().player_by_name("Gal").unwrap().damage, 700.0, "live not polluted by old file");
    // WS payload carries watch state + past snapshot on change.
    let j = snapshot_detailed_live_json_past(&sh, true);
    assert!(j.contains("\"past_watching\":true"), "past_watching in ws json");
    assert!(j.contains("Watching this file for updates"), "past_status in ws json");
    assert!(j.contains("\"past\":{"), "past snapshot embedded");
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    h.join().unwrap();
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn ws_detail_subscription_frame_parse() {
    // Masked client text frame "detail:past" (RFC6455).
    let payload = b"detail:past";
    let mask = [1u8, 2, 3, 4];
    let mut frame = vec![0x81u8, 0x80 | payload.len() as u8];
    frame.extend_from_slice(&mask);
    frame.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    let (texts, close, used) = parse_ws_client_frames(&frame);
    assert_eq!(texts, vec!["detail:past".to_string()]);
    assert!(!close);
    assert_eq!(used, frame.len());
    // Partial frame: nothing consumed yet.
    let (t2, _, u2) = parse_ws_client_frames(&frame[..5]);
    assert!(t2.is_empty() && u2 == 0);
}

#[test]
fn past_parse_progress_and_cancel() {
    // Large-ish log: golden repeated x4 (~96MB, 620k lines) in temp.
    let dir = std::env::temp_dir().join("dpspulse-parse-cancel-test");
    std::fs::create_dir_all(&dir).unwrap();
    let big = dir.join("combatlog_big.log");
    let golden = std::fs::read(LOG).unwrap();
    let mut data = Vec::with_capacity(golden.len() * 4);
    for _ in 0..4 { data.extend_from_slice(&golden); }
    std::fs::write(&big, &data).unwrap();
    let sh = Shared::new();
    let sh2 = sh.clone(); let big2 = big.clone();
    let t0 = std::time::Instant::now();
    let h = std::thread::spawn(move ||
        parse_existing_into_history(&big2, &sh2, StartMode::ParseExistingThenLive));
    // Progress must be observable while parsing (UI banner source).
    let mut saw_progress = false;
    while !h.is_finished() {
        if sh.parse_active.load(std::sync::atomic::Ordering::Relaxed)
            && sh.parse_pct() > 0.0 { saw_progress = true; break; }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(saw_progress, "parse progress visible during background parse");
    let j = snapshot_detailed_live_json_past_opts(&sh, false, false, false);
    assert!(j.contains("\"parse_active\":true"), "progress in light snapshot");
    sh.cancel_parse();
    let n = h.join().unwrap();
    let elapsed = t0.elapsed();
    assert!(!sh.parse_active.load(std::sync::atomic::Ordering::Relaxed));
    assert!(n < 620_880, "cancel stopped early: {n} lines");
    assert!(sh.history_label().contains("cancelled"), "label: {}", sh.history_label());
    eprintln!("cancel test: {n} lines before cancel, join after {:?} total", elapsed);
    // Full parse measure (golden x1) for the record.
    let sh3 = Shared::new(); let t1 = std::time::Instant::now();
    let n3 = parse_existing_into_history(std::path::Path::new(LOG), &sh3, StartMode::ParseExistingThenLive);
    eprintln!("golden parse: {n3} lines in {:?} ({:.0} lines/s)", t1.elapsed(),
        n3 as f64 / t1.elapsed().as_secs_f64());
    assert_eq!(sh3.history.lock().unwrap().parsed, 155_198);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn perf_measure_payload_and_delta() {
    let sh = Shared::new();
    let t0 = std::time::Instant::now();
    let n = parse_existing_into_history(std::path::Path::new(LOG), &sh, StartMode::ParseExistingThenLive);
    let parse_t = t0.elapsed();
    // Light snapshot (1Hz path) size + generation time.
    let t1 = std::time::Instant::now();
    let light = snapshot_detailed_live_json_past_opts(&sh, true, false, false);
    let light_t = t1.elapsed();
    let t2 = std::time::Instant::now();
    let full = snapshot_detailed_live_json_past_opts(&sh, true, true, true);
    let full_t = t2.elapsed();
    eprintln!("PERF parse {n} lines {:?} ({:.0}/s) · light {} bytes gen {:?} · full {} bytes gen {:?}",
        parse_t, n as f64 / parse_t.as_secs_f64(), light.len(), light_t, full.len(), full_t);
    assert!(light.len() < 1_500_000, "light payload {} bytes", light.len());
    assert!(full.len() > light.len() * 4, "detail must stay lazy-only");
    // Delta fingerprint: stable when idle, moves on new data.
    let fp = sh.change_fingerprint();
    assert_eq!(fp, sh.change_fingerprint(), "idle fingerprint stable = no send");
    sh.feed("26:11:22:10:36:50.0::Gal,P[1@x Gal@x],Gal,P[1@x Gal@x],Dummy,C[2 Dummy],Hit,Pn.Hit,Physical,,100,100");
    assert_ne!(fp, sh.change_fingerprint(), "new line moves fingerprint");
}

#[test]
fn past_snapshot_embedded_before_watching_and_final() {
    // Regression: WS marked Past sent during parse while snapshot fn
    // gated embedding on past_watching (false until parse end), so the
    // final Past snapshot never arrived -> choosing a log showed nothing.
    let sh = Shared::new();
    let n = parse_existing_into_history(std::path::Path::new(LOG), &sh, StartMode::ParseExistingThenLive);
    assert_eq!(n, 155_220);
    sh.past_watching.store(false, std::sync::atomic::Ordering::SeqCst); // simulate mid-parse
    let j = snapshot_detailed_live_json_past_opts(&sh, true, false, false);
    assert!(j.contains("\"past\":{"), "past embedded even before watching");
    assert!(j.contains("\"parsed\":155198"), "golden parsed exact in past");
    let fp1 = sh.change_fingerprint();
    sh.past_watching.store(true, std::sync::atomic::Ordering::SeqCst);
    assert_ne!(fp1, sh.change_fingerprint(), "watching transition triggers send");
}

fn line(sec: u32, dmg: u32) -> String { format!(
    "26:11:22:10:37:{sec:02}.6::Gal,P[1 Gal@x],,*,Boss,C[3 Boss_X],Lashing Blade,Pn.a,Physical,,{dmg},2000\n") }
fn wait_for(mut f: impl FnMut() -> bool) -> bool {
    for _ in 0..60 { if f() { return true; } std::thread::sleep(Duration::from_millis(100)); } f()
}

#[test]
fn ws_tauri_windows_https_origin_accepted() {
    // Regression: Tauri v2 Windows origin https://tauri.localhost was
    // not allowlisted -> WS 403 -> Live AND Past Log both dead silent.
    let sh = Shared::new(); let stop = Arc::new(AtomicBool::new(false));
    let port = serve_ws(WsConfig { port: 0, pairing_code: "123456".into(),
        allowed_origins: vec!["https://dpspulse.vercel.app".into()] }, sh.clone(), stop.clone()).unwrap();
    for origin in ["https://tauri.localhost", "http://tauri.localhost", "tauri://localhost"] {
        let mut c = ws_connect(port, "/?code=123456", Some(origin));
        assert!(read_until(&mut c, "hello").contains("101"), "{origin} must connect");
    }
    let mut evil = ws_connect(port, "/?code=123456", Some("https://evil.example"));
    assert!(read_until(&mut evil, "403").contains("403"));
    assert!(sh.events().iter().any(|e| e.contains("WS REJECTED")), "reject logged: {:?}", sh.events());
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
}

#[test]
fn resolve_windows_style_nested_folder_and_case() {
    // Simulated Windows tree: user picks Neverwinter/ (or logs/), logs
    // live in Live/logs/GameClient with mixed-case name.
    let dir = std::env::temp_dir().join(format!("nw-resolve-{}", std::process::id()));
    let gc = dir.join("Live").join("logs").join("GameClient");
    std::fs::create_dir_all(&gc).unwrap();
    std::fs::write(gc.join("CombatLog_2026-01-01_00-00-00.LOG"), line(11, 1000)).unwrap();
    assert_eq!(resolve_log_folder(&dir), gc);
    assert_eq!(resolve_log_folder(&dir.join("Live")), gc);
    assert_eq!(resolve_log_folder(&dir.join("Live").join("logs")), gc);
    assert!(folder_has_logs(&dir));
    assert!(newest_log(&gc).is_some(), "case-insensitive log name");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn empty_folder_missing_and_empty_file_errors_not_silent() {
    let dir = std::env::temp_dir().join(format!("nw-errors-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // Empty folder: explicit error, still watching for /combatlog 1 file.
    let sh = Shared::new(); let stop = Arc::new(AtomicBool::new(false));
    let (d, s2, st) = (dir.clone(), sh.clone(), stop.clone());
    let h = std::thread::spawn(move || tail_folder_mode(d, s2, st, StartMode::ParseExistingThenLive));
    assert!(wait_for(|| sh.error().contains("No combatlog")), "err: {}", sh.error());
    std::fs::write(dir.join("combatlog_2026-01-01_00-00-00.log"), line(11, 700)).unwrap();
    assert!(wait_for(|| sh.agg.lock().unwrap().parsed == 1), "new file picked up live");
    assert!(wait_for(|| sh.error().is_empty()), "error cleared: {}", sh.error());
    stop.store(true, std::sync::atomic::Ordering::SeqCst); h.join().unwrap();
    // Missing file + empty file + garbage file.
    let sh2 = Shared::new();
    assert_eq!(parse_existing_into_history(&dir.join("nope.log"), &sh2, StartMode::ParseExistingThenLive), 0);
    assert!(sh2.error().contains("Could not open"), "{}", sh2.error());
    assert!(!sh2.parse_active.load(std::sync::atomic::Ordering::Relaxed), "parse_active not stuck");
    let empty = dir.join("combatlog_empty.log"); std::fs::write(&empty, "").unwrap();
    parse_existing_into_history(&empty, &sh2, StartMode::ParseExistingThenLive);
    assert!(sh2.error().contains("empty"), "{}", sh2.error());
    assert!(sh2.past_watching.load(std::sync::atomic::Ordering::Relaxed), "empty file still watched");
    let junk = dir.join("combatlog_junk.log"); std::fs::write(&junk, "hello\nworld\n").unwrap();
    parse_existing_into_history(&junk, &sh2, StartMode::ParseExistingThenLive);
    assert!(sh2.error().contains("0 combat lines"), "{}", sh2.error());
    // Snapshot carries error + generation for UI banner.
    let j = snapshot_detailed_live_json_past_opts(&sh2, true, false, false);
    assert!(j.contains("\"source_error\":\"") && j.contains("0 combat lines"), "error in snapshot");
    assert!(j.contains("\"past_generation\":"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn e2e_choose_file_ws_past_then_append_live() {
    // Full path user hit: WS connected first, then choose combatlog,
    // Past snapshot must arrive; appends must update Live + Past.
    let dir = std::env::temp_dir().join(format!("nw-e2e-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f1 = dir.join("combatlog_2026-01-01_00-00-00.log");
    std::fs::write(&f1, format!("{}{}", line(11, 1000), line(12, 500))).unwrap();
    let sh = Shared::new(); let stop = Arc::new(AtomicBool::new(false));
    let port = serve_ws(WsConfig { port: 0, pairing_code: "123456".into(), allowed_origins: vec![] },
        sh.clone(), stop.clone()).unwrap();
    let mut c = ws_connect(port, "/?code=123456", Some("https://tauri.localhost"));
    assert!(read_until(&mut c, "hello").contains("101"));
    let (p, s2, st) = (f1.clone(), sh.clone(), stop.clone());
    let h = std::thread::spawn(move || tail_file_mode(p, s2, st, StartMode::ParseExistingThenLive));
    let got = read_until(&mut c, "\"past\":{");
    assert!(got.contains("\"past\":{") && got.contains("Gal"), "past snapshot over WS");
    let mut f = std::fs::OpenOptions::new().append(true).open(&f1).unwrap();
    f.write_all(line(13, 700).as_bytes()).unwrap(); drop(f);
    assert!(wait_for(|| sh.agg.lock().unwrap().parsed == 1), "live append parsed");
    assert!(wait_for(|| sh.history.lock().unwrap().parsed == 3), "past append parsed");
    let got2 = read_until(&mut c, "\"live_lines_total\":1");
    assert!(got2.contains("\"live_lines_total\":1"), "live update over WS");
    stop.store(true, std::sync::atomic::Ordering::SeqCst); h.join().unwrap();
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn e2e_ipc_choose_file_past_then_live_append_no_websocket() {
    // Simulated Tauri invoke path (exe transport, NO websocket):
    // choose file -> tailer parses -> snapshot(detail,include_past,since)
    // returns Past data; game appends -> fingerprint moves -> Live+Past
    // update; unchanged poll -> "" (idle zero payload).
    let dir = std::env::temp_dir().join(format!("nw-ipc-e2e-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f1 = dir.join("combatlog_2026-01-01_00-00-00.log");
    std::fs::write(&f1, format!("{}{}", line(11, 1000), line(12, 500))).unwrap();
    let sh = Shared::new(); let stop = Arc::new(AtomicBool::new(false));
    let (p, s2, st) = (f1.clone(), sh.clone(), stop.clone());
    let h = std::thread::spawn(move || tail_file_mode(p, s2, st, StartMode::ParseExistingThenLive));
    assert!(wait_for(|| sh.past_watching.load(std::sync::atomic::Ordering::Relaxed)),
        "past parse finished + watching");
    let j = snapshot_ipc_json(&sh, "none", true, "");
    assert!(j.contains("\"transport\":\"tauri-ipc\""), "{j}");
    assert!(j.contains("\"past\":{") && j.contains("Gal"), "past data via IPC: {j}");
    assert!(j.contains("\"fingerprint\":\""), "fingerprint for delta poll");
    let fp = sh.change_fingerprint().to_string();
    assert_eq!(snapshot_ipc_json(&sh, "none", false, &fp), "",
        "unchanged poll must return empty");
    // Detail invoke returns per-event arrays for the past session.
    let jd = snapshot_ipc_json(&sh, "past", true, &fp);
    assert!(jd.contains("\"past\":{"), "detail past via IPC");
    // Game appends: live tail must surface via next IPC poll.
    let mut f = std::fs::OpenOptions::new().append(true).open(&f1).unwrap();
    f.write_all(line(13, 700).as_bytes()).unwrap(); drop(f);
    assert!(wait_for(|| sh.agg.lock().unwrap().parsed == 1), "live append parsed");
    assert!(wait_for(|| sh.history.lock().unwrap().parsed == 3), "past append parsed");
    let j2 = snapshot_ipc_json(&sh, "none", true, &fp);
    assert!(j2.contains("\"live_lines_total\":1"), "live update via IPC: {j2}");
    assert!(j2.contains("\"past\":{"), "past update via IPC");
    stop.store(true, std::sync::atomic::Ordering::SeqCst); h.join().unwrap();
    std::fs::remove_dir_all(&dir).ok();
}
