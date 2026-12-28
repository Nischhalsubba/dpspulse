//! M2 companion: tail combat log -> aggregate (nw-core) -> localhost WS snapshots.
//! Zero dependencies: hand-rolled WebSocket (RFC6455 server, text frames),
//! SHA-1 + base64 for the handshake, manual JSON. Binds 127.0.0.1 only.
use nw_core::Aggregator;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How existing log content is handled at Start. Live recording always
/// continues from EOF afterwards; old content NEVER pollutes Live totals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StartMode {
    /// Ignore existing content; Live starts at 0 (dummy-safe default).
    #[default]
    LiveFromNow,
    /// Parse the whole existing log into the History session, then
    /// record live into the Live session. Both available at once.
    ParseExistingThenLive,
    /// Parse only the last fight (final encounter segment) of the
    /// existing log into History, then record live.
    LastFightOnly,
}
impl StartMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::LiveFromNow => "Live from now",
            Self::ParseExistingThenLive => "Parse existing + continue live",
            Self::LastFightOnly => "Last fight only + live",
        }
    }
    pub fn desc(self) -> &'static str {
        match self {
            Self::LiveFromNow => "Starts at 0, only new combat counts",
            Self::ParseExistingThenLive => "Old log in History tab, new combat in Live tab",
            Self::LastFightOnly => "Final fight of old log in History, then live",
        }
    }
    pub fn as_str(self) -> &'static str {
        match self { Self::LiveFromNow => "live", Self::ParseExistingThenLive => "existing",
            Self::LastFightOnly => "last-fight" }
    }
    pub fn from_str(s: &str) -> Self {
        match s.trim() { "existing" => Self::ParseExistingThenLive,
            "last-fight" => Self::LastFightOnly, _ => Self::LiveFromNow }
    }
    pub const ALL: [StartMode; 3] = [Self::LiveFromNow,
        Self::ParseExistingThenLive, Self::LastFightOnly];
}

// ---------- shared state ----------
pub struct Shared {
    pub agg: Mutex<Aggregator>,
    pub seq: AtomicU64,
    pub lines_recent: Mutex<Vec<(Instant, u64)>>, // for lines/sec
    pub log_file: Mutex<String>,
    pub clients: AtomicU64,
    pub lines_total: AtomicU64,
    pub status: Mutex<String>,
    pub last_line_unix: AtomicU64,
    pub focus_requested: AtomicBool, // second launch asks exe window to focus (never opens browser)
    /// History session: parsed existing/old log (separate from Live agg).
    pub history: Mutex<Aggregator>,
    pub history_label: Mutex<String>,
    pub history_lines: AtomicU64,
    pub start_mode: Mutex<StartMode>,
}
impl Shared {
    pub fn new() -> Arc<Self> {
        Arc::new(Self { agg: Mutex::new(Aggregator::new()), seq: AtomicU64::new(0),
            lines_recent: Mutex::new(Vec::new()), log_file: Mutex::new(String::new()), clients: AtomicU64::new(0), lines_total: AtomicU64::new(0),
            status: Mutex::new("Waiting for new log — type /combatlog 1 in game".into()), last_line_unix: AtomicU64::new(0), focus_requested: AtomicBool::new(false),
            history: Mutex::new(Aggregator::new()), history_label: Mutex::new(String::new()),
            history_lines: AtomicU64::new(0), start_mode: Mutex::new(StartMode::LiveFromNow) })
    }
    pub fn feed(&self, line: &str) { self.feed_batch(std::slice::from_ref(&line.to_string())); }
    /// Batched live feed: ONE aggregator lock + ONE lines/sec entry per
    /// drain chunk (was a lock + Vec push + retain per line — the hot
    /// path during parse catch-up / busy fights).
    pub fn feed_batch(&self, lines: &[String]) {
        if lines.is_empty() { return; }
        self.lines_total.fetch_add(lines.len() as u64, Ordering::Relaxed);
        self.last_line_unix.store(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0), Ordering::Relaxed);
        {
            let mut agg = self.agg.lock().unwrap();
            for line in lines { agg.feed_line(line); }
        }
        let now = Instant::now();
        let mut v = self.lines_recent.lock().unwrap();
        v.push((now, lines.len() as u64));
        v.retain(|(t, _)| now.duration_since(*t) < Duration::from_secs(5));
    }
    pub fn feed_history_batch(&self, lines: &[String]) {
        if lines.is_empty() { return; }
        self.history_lines.fetch_add(lines.len() as u64, Ordering::Relaxed);
        let mut agg = self.history.lock().unwrap();
        for line in lines { agg.feed_line(line); }
    }
    pub fn set_history_label(&self, label: String) { *self.history_label.lock().unwrap() = label; }
    pub fn history_label(&self) -> String { self.history_label.lock().unwrap().clone() }
    pub fn lines_per_sec(&self) -> f64 {
        let now = Instant::now();
        let v = self.lines_recent.lock().unwrap();
        let n: u64 = v.iter().filter(|(t, _)| now.duration_since(*t) < Duration::from_secs(5)).map(|(_, c)| c).sum();
        n as f64 / 5.0
    }
    pub fn set_status(&self, msg: impl Into<String>) { *self.status.lock().unwrap() = msg.into(); }
    pub fn status(&self) -> String { self.status.lock().unwrap().clone() }
    /// Reset encounter/session aggregates. Tailer offset stays at EOF, so only
    /// lines appended after the reset are counted — a fresh recording.
    pub fn reset_session(&self) {
        *self.agg.lock().unwrap() = Aggregator::new();
        self.lines_total.store(0, Ordering::SeqCst);
        self.lines_recent.lock().unwrap().clear();
        self.last_line_unix.store(0, Ordering::SeqCst);
    }
}

