//! M2 companion: tail combat log -> aggregate (nw-core) -> localhost WS snapshots.
//! Zero dependencies: hand-rolled WebSocket (RFC6455 server, text frames),
//! SHA-1 + base64 for the handshake, manual JSON. Binds 127.0.0.1 only.
use nw_core::Aggregator;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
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

fn now_unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs()).unwrap_or(0)
}

/// One archived (previous) live session, kept in memory forever:
/// starting a new session NEVER deletes the old one. Metadata is
/// cached at archive time so the sessions list never has to
/// re-aggregate (encounters()/damage) for old sessions.
pub struct ArchivedSession {
    pub agg: Aggregator,
    pub started_unix: u64,
    pub parsed: u64,
    pub players: usize,
    pub encounters: usize,
    pub damage: f64,
}

// ---------- shared state ----------
pub struct Shared {
    /// RECORDING session (newest): live lines always feed here,
    /// regardless of which session is being viewed.
    pub agg: Mutex<Aggregator>,
    /// Previous live sessions, oldest first. Nothing is ever deleted:
    /// start_new_session/reset/new-log-file/truncation archive the
    /// recording session here and start a fresh one.
    pub archived_sessions: Mutex<Vec<ArchivedSession>>,
    /// When the recording session started (unix seconds).
    pub session_started_unix: AtomicU64,
    /// Viewed session: usize::MAX = recording session, else index
    /// into archived_sessions. Viewing never affects recording.
    pub view_session: AtomicUsize,
    /// Bumped on every session start/view change so the change
    /// fingerprint (and therefore WS/IPC sends) always moves.
    pub session_generation: AtomicU64,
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
    /// Past Log live-watch: the file History was parsed from. If the game
    /// keeps appending to that same file, appended lines ALSO feed History
    /// incrementally (Past Log = whole file, always current), while Live
    /// counts only new lines. Pause stops History feeding; resume catches
    /// up from `past_offset` so no lines are lost.
    pub past_file: Mutex<Option<PathBuf>>,
    pub past_watching: AtomicBool,
    pub past_paused: AtomicBool,
    pub past_updates: AtomicU64, // appended lines fed into History since open
    pub past_last_update_unix: AtomicU64,
    pub past_offset: AtomicU64, // byte offset History has consumed to
    pub past_partial: Mutex<String>,
    /// Background Past Log parse progress (UI stays responsive; cancel
    /// is checked every chunk, never blocks picker/main thread).
    pub parse_active: AtomicBool,
    pub parse_cancel: AtomicBool,
    pub parse_done_bytes: AtomicU64,
    pub parse_total_bytes: AtomicU64,
    pub parse_lines: AtomicU64,
    pub parse_file: Mutex<String>,
    /// Last user-visible source error ("" = none). NEVER silent-fail:
    /// every choose/parse/live problem lands here + status + events,
    /// rides every snapshot, and renders as a UI error banner.
    pub error: Mutex<String>,
    /// Ring of diagnostic events (source/parse/ws/tail), exported in
    /// the shareable diagnostics bundle. No log contents/names.
    pub events: Mutex<Vec<String>>,
    /// Bumped on every Past Log parse start so WS re-sends Past even
    /// when the same file is re-chosen (history_lines unchanged).
    pub past_generation: AtomicU64,
    /// "Auto-found: <folder>" note from the startup/rescan auto-scan.
    /// Prefixed onto recording statuses so it survives tailer restarts;
    /// cleared when the user picks a source manually (session-only).
    pub source_note: Mutex<String>,
}
impl Shared {
    pub fn new() -> Arc<Self> {
        Arc::new(Self { agg: Mutex::new(Aggregator::new()),
            archived_sessions: Mutex::new(Vec::new()),
            session_started_unix: AtomicU64::new(now_unix()),
            view_session: AtomicUsize::new(usize::MAX),
            session_generation: AtomicU64::new(0),
            seq: AtomicU64::new(0),
            lines_recent: Mutex::new(Vec::new()), log_file: Mutex::new(String::new()), clients: AtomicU64::new(0), lines_total: AtomicU64::new(0),
            status: Mutex::new("Waiting for new log — type /combatlog 1 in game".into()), last_line_unix: AtomicU64::new(0), focus_requested: AtomicBool::new(false),
            history: Mutex::new(Aggregator::new()), history_label: Mutex::new(String::new()),
            history_lines: AtomicU64::new(0), start_mode: Mutex::new(StartMode::LiveFromNow),
            past_file: Mutex::new(None), past_watching: AtomicBool::new(false),
            past_paused: AtomicBool::new(false), past_updates: AtomicU64::new(0),
            past_last_update_unix: AtomicU64::new(0), past_offset: AtomicU64::new(0),
            past_partial: Mutex::new(String::new()),
            parse_active: AtomicBool::new(false), parse_cancel: AtomicBool::new(false),
            parse_done_bytes: AtomicU64::new(0), parse_total_bytes: AtomicU64::new(0),
            parse_lines: AtomicU64::new(0), parse_file: Mutex::new(String::new()),
            error: Mutex::new(String::new()), events: Mutex::new(Vec::new()),
            past_generation: AtomicU64::new(0),
            source_note: Mutex::new(String::new()) })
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
    /// Feed appended lines of the Past Log file into History (incremental
    /// live update). No-op unless watching, unpaused, and `path` is the
    /// exact file History was parsed from.
    pub fn feed_past_append(&self, path: &Path, lines: &[String], new_offset: u64) {
        if lines.is_empty() || !self.past_watching.load(Ordering::Relaxed)
            || self.past_paused.load(Ordering::Relaxed) { return; }
        if self.past_file.lock().unwrap().as_deref() != Some(path) { return; }
        self.feed_history_batch(lines);
        self.past_updates.fetch_add(lines.len() as u64, Ordering::Relaxed);
        self.past_offset.store(new_offset, Ordering::Relaxed);
        self.past_last_update_unix.store(
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs()).unwrap_or(0), Ordering::Relaxed);
    }
    pub fn past_file_name(&self) -> String {
        self.past_file.lock().unwrap().as_ref().map(|p| file_name(p)).unwrap_or_default()
    }
    /// Plain-language Past Log watch status for native + web.
    pub fn past_status(&self) -> String {
        if !self.past_watching.load(Ordering::Relaxed) { return String::new(); }
        let name = self.past_file_name();
        let n = self.past_updates.load(Ordering::Relaxed);
        if self.past_paused.load(Ordering::Relaxed) {
            format!("Past Log updates paused — {name} (+{n} new lines added before pause; Resume catches up, nothing lost)")
        } else {
            format!("Watching this file for updates: {name} · +{n} new lines added live")
        }
    }
    /// Pause/resume Past Log live updates. Resume catches up every line
    /// appended while paused (reads from the saved byte offset).
    pub fn set_past_paused(&self, paused: bool) {
        self.past_paused.store(paused, Ordering::Relaxed);
        if !paused { self.catch_up_past(); }
    }
    pub fn catch_up_past(&self) {
        if !self.past_watching.load(Ordering::Relaxed)
            || self.past_paused.load(Ordering::Relaxed) { return; }
        let Some(path) = self.past_file.lock().unwrap().clone() else { return };
        let mut offset = self.past_offset.load(Ordering::Relaxed);
        let mut partial = self.past_partial.lock().unwrap().clone();
        let lines = read_appended(&path, &mut offset, &mut partial, self, false);
        *self.past_partial.lock().unwrap() = partial;
        self.past_offset.store(offset, Ordering::Relaxed);
        if !lines.is_empty() {
            // feed directly (offset already advanced above)
            self.feed_history_batch(&lines);
            self.past_updates.fetch_add(lines.len() as u64, Ordering::Relaxed);
            self.past_last_update_unix.store(
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs()).unwrap_or(0), Ordering::Relaxed);
        }
    }
    /// Cheap change fingerprint: WS sends a snapshot only when this
    /// moves (or 5s heartbeat / detail due) — idle app = zero payload,
    /// zero React re-render. Parse progress included (1% steps).
    pub fn change_fingerprint(&self) -> u64 {
        // Session identity always participates: start/view changes
        // force a send even when no new lines arrived.
        let view = self.view_session.load(Ordering::Relaxed);
        // Viewing an archived session: its data is static, so do NOT
        // hash lines_total — recording continuing into the newest
        // session must not resend the viewed snapshot every 500ms.
        // The archived session's parsed count stands in for it.
        let live_part = if view == usize::MAX {
            self.lines_total.load(Ordering::Relaxed)
        } else {
            self.archived_sessions.lock().unwrap().get(view)
                .map(|a| a.parsed.wrapping_mul(0x9e3779b97f4a7c15) ^ 0x6172636869766564)
                .unwrap_or(0x6172636869766564)
        };
        let mut h = live_part
            ^ (view as u64).wrapping_mul(0x2545f4914f6cdd1d)
            ^ self.session_generation.load(Ordering::Relaxed)
                .wrapping_mul(0x9fb21c651e98df25)
            ^ self.history_lines.load(Ordering::Relaxed).wrapping_mul(0x9e3779b97f4a7c15)
            ^ self.past_updates.load(Ordering::Relaxed).wrapping_mul(0xbf58476d1ce4e5b9);
        if self.parse_active.load(Ordering::Relaxed) {
            h ^= (self.parse_pct() as u64).wrapping_mul(0x94d049bb133111eb) ^ 0x7061727365;
        }
        // Parse finish / watching transition must trigger a send even
        // when history_lines is unchanged since the last mid-parse send.
        if self.past_watching.load(Ordering::Relaxed) { h ^= 0x7761746368; }
        if self.past_paused.load(Ordering::Relaxed) { h ^= 0x7061757365; }
        h ^= self.past_generation.load(Ordering::Relaxed).wrapping_mul(0x2545f4914f6cdd1d);
        // Status/error/source changes must reach UI immediately, not on
        // the 5s heartbeat (silent-fail bug: choosing a log changed
        // only status, fingerprint stayed put).
        for text in [self.status(), self.error(), self.log_file.lock().unwrap().clone()] {
            for b in text.bytes() { h = (h ^ b as u64).wrapping_mul(0x100000001b3); }
        }
        h
    }
    pub fn cancel_parse(&self) { self.parse_cancel.store(true, Ordering::SeqCst); }
    pub fn parse_pct(&self) -> f64 {
        let total = self.parse_total_bytes.load(Ordering::Relaxed);
        if total == 0 { return 0.0; }
        (self.parse_done_bytes.load(Ordering::Relaxed) as f64 / total as f64 * 100.0).min(100.0)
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
    pub fn set_source_note(&self, note: impl Into<String>) {
        *self.source_note.lock().unwrap() = note.into();
    }
    pub fn source_note(&self) -> String { self.source_note.lock().unwrap().clone() }
    /// Recording status, prefixed with the auto-found note when present
    /// ("Auto-found: … · Recording live: …").
    pub fn recording_status(&self, base: String) -> String {
        let note = self.source_note();
        if note.is_empty() { base } else { format!("{note} · {base}") }
    }
    pub fn status(&self) -> String { self.status.lock().unwrap().clone() }
    pub fn log_event(&self, msg: impl Into<String>) {
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs()).unwrap_or(0);
        let mut v = self.events.lock().unwrap();
        v.push(format!("[{ts}] {}", msg.into()));
        let excess = v.len().saturating_sub(200); if excess > 0 { v.drain(..excess); }
    }
    pub fn events(&self) -> Vec<String> { self.events.lock().unwrap().clone() }
    pub fn set_error(&self, msg: impl Into<String>) {
        let m = msg.into();
        self.log_event(format!("ERROR: {m}"));
        self.set_status(m.clone());
        *self.error.lock().unwrap() = m;
    }
    pub fn clear_error(&self) { self.error.lock().unwrap().clear(); }
    pub fn error(&self) -> String { self.error.lock().unwrap().clone() }
    /// Start a NEW live session right now. The previous recording
    /// session is archived in memory (never deleted) when it holds
    /// any lines; an empty current session archives nothing and just
    /// refreshes its start time (no empty old session). The view
    /// switches to the new recording session. Recording always feeds
    /// the newest session, whichever session is being viewed.
    /// Returns true when a previous session was archived.
    pub fn start_new_session(&self) -> bool {
        let now = now_unix();
        let (archived, kept) = {
            // Lock order: archived_sessions before agg (snapshot
            // phases follow the same order; never the reverse).
            let mut sessions = self.archived_sessions.lock().unwrap();
            let mut agg = self.agg.lock().unwrap();
            let archived = if agg.parsed + agg.dropped > 0 {
                let old = std::mem::replace(&mut *agg, Aggregator::new());
                sessions.push(ArchivedSession {
                    parsed: old.parsed,
                    players: old.players.len(),
                    encounters: old.encounters().len(),
                    damage: old.players.values().map(|p| p.damage).sum(),
                    started_unix: self.session_started_unix.load(Ordering::Relaxed),
                    agg: old,
                });
                true
            } else { false };
            (archived, sessions.len())
        };
        self.session_started_unix.store(now, Ordering::SeqCst);
        self.view_session.store(usize::MAX, Ordering::SeqCst);
        self.session_generation.fetch_add(1, Ordering::SeqCst);
        self.lines_recent.lock().unwrap().clear();
        if archived {
            self.log_event(format!(
                "New live session started — previous session archived as Session {kept} ({kept} old session(s) kept in memory, nothing deleted)"));
        } else {
            self.log_event("New live session started — previous session was empty, nothing archived".to_string());
        }
        archived
    }
    /// Switch the VIEWED session: None = recording (newest) session,
    /// Some(i) = archived session i (0 = oldest). Recording is
    /// unaffected. Invalid index = no change. Returns validity.
    pub fn view_session(&self, index: Option<usize>) -> bool {
        let view = match index {
            None => usize::MAX,
            Some(i) if i < self.archived_sessions.lock().unwrap().len() => i,
            Some(_) => return false,
        };
        self.view_session.store(view, Ordering::SeqCst);
        // Always bump: even re-selecting the same session must force
        // the next WS/IPC send.
        self.session_generation.fetch_add(1, Ordering::SeqCst);
        if view == usize::MAX {
            self.log_event("Viewing recording session (newest)".to_string());
        } else {
            self.log_event(format!("Viewing archived Session {} (recording continues into the newest session)", view + 1));
        }
        true
    }
    /// view_session by SESSIONS-LIST index (the snapshot `sessions`
    /// array: archived first, recording last): None or the recording
    /// index (= archived count) views the recording session, any
    /// lower index views that archived session. This is the index
    /// semantics of the WS `session:view:<n>` message and the Tauri
    /// `view_session` command.
    pub fn view_session_list_index(&self, index: Option<usize>) -> bool {
        match index {
            None => self.view_session(None),
            Some(i) => {
                let recording = self.archived_sessions.lock().unwrap().len();
                if i == recording { self.view_session(None) }
                else if i < recording { self.view_session(Some(i)) }
                else { false }
            }
        }
    }
    /// Number of archived (previous) sessions kept in memory.
    pub fn archived_session_count(&self) -> usize {
        self.archived_sessions.lock().unwrap().len()
    }
    /// Reset = start a fresh recording session, but the old session
    /// is ARCHIVED, never deleted (new log file / truncation / GUI
    /// reset all keep it viewable). lines_total stays cumulative
    /// across sessions; only the lines/sec window clears. Tailer
    /// offset stays at EOF, so only lines appended after the reset
    /// count into the new session.
    pub fn reset_session(&self) {
        self.start_new_session();
    }
}

