//! M2 companion: tail combat log -> aggregate (nw-core) -> localhost WS snapshots.
//! Zero dependencies: hand-rolled WebSocket (RFC6455 server, text frames),
//! SHA-1 + base64 for the handshake, manual JSON. Binds 127.0.0.1 only.
use nw_core::Aggregator;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// ---------- shared state ----------
pub struct Shared {
    pub agg: Mutex<Aggregator>,
    pub seq: AtomicU64,
    pub lines_recent: Mutex<Vec<(Instant, u64)>>, // for lines/sec
    pub log_file: Mutex<String>,
    pub clients: AtomicU64,
    pub lines_total: AtomicU64,
}
impl Shared {
    pub fn new() -> Arc<Self> {
        Arc::new(Self { agg: Mutex::new(Aggregator::new()), seq: AtomicU64::new(0),
            lines_recent: Mutex::new(Vec::new()), log_file: Mutex::new(String::new()), clients: AtomicU64::new(0), lines_total: AtomicU64::new(0) })
    }
    pub fn feed(&self, line: &str) {
        self.lines_total.fetch_add(1, Ordering::SeqCst);
        self.agg.lock().unwrap().feed_line(line);
        let now = Instant::now();
        let mut v = self.lines_recent.lock().unwrap();
        v.push((now, 1));
        v.retain(|(t, _)| now.duration_since(*t) < Duration::from_secs(5));
    }
    fn lines_per_sec(&self) -> f64 {
        let now = Instant::now();
        let v = self.lines_recent.lock().unwrap();
        let n: u64 = v.iter().filter(|(t, _)| now.duration_since(*t) < Duration::from_secs(5)).map(|(_, c)| c).sum();
        n as f64 / 5.0
    }
}

fn esc(s: &str) -> String { s.replace('\\', "\\\\").replace('"', "\\\"") }

pub fn snapshot_json(sh: &Shared) -> String {
    let seq = sh.seq.fetch_add(1, Ordering::SeqCst) + 1;
    let agg = sh.agg.lock().unwrap();
    let encs = agg.encounters();
    let (eid, ename, elapsed, estate) = match encs.last() {
        Some(e) => (encs.len(), e.top_target.clone(), e.duration(), "active"),
        None => (0, String::new(), 0.0, "idle"),
    };
    let total_dmg: f64 = agg.players.values().map(|p| p.damage).sum();
    let combat_time: f64 = encs.iter().map(|e| e.duration()).sum();
    let mut players = String::new();
    for (i, p) in agg.sorted_players().iter().enumerate() {
        if i > 0 { players.push(','); }
        let span = (p.last_t - p.first_t).max(1.0);
        let mut powers: Vec<_> = p.powers.iter().collect();
        powers.sort_by(|a, b| b.1.partial_cmp(a.1).unwrap());
        let top: Vec<String> = powers.iter().take(5)
            .map(|(n, d)| format!("{{\"name\":\"{}\",\"damage\":{:.0}}}", esc(n), d)).collect();
        players.push_str(&format!(
            "{{\"name\":\"{}\",\"damage\":{:.0},\"dps\":{:.0},\"combat_dps\":{:.0},\"healing\":{:.0},\"hps\":{:.0},\"incoming\":{:.0},\"shielded\":{:.0},\"hits\":{},\"crit_rate\":{:.4},\"ca_rate\":{:.4},\"deaths\":{},\"share\":{:.4},\"top_powers\":[{}]}}",
            esc(&p.name), p.damage, p.damage / span,
            if combat_time > 0.0 { p.damage / combat_time } else { 0.0 },
            p.healing, p.healing / span, p.incoming, p.shielded, p.hits,
            p.crit_rate(), p.ca_rate(), p.deaths,
            if total_dmg > 0.0 { p.damage / total_dmg } else { 0.0 }, top.join(",")));
    }
    format!("{{\"v\":1,\"seq\":{},\"type\":\"snapshot\",\"log_file\":\"{}\",\"encounter\":{{\"id\":{},\"name\":\"{}\",\"elapsed_s\":{:.1},\"state\":\"{}\",\"count\":{}}},\"players\":[{}],\"parse_health\":{{\"lines_per_sec\":{:.1},\"parsed\":{},\"dropped\":{}}}}}",
        seq, esc(&sh.log_file.lock().unwrap()), eid, esc(&ename), elapsed, estate, encs.len(),
        players, sh.lines_per_sec(), agg.parsed, agg.dropped)
}