fn esc(s: &str) -> String { s.replace('\\', "\\\\").replace('"', "\\\"") }

/// Full NW Hub clone snapshot: detailed v2 (same as web upload) + live fields.
/// Sent to dashboard clients at 1Hz (detailed payload); overlay reads Shared directly.
pub fn snapshot_detailed_live_json(sh: &Shared) -> String {
    let seq = sh.seq.fetch_add(1, Ordering::SeqCst) + 1;
    let agg = sh.agg.lock().unwrap();
    let mut j = nw_core::snapshot_detailed_json(&agg, seq, sh.lines_per_sec());
    drop(agg);
    j.pop(); // closing brace
    j.push_str(&format!(",\"log_file\":\"{}\",\"live_status\":\"{}\",\"last_line_unix\":{}}}",
        esc(&sh.log_file.lock().unwrap()), esc(&sh.status()), sh.last_line_unix.load(Ordering::SeqCst)));
    j
}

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
    format!("{{\"v\":1,\"seq\":{},\"type\":\"snapshot\",\"log_file\":\"{}\",\"encounter\":{{\"id\":{},\"name\":\"{}\",\"elapsed_s\":{:.1},\"state\":\"{}\",\"count\":{}}},\"players\":[{}],\"parse_health\":{{\"lines_per_sec\":{:.1},\"parsed\":{},\"dropped\":{}}},\"live_status\":\"{}\",\"last_line_unix\":{}}}",
        seq, esc(&sh.log_file.lock().unwrap()), eid, esc(&ename), elapsed, estate, encs.len(),
        players, sh.lines_per_sec(), agg.parsed, agg.dropped, esc(&sh.status()), sh.last_line_unix.load(Ordering::SeqCst))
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

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.display().to_string())
}
fn log_files(folder: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(rd) = std::fs::read_dir(folder) {
        for e in rd.flatten() {
            let p = e.path();
            let name = file_name(&p);
            if name.starts_with("combatlog_") && name.ends_with(".log") { v.push(p); }
        }
    }
    v
}