fn esc(s: &str) -> String { s.replace('\\', "\\\\").replace('"', "\\\"") }

/// Full NW Hub clone snapshot: detailed v2 (same as web upload) + live fields.
/// Sent to dashboard clients at 1Hz (detailed payload); overlay reads Shared directly.
pub fn snapshot_detailed_live_json(sh: &Shared) -> String {
    snapshot_detailed_live_json_past(sh, false)
}
/// Detailed live snapshot + Past Log watch state. `include_past` embeds
/// the full Past Log detailed snapshot (same shape as Live) — sent only
/// when History changed, so web Past Log updates live without doubling
/// every 1Hz payload.
pub fn snapshot_detailed_live_json_past(sh: &Shared, include_past: bool) -> String {
    snapshot_detailed_live_json_past_opts(sh, include_past, true, true)
}
/// events=false => light snapshot (no per-event arrays, ~30x smaller).
/// WS sends light at 1Hz and full detail only for the subscribed
/// session every 5s (detail/compare/rotation views).
pub fn snapshot_detailed_live_json_past_opts(sh: &Shared, include_past: bool, live_events: bool, past_events: bool) -> String {
    let seq = sh.seq.fetch_add(1, Ordering::SeqCst) + 1;
    // Top-level detail = the VIEWED session (archived if viewing an
    // old session, else the recording session). `sessions` lists
    // archived sessions first, recording last; index = position in
    // that list, session_view = viewed index, session_recording =
    // recording index (= archived count). Phased locking: archived
    // detail is generated WITHOUT holding the recording agg lock, so
    // recording into the newest session never stalls while an old
    // session is viewed. A session start landing mid-snapshot is
    // corrected by the next send (generation moves the fingerprint).
    let view = sh.view_session.load(Ordering::Relaxed);
    let (archived_meta, archived_detail) = {
        let sessions = sh.archived_sessions.lock().unwrap();
        let meta: Vec<(u64, u64, usize, usize, f64)> = sessions.iter()
            .map(|a| (a.started_unix, a.parsed, a.players, a.encounters, a.damage))
            .collect();
        // Archived detail is static: lines_per_sec 0, like Past Log.
        let detail = if view != usize::MAX {
            sessions.get(view).map(|a|
                nw_core::snapshot_detailed_json_opts(&a.agg, seq, 0.0, live_events))
        } else { None };
        (meta, detail)
    };
    let recording_index = archived_meta.len();
    let viewing_archived = archived_detail.is_some();
    let (mut j, rec_parsed, rec_players, rec_encounters, rec_damage) = {
        let agg = sh.agg.lock().unwrap();
        let detail = match archived_detail {
            Some(d) => d,
            None => nw_core::snapshot_detailed_json_opts(
                &agg, seq, sh.lines_per_sec(), live_events),
        };
        (detail, agg.parsed, agg.players.len(), agg.encounters().len(),
         agg.players.values().map(|p| p.damage).sum::<f64>())
    };
    let session_view = if viewing_archived { view } else { recording_index };
    let mut sessions_json = String::new();
    for (i, (started, parsed, players, encounters, damage)) in
        archived_meta.iter().enumerate() {
        if i > 0 { sessions_json.push(','); }
        sessions_json.push_str(&format!(
            "{{\"index\":{},\"label\":\"Session {}\",\"started_unix\":{},\"parsed\":{},\"players\":{},\"encounters\":{},\"damage\":{:.0},\"recording\":false,\"viewing\":{}}}",
            i, i + 1, started, parsed, players, encounters, damage,
            viewing_archived && view == i));
    }
    if recording_index > 0 { sessions_json.push(','); }
    sessions_json.push_str(&format!(
        "{{\"index\":{},\"label\":\"Session {}\",\"started_unix\":{},\"parsed\":{},\"players\":{},\"encounters\":{},\"damage\":{:.0},\"recording\":true,\"viewing\":{}}}",
        recording_index, recording_index + 1,
        sh.session_started_unix.load(Ordering::Relaxed),
        rec_parsed, rec_players, rec_encounters, rec_damage,
        !viewing_archived));
    j.pop(); // closing brace
    j.push_str(&format!(
        ",\"log_file\":\"{}\",\"live_status\":\"{}\",\"last_line_unix\":{},\
         \"past_watching\":{},\"past_paused\":{},\"past_updates\":{},\
         \"past_file\":\"{}\",\"past_status\":\"{}\",\"history_label\":\"{}\",\
         \"parse_active\":{},\"parse_pct\":{:.1},\"parse_lines\":{},\
         \"parse_done_bytes\":{},\"parse_total_bytes\":{},\"parse_file\":\"{}\",\
         \"source_error\":\"{}\",\"past_generation\":{},\"history_lines\":{},\"live_lines_total\":{},\
         \"sessions\":[{}],\"session_view\":{},\"session_recording\":{}",
        esc(&sh.log_file.lock().unwrap()), esc(&sh.status()),
        sh.last_line_unix.load(Ordering::SeqCst),
        sh.past_watching.load(Ordering::Relaxed),
        sh.past_paused.load(Ordering::Relaxed),
        sh.past_updates.load(Ordering::Relaxed),
        esc(&sh.past_file_name()), esc(&sh.past_status()),
        esc(&sh.history_label()),
        sh.parse_active.load(Ordering::Relaxed), sh.parse_pct(),
        sh.parse_lines.load(Ordering::Relaxed),
        sh.parse_done_bytes.load(Ordering::Relaxed),
        sh.parse_total_bytes.load(Ordering::Relaxed),
        esc(&sh.parse_file.lock().unwrap()),
        esc(&sh.error()), sh.past_generation.load(Ordering::Relaxed),
        sh.history_lines.load(Ordering::Relaxed),
        sh.lines_total.load(Ordering::Relaxed),
        sessions_json, session_view, recording_index));
    if include_past && (sh.past_watching.load(Ordering::Relaxed) || sh.history_lines.load(Ordering::Relaxed) > 0) {
        let hist = sh.history.lock().unwrap();
        let past = nw_core::snapshot_detailed_json_opts(&hist, seq, 0.0, past_events);
        drop(hist);
        j.push_str(&format!(",\"past\":{past}"));
    }
    j.push('}');
    j
}