// ---------- tailer ----------
pub fn newest_log(folder: &Path) -> Option<PathBuf> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for e in std::fs::read_dir(folder).ok()?.flatten() {
        let p = e.path();
        let name = p.file_name()?.to_str()?.to_string();
        if name.starts_with("combatlog_") && name.ends_with(".log") {
            if let Ok(m) = e.metadata().and_then(|md| md.modified()) {
                if best.as_ref().map(|(t, _)| m > *t).unwrap_or(true) { best = Some((m, p)); }
            }
        }
    }
    best.map(|(_, p)| p)
}

/// Tail folder's newest combatlog_*.log forever (until stop). 100ms poll,
/// byte offset + partial-line buffer, auto-switch on newer file, truncation reset.
pub fn tail_folder(folder: PathBuf, sh: Arc<Shared>, stop: Arc<AtomicBool>) {
    let mut current: Option<PathBuf> = None;
    let mut offset: u64 = 0;
    let mut partial = String::new();
    while !stop.load(Ordering::SeqCst) {
        if let Some(newest) = newest_log(&folder) {
            if current.as_ref() != Some(&newest) {
                // switch: start at end of new file? No — from start if first, end if rotation mid-session keeps live-only.
                offset = if current.is_none() { 0 } else { std::fs::metadata(&newest).map(|m| m.len()).unwrap_or(0) };
                partial.clear();
                *sh.log_file.lock().unwrap() = newest.display().to_string();
                current = Some(newest);
            }
        }
        if let Some(path) = &current {
            if let Ok(mut f) = File::open(path) {
                let len = f.metadata().map(|m| m.len()).unwrap_or(0);
                if len < offset { offset = 0; partial.clear(); } // truncated/rotated
                if len > offset && f.seek(SeekFrom::Start(offset)).is_ok() {
                    let mut buf = Vec::new();
                    if f.read_to_end(&mut buf).is_ok() {
                        offset = len;
                        partial.push_str(&String::from_utf8_lossy(&buf));
                        while let Some(i) = partial.find('\n') {
                            let line: String = partial.drain(..=i).collect();
                            sh.feed(line.trim_end_matches(['\r', '\n']));
                        }
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Replay recorded log simulating live appends. speed: 1,10,100 (any f64;
/// very large = near-instant for tests). Paces by log timestamps.
pub fn replay(path: &Path, speed: f64, sh: &Shared) -> std::io::Result<u64> {
    let text = std::fs::read_to_string(path)?;
    *sh.log_file.lock().unwrap() = path.display().to_string();
    let mut prev_t: Option<f64> = None;
    let mut n = 0u64;
    for line in text.lines() {
        if let Some(e) = nw_core::parse_line(line) {
            if let Some(pt) = prev_t {
                let dt = (e.t - pt).max(0.0) / speed;
                if dt > 0.001 { std::thread::sleep(Duration::from_secs_f64(dt.min(5.0))); }
            }
            prev_t = Some(e.t);
        }
        sh.feed(line);
        n += 1;
    }
    Ok(n)
}

// ---------- WebSocket (hand-rolled, server side) ----------
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut msg = data.to_vec();
    let bitlen = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 { msg.push(0); }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 { w[i] = u32::from_be_bytes([chunk[i*4], chunk[i*4+1], chunk[i*4+2], chunk[i*4+3]]); }
        for i in 16..80 { w[i] = (w[i-3] ^ w[i-8] ^ w[i-14] ^ w[i-16]).rotate_left(1); }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let tmp = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(w[i]);
            e = d; d = c; c = b.rotate_left(30); b = a; a = tmp;
        }
        h[0] = h[0].wrapping_add(a); h[1] = h[1].wrapping_add(b); h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d); h[4] = h[4].wrapping_add(e);
    }
    let mut out = [0u8; 20];
    for i in 0..5 { out[i*4..i*4+4].copy_from_slice(&h[i].to_be_bytes()); }
    out
}
fn b64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in data.chunks(3) {
        let n = c.len();
        let v = ((c[0] as u32) << 16) | ((if n > 1 { c[1] } else { 0 } as u32) << 8) | (if n > 2 { c[2] } else { 0 } as u32);
        s.push(T[(v >> 18) as usize & 63] as char);
        s.push(T[(v >> 12) as usize & 63] as char);
        s.push(if n > 1 { T[(v >> 6) as usize & 63] as char } else { '=' });
        s.push(if n > 2 { T[v as usize & 63] as char } else { '=' });
    }
    s
}
pub fn ws_accept(key: &str) -> String {
    b64(&sha1(format!("{}258EAFA5-E914-47DA-95CA-C5AB0DC85B11", key.trim()).as_bytes()))
}
fn send_text(s: &mut TcpStream, text: &str) -> std::io::Result<()> {
    let b = text.as_bytes();
    let mut hdr = vec![0x81u8];
    if b.len() < 126 { hdr.push(b.len() as u8); }
    else if b.len() <= 65535 { hdr.push(126); hdr.extend_from_slice(&(b.len() as u16).to_be_bytes()); }
    else { hdr.push(127); hdr.extend_from_slice(&(b.len() as u64).to_be_bytes()); }
    s.write_all(&hdr)?; s.write_all(b)
}

pub struct WsConfig {
    pub port: u16,
    pub pairing_code: String,
    pub allowed_origins: Vec<String>, // empty = allow any localhost origin / none
}
impl WsConfig {
    fn origin_ok(&self, origin: Option<&str>) -> bool {
        match origin {
            None => true, // non-browser client; pairing code still required
            Some(o) => self.allowed_origins.iter().any(|a| a == o)
                || o.starts_with("http://127.0.0.1") || o.starts_with("http://localhost"),
        }
    }
}

/// Serve WS on 127.0.0.1:port. Client must connect to /?code=PAIRING and
/// (if browser) send allowlisted Origin. Sends hello then snapshot 4x/sec.
pub fn serve_ws(cfg: WsConfig, sh: Arc<Shared>, stop: Arc<AtomicBool>) -> std::io::Result<u16> {
    let listener = TcpListener::bind(("127.0.0.1", cfg.port))?;
    let port = listener.local_addr()?.port();
    listener.set_nonblocking(true)?;
    let cfg = Arc::new(cfg);
    std::thread::spawn(move || {
        while !stop.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let (cfg, sh, stop) = (cfg.clone(), sh.clone(), stop.clone());
                    std::thread::spawn(move || { let _ = handle_client(stream, &cfg, &sh, &stop); });
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(50)),
                Err(_) => break,
            }
        }
    });
    Ok(port)
}