/// Read appended bytes from `path` at `offset`, feeding complete lines.
/// Returns new offset. Label is "Catching up" for existing content, then live.
pub const SKIP_PARTIAL: &str = "\u{1}DPSPULSE_SKIP_TO_NEWLINE";
fn drain(path: &Path, offset: &mut u64, partial: &mut String, sh: &Shared) {
    if let Ok(mut f) = File::open(path) {
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        if len < *offset { *offset = 0; partial.clear(); sh.reset_session(); } // truncated/replaced
        if len > *offset && f.seek(SeekFrom::Start(*offset)).is_ok() {
            let mut buf = Vec::new();
            if f.read_to_end(&mut buf).is_ok() {
                *offset = len;
                partial.push_str(&String::from_utf8_lossy(&buf));
                if partial.starts_with(SKIP_PARTIAL) {
                    // Live-from-now seeked to EOF mid-line: discard the
                    // remainder of that pre-existing line, count only lines
                    // that start after Start.
                    match partial.find('\n') {
                        Some(i) => { partial.drain(..=i); }
                        None => { partial.clear(); partial.push_str(SKIP_PARTIAL); return; }
                    }
                }
                // Collect complete lines, feed as ONE batch (one lock).
                let mut lines: Vec<String> = Vec::new();
                let mut start = 0usize;
                for (i, b) in partial.bytes().enumerate() {
                    if b == b'\n' {
                        lines.push(partial[start..i].trim_end_matches('\r').to_string());
                        start = i + 1;
                    }
                }
                if start > 0 { partial.drain(..start); }
                sh.feed_batch(&lines);
            }
        }
    }
}

/// Stream-parse existing log content into the History session.
/// ParseExistingThenLive: whole file. LastFightOnly: two streaming
/// passes — pass 1 finds the final encounter segment start, pass 2
/// feeds only lines from that fight. Never loads the file into RAM;
/// 4096-line chunks, one lock per chunk. Returns history lines fed.
pub fn parse_existing_into_history(path: &Path, sh: &Shared, mode: StartMode) -> u64 {
    if mode == StartMode::LiveFromNow { return 0; }
    *sh.history.lock().unwrap() = Aggregator::new();
    sh.history_lines.store(0, Ordering::Relaxed);
    let name = file_name(path);
    let mut from_t: Option<f64> = None;
    if mode == StartMode::LastFightOnly {
        // Pass 1: encounter segmentation only.
        let mut probe = Aggregator::new();
        if let Ok(f) = File::open(path) {
            let mut chunk: Vec<String> = Vec::with_capacity(4096);
            for line in BufReader::with_capacity(256 * 1024, f).lines() {
                let Ok(line) = line else { break };
                chunk.push(line);
                if chunk.len() >= 4096 {
                    for l in &chunk { probe.feed_line(l); }
                    chunk.clear();
                }
            }
            for l in &chunk { probe.feed_line(l); }
        }
        match probe.encounters().last() {
            Some(e) => {
                from_t = Some(e.start);
                sh.set_history_label(format!(
                    "Last fight: {} +{} · {} · {} (History — old log, not live)",
                    e.top_target, e.extra, e.class_label(), name));
            }
            None => sh.set_history_label(format!(
                "Last fight: no encounter found in {name} (History)")),
        }
    } else {
        sh.set_history_label(format!("History: {name} (parsed existing log)"));
    }
    sh.set_status(format!("Parsing {} into History…", name));
    // Pass 2 (or only pass): feed history in chunks.
    let Ok(f) = File::open(path) else { return 0 };
    let mut chunk: Vec<String> = Vec::with_capacity(4096);
    for line in BufReader::with_capacity(256 * 1024, f).lines() {
        let Ok(line) = line else { break };
        if let Some(t0) = from_t {
            match nw_core::parse_line(&line) {
                Some(e) if e.t >= t0 => {}
                _ => continue,
            }
        }
        chunk.push(line);
        if chunk.len() >= 4096 { sh.feed_history_batch(&chunk); chunk.clear(); }
    }
    sh.feed_history_batch(&chunk);
    let n = sh.history_lines.load(Ordering::Relaxed);
    sh.set_status(format!("History ready: {} lines parsed · recording live", n));
    n
}

fn eof_offset(path: &Path) -> u64 { std::fs::metadata(path).map(|m| m.len()).unwrap_or(0) }
/// Partial state at EOF: skip remainder only if EOF is mid-line.
fn eof_partial(path: &Path) -> String {
    let len = eof_offset(path);
    if len == 0 { return String::new(); }
    if let Ok(mut f) = File::open(path) {
        if f.seek(SeekFrom::Start(len - 1)).is_ok() {
            let mut b = [0u8; 1];
            if f.read_exact(&mut b).is_ok() && b[0] == b'\n' { return String::new(); }
        }
    }
    SKIP_PARTIAL.to_string()
}