/// Tauri IPC snapshot core: exe UI polls this via the `snapshot`
/// command — NO WebSocket in the exe (origin/CSP/port failures killed
/// Live+Past on Windows). Returns "" when nothing changed since
/// `since_fingerprint` and no detail requested (idle = zero payload).
/// detail: "live"|"past" = full per-event arrays for that session.
pub fn snapshot_ipc_json(sh: &Shared, detail: &str, include_past: bool,
                         since_fingerprint: &str) -> String {
    let fp = sh.change_fingerprint();
    let want_detail = detail == "live" || detail == "past";
    if !want_detail && !include_past && since_fingerprint == fp.to_string() {
        return String::new();
    }
    let mut j = snapshot_detailed_live_json_past_opts(
        sh, include_past, detail == "live", detail == "past");
    j.pop(); // closing brace
    j.push_str(&format!(",\"transport\":\"tauri-ipc\",\"fingerprint\":\"{fp}\"}}"));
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
pub fn is_combat_log_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.starts_with("combatlog") && n.ends_with(".log")
}
pub fn newest_log(folder: &Path) -> Option<PathBuf> {
    log_files(folder).into_iter().max_by_key(|p| {
        std::fs::metadata(p).and_then(|m| m.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH)
    })
}
fn child_dir_ci(parent: &Path, want: &str) -> Option<PathBuf> {
    std::fs::read_dir(parent).ok()?.flatten().map(|e| e.path())
        .find(|p| p.is_dir() && file_name(p).eq_ignore_ascii_case(want))
}
/// Users pick Neverwinter/, Live/, or logs/ instead of GameClient and
/// got silent nothing. Resolve down to the folder actually holding
/// combatlog_*.log (case-insensitive), else return the chosen folder.
pub fn resolve_log_folder(folder: &Path) -> PathBuf {
    if !log_files(folder).is_empty() { return folder.to_path_buf(); }
    for rel in [&["GameClient"][..], &["logs", "GameClient"][..],
                &["Live", "logs", "GameClient"][..], &["logs"][..], &["Live", "logs"][..],
                // Steam installs nest Cryptic Studios between common/ and
                // Neverwinter (user's real path, 2026-12-29 regression):
                // ...\steamapps\common\Cryptic Studios\Neverwinter\Live\...
                &["Cryptic Studios", "Neverwinter", "Live", "logs", "GameClient"][..],
                &["Neverwinter", "Live", "logs", "GameClient"][..],
                &["Cryptic Studios", "Neverwinter"][..]] {
        let mut cur = folder.to_path_buf(); let mut ok = true;
        for part in rel { match child_dir_ci(&cur, part) { Some(d) => cur = d, None => { ok = false; break; } } }
        if ok && !log_files(&cur).is_empty() { return cur; }
    }
    folder.to_path_buf()
}
pub fn folder_has_logs(folder: &Path) -> bool { !log_files(&resolve_log_folder(folder)).is_empty() }


// ---------- auto-scan: find the Neverwinter combat log folder ----------
// Dynamic every launch/rescan — the folder/file is NEVER remembered in
// config. Bounded (<~3s), fail-soft, no new crates: running-process and
// registry probes shell out to Windows tools with hard timeouts, common
// install paths are plain stat calls. Every candidate is resolved with
// resolve_log_folder and must actually hold combatlog_*.log; when
// several do, the folder whose newest combat log was modified most
// recently wins (the install the user actually plays).

#[derive(Debug, Clone, Default)]
pub struct ScanResult {
    /// Winning GameClient folder (resolved, holds combat logs).
    pub folder: Option<PathBuf>,
    /// Newest combatlog_*.log inside `folder`.
    pub newest_log: Option<PathBuf>,
    /// All resolved folders that hold combat logs, newest-log first.
    pub candidates: Vec<PathBuf>,
    /// Candidate paths considered (after dedupe, before existence check).
    pub checked: usize,
    /// Where the winner came from: "running Neverwinter process" |
    /// "registry" | "common install paths" | "" (none found).
    pub source: &'static str,
    pub elapsed_ms: u128,
}
impl ScanResult {
    pub fn found(&self) -> bool { self.folder.is_some() }
    /// One-line result for status/event log/diagnostics (paths are
    /// redacted by the diagnostics exporter, like every other event).
    pub fn summary(&self) -> String {
        match (&self.folder, &self.newest_log) {
            (Some(f), Some(log)) => format!(
                "Auto-found: {} (newest log {}, via {}, {} candidate folder(s) with logs, checked {} paths in {}ms)",
                f.display(), file_name(log), self.source,
                self.candidates.len(), self.checked, self.elapsed_ms),
            _ => format!(
                "No Neverwinter combat log folder auto-found (checked {} paths in {}ms) — choose the GameClient folder manually (Neverwinter\\Live\\logs\\GameClient), or start Neverwinter, type /combatlog 1 in game, then Rescan",
                self.checked, self.elapsed_ms),
        }
    }
}

fn newest_log_mtime(folder: &Path) -> std::time::SystemTime {
    log_files(folder).iter()
        .filter_map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
        .max().unwrap_or(std::time::SystemTime::UNIX_EPOCH)
}

/// Rank candidate install roots / GameClient folders: resolve each to
/// the folder actually holding combatlog_*.log, drop misses, dedupe,
/// sort by newest combat-log mtime (descending). Pure filesystem —
/// unit-testable with temp dirs.
pub fn rank_log_candidates(candidates: Vec<PathBuf>) -> Vec<PathBuf> {
    scan_ranked(candidates.into_iter().map(|p| (p, "common install paths")).collect(),
        Instant::now() + Duration::from_secs(30), Instant::now()).candidates
}

/// Scan an explicit candidate list (tests, manual probes).
pub fn scan_log_candidates(candidates: Vec<PathBuf>) -> ScanResult {
    scan_ranked(candidates.into_iter().map(|p| (p, "common install paths")).collect(),
        Instant::now() + Duration::from_millis(2800), Instant::now())
}