pub fn dashboard_html(code: &str, port: u16) -> String {
    format!(r#"<!doctype html><meta charset=utf-8><title>DPSPULSE — Local Live</title>
<style>body{{font-family:Inter,system-ui,sans-serif;background:#fafafa;color:#171717;margin:0;padding:24px}}
.card{{background:#fff;border:1px solid #e5e5e5;border-radius:16px;padding:20px;max-width:960px;margin:0 auto 16px}}
h1{{font-size:20px;margin:0}} .muted{{color:#737373;font-size:13px}} table{{width:100%;border-collapse:collapse}}
td,th{{padding:8px;text-align:right;border-bottom:1px solid #eee}} td:first-child,th:first-child{{text-align:left}}
.bar{{height:4px;background:#eee;border-radius:2px}} .fill{{height:4px;background:#6366f1;border-radius:2px}}
button{{background:#171717;color:#fff;border:0;border-radius:999px;padding:10px 16px;cursor:pointer;font-weight:600}}
.pill{{display:inline-block;padding:2px 10px;border-radius:999px;background:#dcfce7;color:#166534;font-size:12px;font-weight:600}}</style>
<div class=card><h1>DPSPULSE <span class=muted>local live dashboard</span></h1>
<p class=muted id=status>Connecting…</p>
<p><button onclick="window.open('https://dpspulse.vercel.app/?live=ws://127.0.0.1:{port}/?code={code}','_blank')">Open in DPSPULSE Web (sync) ↗</button></p>
<p class=muted>Pairing code: <b>{code}</b> · Local only — nothing uploaded. In game: /combatlog 1</p></div>
<div class=card><div id=enc class=muted>No encounter yet</div><table><thead><tr><th># Player</th><th>Combat DPS</th><th>Damage</th><th>Crit</th><th>CA</th><th>Deaths</th></tr></thead><tbody id=rows></tbody></table>
<p class=muted id=health></p></div>
<script>
const fmt=n=>n>=1e9?(n/1e9).toFixed(1)+'B':n>=1e6?(n/1e6).toFixed(1)+'M':n>=1e3?(n/1e3).toFixed(1)+'K':Math.round(n);
function connect(){{const ws=new WebSocket('ws://127.0.0.1:{port}/?code={code}');
ws.onopen=()=>status.innerHTML='<span class=pill>● Connected · Synced live</span>';
ws.onclose=()=>{{status.textContent='Reconnecting…';setTimeout(connect,1000)}};
ws.onmessage=e=>{{const d=JSON.parse(e.data);if(d.type!=='snapshot')return;
enc.textContent=(d.encounter.name||'Idle')+' · '+Math.floor(d.encounter.elapsed_s/60)+'m '+Math.floor(d.encounter.elapsed_s%60)+'s · encounter '+d.encounter.id+'/'+d.encounter.count;
const top=d.players[0]?.damage||1;
rows.innerHTML=d.players.map((p,i)=>'<tr><td>'+(i+1)+' '+p.name+'<div class=bar><div class=fill style="width:'+(p.damage/top*100)+'%"></div></div></td><td><b>'+fmt(p.combat_dps)+'</b></td><td>'+fmt(p.damage)+'</td><td>'+(p.crit_rate*100).toFixed(1)+'%</td><td>'+(p.ca_rate*100).toFixed(1)+'%</td><td>'+p.deaths+'</td></tr>').join('')||'<tr><td colspan=6 class=muted>Waiting for combat… /combatlog 1 in game, then fight.</td></tr>';
health.textContent='Log: '+(d.log_file||'waiting')+' · parsed '+d.parse_health.parsed+' · dropped '+d.parse_health.dropped+' · '+d.parse_health.lines_per_sec.toFixed(0)+' lines/s';}}}}
connect();
</script>"#)
}

fn handle_client(mut s: TcpStream, cfg: &WsConfig, sh: &Shared, stop: &AtomicBool) -> std::io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut buf = [0u8; 8192];
    let n = s.read(&mut buf)?;
    let req = String::from_utf8_lossy(&buf[..n]).to_string();
    let mut headers: HashMap<String, String> = HashMap::new();
    let mut path = String::new();
    for (i, line) in req.lines().enumerate() {
        if i == 0 { path = line.split_whitespace().nth(1).unwrap_or("").to_string(); }
        else if let Some((k, v)) = line.split_once(':') { headers.insert(k.trim().to_lowercase(), v.trim().to_string()); }
    }
    if !headers.contains_key("sec-websocket-key") {
        // Local dashboard (same port/origin, no pairing friction locally)
        let port = s.local_addr().map(|a| a.port()).unwrap_or(17321);
        let body = dashboard_html(&cfg.pairing_code, port);
        s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).as_bytes())?;
        return Ok(());
    }
    let code_ok = path.split("code=").nth(1).map(|c| c.split('&').next().unwrap_or("") == cfg.pairing_code).unwrap_or(false);
    if !code_ok || !cfg.origin_ok(headers.get("origin").map(|x| x.as_str())) {
        s.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")?;
        return Ok(());
    }
    let key = headers.get("sec-websocket-key").cloned().unwrap_or_default();
    s.write_all(format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n", ws_accept(&key)).as_bytes())?;
    sh.clients.fetch_add(1, Ordering::SeqCst);
    let _r = (|| -> std::io::Result<()> { send_text(&mut s, "{\"v\":1,\"type\":\"hello\",\"parser\":\"nw-core 0.1.0\",\"paired\":true}")?;
    s.set_read_timeout(Some(Duration::from_millis(10)))?;
    while !stop.load(Ordering::SeqCst) {
        // drain client frames (ping/close); read-only stream
        let mut b = [0u8; 512];
        match s.read(&mut b) {
            Ok(0) => break,
            Ok(m) if m > 0 && (b[0] & 0x0f) == 8 => break, // close
            _ => {}
        }
        if send_text(&mut s, &snapshot_json(sh)).is_err() { break; }
        std::thread::sleep(Duration::from_millis(250)); // 4x/sec
    }
    Ok(()) })();
    sh.clients.fetch_sub(1, Ordering::SeqCst);
    _r
}

pub fn gen_pairing_code() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    format!("{:06}", (t.as_nanos() % 900_000) as u64 + 100_000)
}