/// Tail a specific chosen log file in `mode`. Live always records from
/// EOF (starts at 0); existing content goes to History per mode, never
/// into Live totals. Truncation resets the Live session only.
pub fn tail_file_mode(path: PathBuf, sh: Arc<Shared>, stop: Arc<AtomicBool>, mode: StartMode) {
    *sh.log_file.lock().unwrap() = path.display().to_string();
    *sh.start_mode.lock().unwrap() = mode;
    if mode != StartMode::LiveFromNow {
        parse_existing_into_history(&path, &sh, mode);
    }
    let (mut offset, mut partial) = (eof_offset(&path), eof_partial(&path));
    sh.set_status(format!("Recording live: {} · {}", file_name(&path), mode.label()));
    while !stop.load(Ordering::Relaxed) {
        drain(&path, &mut offset, &mut partial, &sh);
        std::thread::sleep(Duration::from_millis(100));
    }
}
/// Legacy bool wrapper: true = parse existing + live, false = live only.
pub fn tail_file(path: PathBuf, sh: Arc<Shared>, stop: Arc<AtomicBool>, include_existing: bool) {
    tail_file_mode(path, sh, stop, if include_existing {
        StartMode::ParseExistingThenLive } else { StartMode::LiveFromNow })
}

/// Watch folder for live recording (100ms poll = auto-switch within 1s):
/// - Existing latest log: History per `mode`; Live seeks EOF (0 damage
///   until new lines arrive) in every mode.
/// - NEW combatlog_*.log created by /combatlog 1: reset Live session,
///   byte 0; History is preserved.
/// - 24h /combatlog 1: same file keeps appending; core segments
///   encounters (5s gap) with bounded per-encounter aggregates.
pub fn tail_folder_mode(folder: PathBuf, sh: Arc<Shared>, stop: Arc<AtomicBool>, mode: StartMode) {
    use std::collections::HashSet;
    *sh.start_mode.lock().unwrap() = mode;
    let mut known: HashSet<PathBuf> = log_files(&folder).into_iter().collect();
    let mut current: Option<PathBuf> = newest_log(&folder);
    let (mut offset, mut partial) = (0u64, String::new());
    match &current {
        Some(p) => {
            *sh.log_file.lock().unwrap() = p.display().to_string();
            if mode != StartMode::LiveFromNow {
                parse_existing_into_history(p, &sh, mode);
            }
            offset = eof_offset(p); partial = eof_partial(p);
            sh.set_status(format!("Recording live: {} · {} · Watching for new /combatlog 1 file",
                file_name(p), mode.label()));
        }
        None => sh.set_status("Waiting for new log — type /combatlog 1 in game"),
    }
    while !stop.load(Ordering::Relaxed) {
        let files = log_files(&folder);
        let fresh: Vec<&PathBuf> = files.iter().filter(|p| !known.contains(*p)).collect();
        if let Some(newest_fresh) = fresh.iter().max_by_key(|p| {
            std::fs::metadata(p).and_then(|m| m.modified()).unwrap_or(std::time::SystemTime::UNIX_EPOCH)
        }) {
            let p = (*newest_fresh).clone();
            sh.reset_session(); // Live only; History preserved
            offset = 0; partial.clear();
            *sh.log_file.lock().unwrap() = p.display().to_string();
            drain(&p, &mut offset, &mut partial, &sh);
            sh.set_status(format!("Recording live: {}", file_name(&p)));
            current = Some(p);
        }
        known = files.into_iter().collect();
        if let Some(p) = current.clone() {
            drain(&p, &mut offset, &mut partial, &sh);
        } else if let Some(p) = newest_log(&folder) {
            offset = 0; partial.clear();
            *sh.log_file.lock().unwrap() = p.display().to_string();
            drain(&p, &mut offset, &mut partial, &sh);
            sh.set_status(format!("Recording live: {}", file_name(&p)));
            current = Some(p);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
/// Legacy bool wrapper: true = parse existing + live, false = live only.
pub fn tail_folder(folder: PathBuf, sh: Arc<Shared>, stop: Arc<AtomicBool>, include_existing: bool) {
    tail_folder_mode(folder, sh, stop, if include_existing {
        StartMode::ParseExistingThenLive } else { StartMode::LiveFromNow })
}

/// Replay recorded log simulating live appends. speed: 1,10,100 (any f64;
/// very large = near-instant for tests). Paces by log timestamps.
pub fn replay(path: &Path, speed: f64, sh: &Shared) -> std::io::Result<u64> {
    // Streaming: never holds the whole log in RAM.
    let file = File::open(path)?;
    *sh.log_file.lock().unwrap() = path.display().to_string();
    let mut prev_t: Option<f64> = None;
    let mut n = 0u64;
    for line in BufReader::with_capacity(256 * 1024, file).lines() {
        let line = line?;
        let line = &line;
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
pub fn serve_ws(mut cfg: WsConfig, sh: Arc<Shared>, stop: Arc<AtomicBool>) -> std::io::Result<u16> {
    // Port fallback: if 17321 busy (another DPSPULSE / stale), try next 20.
    // Recording must never be blocked by a busy dashboard port.
    let mut listener = None; let mut last_err = None;
    for p in cfg.port..=cfg.port.saturating_add(20) {
        match TcpListener::bind(("127.0.0.1", p)) {
            Ok(l) => { cfg.port = p; listener = Some(l); break; }
            Err(e) => last_err = Some(e),
        }
    }
    let listener = match listener { Some(l) => l, None => return Err(last_err.unwrap()) };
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


pub const CLONE_JS: &str = concat!(include_str!("../assets/app-0.js.part"), include_str!("../assets/app-1.js.part"), include_str!("../assets/app-2.js.part"));
pub const CLONE_CSS: &str = include_str!("../assets/app.css");

/// Full NW Hub clone UI (same bundle as dpspulse.vercel.app), embedded in exe,
/// fed live detailed snapshots from this companion. Works offline.
pub fn clone_html(code: &str, port: u16) -> String {
    format!(r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>DPSPULSE — Live combat, exact numbers</title><link rel="stylesheet" href="/app.css"><style>body{{font-family:Inter,sans-serif;margin:0}}</style></head><body><div id="app"><p style="padding:24px">Loading DPSPULSE…</p></div><script>window.__DPSPULSE_LIVE__="ws://127.0.0.1:{port}/?code={code}";</script><script src="/app.js"></script></body></html>"#)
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
health.textContent=(d.live_status||'')+' · Log: '+(d.log_file||'waiting')+' · parsed '+d.parse_health.parsed+' · dropped '+d.parse_health.dropped+' · '+d.parse_health.lines_per_sec.toFixed(0)+' lines/s';}}}}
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
        // Local dashboard = SAME full NW Hub clone as dpspulse.vercel.app,
        // embedded in the exe (offline). /basic = simplified fallback, labelled.
        let port = s.local_addr().map(|a| a.port()).unwrap_or(17321);
        let (ctype, body): (&str, String) = if path.starts_with("/dpspulse-focus") {
            sh.focus_requested.store(true, Ordering::SeqCst);
            ("application/json", format!(r#"{{"app":"DPSPULSE","focus":true,"port":{port}}}"#))
        } else if path.starts_with("/dpspulse-ping") {
            ("application/json", format!(r#"{{"app":"DPSPULSE","port":{port}}}"#))
        } else if path.starts_with("/app.js") {
            ("text/javascript; charset=utf-8", CLONE_JS.to_string())
        } else if path.starts_with("/app.css") {
            ("text/css; charset=utf-8", CLONE_CSS.to_string())
        } else if path.starts_with("/basic") {
            ("text/html; charset=utf-8", dashboard_html(&cfg.pairing_code, port))
        } else {
            ("text/html; charset=utf-8", clone_html(&cfg.pairing_code, port))
        };
        s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n{}", ctype, body.len(), body).as_bytes())?;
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
        if send_text(&mut s, &snapshot_detailed_live_json(sh)).is_err() { break; }
        std::thread::sleep(Duration::from_millis(1000)); // detailed v2 at 1Hz
    }
    Ok(()) })();
    sh.clients.fetch_sub(1, Ordering::SeqCst);
    _r
}

pub fn gen_pairing_code() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    format!("{:06}", (t.as_nanos() % 900_000) as u64 + 100_000)
}