fn scan_ranked(candidates: Vec<(PathBuf, &'static str)>, deadline: Instant,
               started: Instant) -> ScanResult {
    // Dedupe case-insensitively, keeping the highest-priority origin
    // (process candidates are pushed first, then registry, then common).
    let mut seen: Vec<String> = Vec::new();
    let mut uniq: Vec<(PathBuf, &'static str)> = Vec::new();
    for (p, origin) in candidates {
        let key = p.display().to_string().to_ascii_lowercase();
        if !seen.contains(&key) { seen.push(key); uniq.push((p, origin)); }
    }
    let checked = uniq.len();
    let mut hits: Vec<(PathBuf, &'static str, std::time::SystemTime)> = Vec::new();
    for (p, origin) in uniq {
        if Instant::now() >= deadline { break; }
        if !p.is_dir() { continue; }
        let resolved = resolve_log_folder(&p);
        if log_files(&resolved).is_empty() { continue; }
        let key = resolved.display().to_string().to_ascii_lowercase();
        if hits.iter().any(|(h, _, _)| h.display().to_string().to_ascii_lowercase() == key) {
            continue;
        }
        let mtime = newest_log_mtime(&resolved);
        hits.push((resolved, origin, mtime));
    }
    // Newest combat log wins; origin priority breaks exact ties
    // (stable sort keeps process > registry > common order).
    hits.sort_by(|a, b| b.2.cmp(&a.2));
    let folder = hits.first().map(|h| h.0.clone());
    ScanResult {
        newest_log: folder.as_deref().and_then(newest_log),
        source: hits.first().map(|h| h.1).unwrap_or(""),
        candidates: hits.into_iter().map(|h| h.0).collect(),
        folder,
        checked,
        elapsed_ms: started.elapsed().as_millis(),
    }
}

/// Common Neverwinter install roots (pure generation, no filesystem):
/// Cryptic standalone (Public\Games), Program Files variants, Steam,
/// Epic, Arc, per-user Games, and bounded per-drive roots. Candidates
/// are install roots; resolve_log_folder descends Live\logs\GameClient.
/// `env` is (name, value) pairs so tests need no real environment.
pub fn common_log_candidates(env: &[(&str, &str)], drives: &[char]) -> Vec<PathBuf> {
    let get = |name: &str, default: &str| -> String {
        env.iter().find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.trim_end_matches(['\\', '/']).to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| default.to_string())
    };
    let public = get("PUBLIC", r"C:\Users\Public");
    let pf = get("ProgramFiles", r"C:\Program Files");
    let pf86 = get("ProgramFiles(x86)", r"C:\Program Files (x86)");
    let mut roots: Vec<String> = vec![
        format!(r"{public}\Games\Cryptic Studios\Neverwinter"),
        format!(r"{public}\Games\Neverwinter"),
        format!(r"{pf}\Cryptic Studios\Neverwinter"),
        format!(r"{pf}\Neverwinter"),
        format!(r"{pf86}\Cryptic Studios\Neverwinter"),
        format!(r"{pf86}\Neverwinter"),
        format!(r"{pf}\Steam\steamapps\common\Neverwinter"),
        format!(r"{pf86}\Steam\steamapps\common\Neverwinter"),
        // Real Steam layout (verified on user's PC): Cryptic Studios level.
        format!(r"{pf}\Steam\steamapps\common\Cryptic Studios\Neverwinter"),
        format!(r"{pf86}\Steam\steamapps\common\Cryptic Studios\Neverwinter"),
        format!(r"{pf}\Epic Games\Neverwinter"),
        format!(r"{pf86}\Epic Games\Neverwinter"),
        format!(r"{pf}\Arc\Neverwinter"),
        format!(r"{pf86}\Arc\Neverwinter"),
    ];
    if let Some((_, user)) = env.iter().find(|(n, _)| n.eq_ignore_ascii_case("USERPROFILE")) {
        let user = user.trim_end_matches(['\\', '/']);
        if !user.is_empty() {
            roots.push(format!(r"{user}\Games\Neverwinter"));
            roots.push(format!(r"{user}\Games\Cryptic Studios\Neverwinter"));
        }
    }
    for d in drives {
        roots.push(format!(r"{d}:\Neverwinter"));
        roots.push(format!(r"{d}:\Games\Neverwinter"));
        roots.push(format!(r"{d}:\Games\Cryptic Studios\Neverwinter"));
        roots.push(format!(r"{d}:\SteamLibrary\steamapps\common\Neverwinter"));
        roots.push(format!(r"{d}:\Steam\steamapps\common\Neverwinter"));
        roots.push(format!(r"{d}:\SteamLibrary\steamapps\common\Cryptic Studios\Neverwinter"));
        roots.push(format!(r"{d}:\Steam\steamapps\common\Cryptic Studios\Neverwinter"));
        roots.push(format!(r"{d}:\Epic Games\Neverwinter"));
    }
    let mut seen: Vec<String> = Vec::new();
    roots.into_iter().filter(|r| {
        let k = r.to_ascii_lowercase();
        if seen.contains(&k) { false } else { seen.push(k); true }
    }).map(PathBuf::from).collect()
}

/// Steam library roots from libraryfolders.vdf ("path" entries).
/// Pure parse; caller appends steamapps\common\Neverwinter.
pub fn parse_steam_library_paths(vdf: &str) -> Vec<String> {
    // Quoted tokens alternate key/value: "path" "D:\\SteamLibrary".
    let tokens: Vec<&str> = vdf.split('"').skip(1).step_by(2).collect();
    let mut out = Vec::new();
    for pair in tokens.windows(2) {
        if !pair[0].eq_ignore_ascii_case("path") { continue; }
        let v = pair[1].replace("\\\\", "\\").trim_end_matches('\\').to_string();
        if !v.is_empty() && !out.contains(&v) { out.push(v); }
    }
    out
}

/// Candidate roots derived from a running game's exe path: every
/// ancestor up to 5 levels (exe may sit in Live\, Live\x64\, or the
/// install root; resolve_log_folder descends to Live\logs\GameClient).
/// String-based so Windows paths parse identically in Linux tests.
pub fn log_candidates_from_exe_path(exe: &str) -> Vec<PathBuf> {
    let norm = exe.trim().trim_matches('"').replace('/', "\\");
    let mut parts: Vec<&str> = norm.split('\\').filter(|s| !s.is_empty()).collect();
    if parts.len() < 2 { return Vec::new(); }
    parts.pop(); // exe file name
    // Re-attach drive root ("C:" + rest); UNC paths lose the leading \\
    // but still resolve as relative candidates that simply miss.
    let mut out = Vec::new();
    for depth in 0..5.min(parts.len()) {
        let keep = parts.len() - depth;
        out.push(PathBuf::from(parts[..keep].join("\\")));
    }
    out
}

/// Install locations from `reg query` output (REG_SZ values named
/// InstallLocation / InstallDir / InstallPath). Pure parse.
#[cfg(any(windows, test))]
pub fn parse_reg_install_locations(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some((name, rest)) = line.split_once("REG_SZ")
            .or_else(|| line.split_once("REG_EXPAND_SZ")) else { continue };
        let name = name.trim();
        if !["InstallLocation", "InstallDir", "InstallPath", "Install_Dir"]
            .iter().any(|n| name.eq_ignore_ascii_case(n)) { continue; }
        let v = rest.trim().trim_matches('"').trim_end_matches('\\').to_string();
        if !v.is_empty() && !out.contains(&v) { out.push(v); }
    }
    out
}

/// Run a command with a hard timeout, capturing stdout. Fail-soft:
/// any spawn/timeout/non-zero error yields None. No console window.
#[cfg(windows)]
fn run_command_timeout(program: &str, args: &[&str], timeout: Duration) -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut child = std::process::Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn().ok()?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(_) => return None,
        }
    }
    let out = child.wait_with_output().ok()?;
    if !out.status.success() { return None; }
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

/// 1) Running Neverwinter process -> exe path -> install root.
/// PowerShell CIM (wmic is removed on current Windows; tasklist has
/// no path column). Hard 1.4s timeout, fail-soft.
#[cfg(windows)]
fn process_log_candidates() -> Vec<PathBuf> {
    let script = "Get-CimInstance Win32_Process -Filter \"Name='GameClient.exe' OR Name='Neverwinter.exe'\" | ForEach-Object { $_.ExecutablePath }";
    let Some(out) = run_command_timeout("powershell.exe",
        &["-NoProfile", "-NonInteractive", "-Command", script],
        Duration::from_millis(1400)) else { return Vec::new() };
    let mut cands = Vec::new();
    for line in out.lines() {
        let line = line.trim();
        let lower = line.to_ascii_lowercase();
        if lower.ends_with(".exe")
            && (lower.contains("neverwinter") || lower.contains("gameclient")) {
            cands.extend(log_candidates_from_exe_path(line));
        }
    }
    cands
}

/// 2) Registry install locations: Steam uninstall key (app 109600),
/// Cryptic Studios keys, generic Neverwinter uninstall keys, both
/// registry views. Per-query timeout, overall bounded, fail-soft.
#[cfg(windows)]
fn registry_log_candidates(deadline: Instant) -> Vec<PathBuf> {
    const KEYS: [&str; 8] = [
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Steam App 109600",
        r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Steam App 109600",
        r"HKLM\SOFTWARE\Cryptic Studios\Neverwinter",
        r"HKLM\SOFTWARE\WOW6432Node\Cryptic Studios\Neverwinter",
        r"HKCU\SOFTWARE\Cryptic Studios\Neverwinter",
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Neverwinter",
        r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Neverwinter",
        r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Neverwinter",
    ];
    let mut cands = Vec::new();
    for key in KEYS {
        if Instant::now() >= deadline { break; }
        let Some(out) = run_command_timeout("reg.exe", &["query", key],
            Duration::from_millis(300)) else { continue };
        for loc in parse_reg_install_locations(&out) {
            if loc.to_ascii_lowercase().ends_with(".exe") {
                cands.extend(log_candidates_from_exe_path(&loc));
            } else {
                cands.push(PathBuf::from(format!(r"{loc}\Neverwinter")));
                cands.push(PathBuf::from(loc));
            }
        }
    }
    cands
}

/// Full auto-scan: process + registry probes run in parallel with the
/// common-path generation; all candidates ranked together, newest
/// combat log wins. Overall budget ~2.8s, typically well under 1s.
pub fn auto_scan_log_folder() -> ScanResult {
    let started = Instant::now();
    let deadline = started + Duration::from_millis(2800);
    let mut candidates: Vec<(PathBuf, &'static str)> = Vec::new();

    #[cfg(windows)]
    let (proc_rx, reg_rx) = {
        let (ptx, prx) = std::sync::mpsc::channel();
        std::thread::spawn(move || { let _ = ptx.send(process_log_candidates()); });
        let (rtx, rrx) = std::sync::mpsc::channel();
        let reg_deadline = started + Duration::from_millis(1600);
        std::thread::spawn(move || { let _ = rtx.send(registry_log_candidates(reg_deadline)); });
        (prx, rrx)
    };

    // 3) Common install paths (+ Steam libraries from libraryfolders.vdf).
    let env: Vec<(String, String)> = ["PUBLIC", "ProgramFiles", "ProgramFiles(x86)", "USERPROFILE"]
        .iter().filter_map(|n| std::env::var(n).ok().map(|v| (n.to_string(), v))).collect();
    let env_refs: Vec<(&str, &str)> = env.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
    #[cfg(windows)]
    let drives: Vec<char> = ('C'..='Z')
        .filter(|d| Path::new(&format!("{d}:\\")).is_dir()).collect();
    #[cfg(not(windows))]
    let drives: Vec<char> = Vec::new();
    let mut common = common_log_candidates(&env_refs, &drives);
    for steam_root in [r"C:\Program Files (x86)\Steam", r"C:\Program Files\Steam"] {
        let vdf = Path::new(steam_root).join(r"steamapps\libraryfolders.vdf");
        if std::fs::metadata(&vdf).map(|m| m.len() < 1_000_000).unwrap_or(false) {
            if let Ok(text) = std::fs::read_to_string(&vdf) {
                for lib in parse_steam_library_paths(&text) {
                    common.push(PathBuf::from(
                        format!(r"{lib}\steamapps\common\Neverwinter")));
                    common.push(PathBuf::from(
                        format!(r"{lib}\steamapps\common\Cryptic Studios\Neverwinter")));
                }
            }
        }
    }

    #[cfg(windows)]
    {
        // Cap probe waits so slow PowerShell/reg can never starve the
        // cheap filesystem scan below (2026-12-29 regression).
        let probe_deadline = started + Duration::from_millis(1800);
        let wait = probe_deadline.saturating_duration_since(Instant::now());
        if let Ok(c) = proc_rx.recv_timeout(wait) {
            candidates.extend(c.into_iter().map(|p| (p, "running Neverwinter process")));
        }
        let wait = probe_deadline.saturating_duration_since(Instant::now());
        if let Ok(c) = reg_rx.recv_timeout(wait) {
            candidates.extend(c.into_iter().map(|p| (p, "registry")));
        }
    }
    candidates.extend(common.into_iter().map(|p| (p, "common install paths")));
    // Filesystem ranking always gets its own budget after probes.
    let scan_deadline = deadline.max(Instant::now() + Duration::from_millis(1200));
    scan_ranked(candidates, scan_deadline, started)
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
            if is_combat_log_name(&name) { v.push(p); }
        }
    }
    v
}

/// Read appended bytes from `path` at `offset`, returning complete lines.
/// Truncation/replacement: a fresh Live session starts and the old
/// one is archived in memory, never deleted (only when `reset_live`);
/// a truncated Past Log file stops being watched (reopen to reparse —
/// never silently double-count).
pub const SKIP_PARTIAL: &str = "\u{1}DPSPULSE_SKIP_TO_NEWLINE";
fn read_appended(path: &Path, offset: &mut u64, partial: &mut String,
                 sh: &Shared, reset_live: bool) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    if let Ok(mut f) = File::open(path) {
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        if len < *offset {
            *offset = 0; partial.clear();
            if reset_live { sh.reset_session(); }
            if sh.past_file.lock().unwrap().as_deref() == Some(path)
                && sh.past_watching.load(Ordering::Relaxed) {
                sh.past_watching.store(false, Ordering::Relaxed);
                sh.set_history_label(format!(
                    "Past Log file was replaced/truncated: {} — Open Past Log again to reparse (updates stopped, nothing double-counted)",
                    file_name(path)));
            }
        }
        if len > *offset && f.seek(SeekFrom::Start(*offset)).is_ok() {
            let mut buf = Vec::new();
            if f.read_to_end(&mut buf).is_ok() {
                *offset = len;
                partial.push_str(&String::from_utf8_lossy(&buf));
                if partial.starts_with(SKIP_PARTIAL) {
                    // Seeked to EOF mid-line: discard the remainder of
                    // that pre-existing line, count only lines that
                    // start after Start.
                    match partial.find('\n') {
                        Some(i) => { partial.drain(..=i); }
                        None => { partial.clear(); partial.push_str(SKIP_PARTIAL); return lines; }
                    }
                }
                let mut start = 0usize;
                for (i, b) in partial.bytes().enumerate() {
                    if b == b'\n' {
                        lines.push(partial[start..i].trim_end_matches('\r').to_string());
                        start = i + 1;
                    }
                }
                if start > 0 { partial.drain(..start); }
            }
        }
    }
    lines
}

/// Drain appended lines into Live, and — when this is the Past Log file
/// being watched — also into History so Past Log updates live.
fn drain(path: &Path, offset: &mut u64, partial: &mut String, sh: &Shared) {
    let lines = read_appended(path, offset, partial, sh, true);
    if lines.is_empty() { return; }
    if sh.lines_total.load(Ordering::Relaxed) == 0 {
        sh.log_event(format!("First live lines received from {}", file_name(path)));
        sh.clear_error();
    }
    sh.feed_batch(&lines);
    // Keep Past Log offset/partial in sync even while paused? No: paused
    // must NOT advance past_offset, so Resume catch-up re-reads exactly
    // the lines appended during the pause.
    if !sh.past_paused.load(Ordering::Relaxed) {
        sh.feed_past_append(path, &lines, *offset);
        if sh.past_file.lock().unwrap().as_deref() == Some(path) {
            *sh.past_partial.lock().unwrap() = partial.clone();
        }
    }
}

/// Drain appended lines of the Past Log file into History ONLY (folder
/// mode after Live switched to a newer file: the old Past Log file may
/// still be appended by the game and must keep updating).
fn drain_past_only(sh: &Shared) {
    if !sh.past_watching.load(Ordering::Relaxed)
        || sh.past_paused.load(Ordering::Relaxed) { return; }
    sh.catch_up_past();
}

/// Stream-parse existing log content into the History session.
/// ParseExistingThenLive: whole file. LastFightOnly: two streaming
/// passes — pass 1 finds the final encounter segment start, pass 2
/// feeds only lines from that fight. Never loads the file into RAM;
/// 4096-line chunks, one lock per chunk. Returns history lines fed.
pub fn parse_existing_into_history(path: &Path, sh: &Shared, mode: StartMode) -> u64 {
    parse_existing_into_history_stoppable(path, sh, mode, None)
}
pub fn parse_existing_into_history_stoppable(path: &Path, sh: &Shared, mode: StartMode,
                                             stop: Option<&AtomicBool>) -> u64 {
    if mode == StartMode::LiveFromNow { return 0; }
    sh.past_generation.fetch_add(1, Ordering::SeqCst);
    sh.log_event(format!("Past Log parse start: {} mode={}", file_name(path), mode.as_str()));
    if let Err(e) = File::open(path) {
        sh.parse_active.store(false, Ordering::SeqCst);
        sh.past_watching.store(false, Ordering::Relaxed);
        sh.set_error(format!("Could not open combat log {} ({e}). Choose the file again or check it still exists.", file_name(path)));
        return 0;
    }
    let cancelled = |sh: &Shared| sh.parse_cancel.load(Ordering::SeqCst)
        || stop.map(|f| f.load(Ordering::SeqCst)).unwrap_or(false);
    // Empty history must not embed as authoritative past:{} while parsing.
    sh.past_watching.store(false, Ordering::Relaxed);
    *sh.history.lock().unwrap() = Aggregator::new();
    sh.history_lines.store(0, Ordering::Relaxed);
    // Byte limit captured BEFORE parsing: lines the game appends while we
    // parse are drained afterwards (Live + Past Log), never lost/doubled.
    let limit = eof_offset(path);
    let name = file_name(path);
    sh.parse_cancel.store(false, Ordering::SeqCst);
    sh.parse_done_bytes.store(0, Ordering::Relaxed);
    sh.parse_total_bytes.store(limit, Ordering::Relaxed);
    sh.parse_lines.store(0, Ordering::Relaxed);
    *sh.parse_file.lock().unwrap() = name.clone();
    sh.parse_active.store(true, Ordering::SeqCst);
    let mut from_t: Option<f64> = None;
    if mode == StartMode::LastFightOnly {
        // Pass 1: encounter segmentation only.
        let mut probe = Aggregator::new();
        if let Ok(f) = File::open(path) {
            let mut chunk: Vec<String> = Vec::with_capacity(4096);
            for line in BufReader::with_capacity(256 * 1024, f.take(limit)).lines() {
                let Ok(line) = line else { break };
                sh.parse_done_bytes.fetch_add(line.len() as u64 + 1, Ordering::Relaxed);
                chunk.push(line);
                if chunk.len() >= 2048 {
                    if cancelled(sh) { break; }
                    for l in &chunk { probe.feed_line(l); }
                    chunk.clear();
                    std::thread::yield_now();
                }
            }
            for l in &chunk { probe.feed_line(l); }
        }
        match probe.encounters().last() {
            Some(e) => {
                from_t = Some(e.start);
                sh.set_history_label(format!(
                    "Last fight: {} +{} · {} · {} (Past Log — watching this file for updates)",
                    e.top_target, e.extra, e.class_label(), name));
            }
            None => sh.set_history_label(format!(
                "Last fight: no encounter found in {name} (Past Log — watching this file for updates)")),
        }
    } else {
        sh.set_history_label(format!(
            "Past Log: {name} — watching this file for updates (new lines the game writes are added live)"));
    }
    if cancelled(sh) {
        sh.parse_active.store(false, Ordering::SeqCst);
        sh.past_watching.store(false, Ordering::Relaxed);
        sh.set_history_label(format!("Past Log parse cancelled: {name} — Open Past Log again when ready"));
        sh.set_status(format!("Past Log parse cancelled: {name} · Live keeps recording"));
        return sh.history_lines.load(Ordering::Relaxed);
    }
    if mode == StartMode::LastFightOnly { // pass 2 progress restarts
        sh.parse_done_bytes.store(0, Ordering::Relaxed);
    }
    sh.set_status(format!("Parsing {} into Past Log in the background…", name));
    // Pass 2 (or only pass): feed history in chunks.
    let f = match File::open(path) { Ok(f) => f, Err(e) => {
        sh.parse_active.store(false, Ordering::SeqCst);
        sh.set_error(format!("Could not open combat log {} ({e}).", file_name(path)));
        return 0; } };
    let mut chunk: Vec<String> = Vec::with_capacity(4096);
    for line in BufReader::with_capacity(256 * 1024, f.take(limit)).lines() {
        let Ok(line) = line else { break };
        sh.parse_done_bytes.fetch_add(line.len() as u64 + 1, Ordering::Relaxed);
        sh.parse_lines.fetch_add(1, Ordering::Relaxed);
        if let Some(t0) = from_t {
            match nw_core::parse_line(&line) {
                Some(e) if e.t >= t0 => {}
                _ => continue,
            }
        }
        chunk.push(line);
        if chunk.len() >= 2048 {
            sh.feed_history_batch(&chunk); chunk.clear();
            if cancelled(sh) { break; }
            std::thread::yield_now(); // keep UI/snapshot threads responsive
        }
    }
    sh.feed_history_batch(&chunk);
    sh.parse_active.store(false, Ordering::SeqCst);
    if cancelled(sh) {
        sh.past_watching.store(false, Ordering::Relaxed);
        sh.set_history_label(format!("Past Log parse cancelled: {name} — partial data shown; Open Past Log again to reparse"));
        sh.set_status(format!("Past Log parse cancelled: {name} · Live keeps recording"));
        return sh.history_lines.load(Ordering::Relaxed);
    }
    let n = sh.history_lines.load(Ordering::Relaxed);
    // Start watching THIS file: appended lines update Past Log live.
    *sh.past_file.lock().unwrap() = Some(path.to_path_buf());
    sh.past_offset.store(limit, Ordering::Relaxed);
    *sh.past_partial.lock().unwrap() = eof_partial_at(path, limit);
    sh.past_updates.store(0, Ordering::Relaxed);
    sh.past_paused.store(false, Ordering::Relaxed);
    sh.past_watching.store(true, Ordering::Relaxed);
    let parsed = sh.history.lock().unwrap().parsed;
    sh.log_event(format!("Past Log parse done: {name} lines={n} parsed={parsed}"));
    if n == 0 {
        sh.set_error(format!("{name} is empty — nothing to parse yet. In game type /combatlog 1, fight, and Past Log will update live from this file."));
    } else if parsed == 0 {
        sh.set_error(format!("{name}: {n} lines but 0 combat lines recognized — is this really a Neverwinter combatlog_*.log file?"));
    } else {
        sh.clear_error();
        sh.set_status(format!(
            "Past Log ready: {} lines parsed · watching this file for updates · recording live", n));
    }
    n
}

fn eof_offset(path: &Path) -> u64 { std::fs::metadata(path).map(|m| m.len()).unwrap_or(0) }
/// Partial state at EOF: skip remainder only if EOF is mid-line.
fn eof_partial(path: &Path) -> String { eof_partial_at(path, eof_offset(path)) }
fn eof_partial_at(path: &Path, len: u64) -> String {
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
/// into Live totals. Truncation starts a fresh Live session and
/// archives the old one in memory (never deleted).
pub fn tail_file_mode(path: PathBuf, sh: Arc<Shared>, stop: Arc<AtomicBool>, mode: StartMode) {
    sh.log_event(format!("Source file chosen: {} mode={}", file_name(&path), mode.as_str()));
    if !path.is_file() {
        sh.set_error(format!("Combat log file not found: {} — choose it again (was it moved/deleted?).", path.display()));
    }
    *sh.log_file.lock().unwrap() = path.display().to_string();
    *sh.start_mode.lock().unwrap() = mode;
    if mode != StartMode::LiveFromNow {
        parse_existing_into_history_stoppable(&path, &sh, mode, Some(&stop));
    }
    // Start draining at the exact byte Past Log parsing stopped, so lines
    // appended during the parse count in Live AND Past Log.
    let (mut offset, mut partial) = if sh.past_watching.load(Ordering::Relaxed) {
        (sh.past_offset.load(Ordering::Relaxed),
         sh.past_partial.lock().unwrap().clone())
    } else { (eof_offset(&path), eof_partial(&path)) };
    sh.set_status(sh.recording_status(format!("Recording live: {} · {} · {}",
        file_name(&path), mode.label(), sh.past_status())));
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
/// - NEW combatlog_*.log created by /combatlog 1: fresh Live session
///   from byte 0, previous session archived in memory (never
///   deleted); History is preserved.
/// - 24h /combatlog 1: same file keeps appending; core segments
///   encounters (5s gap) with bounded per-encounter aggregates.
pub fn tail_folder_mode(folder: PathBuf, sh: Arc<Shared>, stop: Arc<AtomicBool>, mode: StartMode) {
    use std::collections::HashSet;
    let folder = resolve_log_folder(&folder);
    sh.log_event(format!("Source folder: {} mode={}", folder.display(), mode.as_str()));
    if !folder.is_dir() {
        sh.set_error(format!("Log folder not found: {} — choose Neverwinter\\Live\\logs\\GameClient again.", folder.display()));
    }
    *sh.start_mode.lock().unwrap() = mode;
    let mut known: HashSet<PathBuf> = log_files(&folder).into_iter().collect();
    let mut current: Option<PathBuf> = newest_log(&folder);
    let (mut offset, mut partial) = (0u64, String::new());
    match &current {
        Some(p) => {
            *sh.log_file.lock().unwrap() = p.display().to_string();
            if mode != StartMode::LiveFromNow {
                parse_existing_into_history_stoppable(p, &sh, mode, Some(&stop));
            }
            if sh.past_watching.load(Ordering::Relaxed) {
                offset = sh.past_offset.load(Ordering::Relaxed);
                partial = sh.past_partial.lock().unwrap().clone();
            } else { offset = eof_offset(p); partial = eof_partial(p); }
            sh.set_status(sh.recording_status(format!("Recording live: {} · {} · {} · Watching folder for new /combatlog 1 file",
                file_name(p), mode.label(), sh.past_status())));
        }
        None => sh.set_error(format!("No combatlog_*.log found in {} — choose the GameClient folder (Neverwinter\\Live\\logs\\GameClient), or type /combatlog 1 in game and DPSPULSE will pick the new file up automatically.", folder.display())),
    }
    while !stop.load(Ordering::Relaxed) {
        let files = log_files(&folder);
        let fresh: Vec<&PathBuf> = files.iter().filter(|p| !known.contains(*p)).collect();
        if let Some(newest_fresh) = fresh.iter().max_by_key(|p| {
            std::fs::metadata(p).and_then(|m| m.modified()).unwrap_or(std::time::SystemTime::UNIX_EPOCH)
        }) {
            let p = (*newest_fresh).clone();
            sh.reset_session(); // archives old Live session; History preserved
            offset = 0; partial.clear();
            *sh.log_file.lock().unwrap() = p.display().to_string();
            drain(&p, &mut offset, &mut partial, &sh);
            sh.set_status(sh.recording_status(format!("Recording live: {}", file_name(&p))));
            current = Some(p);
        }
        known = files.into_iter().collect();
        if let Some(p) = current.clone() {
            drain(&p, &mut offset, &mut partial, &sh);
            // Past Log file may differ from Live's current file (after a
            // /combatlog 1 switch): keep tailing it into Past Log only.
            if sh.past_file.lock().unwrap().as_deref() != Some(p.as_path()) {
                drain_past_only(&sh);
            }
        } else if let Some(p) = newest_log(&folder) {
            offset = 0; partial.clear();
            *sh.log_file.lock().unwrap() = p.display().to_string();
            sh.clear_error();
            drain(&p, &mut offset, &mut partial, &sh);
            sh.set_status(sh.recording_status(format!("Recording live: {}", file_name(&p))));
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
            // Tauri webview origins: Windows https://tauri.localhost
            // (v2 default; http in older), macOS/Linux tauri://localhost.
            // Missing the https variant = WS 403 = Live AND Past dead.
            Some(o) => self.allowed_origins.iter().any(|a| a == o)
                || o.starts_with("http://127.0.0.1") || o.starts_with("http://localhost")
                || matches!(o, "https://tauri.localhost" | "http://tauri.localhost"
                    | "tauri://localhost" | "https://asset.localhost" | "http://asset.localhost"),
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

/// Decode client->server masked text frames (small control messages
/// like "detail:live" / "detail:past" / "detail:none"). Returns
/// (texts, close_seen, bytes_consumed).
pub fn parse_ws_client_frames(b: &[u8]) -> (Vec<String>, bool, usize) {
    let (mut out, mut close, mut i) = (Vec::new(), false, 0usize);
    while i + 2 <= b.len() {
        let opcode = b[i] & 0x0f;
        let masked = b[i + 1] & 0x80 != 0;
        let mut len = (b[i + 1] & 0x7f) as usize;
        let mut hdr = 2usize;
        if len == 126 { if i + 4 > b.len() { break; } len = u16::from_be_bytes([b[i+2], b[i+3]]) as usize; hdr = 4; }
        else if len == 127 { if i + 10 > b.len() { break; } len = u64::from_be_bytes(b[i+2..i+10].try_into().unwrap()) as usize; hdr = 10; }
        if len > 65536 { break; }
        let mask_at = i + hdr;
        let data_at = mask_at + if masked { 4 } else { 0 };
        if data_at + len > b.len() { break; }
        let mut payload = b[data_at..data_at + len].to_vec();
        if masked { for (k, v) in payload.iter_mut().enumerate() { *v ^= b[mask_at + k % 4]; } }
        match opcode {
            1 => out.push(String::from_utf8_lossy(&payload).to_string()),
            8 => close = true,
            _ => {}
        }
        i = data_at + len;
    }
    (out, close, i)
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
        sh.log_event(format!("WS REJECTED code_ok={code_ok} origin={:?} path={path}",
            headers.get("origin")));
        s.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")?;
        return Ok(());
    }
    let key = headers.get("sec-websocket-key").cloned().unwrap_or_default();
    s.write_all(format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n", ws_accept(&key)).as_bytes())?;
    sh.clients.fetch_add(1, Ordering::SeqCst);
    sh.log_event(format!("WS client connected origin={:?}", headers.get("origin")));
    let _r = (|| -> std::io::Result<()> { send_text(&mut s, "{\"v\":1,\"type\":\"hello\",\"parser\":\"nw-core 0.1.0\",\"paired\":true}")?;
    s.set_read_timeout(Some(Duration::from_millis(10)))?;
    let mut last_hist_sent = u64::MAX; // send Past Log snapshot on change
    let mut last_past_gen_sent = u64::MAX;
    // Perf: light snapshot (no per-event arrays, ~30x smaller) at 1Hz.
    // Full detail only for the session the client subscribed to
    // ("detail:live"|"detail:past"), immediately then every 5s.
    let mut detail_sub: Option<&'static str> = None;
    let mut pending_detail = false;
    let mut last_send = Instant::now() - Duration::from_secs(2);
    let mut last_detail = Instant::now() - Duration::from_secs(10);
    let mut last_past_send = Instant::now() - Duration::from_secs(10);
    let mut last_fingerprint = u64::MAX; // delta sends only
    let mut force_send = false; // session start/view: send immediately
    let mut rx: Vec<u8> = Vec::new();
    while !stop.load(Ordering::SeqCst) {
        let mut b = [0u8; 4096];
        match s.read(&mut b) {
            Ok(0) => break,
            Ok(m) if m > 0 => {
                rx.extend_from_slice(&b[..m]);
                let (texts, close, used) = parse_ws_client_frames(&rx);
                rx.drain(..used);
                if rx.len() > 65536 { rx.clear(); }
                if close { break; }
                for t in texts {
                    // Session control: start a new session anytime
                    // (old sessions stay in memory) / switch the
                    // viewed session. `session:view:<n>` uses the
                    // snapshot `sessions` list index (recording
                    // index = view current). Generation bump moves
                    // the fingerprint; force_send skips the 500ms
                    // delta gate so the reply is immediate.
                    match t.trim() {
                        "session:new" => {
                            sh.start_new_session();
                            force_send = true;
                            continue;
                        }
                        "session:view:current" => {
                            sh.view_session(None);
                            force_send = true;
                            continue;
                        }
                        msg if msg.starts_with("session:view:") => {
                            if let Ok(n) = msg["session:view:".len()..]
                                .trim().parse::<usize>() {
                                if sh.view_session_list_index(Some(n)) {
                                    force_send = true;
                                }
                            }
                            continue;
                        }
                        _ => {}
                    }
                    let sub = match t.trim() {
                        "detail:live" => Some("live"),
                        "detail:past" => Some("past"),
                        "detail:none" => None,
                        _ => continue,
                    };
                    if sub != detail_sub { detail_sub = sub; pending_detail = sub.is_some(); }
                }
            }
            _ => {}
        }
        let detail_due = detail_sub.is_some()
            && (pending_detail || last_detail.elapsed() >= Duration::from_secs(5));
        let fingerprint = sh.change_fingerprint();
        let changed = fingerprint != last_fingerprint;
        // Delta: 1Hz only when data moved; 5s heartbeat otherwise.
        if force_send || detail_due
            || (changed && last_send.elapsed() >= Duration::from_millis(500))
            || last_send.elapsed() >= Duration::from_secs(5) {
            force_send = false;
            last_fingerprint = fingerprint;
            let hist_lines = sh.history_lines.load(Ordering::Relaxed);
            let parsing = sh.parse_active.load(Ordering::Relaxed);
            // Light first: while parsing, Past snapshot at most every 5s
            // and never full per-event detail; progress fields ride the
            // 1Hz light Live snapshot so UI updates without freezing.
            let past_gen = sh.past_generation.load(Ordering::Relaxed);
            let past_changed = (hist_lines != last_hist_sent || past_gen != last_past_gen_sent)
                && (!parsing || last_past_send.elapsed() >= Duration::from_secs(5));
            let include_past = past_changed
                || (!parsing && detail_due && detail_sub == Some("past"));
            let past_embedded = include_past && (sh.past_watching.load(Ordering::Relaxed) || hist_lines > 0);
            if past_embedded { last_hist_sent = hist_lines; last_past_gen_sent = past_gen; last_past_send = Instant::now(); }
            let msg = snapshot_detailed_live_json_past_opts(
                sh, include_past,
                detail_due && detail_sub == Some("live"),
                !parsing && detail_due && detail_sub == Some("past"));
            if send_text(&mut s, &msg).is_err() { break; }
            last_send = Instant::now();
            if detail_due { last_detail = Instant::now(); pending_detail = false; }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(()) })();
    sh.clients.fetch_sub(1, Ordering::SeqCst);
    _r
}

pub fn gen_pairing_code() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    format!("{:06}", (t.as_nanos() % 900_000) as u64 + 100_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "dpspulse-scan-test-{}-{}-{}", tag, std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos()).unwrap_or(0)));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    fn make_install(root: &Path, log_name: &str) -> PathBuf {
        let gc = root.join("Live").join("logs").join("GameClient");
        std::fs::create_dir_all(&gc).unwrap();
        std::fs::write(gc.join(log_name), "line\n").unwrap();
        gc
    }

    #[test]
    fn scan_finds_nested_gameclient_from_install_root() {
        let root = temp_root("nested");
        let install = root.join("Neverwinter");
        let gc = make_install(&install, "combatlog_2026-12-29.log");
        // Candidate = install root, Live folder, and a miss: nested
        // GameClient is found, miss ignored, summary says Auto-found.
        let r = scan_log_candidates(vec![
            root.join("does-not-exist"), install.clone()]);
        assert_eq!(r.folder.as_deref(), Some(gc.as_path()));
        assert_eq!(r.newest_log.as_deref(),
            Some(gc.join("combatlog_2026-12-29.log").as_path()));
        assert!(r.summary().starts_with("Auto-found: "), "{}", r.summary());
        let r2 = scan_log_candidates(vec![install.join("Live")]);
        assert_eq!(r2.folder.as_deref(), Some(gc.as_path()));
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn scan_none_found_is_error_free_prompt() {
        let root = temp_root("none");
        std::fs::create_dir_all(root.join("Neverwinter").join("Live")).unwrap();
        let r = scan_log_candidates(vec![root.join("Neverwinter")]);
        assert!(!r.found() && r.candidates.is_empty());
        assert!(r.summary().contains("choose the GameClient folder manually"),
            "{}", r.summary());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn candidate_ranking_newest_log_wins() {
        let root = temp_root("rank");
        let old_gc = make_install(&root.join("old").join("Neverwinter"),
            "combatlog_old.log");
        std::thread::sleep(Duration::from_millis(30));
        let new_gc = make_install(&root.join("new").join("Neverwinter"),
            "combatlog_new.log");
        // Old listed first: ranking is by log mtime, not list order.
        let ranked = rank_log_candidates(vec![
            root.join("old").join("Neverwinter"),
            root.join("new").join("Neverwinter"),
            root.join("new").join("Neverwinter"), // dupe collapses
        ]);
        assert_eq!(ranked, vec![new_gc, old_gc]);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn scan_finds_steam_cryptic_studios_nested_install() {
        // Regression 2026-12-29: user's real Steam path nests
        // Cryptic Studios between steamapps/common and Neverwinter;
        // autoscan missed it and Live showed nothing.
        let root = temp_root("steam-cryptic");
        let common = root.join("Steam").join("steamapps").join("common");
        let install = common.join("Cryptic Studios").join("Neverwinter");
        let gc = make_install(&install, "combatlog_2026-12-29_00-00-00.log");
        // Candidate as generated (install root) and as ancestor (common).
        assert_eq!(rank_log_candidates(vec![install.clone()]), vec![gc.clone()]);
        assert_eq!(rank_log_candidates(vec![common]), vec![gc]);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn common_candidates_pure_generation() {
        let env = [("PUBLIC", r"C:\Users\Public"),
                   ("ProgramFiles", r"C:\Program Files"),
                   ("ProgramFiles(x86)", r"C:\Program Files (x86)"),
                   ("USERPROFILE", r"C:\Users\bob")];
        let cands: Vec<String> = common_log_candidates(&env, &['C', 'D'])
            .iter().map(|p| p.display().to_string()).collect();
        for want in [
            r"C:\Users\Public\Games\Cryptic Studios\Neverwinter",
            r"C:\Program Files\Cryptic Studios\Neverwinter",
            r"C:\Program Files (x86)\Steam\steamapps\common\Neverwinter",
            r"C:\Program Files (x86)\Steam\steamapps\common\Cryptic Studios\Neverwinter",
            r"C:\Program Files\Epic Games\Neverwinter",
            r"C:\Users\bob\Games\Neverwinter",
            r"D:\Neverwinter",
            r"D:\Games\Neverwinter",
            r"D:\SteamLibrary\steamapps\common\Neverwinter",
            r"D:\Epic Games\Neverwinter",
        ] {
            assert!(cands.iter().any(|c| c == want), "missing {want}: {cands:?}");
        }
        // Deduped, bounded: 14 fixed + 2 user + 2 drives x 8.
        assert_eq!(cands.len(), 32);
        // Defaults kick in when env is empty.
        let defaults: Vec<String> = common_log_candidates(&[], &[])
            .iter().map(|p| p.display().to_string()).collect();
        assert!(defaults.iter().any(|c|
            c == r"C:\Users\Public\Games\Cryptic Studios\Neverwinter"));
    }

    #[test]
    fn exe_path_and_registry_and_steam_parsing() {
        let cands: Vec<String> =
            log_candidates_from_exe_path(r"D:\Games\Neverwinter\Live\x64\GameClient.exe")
                .iter().map(|p| p.display().to_string()).collect();
        assert!(cands.iter().any(|c| c == r"D:\Games\Neverwinter\Live"));
        assert!(cands.iter().any(|c| c == r"D:\Games\Neverwinter"));
        let reg = "HKEY_LOCAL_MACHINE\\SOFTWARE\\...\\Steam App 109600\n    DisplayName    REG_SZ    Neverwinter\n    InstallLocation    REG_SZ    D:\\SteamLibrary\\steamapps\\common\\Neverwinter\n    UninstallString    REG_SZ    \"C:\\Steam\\uninstall.exe\"\n";
        assert_eq!(parse_reg_install_locations(reg),
            vec![r"D:\SteamLibrary\steamapps\common\Neverwinter".to_string()]);
        let vdf = "\"libraryfolders\"\n{\n \"0\" { \"path\" \"C:\\\\Program Files (x86)\\\\Steam\" }\n \"1\" { \"path\" \"D:\\\\SteamLibrary\" }\n}\n";
        assert_eq!(parse_steam_library_paths(vdf),
            vec![r"C:\Program Files (x86)\Steam".to_string(),
                 r"D:\SteamLibrary".to_string()]);
    }

    #[test]
    fn source_note_prefixes_recording_status() {
        let sh = Shared::new();
        assert_eq!(sh.recording_status("Recording live: x".into()),
            "Recording live: x");
        sh.set_source_note("Auto-found: C:\\Games\\GameClient");
        assert_eq!(sh.recording_status("Recording live: x".into()),
            "Auto-found: C:\\Games\\GameClient · Recording live: x");
        sh.set_source_note("");
        assert_eq!(sh.recording_status("Recording live: x".into()),
            "Recording live: x");
    }

    /// Synthetic counted-damage line (same shape as core tests).
    fn dmg_line(sec: u32, player: &str, amount: u32) -> String {
        format!("26:11:22:10:37:{sec:02}.0::{player},P[1 {player}@x],,*,Boss,C[3 Boss],Rapid Strike,Pn.abc,Physical,,{amount},{amount}")
    }
    fn feed_n(sh: &Shared, n: u32, player: &str, amount: u32) {
        let lines: Vec<String> = (0..n).map(|i| dmg_line(10 + i, player, amount)).collect();
        sh.feed_batch(&lines);
    }

    #[test]
    fn start_new_session_archives_and_view_old_while_recording() {
        let sh = Shared::new();
        feed_n(&sh, 3, "Gal", 100);
        let j = snapshot_detailed_live_json_past_opts(&sh, false, false, false);
        assert!(j.contains("\"parsed\":3,\"dropped\":0"), "{j}");
        assert!(j.contains("\"sessions\":[{\"index\":0,\"label\":\"Session 1\""), "{j}");
        assert!(j.contains("\"recording\":true,\"viewing\":true}],\"session_view\":0,\"session_recording\":0"), "{j}");

        // Start new: old session archived, fresh recording counts.
        assert!(sh.start_new_session());
        assert_eq!(sh.archived_session_count(), 1);
        assert_eq!(sh.agg.lock().unwrap().parsed, 0);
        let j = snapshot_detailed_live_json_past_opts(&sh, false, false, false);
        assert!(j.contains("\"parsed\":0,\"dropped\":0"), "fresh detail: {j}");
        assert!(j.contains("\"index\":0,\"label\":\"Session 1\""), "{j}");
        assert!(j.contains("\"parsed\":3,\"players\":1,\"encounters\":1,\"damage\":300,\"recording\":false,\"viewing\":false"), "{j}");
        assert!(j.contains("\"index\":1,\"label\":\"Session 2\""), "{j}");
        assert!(j.contains("\"session_view\":1,\"session_recording\":1"), "{j}");

        // New lines record into the newest session only.
        feed_n(&sh, 1, "Gal", 50);
        assert_eq!(sh.agg.lock().unwrap().parsed, 1);

        // View the archived session: detail shows OLD data.
        assert!(sh.view_session(Some(0)));
        let j = snapshot_detailed_live_json_past_opts(&sh, false, false, false);
        assert!(j.contains("\"parsed\":3,\"dropped\":0"), "old detail: {j}");
        assert!(j.contains("\"recording\":false,\"viewing\":true"), "{j}");
        assert!(j.contains("\"session_view\":0,\"session_recording\":1"), "{j}");

        // Recording continues into the newest session while viewing
        // the old one, and the fingerprint does NOT move (static
        // viewed data must not resend every 500ms).
        let fp = sh.change_fingerprint();
        feed_n(&sh, 1, "Gal", 50);
        assert_eq!(sh.agg.lock().unwrap().parsed, 2, "recorded into newest");
        assert_eq!(fp, sh.change_fingerprint(), "archived view fingerprint stable");
        let j = snapshot_detailed_live_json_past_opts(&sh, false, false, false);
        assert!(j.contains("\"parsed\":3,\"dropped\":0"), "still old detail: {j}");
        assert!(j.contains("\"parsed\":2,\"players\":1"), "recording meta advanced: {j}");

        // Sessions-list index semantics: recording index = current.
        assert!(sh.view_session_list_index(Some(1)));
        let j = snapshot_detailed_live_json_past_opts(&sh, false, false, false);
        assert!(j.contains("\"parsed\":2,\"dropped\":0"), "recording detail: {j}");
        assert!(j.contains("\"session_view\":1,\"session_recording\":1"), "{j}");
        assert!(sh.view_session_list_index(Some(0)));
        assert!(sh.view_session(None));
        // Invalid indexes change nothing.
        assert!(!sh.view_session(Some(9)));
        assert!(!sh.view_session_list_index(Some(9)));
        let j = snapshot_detailed_live_json_past_opts(&sh, false, false, false);
        assert!(j.contains("\"session_view\":1"), "{j}");
    }

    #[test]
    fn reset_session_archives_not_deletes_lines_total_cumulative() {
        let sh = Shared::new();
        feed_n(&sh, 2, "Gal", 100);
        assert_eq!(sh.lines_total.load(Ordering::Relaxed), 2);
        sh.reset_session();
        assert_eq!(sh.archived_session_count(), 1, "old session kept");
        assert_eq!(sh.agg.lock().unwrap().parsed, 0);
        assert_eq!(sh.lines_total.load(Ordering::Relaxed), 2, "cumulative, not reset");
        assert_eq!(sh.lines_per_sec(), 0.0, "lines/sec window cleared");
        feed_n(&sh, 1, "Gal", 100);
        assert_eq!(sh.lines_total.load(Ordering::Relaxed), 3);
        // The pre-reset session is still fully viewable.
        assert!(sh.view_session(Some(0)));
        let j = snapshot_detailed_live_json_past_opts(&sh, false, false, false);
        assert!(j.contains("\"parsed\":2,\"dropped\":0"), "{j}");
        assert!(j.contains("\"live_lines_total\":3"), "{j}");
    }

    #[test]
    fn empty_start_creates_no_archived_session() {
        let sh = Shared::new();
        assert!(!sh.start_new_session());
        assert!(!sh.start_new_session());
        assert_eq!(sh.archived_session_count(), 0);
        let j = snapshot_detailed_live_json_past_opts(&sh, false, false, false);
        assert!(j.contains("\"session_view\":0,\"session_recording\":0"), "{j}");
        // Dropped-only content still counts as a session worth keeping.
        sh.feed("not a combat log line");
        assert!(sh.start_new_session());
        assert_eq!(sh.archived_session_count(), 1);
        // Starting again on the empty recording archives nothing more.
        assert!(!sh.start_new_session());
        assert_eq!(sh.archived_session_count(), 1);
        let j = snapshot_detailed_live_json_past_opts(&sh, false, false, false);
        assert!(j.contains("\"session_view\":1,\"session_recording\":1"), "{j}");
    }

    #[test]
    fn session_start_and_view_move_fingerprint_without_lines() {
        let sh = Shared::new();
        let fp = sh.change_fingerprint();
        assert!(sh.view_session(None), "re-selecting current is valid");
        assert_ne!(fp, sh.change_fingerprint(), "view forces next send");
        let fp = sh.change_fingerprint();
        assert!(!sh.start_new_session(), "empty start");
        assert_ne!(fp, sh.change_fingerprint(), "start forces next send");
    }
}
