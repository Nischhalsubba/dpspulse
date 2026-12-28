//! Native egui dashboard — entire NW Hub-style breakdown inside the exe.
//! No browser, no webview: Rust + egui painter, OpenUI light tokens, Inter.
//! OpenUI language: 16px-radius white cards on #FAFAFA, soft shadow, generous
//! spacing, indigo accent, streaming build-in (staggered fade/slide), animated
//! KPI numbers, custom-painter area/bar/donut/segmented charts with hover
//! tooltips, hover states on rows and buttons.
use eframe::egui;
use nw_core::{powerdb, Aggregator, Encounter, EncounterClass, PlayerStats};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

pub const BG: egui::Color32 = egui::Color32::from_rgb(250, 250, 250);
pub const SURFACE: egui::Color32 = egui::Color32::WHITE;
pub const BORDER: egui::Color32 = egui::Color32::from_rgb(229, 229, 229);
pub const INK: egui::Color32 = egui::Color32::from_rgb(23, 23, 23);
pub const MUTED: egui::Color32 = egui::Color32::from_rgb(115, 115, 115);
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(79, 70, 229); // indigo-600
pub const EMBER: egui::Color32 = egui::Color32::from_rgb(255, 110, 40);
pub const GOOD: egui::Color32 = egui::Color32::from_rgb(7, 148, 85);
pub const GOLD: egui::Color32 = egui::Color32::from_rgb(217, 119, 6);
pub const CA_BLUE: egui::Color32 = egui::Color32::from_rgb(2, 132, 199);
const HOVER_BG: egui::Color32 = egui::Color32::from_rgb(245, 245, 250);
const ZEBRA: egui::Color32 = egui::Color32::from_rgb(250, 250, 252);
/// OpenUI-ish categorical palette (indigo first).
pub const PALETTE: [egui::Color32; 10] = [
    egui::Color32::from_rgb(79, 70, 229),   // indigo
    egui::Color32::from_rgb(255, 110, 40),  // ember
    egui::Color32::from_rgb(13, 148, 136),  // teal
    egui::Color32::from_rgb(217, 119, 6),   // gold
    egui::Color32::from_rgb(2, 132, 199),   // blue (CA)
    egui::Color32::from_rgb(147, 51, 234),  // purple
    egui::Color32::from_rgb(219, 39, 119),  // pink
    egui::Color32::from_rgb(7, 148, 85),    // green
    egui::Color32::from_rgb(100, 116, 139), // slate
    egui::Color32::from_rgb(180, 83, 9),    // brown
];
pub fn palette(i: usize) -> egui::Color32 { PALETTE[i % PALETTE.len()] }

#[derive(Clone, Copy, PartialEq)]
pub enum Tab { Dashboard, Players, Compare, Rotation, Encounters, Diagnostics }
#[derive(Clone, Copy, PartialEq)]
pub enum SegmentMode { Encounter, Boss, Min1, Min5, Min15, Session }
impl SegmentMode {
    pub fn label(self) -> &'static str {
        match self { Self::Encounter=>"Encounter (5s gap)", Self::Boss=>"Boss pull",
            Self::Min1=>"Time 1m", Self::Min5=>"Time 5m", Self::Min15=>"Time 15m", Self::Session=>"Session" }
    }
    fn window(self) -> Option<f64> {
        match self { Self::Min1=>Some(60.0), Self::Min5=>Some(300.0), Self::Min15=>Some(900.0), _=>None }
    }
}

/// NW Hub Party Rotation SHOW categories (chip label -> activation category).
pub const SHOW_CATS: [(&str, &str); 9] = [
    ("At-Wills", "At-Will"), ("Encounters", "Encounter"), ("Dailies", "Daily"),
    ("Artifacts", "Artifact"), ("Mount", "Mount"), ("Belt", "Belt"),
    ("Procs / DoT ticks", "Proc"), ("Pets", "Pet"), ("Unknown", "Unknown"),
];

pub struct DashState {
    pub tab: Tab,
    pub segment: SegmentMode,
    pub selected_player: Option<String>,
    pub split_pets: bool,
    textures: HashMap<String, Option<egui::TextureHandle>>,
    pub compare: HashSet<String>,
    pub show_cats: HashSet<&'static str>,
    pub rot_zoom: f32,
    // streaming build-in + animated numbers
    anim_start: Instant,
    last_tab: Tab,
    had_data: bool,
    card_idx: usize,
    tweens: HashMap<String, f64>,
    last_frame: Instant,
    dt: f32,
    pub export_msg: Option<String>,
    pub sort_key: &'static str,
    pub sort_asc: bool,
    pub pets_included: bool,
}
impl Default for DashState {
    fn default() -> Self { Self { tab: Tab::Players, segment: SegmentMode::Encounter,
        selected_player: None, split_pets: false, textures: HashMap::new(),
        compare: HashSet::new(),
        show_cats: SHOW_CATS.iter().map(|(_, c)| *c).collect(),
        rot_zoom: 1.0, anim_start: Instant::now(), last_tab: Tab::Players,
        had_data: false, card_idx: 0, tweens: HashMap::new(),
        last_frame: Instant::now(), dt: 0.016, export_msg: None,
        sort_key: "Damage", sort_asc: false, pets_included: true } }
}

/// Owned snapshot cloned from the aggregator (lock held only for the clone).
pub struct Snap {
    pub players: Vec<PlayerStats>,
    pub encounters: Vec<Encounter>,
    pub parsed: u64, pub dropped: u64,
    pub types: Vec<(String, u64)>, pub flags: Vec<(String, u64)>,
    pub dropped_samples: Vec<String>,
    pub pets: Vec<((String, String), nw_core::PetStats)>,
    pub first_t: f64, pub last_t: f64,
}
impl Snap {
    pub fn from_agg(agg: &Aggregator) -> Self {
        let mut players: Vec<PlayerStats> = agg.sorted_players().into_iter().cloned().collect();
        players.retain(|p| p.damage > 0.0 || p.healing > 0.0);
        let mut types: Vec<_> = agg.types.iter().map(|(k, v)| (k.clone(), *v)).collect();
        types.sort_by(|a, b| b.1.cmp(&a.1));
        let mut flags: Vec<_> = agg.flags.iter().map(|(k, v)| (k.clone(), *v)).collect();
        flags.sort_by(|a, b| b.1.cmp(&a.1));
        let mut pets: Vec<_> = agg.pets.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        pets.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
        Self { players, encounters: agg.encounters(), parsed: agg.parsed, dropped: agg.dropped,
            types, flags, dropped_samples: agg.dropped_samples.clone(), pets,
            first_t: agg.first_t, last_t: agg.last_t }
    }
    pub fn party_damage(&self) -> f64 { self.players.iter().map(|p| p.damage).sum() }
    pub fn combat_time(&self) -> f64 {
        let enc: f64 = self.encounters.iter().map(|e| e.duration()).sum();
        if enc > 0.0 { return enc; }
        // Dummy-only / no closed encounter yet: fall back to active span so
        // Combat DPS is never 0 while damage exists (screenshot bug).
        let span = self.players.iter().map(|p| (p.last_t - p.first_t).max(0.0)).fold(0.0, f64::max);
        if span > 0.0 { span } else { (self.last_t - self.first_t).max(0.0) }
    }
    pub fn combat_dps(&self, damage: f64) -> f64 {
        let t = self.combat_time();
        if t > 0.0 { damage / t } else { 0.0 }
    }
}

pub fn fmt_short(v: f64) -> String {
    let a = v.abs();
    if a >= 1e9 { format!("{:.1}B", v / 1e9) }
    else if a >= 1e6 { format!("{:.1}M", v / 1e6) }
    else if a >= 1e3 { format!("{:.1}K", v / 1e3) }
    else { format!("{:.0}", v) }
}
pub fn fmt_full(v: f64) -> String {
    let s = format!("{:.0}", v.abs()); let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 { o.push(','); }
        o.push(c);
    }
    if v < 0.0 { format!("-{o}") } else { o }
}
pub fn fmt_dur(s: f64) -> String {
    let s = s.max(0.0) as u64;
    if s >= 7200 { format!("{}h {}m", s / 3600, (s % 3600) / 60) }
    else if s >= 60 { format!("{}m {}s", s / 60, s % 60) }
    else { format!("{s}s") }
}
fn norm(s: &str) -> String { s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect() }
pub fn class_of(p: &PlayerStats) -> &'static str {
    let powers: Vec<(String, f64)> = p.power_stats.iter().map(|(n, s)| (n.clone(), s.damage)).collect();
    powerdb::class_for_powers(&powers)
}

// ---------- animation primitives (pure, tested) ----------
pub fn ease_out_cubic(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); 1.0 - (1.0 - t).powi(3) }
/// Streaming build-in: card `idx` starts 70ms after the previous, 420ms ease.
pub fn stagger_progress(elapsed_s: f32, idx: usize) -> f32 {
    ease_out_cubic((elapsed_s - idx as f32 * 0.07) / 0.42)
}
/// Exponential KPI number tween toward target (frame-rate independent).
pub fn tween_step(cur: f64, target: f64, dt: f32) -> f64 {
    if (target - cur).abs() <= target.abs().max(1.0) * 0.0005 { return target; }
    cur + (target - cur) * (1.0 - (-dt.max(0.0) * 7.0).exp() as f64)
}
pub fn share_fractions(values: &[f64]) -> Vec<f64> {
    let total: f64 = values.iter().map(|v| v.max(0.0)).sum();
    if total <= 0.0 { return vec![0.0; values.len()]; }
    values.iter().map(|v| v.max(0.0) / total).collect()
}

// ---------- derived NW Hub data (pure, tested) ----------
/// Category totals for one player, damage-desc.
pub fn category_totals(p: &PlayerStats) -> Vec<(&'static str, f64)> {
    let mut m: HashMap<&'static str, f64> = HashMap::new();
    for (name, s) in &p.power_stats { *m.entry(powerdb::category(name, s.pet())).or_default() += s.damage; }
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    v
}
pub fn party_category_totals(snap: &Snap) -> Vec<(&'static str, f64)> {
    let mut m: HashMap<&'static str, f64> = HashMap::new();
    for p in &snap.players { for (c, d) in category_totals(p) { *m.entry(c).or_default() += d; } }
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    v
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimingRow {
    pub power: String, pub category: &'static str, pub casts: usize,
    pub avg_interval_s: f64, pub avg_mult: f64, pub best_mult: f64,
    pub damage: f64, pub potential: f64, pub missed: f64,
}
/// Timing (NW Hub): per-power cast cadence + multiplier efficiency.
/// Potential = base damage re-priced at that power's best observed multiplier
/// (our honest stand-in for NW Hub's debuff-window best; no window data in log).
pub fn timing_rows(p: &PlayerStats) -> Vec<TimingRow> {
    let mut by: HashMap<&str, Vec<&nw_core::Activation>> = HashMap::new();
    for a in &p.activations { by.entry(a.power.as_str()).or_default().push(a); }
    let mut rows: Vec<TimingRow> = by.into_iter().map(|(power, mut acts)| {
        acts.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap());
        let casts = acts.len();
        let avg_interval_s = if casts > 1 {
            (acts[casts - 1].t - acts[0].t) / (casts - 1) as f64
        } else { 0.0 };
        let (mut dmg, mut base, mut best) = (0.0, 0.0, 0.0f64);
        for a in &acts {
            dmg += a.damage; base += a.base;
            if a.base > 0.0 { best = best.max(a.damage / a.base); }
        }
        let avg_mult = if base > 0.0 { dmg / base } else { 0.0 };
        let potential = if best > 0.0 { base * best } else { dmg };
        TimingRow { power: power.to_string(), category: acts[0].category, casts,
            avg_interval_s, avg_mult, best_mult: best, damage: dmg,
            potential, missed: (potential - dmg).max(0.0) }
    }).collect();
    rows.sort_by(|a, b| b.missed.partial_cmp(&a.missed).unwrap());
    rows
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Positioning {
    pub ca_hits: u64, pub hits: u64, pub ca_damage_share: f64,
    pub ca_crit_rate: f64, pub non_ca_crit_rate: f64,
    pub by_category: Vec<(&'static str, f64)>, // category -> CA% of casts
}
/// Positioning (NW Hub): Combat Advantage uptime/quality from activations,
/// falling back to hit counters when no categorized activations exist.
pub fn positioning(p: &PlayerStats) -> Positioning {
    let mut out = Positioning { hits: p.hits, ca_hits: p.flanks, ..Default::default() };
    if p.activations.is_empty() { return out; }
    let (mut ca_d, mut tot_d) = (0.0, 0.0);
    let (mut ca_n, mut ca_crit, mut n_n, mut n_crit) = (0u64, 0u64, 0u64, 0u64);
    let mut cat: HashMap<&'static str, (u64, u64)> = HashMap::new();
    for a in &p.activations {
        tot_d += a.damage;
        let e = cat.entry(a.category).or_default(); e.1 += 1;
        if a.flank { ca_d += a.damage; ca_n += 1; e.0 += 1; if a.crit { ca_crit += 1; } }
        else { n_n += 1; if a.crit { n_crit += 1; } }
    }
    out.ca_damage_share = if tot_d > 0.0 { ca_d / tot_d } else { 0.0 };
    out.ca_crit_rate = if ca_n > 0 { ca_crit as f64 / ca_n as f64 } else { 0.0 };
    out.non_ca_crit_rate = if n_n > 0 { n_crit as f64 / n_n as f64 } else { 0.0 };
    out.by_category = cat.into_iter()
        .map(|(c, (ca, n))| (c, if n > 0 { ca as f64 / n as f64 } else { 0.0 })).collect();
    out.by_category.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    out
}

/// Party sort (NW Hub sortable columns), pure + tested.
pub fn sort_players(players: &mut [PlayerStats], snap: &Snap, key: &str, asc: bool) {
    let val = |p: &PlayerStats| -> f64 {
        let span = (p.last_t - p.first_t).max(1.0);
        match key {
            "DPS" => p.damage / span,
            "Combat DPS" => snap.combat_dps(p.damage),
            "Hits" => p.hits as f64,
            "Crit" => p.crit_rate(),
            "CA" => p.ca_rate(),
            "Deaths" => p.deaths as f64,
            "Duration" => p.last_t - p.first_t,
            _ => p.damage,
        }
    };
    players.sort_by(|a, b| {
        let ord = val(a).partial_cmp(&val(b)).unwrap_or(std::cmp::Ordering::Equal);
        if asc { ord } else { ord.reverse() }
    });
}
pub fn rotation_visible(category: &str, show: &HashSet<&'static str>) -> bool {
    show.contains(category)
}

// ---------- exports (pure builders, tested) ----------
pub fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}
pub fn json_escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c { '"' => o.push_str("\\\""), '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"), '\r' => o.push_str("\\r"), '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c) }
    }
    o
}
fn player_csv_row(snap: &Snap, p: &PlayerStats) -> String {
    let span = (p.last_t - p.first_t).max(1.0);
    format!("{},{},{},{:.0},{:.0},{:.0},{},{:.1},{:.1},{},{:.0},{:.2}",
        csv_escape(&p.name), csv_escape(&p.handle), class_of(p), p.damage,
        p.damage / span, snap.combat_dps(p.damage), p.hits,
        p.crit_rate() * 100.0, p.ca_rate() * 100.0, p.deaths, span, p.avg_mult())
}
pub const PLAYERS_CSV_HEADER: &str =
    "Player,Handle,Class,Damage,DPS,CombatDPS,Hits,Crit%,CA%,Deaths,DurationSec,AvgMult";
pub fn players_csv(snap: &Snap) -> String {
    let mut s = String::from(PLAYERS_CSV_HEADER); s.push('\n');
    for p in &snap.players { s.push_str(&player_csv_row(snap, p)); s.push('\n'); }
    s
}
pub fn compare_csv(snap: &Snap, selected: &HashSet<String>) -> String {
    let chosen: Vec<&PlayerStats> = snap.players.iter().filter(|p| selected.contains(&p.name)).collect();
    let mut s = String::from(PLAYERS_CSV_HEADER); s.push('\n');
    for p in &chosen { s.push_str(&player_csv_row(snap, p)); s.push('\n'); }
    s.push_str("\nCategory");
    for p in &chosen { s.push(','); s.push_str(&csv_escape(&p.name)); }
    s.push('\n');
    let mut cats: Vec<&'static str> = Vec::new();
    for p in &chosen { for (c, _) in category_totals(p) { if !cats.contains(&c) { cats.push(c); } } }
    for c in cats {
        s.push_str(c);
        for p in &chosen {
            let v = category_totals(p).iter().find(|(k, _)| *k == c).map(|(_, v)| *v).unwrap_or(0.0);
            s.push_str(&format!(",{v:.0}"));
        }
        s.push('\n');
    }
    s
}
pub fn player_powers_csv(p: &PlayerStats) -> String {
    let mut s = String::from("Power,Category,Hits,Damage,Share%,Avg,Max,Crit%,CA%,Base,Mult\n");
    let mut powers: Vec<_> = p.power_stats.iter().collect();
    powers.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
    for (name, st) in powers {
        s.push_str(&format!("{},{},{},{:.0},{:.1},{:.0},{:.0},{:.1},{:.1},{:.0},{:.2}\n",
            csv_escape(name), powerdb::category(name, st.pet()), st.hits, st.damage,
            if p.damage > 0.0 { st.damage / p.damage * 100.0 } else { 0.0 },
            if st.hits > 0 { st.damage / st.hits as f64 } else { 0.0 }, st.max,
            if st.hits > 0 { st.crits as f64 / st.hits as f64 * 100.0 } else { 0.0 },
            if st.hits > 0 { st.flanks as f64 / st.hits as f64 * 100.0 } else { 0.0 },
            st.base, if st.base > 0.0 { st.damage / st.base } else { 0.0 }));
    }
    s
}
pub fn diagnostics_json(snap: &Snap) -> String {
    let mut s = String::from("{\n");
    s.push_str(&format!("  \"parsed\": {}, \"dropped\": {}, \"players\": {}, \"encounters\": {},\n",
        snap.parsed, snap.dropped, snap.players.len(), snap.encounters.len()));
    s.push_str(&format!("  \"partyDamage\": {:.0}, \"combatTimeSec\": {:.1},\n",
        snap.party_damage(), snap.combat_time()));
    let pairs = |v: &[(String, u64)]| v.iter()
        .map(|(k, n)| format!("\"{}\": {}", json_escape(k), n)).collect::<Vec<_>>().join(", ");
    s.push_str(&format!("  \"recordTypes\": {{{}}},\n  \"flags\": {{{}}},\n", pairs(&snap.types), pairs(&snap.flags)));
    s.push_str("  \"playerRows\": [");
    s.push_str(&snap.players.iter().map(|p| format!(
        "{{\"name\": \"{}\", \"class\": \"{}\", \"damage\": {:.0}, \"combatDps\": {:.0}, \"hits\": {}, \"critPct\": {:.1}, \"caPct\": {:.1}, \"deaths\": {}}}",
        json_escape(&p.name), class_of(p), p.damage, snap.combat_dps(p.damage),
        p.hits, p.crit_rate() * 100.0, p.ca_rate() * 100.0, p.deaths))
        .collect::<Vec<_>>().join(", "));
    s.push_str("],\n  \"droppedSamples\": [");
    s.push_str(&snap.dropped_samples.iter()
        .map(|d| format!("\"{}\"", json_escape(d))).collect::<Vec<_>>().join(", "));
    s.push_str("]\n}\n");
    s
}
/// Save via native dialog; honest status either way (never silent).
fn do_export(st: &mut DashState, file_name: &str, contents: &str) {
    match rfd::FileDialog::new().set_file_name(file_name).save_file() {
        Some(path) => match std::fs::write(&path, contents) {
            Ok(()) => st.export_msg = Some(format!("Exported {}", path.display())),
            Err(e) => st.export_msg = Some(format!("Export failed ({e}): {}", path.display())),
        },
        None => st.export_msg = Some("Export cancelled".into()),
    }
}

// ---------- icons ----------
fn decode_png(bytes: &[u8]) -> Option<egui::ColorImage> {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => buf[..w * h * 4].to_vec(),
        png::ColorType::Rgb => buf[..w * h * 3].chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        _ => return None,
    };
    Some(egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba))
}

impl DashState {
    fn icon_texture(&mut self, ui: &egui::Ui, key: &str) -> Option<egui::TextureId> {
        if !self.textures.contains_key(key) {
            let tex = crate::icons::icon_png(key)
                .and_then(decode_png)
                .map(|img| ui.ctx().load_texture(key.to_string(), img, egui::TextureOptions::LINEAR));
            self.textures.insert(key.to_string(), tex);
        }
        self.textures.get(key).and_then(|t| t.as_ref()).map(|t| t.id())
    }
    fn icon(&mut self, ui: &mut egui::Ui, key: &str, size: f32) {
        let _ = self.icon_texture(ui, key);
        match self.textures.get(key).and_then(|t| t.as_ref()) {
            Some(t) => { ui.add(egui::Image::new((t.id(), egui::vec2(size, size))).corner_radius(6)); }
            None => {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
                ui.painter().rect_filled(rect, 6.0, egui::Color32::from_rgb(238, 242, 255));
            }
        }
    }
    fn power_icon(&mut self, ui: &mut egui::Ui, power: &str) {
        let key = format!("powers-{}", norm(power));
        self.icon(ui, &key, 28.0);
    }
    fn class_icon(&mut self, ui: &mut egui::Ui, class: &str) {
        let key = format!("classes-{}", norm(class));
        self.icon(ui, &key, 28.0);
    }

    /// Streaming build-in progress for the next card (staggered).
    fn card_progress(&mut self) -> f32 {
        let idx = self.card_idx; self.card_idx += 1;
        stagger_progress(self.anim_start.elapsed().as_secs_f32(), idx)
    }
    fn progress(&self) -> f32 {
        ease_out_cubic(self.anim_start.elapsed().as_secs_f32() / 0.6)
    }
    /// Animated KPI number: tweens toward target, repaints while moving.
    fn tween(&mut self, ui: &egui::Ui, key: &str, target: f64) -> f64 {
        let cur = *self.tweens.entry(key.to_string()).or_insert(0.0);
        let next = tween_step(cur, target, self.dt);
        if next != target { ui.ctx().request_repaint(); }
        self.tweens.insert(key.to_string(), next);
        next
    }
    fn kpi(&mut self, ui: &mut egui::Ui, key: &str, label: &str, target: f64,
           fmt: impl Fn(f64) -> String, hint: &str) {
        let shown = self.tween(ui, key, target);
        card_frame(ui, self.card_progress(), |ui| {
            caption(ui, label);
            ui.add_space(4.0);
            ui.label(egui::RichText::new(fmt(shown)).size(28.0).strong().color(INK));
            ui.add_space(2.0);
            muted(ui, hint.to_string());
        });
    }
}


/// OpenUI card frame: white, radius 16, soft shadow, fade/slide by progress.
fn card_frame(ui: &mut egui::Ui, p: f32, add: impl FnOnce(&mut egui::Ui)) {
    if p < 1.0 { ui.ctx().request_repaint(); ui.add_space((1.0 - p) * 12.0); }
    ui.scope(|ui| {
        ui.set_opacity(p.max(0.02));
        egui::Frame::new().fill(SURFACE).corner_radius(16)
            .stroke(egui::Stroke::new(1.0_f32, BORDER))
            .shadow(egui::Shadow { offset: [0, 2], blur: 12, spread: 0,
                color: egui::Color32::from_rgba_unmultiplied(16, 24, 40, 14) })
            .inner_margin(egui::Margin::same(24)).show(ui, add);
    });
}

// Inter type scale (OpenUI): caption 11 / small 12 / body 14 / heading 16 / KPI 28.
fn heading(ui: &mut egui::Ui, t: &str) { ui.label(egui::RichText::new(t).size(16.0).strong().color(INK)); }
fn caption(ui: &mut egui::Ui, t: &str) {
    ui.label(egui::RichText::new(t.to_uppercase()).size(11.0).strong().color(MUTED));
}
fn muted(ui: &mut egui::Ui, t: String) { ui.label(egui::RichText::new(t).size(12.0).color(MUTED)); }
/// No-wrap label: table headers/numbers must NEVER wrap letter-by-letter
/// (screenshot bug: vertical stacks in right-to-left layout got ~0 width).
fn nowrap(ui: &mut egui::Ui, t: impl Into<String>, size: f32, color: egui::Color32, strong: bool) {
    let mut rt = egui::RichText::new(t.into()).size(size).color(color);
    if strong { rt = rt.strong(); }
    ui.add(egui::Label::new(rt).wrap_mode(egui::TextWrapMode::Extend));
}
fn trunc_label(ui: &mut egui::Ui, t: impl Into<String>, size: f32, color: egui::Color32, strong: bool) {
    let mut rt = egui::RichText::new(t.into()).size(size).color(color);
    if strong { rt = rt.strong(); }
    ui.add(egui::Label::new(rt).truncate());
}
/// Fixed table columns (label, width) right-aligned from rect right edge.
/// Pure + tested: columns never overlap, total fits or caller hides extras.
pub fn fixed_columns(right: f32, cols: &[(&str, f32)]) -> Vec<(String, f32, f32)> {
    let mut x = right;
    let mut out = Vec::new();
    for (label, w) in cols.iter().rev() {
        x -= w;
        out.push((label.to_string(), x, x + w));
    }
    out.reverse();
    out
}
/// Which optional Party columns fit at this card width (name keeps >=230px).
pub fn party_columns(width: f32) -> Vec<(&'static str, f32)> {
    let mut cols = vec![("Damage", 104.0), ("DPS", 92.0), ("Combat DPS", 118.0)];
    if width >= 840.0 { cols.push(("Hits", 92.0)); }
    if width >= 1020.0 { cols.push(("Crit", 92.0)); cols.push(("CA", 84.0)); }
    if width >= 1120.0 { cols.push(("Deaths", 84.0)); }
    cols.push(("Duration", 84.0));
    cols
}
fn bar(ui: &mut egui::Ui, frac: f64, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().max(40.0), 6.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 3.0, egui::Color32::from_rgb(238, 238, 238));
    let mut f = rect; f.set_width(rect.width() * frac.clamp(0.0, 1.0) as f32);
    p.rect_filled(f, 3.0, color);
}
/// Pill chip button with hover state; returns clicked.
fn chip(ui: &mut egui::Ui, label: &str, selected: bool) -> bool {
    let btn = egui::Button::new(egui::RichText::new(label).size(12.0).strong()
        .color(if selected { egui::Color32::WHITE } else { INK }))
        .fill(if selected { INK } else { SURFACE }).corner_radius(255)
        .stroke(egui::Stroke::new(1.0_f32, if selected { INK } else { BORDER }))
        .min_size(egui::vec2(0.0, 32.0));
    ui.add(btn).clicked()
}
fn ghost_button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(egui::Button::new(egui::RichText::new(label).size(12.0).strong().color(INK))
        .fill(SURFACE).corner_radius(255)
        .stroke(egui::Stroke::new(1.0_f32, BORDER))
        .min_size(egui::vec2(0.0, 32.0))).clicked()
}

// ---------- custom-painter charts (hover tooltips) ----------
struct ChartItem { label: String, value: f64, color: egui::Color32 }

/// Indigo area chart over 5s buckets, gridlines, hover crosshair + tooltip.
fn area_chart(ui: &mut egui::Ui, series: &[(String, Vec<f64>, egui::Color32)], height: f32, progress: f32) {
    let n = series.iter().map(|(_, v, _)| v.len()).max().unwrap_or(0);
    if n == 0 { muted(ui, "No timeline yet".into()); return; }
    let max = series.iter().flat_map(|(_, v, _)| v.iter()).cloned().fold(1.0, f64::max);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 12.0, egui::Color32::from_rgb(248, 248, 252));
    let plot = rect.shrink2(egui::vec2(10.0, 18.0));
    for i in 0..=3 {
        let y = plot.bottom() - plot.height() * i as f32 / 3.0;
        painter.line_segment([egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)],
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(234, 234, 240)));
        painter.text(egui::pos2(plot.left(), y - 2.0), egui::Align2::LEFT_BOTTOM,
            fmt_short(max * i as f64 / 3.0), egui::FontId::proportional(10.0), MUTED);
    }
    let x_at = |i: usize| plot.left() + plot.width() * i as f32 / (n.max(2) - 1) as f32;
    let y_at = |v: f64| plot.bottom() - plot.height() * (v / max) as f32 * progress;
    for (si, (_, values, color)) in series.iter().enumerate() {
        let pts: Vec<egui::Pos2> = values.iter().enumerate()
            .map(|(i, v)| egui::pos2(x_at(i), y_at(*v))).collect();
        if si == 0 && series.len() == 1 {
            // layered translucent fill under the indigo line (gradient feel)
            for w in pts.windows(2) {
                for (alpha, frac) in [(28u8, 1.0f32), (20, 0.66), (14, 0.33)] {
                    let top = w[0].y.min(w[1].y);
                    let fill = egui::Rect::from_min_max(
                        egui::pos2(w[0].x, plot.bottom() - (plot.bottom() - top) * frac),
                        egui::pos2(w[1].x.max(w[0].x + 1.0), plot.bottom()));
                    painter.rect_filled(fill, 0.0,
                        egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha));
                }
            }
        }
        for w in pts.windows(2) {
            painter.line_segment([w[0], w[1]], egui::Stroke::new(2.0_f32, *color));
        }
        if let Some(last) = pts.last() { painter.circle_filled(*last, 3.0, *color); }
    }
    if let Some(pos) = resp.hover_pos() {
        if plot.contains(pos) {
            let i = (((pos.x - plot.left()) / plot.width()) * (n.max(2) - 1) as f32)
                .round().clamp(0.0, (n - 1) as f32) as usize;
            painter.line_segment([egui::pos2(x_at(i), plot.top()), egui::pos2(x_at(i), plot.bottom())],
                egui::Stroke::new(1.0_f32, MUTED));
            for (_, values, color) in series {
                if let Some(v) = values.get(i) { painter.circle_filled(egui::pos2(x_at(i), y_at(*v)), 4.0, *color); }
            }
            let lines: Vec<String> = series.iter()
                .map(|(label, values, _)| format!("{label}: {} DPS", fmt_short(values.get(i).cloned().unwrap_or(0.0))))
                .collect();
            resp.clone().on_hover_ui_at_pointer(|ui| {
                ui.label(egui::RichText::new(format!("t +{}", fmt_dur(i as f64 * 5.0))).size(11.0).color(MUTED));
                for l in &lines { ui.label(egui::RichText::new(l).size(12.0).strong()); }
            });
        }
    }
}

/// Vertical bar chart, animated grow, hover tooltip per bar.
fn bar_chart(ui: &mut egui::Ui, items: &[ChartItem], height: f32, progress: f32) {
    if items.is_empty() { muted(ui, "No data yet".into()); return; }
    let max = items.iter().map(|i| i.value).fold(1.0, f64::max);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let plot = rect.shrink2(egui::vec2(6.0, 20.0));
    let slot = plot.width() / items.len() as f32;
    let bw = (slot * 0.62).min(56.0);
    let hover = resp.hover_pos();
    let mut hovered: Option<usize> = None;
    for (i, item) in items.iter().enumerate() {
        let cx = plot.left() + slot * (i as f32 + 0.5);
        let h = plot.height() * (item.value / max) as f32 * progress;
        let bar_rect = egui::Rect::from_min_max(
            egui::pos2(cx - bw / 2.0, plot.bottom() - h), egui::pos2(cx + bw / 2.0, plot.bottom()));
        let is_hover = hover.map(|p| bar_rect.expand(4.0).contains(p)).unwrap_or(false);
        if is_hover { hovered = Some(i); }
        painter.rect_filled(bar_rect, egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 },
            if is_hover { item.color } else { item.color.gamma_multiply(0.88) });
        painter.text(egui::pos2(cx, bar_rect.top() - 4.0), egui::Align2::CENTER_BOTTOM,
            fmt_short(item.value), egui::FontId::proportional(10.0), MUTED);
        let label: String = item.label.chars().take(12).collect();
        painter.text(egui::pos2(cx, plot.bottom() + 4.0), egui::Align2::CENTER_TOP,
            label, egui::FontId::proportional(10.0), MUTED);
    }
    if let Some(i) = hovered {
        let item = &items[i];
        let total: f64 = items.iter().map(|x| x.value).sum();
        resp.clone().on_hover_ui_at_pointer(|ui| {
            ui.label(egui::RichText::new(&item.label).size(12.0).strong());
            ui.label(format!("{} · {:.1}%", fmt_full(item.value),
                if total > 0.0 { item.value / total * 100.0 } else { 0.0 }));
        });
    }
}

/// Donut chart with center total, hover slice tooltip + legend.
fn donut_chart(ui: &mut egui::Ui, items: &[ChartItem], size: f32, progress: f32) {
    if items.is_empty() { muted(ui, "No data yet".into()); return; }
    let total: f64 = items.iter().map(|i| i.value.max(0.0)).sum();
    ui.horizontal(|ui| {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        let center = rect.center();
        let radius = size / 2.0 - 14.0;
        let hover_angle = resp.hover_pos().and_then(|p| {
            let d = p - center;
            if d.length() > radius - 16.0 && d.length() < radius + 16.0 {
                Some((d.y.atan2(d.x) + std::f32::consts::FRAC_PI_2).rem_euclid(std::f32::consts::TAU))
            } else { None }
        });
        let mut start = 0.0f32;
        let mut hovered: Option<usize> = None;
        for (i, item) in items.iter().enumerate() {
            let frac = if total > 0.0 { (item.value.max(0.0) / total) as f32 } else { 0.0 };
            let sweep = frac * std::f32::consts::TAU * progress;
            if let Some(a) = hover_angle {
                if a >= start && a < start + frac * std::f32::consts::TAU { hovered = Some(i); }
            }
            let steps = ((sweep / 0.08).ceil() as usize).max(2);
            let pts: Vec<egui::Pos2> = (0..=steps).map(|s| {
                let a = start + sweep * s as f32 / steps as f32 - std::f32::consts::FRAC_PI_2;
                center + egui::vec2(a.cos(), a.sin()) * radius
            }).collect();
            let width: f32 = if hovered == Some(i) { 24.0 } else { 18.0 };
            for w in pts.windows(2) {
                painter.line_segment([w[0], w[1]], egui::Stroke::new(width, item.color));
            }
            start += frac * std::f32::consts::TAU;
        }
        painter.text(center - egui::vec2(0.0, 8.0), egui::Align2::CENTER_CENTER,
            fmt_short(total), egui::FontId::proportional(16.0), INK);
        painter.text(center + egui::vec2(0.0, 10.0), egui::Align2::CENTER_CENTER,
            "total", egui::FontId::proportional(10.0), MUTED);
        if let Some(i) = hovered {
            let item = &items[i];
            resp.clone().on_hover_ui_at_pointer(|ui| {
                ui.label(egui::RichText::new(&item.label).size(12.0).strong());
                ui.label(format!("{} · {:.1}%", fmt_full(item.value),
                    if total > 0.0 { item.value / total * 100.0 } else { 0.0 }));
            });
        }
        ui.vertical(|ui| {
            for item in items {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 3.0, item.color);
                    ui.label(egui::RichText::new(&item.label).size(12.0));
                    muted(ui, format!("{:.1}%", if total > 0.0 { item.value / total * 100.0 } else { 0.0 }));
                });
            }
        });
    });
}

/// Segmented share bar (OpenUI SegmentedBar): one bar, proportional segments.
fn segmented_bar(ui: &mut egui::Ui, items: &[ChartItem], progress: f32) {
    if items.is_empty() { muted(ui, "No data yet".into()); return; }
    let total: f64 = items.iter().map(|i| i.value.max(0.0)).sum();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 11.0, egui::Color32::from_rgb(238, 238, 238));
    let hover = resp.hover_pos();
    let mut x = rect.left();
    let mut hovered: Option<usize> = None;
    let fractions = share_fractions(&items.iter().map(|i| i.value).collect::<Vec<_>>());
    for (i, item) in items.iter().enumerate() {
        let frac = fractions[i] as f32;
        let w = rect.width() * frac * progress;
        if w > 0.5 {
            let seg = egui::Rect::from_min_max(egui::pos2(x, rect.top()), egui::pos2(x + w, rect.bottom()));
            if hover.map(|p| seg.contains(p)).unwrap_or(false) { hovered = Some(i); }
            painter.rect_filled(seg.shrink2(egui::vec2(1.0, 0.0)), 6.0, item.color);
        }
        x += rect.width() * frac;
    }
    if let Some(i) = hovered {
        let item = &items[i];
        resp.clone().on_hover_ui_at_pointer(|ui| {
            ui.label(egui::RichText::new(&item.label).size(12.0).strong());
            ui.label(format!("{} · {:.1}%", fmt_full(item.value),
                if total > 0.0 { item.value / total * 100.0 } else { 0.0 }));
        });
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        for item in items {
            let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
            ui.painter().rect_filled(r, 3.0, item.color);
            ui.label(egui::RichText::new(format!("{} {:.1}%", item.label,
                if total > 0.0 { item.value / total * 100.0 } else { 0.0 })).size(11.0).color(MUTED));
            ui.add_space(8.0);
        }
    });
}

/// Segment list: (label, start, end, damage, boss, idle_gap_before)
pub fn segments(snap: &Snap, mode: SegmentMode) -> Vec<(String, f64, f64, f64, bool, f64)> {
    let encs = &snap.encounters;
    if encs.is_empty() { return Vec::new(); }
    match mode {
        SegmentMode::Encounter | SegmentMode::Boss => {
            let mut out = Vec::new(); let mut prev_end: Option<f64> = None;
            for (i, e) in encs.iter().enumerate() {
                let boss = e.class == EncounterClass::Boss;
                if mode == SegmentMode::Boss && !boss { prev_end = Some(e.end); continue; }
                let gap = prev_end.map(|p| (e.start - p).max(0.0)).unwrap_or(0.0);
                let name = if e.extra > 0 { format!("#{} {} +{}", i + 1, e.top_target, e.extra) }
                           else { format!("#{} {}", i + 1, e.top_target) };
                out.push((name, e.start, e.end, e.damage, boss, gap));
                prev_end = Some(e.end);
            }
            out
        }
        SegmentMode::Session => vec![("Session".into(), encs[0].start,
            encs.last().unwrap().end, encs.iter().map(|e| e.damage).sum(),
            encs.iter().any(|e| e.class == EncounterClass::Boss), 0.0)],
        _ => {
            let w = mode.window().unwrap();
            let t0 = encs[0].start;
            let mut buckets: std::collections::BTreeMap<i64, (f64, f64, f64, bool)> = Default::default();
            for e in encs {
                let k = ((e.start - t0) / w).floor() as i64;
                let b = buckets.entry(k).or_insert((e.start, e.end, 0.0, false));
                b.0 = b.0.min(e.start); b.1 = b.1.max(e.end); b.2 += e.damage;
                b.3 |= e.class == EncounterClass::Boss;
            }
            let mut out = Vec::new(); let mut prev: Option<f64> = None;
            for (k, (s, e, d, boss)) in buckets {
                out.push((format!("{} window {}", mode.label(), k + 1), s, e, d, boss,
                    prev.map(|p| (s - p).max(0.0)).unwrap_or(0.0)));
                prev = Some(e);
            }
            out
        }
    }
}

pub fn tab_bar(ui: &mut egui::Ui, st: &mut DashState, snap: Option<&Snap>) {
    let (np, ne) = snap.map(|s| (s.players.len(), s.encounters.len())).unwrap_or((0, 0));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        for (tab, label) in [(Tab::Players, format!("Players ({np})")),
                             (Tab::Compare, "Compare".to_string()),
                             (Tab::Rotation, "Party Rotation".to_string()),
                             (Tab::Encounters, format!("Encounters ({ne})")),
                             (Tab::Diagnostics, "Diagnostics".to_string()),
                             (Tab::Dashboard, "Dashboard".to_string())] {
            let sel = st.tab == tab;
            let btn = egui::Button::new(egui::RichText::new(label).size(14.0).strong()
                .color(if sel { egui::Color32::WHITE } else { INK }))
                .fill(if sel { INK } else { SURFACE }).corner_radius(255)
                .stroke(egui::Stroke::new(1.0_f32, BORDER))
                .min_size(egui::vec2(0.0, 38.0));
            if ui.add(btn).clicked() { st.tab = tab; if tab != Tab::Players { st.selected_player = None; } }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(snap) = snap {
                if ghost_button(ui, "Export JSON") {
                    let c = diagnostics_json(snap);
                    do_export(st, "dpspulse-diagnostics.json", &c);
                }
                if ghost_button(ui, "Export CSV") {
                    let c = players_csv(snap);
                    do_export(st, "dpspulse-players.csv", &c);
                }
                if ghost_button(ui, "Copy CSV") {
                    ui.ctx().copy_text(players_csv(snap));
                    st.export_msg = Some("Players CSV copied to clipboard".into());
                }
            }
        });
    });
}

pub fn show(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap, live_status: &str) {
    // frame timing for tweens; restart build-in on tab switch / first data
    let now = Instant::now();
    st.dt = now.duration_since(st.last_frame).as_secs_f32().clamp(0.001, 0.1);
    st.last_frame = now;
    let has_data = !snap.players.is_empty();
    if st.tab != st.last_tab || (has_data && !st.had_data) {
        st.anim_start = now;
        st.last_tab = st.tab;
    }
    st.had_data = has_data;
    st.card_idx = 0;
    ui.spacing_mut().item_spacing = egui::vec2(12.0, 8.0);
    if let Some(msg) = st.export_msg.clone() {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(msg).size(12.0).color(GOOD).strong());
            if ui.small_button("✕").clicked() { st.export_msg = None; }
        });
        ui.add_space(6.0);
    }
    match st.tab {
        Tab::Dashboard => dashboard(ui, st, snap, live_status),
        Tab::Players => {
            if let Some(name) = st.selected_player.clone() {
                if let Some(p) = snap.players.iter().find(|p| p.name == name).cloned() {
                    player_detail(ui, st, snap, &p);
                } else { st.selected_player = None; players(ui, st, snap); }
            } else { players(ui, st, snap); }
        }
        Tab::Compare => compare(ui, st, snap),
        Tab::Rotation => rotation(ui, st, snap),
        Tab::Encounters => encounters(ui, st, snap),
        Tab::Diagnostics => diagnostics(ui, st, snap),
    }
}

fn party_series(snap: &Snap) -> Vec<f64> {
    let n = snap.players.iter().map(|p| p.timeline.len()).max().unwrap_or(0);
    let mut buckets = vec![0.0f64; n];
    for p in &snap.players { for (i, v) in p.timeline.iter().enumerate() { buckets[i] += v / 5.0; } }
    buckets
}

fn dashboard(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap, live_status: &str) {
    let combat = snap.combat_time();
    let top_dps = snap.players.iter().map(|p| snap.combat_dps(p.damage)).fold(0.0, f64::max);
    let healing: f64 = snap.players.iter().map(|p| p.healing).sum();
    ui.columns(4, |cols| {
        st.kpi(&mut cols[0], "party-damage", "Party damage", snap.party_damage(), fmt_short,
               &format!("{} players", snap.players.len()));
        st.kpi(&mut cols[1], "combat-time", "Combat time", combat, fmt_dur,
               &format!("{} encounters", snap.encounters.len()));
        st.kpi(&mut cols[2], "top-dps", "Top Combat DPS", top_dps, fmt_short,
               "damage / encounter time");
        st.kpi(&mut cols[3], "healing", "Healing", healing, fmt_short, live_status);
    });
    ui.add_space(16.0);
    if snap.players.is_empty() {
        card_frame(ui, st.card_progress(), |ui| {
            heading(ui, "Waiting for combat");
            muted(ui, "Choose Log Folder, type /combatlog 1 in game, then fight — data appears here live, inside the app. No browser needed.".into());
        });
        return;
    }
    let progress = st.progress();
    card_frame(ui, st.card_progress(), |ui| {
        heading(ui, "Damage share");
        ui.add_space(8.0);
        let items: Vec<ChartItem> = snap.players.iter().take(10).enumerate()
            .map(|(i, p)| ChartItem { label: p.name.clone(), value: p.damage, color: palette(i) }).collect();
        segmented_bar(ui, &items, progress);
    });
    ui.add_space(16.0);
    ui.columns(2, |cols| {
        card_frame(&mut cols[0], st.card_progress(), |ui| {
            heading(ui, "Damage leaderboard");
            ui.add_space(8.0);
            let top = snap.players[0].damage.max(1.0);
            let party = snap.party_damage().max(1.0);
            for (i, p) in snap.players.iter().take(10).enumerate() {
                let class = class_of(p);
                ui.horizontal(|ui| {
                    st.class_icon(ui, class);
                    if ui.add(egui::Button::new(egui::RichText::new(&p.name).size(14.0).strong().color(INK))
                        .frame(false)).clicked() {
                        st.selected_player = Some(p.name.clone()); st.tab = Tab::Players;
                    }
                    muted(ui, class.to_string());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        muted(ui, format!("{:.1}%", p.damage / party * 100.0));
                        ui.label(egui::RichText::new(fmt_short(p.damage)).size(14.0).strong());
                    });
                });
                bar(ui, p.damage / top * progress as f64, palette(i));
                ui.add_space(6.0);
            }
            ui.add_space(8.0);
            heading(ui, "Damage by player");
            ui.add_space(6.0);
            let items: Vec<ChartItem> = snap.players.iter().take(8).enumerate()
                .map(|(i, p)| ChartItem { label: p.name.clone(), value: p.damage, color: palette(i) }).collect();
            bar_chart(ui, &items, 170.0, progress);
        });
        card_frame(&mut cols[1], st.card_progress(), |ui| {
            heading(ui, "Party DPS (5s buckets)");
            ui.add_space(8.0);
            area_chart(ui, &[("Party".into(), party_series(snap), ACCENT)], 190.0, progress);
            ui.add_space(12.0);
            heading(ui, "Damage by category");
            ui.add_space(8.0);
            let items: Vec<ChartItem> = party_category_totals(snap).into_iter().take(8).enumerate()
                .map(|(i, (c, v))| ChartItem { label: c.to_string(), value: v, color: palette(i) }).collect();
            donut_chart(ui, &items, 170.0, progress);
            ui.add_space(12.0);
            heading(ui, "Parse health");
            muted(ui, format!("Parsed {} · Dropped {} · Span {}",
                fmt_full(snap.parsed as f64), fmt_full(snap.dropped as f64),
                fmt_dur((snap.last_t - snap.first_t).max(0.0))));
            ui.add_space(8.0);
            heading(ui, "Recent segments");
            for (name, s, e, d, boss, _gap) in segments(snap, st.segment).iter().rev().take(6) {
                ui.horizontal(|ui| {
                    if *boss { ui.label(egui::RichText::new("🔥").size(12.0)); }
                    ui.label(egui::RichText::new(name).size(12.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        muted(ui, format!("{} · {}", fmt_dur(e - s), fmt_short(*d)));
                    });
                });
            }
        });
    });
}

/// One hoverable player row (NW Hub Party Overview); true when clicked.
/// FIXED painter columns — no egui flow layout, so headers/numbers can
/// never collapse into vertical letters or overflow the card (screenshot bug).
fn player_row(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap, i: usize, p: &PlayerStats) -> bool {
    let class = class_of(p);
    let span = (p.last_t - p.first_t).max(1.0);
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 56.0), egui::Sense::click());
    let bg = if resp.hovered() { HOVER_BG } else if i % 2 == 1 { ZEBRA } else { SURFACE };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 10.0, bg);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    let cols = fixed_columns(rect.right() - 16.0, &party_columns(width));
    let name_right = cols.first().map(|c| c.1 - 16.0).unwrap_or(rect.right() - 16.0);
    // rank + class icon + name/handle, clipped to the name column
    painter.text(egui::pos2(rect.left() + 16.0, rect.center().y),
        egui::Align2::LEFT_CENTER, format!("{}", i + 1),
        egui::FontId::proportional(12.0), MUTED);
    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 44.0, rect.center().y - 16.0), egui::vec2(32.0, 32.0));
    match st.icon_texture(ui, &format!("classes-{}", norm(class))) {
        Some(id) => { painter.image(id, icon_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE); }
        None => { painter.rect_filled(icon_rect, 6.0, egui::Color32::from_rgb(238, 242, 255)); }
    }
    let name_x = rect.left() + 88.0;
    let clip = egui::Rect::from_min_max(egui::pos2(name_x, rect.top()),
        egui::pos2(name_right.max(name_x + 40.0), rect.bottom()));
    let np = painter.with_clip_rect(clip);
    np.text(egui::pos2(name_x, rect.top() + 18.0), egui::Align2::LEFT_CENTER,
        &p.name, egui::FontId::proportional(15.0), ACCENT);
    let sub = if p.handle.is_empty() { class.to_string() }
              else { format!("{class} · @{}", p.handle) };
    np.text(egui::pos2(name_x, rect.top() + 38.0), egui::Align2::LEFT_CENTER,
        sub, egui::FontId::proportional(12.0), MUTED);
    // numeric columns: caption above value, right-aligned in fixed slots
    let value = |label: &str| -> (String, bool) {
        match label {
            "Damage" => (fmt_short(p.damage), true),
            "DPS" => (fmt_short(p.damage / span), false),
            "Combat DPS" => (fmt_short(snap.combat_dps(p.damage)), true),
            "Hits" => (fmt_full(p.hits as f64), false),
            "Crit" => (format!("{:.1}%", p.crit_rate() * 100.0), false),
            "CA" => (format!("{:.1}%", p.ca_rate() * 100.0), false),
            "Deaths" => (format!("{}", p.deaths), false),
            _ => (fmt_dur(p.last_t - p.first_t), false),
        }
    };
    for (label, _x0, x1) in &cols {
        painter.text(egui::pos2(x1 - 8.0, rect.top() + 16.0), egui::Align2::RIGHT_CENTER,
            label.to_uppercase(), egui::FontId::proportional(10.0), MUTED);
        let (v, strong) = value(label);
        painter.text(egui::pos2(x1 - 8.0, rect.top() + 38.0), egui::Align2::RIGHT_CENTER,
            v, egui::FontId::proportional(if strong { 16.0 } else { 14.0 }), INK);
    }
    resp.on_hover_text("Open player detail").clicked()
}

fn players(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap) {
    let fill_h = (ui.available_height() - 4.0).clamp(320.0, 2400.0);
    card_frame(ui, st.card_progress(), |ui| {
        ui.set_min_height(fill_h);
        ui.horizontal(|ui| {
            heading(ui, &format!("Party Overview ({})", snap.players.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.checkbox(&mut st.split_pets, "Split Pets");
                if ghost_button(ui, "Compare Players") { st.tab = Tab::Compare; }
            });
        });
        muted(ui, "Combat DPS = damage / total encounter time (labelled, one denominator everywhere). DPS = damage / wall-clock span incl. idle. Click a player for full attack breakdown.".into());
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            caption(ui, "Sort");
            for key in ["Damage", "DPS", "Combat DPS", "Hits", "Crit", "CA", "Deaths", "Duration"] {
                let sel = st.sort_key == key;
                let label = if sel { format!("{key} {}", if st.sort_asc { "↑" } else { "↓" }) } else { key.to_string() };
                if chip(ui, &label, sel) {
                    if sel { st.sort_asc = !st.sort_asc; } else { st.sort_key = key; st.sort_asc = false; }
                }
            }
        });
        ui.add_space(10.0);
        if snap.players.is_empty() {
            muted(ui, "Waiting for combat — /combatlog 1 in game, then fight.".into());
        }
        let mut rows: Vec<PlayerStats> = snap.players.clone();
        sort_players(&mut rows, snap, st.sort_key, st.sort_asc);
        let mut clicked: Option<String> = None;
        for (i, p) in rows.iter().enumerate() {
            if player_row(ui, st, snap, i, p) { clicked = Some(p.name.clone()); }
            ui.add_space(2.0);
        }
        if !rows.is_empty() {
            ui.add_space(8.0);
            ui.separator();
            ui.horizontal(|ui| {
                nowrap(ui, format!("Party total · {} players", rows.len()), 13.0, INK, true);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    nowrap(ui, format!("{} hits", fmt_full(rows.iter().map(|p| p.hits).sum::<u64>() as f64)), 12.0, MUTED, false);
                    nowrap(ui, format!("{} Combat DPS", fmt_short(snap.combat_dps(snap.party_damage()))), 13.0, INK, true);
                    nowrap(ui, fmt_short(snap.party_damage()), 14.0, INK, true);
                });
            });
        }
        if let Some(name) = clicked { st.selected_player = Some(name); }
        if st.split_pets {
            ui.add_space(8.0);
            heading(ui, "Companions (split)");
            for ((owner, pet), s) in &snap.pets {
                ui.horizontal(|ui| {
                    ui.label("🐾");
                    trunc_label(ui, format!("{pet} ({owner})"), 13.0, INK, false);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        muted(ui, format!("{} hits · Crit {:.1}% · CA {:.1}% · {}",
                            fmt_full(s.hits as f64),
                            if s.hits > 0 { s.crits as f64 / s.hits as f64 * 100.0 } else { 0.0 },
                            if s.hits > 0 { s.flanks as f64 / s.hits as f64 * 100.0 } else { 0.0 },
                            fmt_dur(s.last_t - s.first_t)));
                        ui.label(egui::RichText::new(fmt_short(s.damage)).size(13.0).strong());
                    });
                });
                ui.add_space(2.0);
            }
        }
    });
}

fn compare(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap) {
    card_frame(ui, st.card_progress(), |ui| {
        ui.horizontal(|ui| {
            heading(ui, "Compare Players");
            muted(ui, format!("{} selected — pick 2 or more", st.compare.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ghost_button(ui, "Export Compare CSV") {
                    let c = compare_csv(snap, &st.compare);
                    do_export(st, "dpspulse-compare.csv", &c);
                }
                if ghost_button(ui, "Clear") { st.compare.clear(); }
            });
        });
        ui.add_space(10.0);
        // selectable rows (checkbox + class icon + headline numbers), hover bg
        for (i, p) in snap.players.iter().enumerate() {
            let selected = st.compare.contains(&p.name);
            let width = ui.available_width();
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 46.0), egui::Sense::click());
            let bg = if selected { egui::Color32::from_rgb(238, 242, 255) }
                     else if resp.hovered() { HOVER_BG }
                     else if i % 2 == 1 { ZEBRA } else { SURFACE };
            ui.painter().rect_filled(rect, 10.0, bg);
            if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(12.0, 6.0))));
            child.horizontal(|ui| {
                let mut checked = selected;
                ui.checkbox(&mut checked, "");
                st.class_icon(ui, class_of(p));
                trunc_label(ui, p.name.clone(), 14.0, INK, true);
                muted(ui, class_of(p).to_string());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    muted(ui, format!("Crit {:.1}% · CA {:.1}%", p.crit_rate() * 100.0, p.ca_rate() * 100.0));
                    ui.label(egui::RichText::new(format!("{} Combat DPS", fmt_short(snap.combat_dps(p.damage)))).size(13.0).strong());
                    ui.label(egui::RichText::new(fmt_short(p.damage)).size(13.0));
                });
            });
            if resp.clicked() {
                if selected { st.compare.remove(&p.name); } else { st.compare.insert(p.name.clone()); }
            }
            ui.add_space(2.0);
        }
        if snap.players.is_empty() { muted(ui, "Waiting for combat — players appear here live.".into()); }
    });
    let chosen: Vec<PlayerStats> = snap.players.iter()
        .filter(|p| st.compare.contains(&p.name)).cloned().collect();
    if chosen.len() < 2 {
        ui.add_space(16.0);
        card_frame(ui, st.card_progress(), |ui| {
            heading(ui, "Select 2 or more players");
            muted(ui, "KPI cards, DPS timeline and category totals appear here once two players are selected.".into());
        });
        return;
    }
    ui.add_space(16.0);
    // KPI cards per selected player (NW Hub: DPS, CombatDPS, Total, Duration, Crit, Flank, AvgMult)
    egui::ScrollArea::horizontal().id_salt("compare-kpis").show(ui, |ui| {
        ui.horizontal(|ui| {
            for (i, p) in chosen.iter().enumerate() {
                let span = (p.last_t - p.first_t).max(1.0);
                let shown = st.tween(ui, &format!("cmp-{}", p.name), p.damage);
                ui.allocate_ui(egui::vec2(250.0, 0.0), |ui| {
                    card_frame(ui, st.card_progress(), |ui| {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                            ui.painter().rect_filled(r, 3.0, palette(i));
                            st.class_icon(ui, class_of(p));
                            ui.label(egui::RichText::new(&p.name).size(15.0).strong());
                        });
                        muted(ui, class_of(p).to_string());
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new(fmt_short(shown)).size(26.0).strong());
                        caption(ui, "Total damage");
                        ui.add_space(8.0);
                        for (label, value) in [
                            ("DPS", fmt_short(p.damage / span)),
                            ("Combat DPS", fmt_short(snap.combat_dps(p.damage))),
                            ("Duration", fmt_dur(span)),
                            ("Crit", format!("{:.1}%", p.crit_rate() * 100.0)),
                            ("Flank (CA)", format!("{:.1}%", p.ca_rate() * 100.0)),
                            ("Avg multiplier", format!("{:.2}×", p.avg_mult())),
                            ("Hits", fmt_full(p.hits as f64)),
                            ("Deaths", format!("{}", p.deaths)),
                        ] {
                            ui.horizontal(|ui| {
                                muted(ui, label.to_string());
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(egui::RichText::new(value).size(13.0).strong());
                                });
                            });
                        }
                    });
                });
            }
        });
    });
    ui.add_space(16.0);
    let progress = st.progress();
    card_frame(ui, st.card_progress(), |ui| {
        heading(ui, "DPS Timeline (5s buckets)");
        ui.add_space(8.0);
        let series: Vec<(String, Vec<f64>, egui::Color32)> = chosen.iter().enumerate()
            .map(|(i, p)| (p.name.clone(),
                p.timeline.iter().map(|v| v / 5.0).collect(), palette(i))).collect();
        area_chart(ui, &series, 210.0, progress);
        ui.horizontal_wrapped(|ui| {
            for (i, p) in chosen.iter().enumerate() {
                let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                ui.painter().rect_filled(r, 3.0, palette(i));
                ui.label(egui::RichText::new(&p.name).size(11.0).color(MUTED));
                ui.add_space(8.0);
            }
        });
    });
    ui.add_space(16.0);
    card_frame(ui, st.card_progress(), |ui| {
        heading(ui, "Category Totals");
        ui.add_space(8.0);
        let mut cats: Vec<&'static str> = Vec::new();
        for p in &chosen { for (c, _) in category_totals(p) { if !cats.contains(&c) { cats.push(c); } } }
        egui::ScrollArea::horizontal().id_salt("compare-cats-scroll").show(ui, |ui| {
        egui::Grid::new("compare-cats").striped(true).spacing([24.0, 12.0]).show(ui, |ui| {
            nowrap(ui, "Category", 11.0, MUTED, true);
            for p in &chosen {
                nowrap(ui, p.name.clone(), 11.0, MUTED, true);
            }
            ui.end_row();
            for c in &cats {
                nowrap(ui, *c, 13.0, INK, true);
                for p in &chosen {
                    let v = category_totals(p).iter().find(|(k, _)| k == c).map(|(_, v)| *v).unwrap_or(0.0);
                    nowrap(ui, format!("{} ({:.1}%)", fmt_short(v),
                        if p.damage > 0.0 { v / p.damage * 100.0 } else { 0.0 }), 13.0, INK, false);
                }
                ui.end_row();
            }
        }); });
        ui.add_space(12.0);
        heading(ui, "Category damage — first selected vs rest");
        ui.add_space(6.0);
        let items: Vec<ChartItem> = cats.iter().enumerate().map(|(i, c)| ChartItem {
            label: c.to_string(),
            value: category_totals(&chosen[0]).iter().find(|(k, _)| k == c).map(|(_, v)| *v).unwrap_or(0.0),
            color: palette(i),
        }).collect();
        bar_chart(ui, &items, 170.0, progress);
    });
}

fn rotation(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap) {
    card_frame(ui, st.card_progress(), |ui| {
        ui.horizontal(|ui| {
            heading(ui, "Party Rotation");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if chip(ui, "Fit", (st.rot_zoom - 1.0).abs() < 0.01) { st.rot_zoom = 1.0; }
                if ghost_button(ui, "+") { st.rot_zoom = (st.rot_zoom * 1.5).min(24.0); }
                ui.label(egui::RichText::new(format!("{:.0}%", st.rot_zoom * 100.0)).size(12.0).strong());
                if ghost_button(ui, "−") { st.rot_zoom = (st.rot_zoom / 1.5).max(0.5); }
                muted(ui, "Zoom".into());
            });
        });
        muted(ui, "One lane per player, shared time axis. Bigger dot = more damage. Green bands = encounters. Hover a cast for details; scroll sideways when zoomed.".into());
        ui.add_space(8.0);
        // legend (NW Hub semantics)
        ui.horizontal_wrapped(|ui| {
            for (label, color) in [("CA", CA_BLUE), ("Crit", GOLD),
                ("Deflected", egui::Color32::from_rgb(203, 213, 225)),
                ("Encounter band", egui::Color32::from_rgb(187, 247, 208)),
                ("Other", ACCENT)] {
                let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 5.0, color);
                ui.label(egui::RichText::new(label).size(11.0).color(MUTED));
                ui.add_space(8.0);
            }
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            caption(ui, "Show");
            for (label, cat) in SHOW_CATS {
                let on = st.show_cats.contains(cat);
                if chip(ui, label, on) {
                    if on { st.show_cats.remove(cat); } else { st.show_cats.insert(cat); }
                }
            }
        });
    });
    ui.add_space(16.0);
    if snap.players.is_empty() {
        card_frame(ui, st.card_progress(), |ui| { heading(ui, "Waiting for combat"); muted(ui, "Rotation lanes appear once activations are recorded.".into()); });
        return;
    }
    let t0 = snap.first_t;
    let t1 = snap.last_t.max(t0 + 1.0);
    let total_visible: usize = snap.players.iter()
        .flat_map(|p| p.activations.iter())
        .filter(|a| rotation_visible(a.category, &st.show_cats)).count();
    card_frame(ui, st.card_progress(), |ui| {
        muted(ui, format!("{} activations shown · span {}", fmt_full(total_visible as f64), fmt_dur(t1 - t0)));
        ui.add_space(8.0);
        let lane_w = ((ui.available_width() - 170.0).max(300.0)) * st.rot_zoom;
        egui::ScrollArea::horizontal().id_salt("rotation-lanes").show(ui, |ui| {
            // time axis
            ui.horizontal(|ui| {
                ui.allocate_exact_size(egui::vec2(160.0, 16.0), egui::Sense::hover());
                let (rect, _) = ui.allocate_exact_size(egui::vec2(lane_w, 16.0), egui::Sense::hover());
                let painter = ui.painter_at(rect);
                for i in 0..=6 {
                    let x = rect.left() + rect.width() * i as f32 / 6.0;
                    painter.text(egui::pos2(x, rect.top()), egui::Align2::CENTER_TOP,
                        fmt_dur((t1 - t0) * i as f64 / 6.0), egui::FontId::proportional(10.0), MUTED);
                }
            });
            for (pi, p) in snap.players.iter().take(12).enumerate() {
                let visible: Vec<&nw_core::Activation> = p.activations.iter()
                    .filter(|a| rotation_visible(a.category, &st.show_cats)).collect();
                ui.horizontal(|ui| {
                    ui.allocate_ui(egui::vec2(160.0, 48.0), |ui| {
                        ui.horizontal(|ui| {
                            st.class_icon(ui, class_of(p));
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(&p.name).size(12.0).strong());
                                muted(ui, format!("{} casts", visible.len()));
                            });
                        });
                    });
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(lane_w, 48.0), egui::Sense::hover());
                    let painter = ui.painter_at(rect);
                    painter.rect_filled(rect, 8.0, if pi % 2 == 1 { ZEBRA } else { egui::Color32::from_rgb(248, 248, 252) });
                    if resp.hovered() {
                        painter.rect_stroke(rect, 8.0, egui::Stroke::new(1.0_f32, BORDER), egui::StrokeKind::Inside);
                    }
                    // encounter bands (green, NW Hub debuff-window stand-in)
                    for e in &snap.encounters {
                        let x0 = rect.left() + rect.width() * ((e.start - t0) / (t1 - t0)) as f32;
                        let x1 = rect.left() + rect.width() * ((e.end - t0) / (t1 - t0)) as f32;
                        painter.rect_filled(
                            egui::Rect::from_min_max(egui::pos2(x0, rect.top()), egui::pos2(x1.max(x0 + 1.0), rect.bottom())),
                            0.0, egui::Color32::from_rgba_unmultiplied(34, 197, 94, 26));
                    }
                    let max_d = visible.iter().map(|a| a.damage).fold(1.0, f64::max);
                    // stride-sample very dense lanes so the exe stays snappy
                    let stride = (visible.len() / 2500).max(1);
                    for a in visible.iter().step_by(stride) {
                        let x = rect.left() + rect.width() * ((a.t - t0) / (t1 - t0)) as f32;
                        let r = 2.5 + 5.5 * (a.damage / max_d).sqrt() as f32;
                        let color = if a.deflected { egui::Color32::from_rgb(203, 213, 225) }
                            else if a.crit { GOLD } else if a.flank { CA_BLUE } else { ACCENT };
                        painter.circle_filled(egui::pos2(x, rect.center().y), r, color);
                    }
                    if let Some(pos) = resp.hover_pos() {
                        if let Some(a) = visible.iter().min_by(|a, b| {
                            let xa = rect.left() + rect.width() * ((a.t - t0) / (t1 - t0)) as f32;
                            let xb = rect.left() + rect.width() * ((b.t - t0) / (t1 - t0)) as f32;
                            (xa - pos.x).abs().partial_cmp(&(xb - pos.x).abs()).unwrap()
                        }) {
                            let x = rect.left() + rect.width() * ((a.t - t0) / (t1 - t0)) as f32;
                            if (x - pos.x).abs() < 14.0 {
                                painter.circle_stroke(egui::pos2(x, rect.center().y), 9.0,
                                    egui::Stroke::new(1.5_f32, INK));
                                let (power, cat, t, dmg, base, crit, flank) =
                                    (a.power.clone(), a.category, a.t, a.damage, a.base, a.crit, a.flank);
                                resp.clone().on_hover_ui_at_pointer(|ui| {
                                    ui.label(egui::RichText::new(power).size(12.0).strong());
                                    ui.label(format!("{cat} · t +{}", fmt_dur(t - t0)));
                                    ui.label(format!("This cast {} · {:.2}× base{}",
                                        fmt_full(dmg), if base > 0.0 { dmg / base } else { 0.0 },
                                        if crit { " · CRIT" } else { "" }));
                                    if flank { ui.label("Combat Advantage"); }
                                });
                            }
                        }
                    }
                });
                ui.add_space(4.0);
            }
        });
    });
}

fn player_detail(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap, p: &PlayerStats) {
    let class = class_of(p);
    ui.horizontal(|ui| {
        if ghost_button(ui, "← Players") { st.selected_player = None; }
        st.class_icon(ui, class);
        ui.label(egui::RichText::new(&p.name).size(22.0).strong());
        ui.label(egui::RichText::new(class).size(12.0).color(ACCENT).strong());
        if !p.handle.is_empty() { muted(ui, format!("@{}", p.handle)); }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ghost_button(ui, "Export Powers CSV") {
                let c = player_powers_csv(p);
                do_export(st, "dpspulse-powers.csv", &c);
            }
            if ghost_button(ui, "Copy Powers CSV") {
                ui.ctx().copy_text(player_powers_csv(p));
                st.export_msg = Some("Powers CSV copied to clipboard".into());
            }
            if ghost_button(ui, "Simulator handoff (copy)") {
                ui.ctx().copy_text(format!("DPSPULSE → NW Hub Simulator Power Matching\nPlayer: {} ({})\nPaste powers CSV into Power Matching import:\n{}", p.name, class, player_powers_csv(p)));
                st.export_msg = Some("Simulator handoff copied — paste into NW Hub Simulator Power Matching".into());
            }
            ui.checkbox(&mut st.pets_included, "Pets Included");
        });
    });
    ui.add_space(12.0);
    ui.columns(5, |cols| {
        st.kpi(&mut cols[0], &format!("pd-dmg-{}", p.name), "Damage", p.damage, fmt_short, "total");
        st.kpi(&mut cols[1], &format!("pd-cdps-{}", p.name), "Combat DPS",
               snap.combat_dps(p.damage), fmt_short, "damage / encounter time");
        st.kpi(&mut cols[2], &format!("pd-hits-{}", p.name), "Hits", p.hits as f64, fmt_full,
               &format!("max {} ({})", fmt_short(p.max_hit), p.max_hit_power));
        card_frame(&mut cols[3], st.card_progress(), |ui| {
            caption(ui, "Crit / CA");
            ui.add_space(4.0);
            ui.label(egui::RichText::new(format!("{:.1}% / {:.1}%",
                p.crit_rate() * 100.0, p.ca_rate() * 100.0)).size(24.0).strong());
            muted(ui, format!("avg mult {:.2}×", p.avg_mult()));
        });
        st.kpi(&mut cols[4], &format!("pd-deaths-{}", p.name), "Deaths", p.deaths as f64,
               |v| format!("{v:.0}"), &format!("{} kills", p.kills));
    });
    ui.add_space(16.0);
    let progress = st.progress();
    ui.columns(2, |cols| {
        card_frame(&mut cols[0], st.card_progress(), |ui| {
            heading(ui, "Category share");
            ui.add_space(8.0);
            let items: Vec<ChartItem> = category_totals(p).into_iter().enumerate()
                .map(|(i, (c, v))| ChartItem { label: c.to_string(), value: v, color: palette(i) }).collect();
            segmented_bar(ui, &items, progress);
        });
        card_frame(&mut cols[1], st.card_progress(), |ui| {
            heading(ui, "Damage by category");
            ui.add_space(8.0);
            let items: Vec<ChartItem> = category_totals(p).into_iter().take(8).enumerate()
                .map(|(i, (c, v))| ChartItem { label: c.to_string(), value: v, color: palette(i) }).collect();
            donut_chart(ui, &items, 160.0, progress);
        });
    });
    ui.add_space(16.0);
    // Overview Top 8 powers (NW Hub) with % bars
    card_frame(ui, st.card_progress(), |ui| {
        heading(ui, "Overview — Top 8 powers");
        ui.add_space(8.0);
        let mut top: Vec<_> = p.power_stats.iter().collect();
        top.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
        let top_d = top.first().map(|(_, s)| s.damage).unwrap_or(1.0).max(1.0);
        for (name, s) in top.iter().take(8) {
            ui.horizontal(|ui| {
                st.power_icon(ui, name);
                trunc_label(ui, if s.pet() { format!("{name} 🐾") } else { name.to_string() }, 13.0, INK, false);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    nowrap(ui, format!("{:.1}%", if p.damage > 0.0 { s.damage / p.damage * 100.0 } else { 0.0 }), 12.0, MUTED, false);
                    nowrap(ui, fmt_short(s.damage), 13.0, INK, true);
                });
            });
            bar(ui, s.damage / top_d * progress as f64, ACCENT);
            ui.add_space(6.0);
        }
        if top.is_empty() { muted(ui, "No powers yet".into()); }
    });
    ui.add_space(16.0);
    // Damage Out — full attack breakdown with icons
    card_frame(ui, st.card_progress(), |ui| {
        heading(ui, "Damage Out — attack breakdown");
        ui.add_space(8.0);
        let mut powers: Vec<_> = p.power_stats.iter()
            .filter(|(_, s)| st.pets_included || !s.pet()).collect();
        powers.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
        egui::ScrollArea::horizontal().id_salt("powers-scroll").show(ui, |ui| {
        egui::Grid::new("powers").striped(true).spacing([18.0, 12.0]).show(ui, |ui| {
            for h in ["Power", "Category", "Hits", "Damage", "%", "Avg", "Max", "Crit%", "CA%", "Base", "Mult"] {
                nowrap(ui, h, 11.0, MUTED, true);
            }
            ui.end_row();
            for (name, s) in &powers {
                ui.horizontal(|ui| {
                    st.power_icon(ui, name);
                    nowrap(ui, if s.pet() { format!("{name} 🐾") } else { name.to_string() }, 12.0, INK, false);
                });
                nowrap(ui, powerdb::category(name, s.pet()), 13.0, INK, false);
                nowrap(ui, fmt_full(s.hits as f64), 13.0, INK, false);
                nowrap(ui, fmt_short(s.damage), 13.0, INK, true);
                nowrap(ui, format!("{:.1}%", if p.damage > 0.0 { s.damage / p.damage * 100.0 } else { 0.0 }), 13.0, INK, false);
                nowrap(ui, fmt_short(if s.hits > 0 { s.damage / s.hits as f64 } else { 0.0 }), 13.0, INK, false);
                nowrap(ui, fmt_short(s.max), 13.0, INK, false);
                nowrap(ui, format!("{:.1}%", if s.hits > 0 { s.crits as f64 / s.hits as f64 * 100.0 } else { 0.0 }), 13.0, INK, false);
                nowrap(ui, format!("{:.1}%", if s.hits > 0 { s.flanks as f64 / s.hits as f64 * 100.0 } else { 0.0 }), 13.0, INK, false);
                nowrap(ui, fmt_short(s.base), 13.0, INK, false);
                nowrap(ui, format!("{:.2}×", if s.base > 0.0 { s.damage / s.base } else { 0.0 }), 13.0, INK, false);
                ui.end_row();
            }
        }); });
        muted(ui, format!("Total {} hits · {} damage · {:.1}% crit · {:.1}% CA · max hit {} ({})",
            fmt_full(p.hits as f64), fmt_short(p.damage), p.crit_rate() * 100.0,
            p.ca_rate() * 100.0, fmt_short(p.max_hit), p.max_hit_power));
    });
    ui.add_space(16.0);
    // Timing (NW Hub)
    let rows = timing_rows(p);
    let (actual, potential): (f64, f64) = rows.iter()
        .fold((0.0, 0.0), |(a, b), r| (a + r.damage, b + r.potential));
    ui.columns(3, |cols| {
        st.kpi(&mut cols[0], &format!("timing-eff-{}", p.name), "Timing efficiency",
               if potential > 0.0 { actual / potential * 100.0 } else { 0.0 },
               |v| format!("{v:.1}%"), "actual / potential");
        st.kpi(&mut cols[1], &format!("timing-pot-{}", p.name), "Potential",
               potential, fmt_short, "base at best observed multiplier");
        st.kpi(&mut cols[2], &format!("timing-missed-{}", p.name), "Missed",
               (potential - actual).max(0.0), fmt_short, "potential − actual");
    });
    ui.add_space(16.0);
    card_frame(ui, st.card_progress(), |ui| {
        heading(ui, "Timing — cast cadence & multiplier efficiency");
        muted(ui, "Potential re-prices each power's base damage at its best observed multiplier (log has no debuff-window data, so this is the honest ceiling). Sorted by missed damage.".into());
        ui.add_space(8.0);
        if rows.is_empty() { muted(ui, "No categorized activations yet".into()); }
        egui::ScrollArea::horizontal().id_salt("timing-scroll").show(ui, |ui| {
        egui::Grid::new("timing").striped(true).spacing([18.0, 12.0]).show(ui, |ui| {
            for h in ["Power", "Category", "Casts", "Avg interval", "Avg mult", "Best mult", "Efficiency", "Damage", "Potential", "Missed"] {
                nowrap(ui, h, 11.0, MUTED, true);
            }
            ui.end_row();
            for r in rows.iter().take(20) {
                ui.horizontal(|ui| {
                    st.power_icon(ui, &r.power);
                    nowrap(ui, r.power.clone(), 12.0, INK, false);
                });
                nowrap(ui, r.category, 13.0, INK, false);
                nowrap(ui, format!("{}", r.casts), 13.0, INK, false);
                nowrap(ui, if r.avg_interval_s > 0.0 { format!("{:.1}s", r.avg_interval_s) } else { "—".into() }, 13.0, INK, false);
                nowrap(ui, format!("{:.2}×", r.avg_mult), 13.0, INK, false);
                nowrap(ui, format!("{:.2}×", r.best_mult), 13.0, INK, false);
                nowrap(ui, format!("{:.1}%", if r.best_mult > 0.0 { r.avg_mult / r.best_mult * 100.0 } else { 0.0 }), 13.0, INK, false);
                nowrap(ui, fmt_short(r.damage), 13.0, INK, false);
                nowrap(ui, fmt_short(r.potential), 13.0, INK, false);
                ui.label(egui::RichText::new(fmt_short(r.missed)).strong()
                    .color(if r.missed > 0.0 { GOLD } else { MUTED }));
                ui.end_row();
            }
        }); });
    });
    ui.add_space(16.0);
    // Positioning (NW Hub)
    let pos = positioning(p);
    ui.columns(2, |cols| {
        card_frame(&mut cols[0], st.card_progress(), |ui| {
            heading(ui, "Positioning — Combat Advantage");
            ui.add_space(8.0);
            let ca_pct = p.ca_rate() * 100.0;
            ui.label(egui::RichText::new(format!("{ca_pct:.1}% CA")).size(26.0).strong().color(CA_BLUE));
            muted(ui, format!("{} of {} hits from Combat Advantage",
                fmt_full(pos.ca_hits as f64), fmt_full(pos.hits as f64)));
            ui.add_space(8.0);
            bar(ui, p.ca_rate() * progress as f64, CA_BLUE);
            ui.add_space(10.0);
            for (label, value) in [
                ("CA damage share", format!("{:.1}%", pos.ca_damage_share * 100.0)),
                ("Crit rate in CA", format!("{:.1}%", pos.ca_crit_rate * 100.0)),
                ("Crit rate out of CA", format!("{:.1}%", pos.non_ca_crit_rate * 100.0)),
            ] {
                ui.horizontal(|ui| {
                    muted(ui, label.to_string());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(value).size(13.0).strong());
                    });
                });
            }
            ui.add_space(8.0);
            muted(ui, if ca_pct >= 80.0 { "Excellent positioning — CA is nearly always up.".into() }
                else if ca_pct >= 50.0 { "Solid CA uptime; flank more on encounter powers.".into() }
                else { "Low CA — reposition behind targets / opposite the tank.".into() });
        });
        card_frame(&mut cols[1], st.card_progress(), |ui| {
            heading(ui, "CA% by category");
            ui.add_space(8.0);
            if pos.by_category.is_empty() { muted(ui, "No categorized activations yet".into()); }
            for (cat, frac) in &pos.by_category {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(*cat).size(12.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(format!("{:.1}%", frac * 100.0)).size(12.0).strong());
                    });
                });
                bar(ui, frac * progress as f64, CA_BLUE);
                ui.add_space(6.0);
            }
            ui.add_space(8.0);
            heading(ui, "CA vs non-CA damage");
            ui.add_space(6.0);
            let ca_d = pos.ca_damage_share * p.damage;
            donut_chart(ui, &[
                ChartItem { label: "In CA".into(), value: ca_d, color: CA_BLUE },
                ChartItem { label: "Out of CA".into(), value: (p.damage - ca_d).max(0.0),
                    color: egui::Color32::from_rgb(203, 213, 225) },
            ], 140.0, progress);
        });
    });
    ui.add_space(16.0);
    ui.columns(2, |cols| {
        card_frame(&mut cols[0], st.card_progress(), |ui| {
            heading(ui, "Healing");
            amount_table(ui, st, &p.healing_powers, p.healing);
            ui.add_space(12.0);
            heading(ui, "Shielding");
            amount_table(ui, st, &p.shielding_powers, p.shielded);
        });
        card_frame(&mut cols[1], st.card_progress(), |ui| {
            heading(ui, "Damage Taken (by source)");
            let mut taken: Vec<_> = p.taken_by_source.iter().collect();
            taken.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
            for ((src, power), s) in taken.iter().take(15) {
                ui.horizontal(|ui| {
                    st.power_icon(ui, power);
                    trunc_label(ui, format!("{src} — {power}"), 12.0, INK, false);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        muted(ui, format!("{} hits · max {}", s.hits, fmt_short(s.max)));
                        ui.label(fmt_short(s.damage));
                    });
                });
            }
            ui.add_space(12.0);
            heading(ui, "Damage Taken (by type)");
            let mut by_type: Vec<_> = p.taken_by_type.iter().collect();
            by_type.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
            if by_type.is_empty() { muted(ui, "None".into()); }
            for (kind, s) in by_type.iter().take(10) {
                ui.horizontal(|ui| {
                    trunc_label(ui, (*kind).clone(), 12.0, INK, false);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        nowrap(ui, format!("{} hits · max {}", s.hits, fmt_short(s.max)), 12.0, MUTED, false);
                        nowrap(ui, fmt_short(s.damage), 12.0, INK, true);
                    });
                });
            }
            ui.add_space(12.0);
            heading(ui, "Other");
            for (label, value) in [
                ("Kills", format!("{}", p.kills)),
                ("Healing done", fmt_short(p.healing)),
                ("Shielded", fmt_short(p.shielded)),
                ("Damage taken", fmt_short(p.incoming)),
                ("Avg multiplier", format!("{:.2}×", p.avg_mult())),
                ("Max hit", format!("{} ({})", fmt_short(p.max_hit), p.max_hit_power)),
                ("Activations", fmt_full(p.activations.len() as f64)),
            ] {
                ui.horizontal(|ui| {
                    nowrap(ui, label, 12.0, MUTED, false);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        trunc_label(ui, value, 12.0, INK, true);
                    });
                });
            }
            ui.add_space(12.0);
            heading(ui, &format!("Deaths ({})", p.deaths));
            for (t, killer) in p.death_log.iter().rev().take(10) {
                muted(ui, format!("{} — killed by {}", fmt_dur(t - snap.first_t), killer));
            }
        });
    });
    ui.add_space(16.0);
    card_frame(ui, st.card_progress(), |ui| {
        heading(ui, "Timeline — latest activations");
        ui.add_space(8.0);
        let mut acts: Vec<_> = p.activations.iter().collect();
        acts.sort_by(|a, b| b.t.partial_cmp(&a.t).unwrap());
        for a in acts.iter().take(60) {
            ui.horizontal(|ui| {
                muted(ui, fmt_dur(a.t - snap.first_t));
                st.power_icon(ui, &a.power);
                trunc_label(ui, a.power.clone(), 12.0, INK, false);
                muted(ui, a.category.to_string());
                if a.crit { ui.label(egui::RichText::new("CRIT").size(10.0).strong().color(GOLD)); }
                if a.flank { ui.label(egui::RichText::new("CA").size(10.0).strong().color(CA_BLUE)); }
                if a.deflected { ui.label(egui::RichText::new("DEFL").size(10.0).color(MUTED)); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    muted(ui, format!("{:.2}×", if a.base > 0.0 { a.damage / a.base } else { 0.0 }));
                    ui.label(fmt_short(a.damage));
                });
            });
        }
        if acts.is_empty() { muted(ui, "No categorized activations yet".into()); }
    });
}

fn amount_table(ui: &mut egui::Ui, st: &mut DashState,
                map: &HashMap<String, nw_core::AmountStats>, total: f64) {
    let mut rows: Vec<_> = map.iter().collect();
    rows.sort_by(|a, b| b.1.amount.partial_cmp(&a.1.amount).unwrap());
    if rows.is_empty() { muted(ui, "None".into()); return; }
    for (name, s) in rows.iter().take(12) {
        ui.horizontal(|ui| {
            st.power_icon(ui, name);
            trunc_label(ui, (*name).clone(), 12.0, INK, false);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                muted(ui, format!("{:.1}% · {} hits", if total > 0.0 { s.amount / total * 100.0 } else { 0.0 }, s.hits));
                ui.label(fmt_short(s.amount));
            });
        });
    }
}

fn encounters(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap) {
    let progress = st.progress();
    let fill_h = (ui.available_height() - 4.0).clamp(320.0, 2400.0);
    card_frame(ui, st.card_progress(), |ui| {
        ui.set_min_height(fill_h);
        ui.horizontal_wrapped(|ui| {
            heading(ui, "Encounters");
            ui.label(egui::RichText::new("Segment by").size(12.0).color(MUTED));
            for mode in [SegmentMode::Encounter, SegmentMode::Boss, SegmentMode::Min1,
                         SegmentMode::Min5, SegmentMode::Min15, SegmentMode::Session] {
                if chip(ui, mode.label(), st.segment == mode) { st.segment = mode; }
            }
        });
        let segs = segments(snap, st.segment);
        muted(ui, format!("{} segments · combat {} · leave /combatlog 1 on all day, segments stay bounded in RAM",
            segs.len(), fmt_dur(snap.combat_time())));
        ui.add_space(10.0);
        if !segs.is_empty() {
            let items: Vec<ChartItem> = segs.iter().rev().take(12).rev().enumerate()
                .map(|(i, (name, _, _, d, boss, _))| ChartItem {
                    label: name.clone(), value: *d,
                    color: if *boss { EMBER } else { palette(i) } }).collect();
            bar_chart(ui, &items, 170.0, progress);
            ui.add_space(12.0);
        }
        for (i, (name, s, e, d, boss, gap)) in segs.iter().rev().enumerate() {
            let width = ui.available_width();
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 44.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 10.0,
                if resp.hovered() { HOVER_BG } else if i % 2 == 1 { ZEBRA } else { SURFACE });
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(12.0, 6.0))));
            child.horizontal(|ui| {
                if *boss { ui.label("🔥"); }
                trunc_label(ui, name.clone(), 13.0, INK, true);
                if *gap > 5.0 { muted(ui, format!("idle {} before", fmt_dur(*gap))); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    muted(ui, format!("{} DPS", fmt_short(if e > s { d / (e - s) } else { 0.0 })));
                    ui.label(egui::RichText::new(fmt_short(*d)).strong());
                    muted(ui, fmt_dur(e - s));
                });
            });
            ui.add_space(2.0);
        }
        if segs.is_empty() { muted(ui, "No encounters yet — fight something.".into()); }
    });
}

fn diagnostics(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap) {
    let progress = st.progress();
    ui.columns(2, |cols| {
        card_frame(&mut cols[0], st.card_progress(), |ui| {
            ui.horizontal(|ui| {
                heading(ui, "Parse stats");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ghost_button(ui, "Export JSON") {
                        let c = diagnostics_json(snap);
                        do_export(st, "dpspulse-diagnostics.json", &c);
                    }
                    if ghost_button(ui, "Export CSV") {
                        let c = players_csv(snap);
                        do_export(st, "dpspulse-players.csv", &c);
                    }
                });
            });
            muted(ui, format!("Parsed {} · Dropped {} · Players {} · Encounters {}",
                fmt_full(snap.parsed as f64), fmt_full(snap.dropped as f64),
                snap.players.len(), snap.encounters.len()));
            ui.add_space(12.0);
            heading(ui, "Record types");
            ui.add_space(6.0);
            let items: Vec<ChartItem> = snap.types.iter().take(8).enumerate()
                .map(|(i, (k, v))| ChartItem { label: k.clone(), value: *v as f64, color: palette(i) }).collect();
            bar_chart(ui, &items, 160.0, progress);
            for (k, v) in &snap.types { ui.horizontal(|ui| {
                ui.label(k); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),
                    |ui| { ui.label(fmt_full(*v as f64)); }); }); }
            ui.add_space(12.0);
            heading(ui, "Flags");
            for (k, v) in &snap.flags { ui.horizontal(|ui| {
                ui.label(k); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),
                    |ui| { ui.label(fmt_full(*v as f64)); }); }); }
        });
        card_frame(&mut cols[1], st.card_progress(), |ui| {
            heading(ui, "Dropped line samples");
            if snap.dropped_samples.is_empty() { muted(ui, "None dropped 🎉".into()); }
            for s in &snap.dropped_samples {
                ui.label(egui::RichText::new(s).size(10.0).color(MUTED).monospace());
            }
            ui.add_space(12.0);
            heading(ui, "Unknown powers (not in power DB)");
            let mut unknown: Vec<(String, f64)> = Vec::new();
            for pl in &snap.players {
                for (name, s) in &pl.power_stats {
                    if powerdb::category(name, s.pet()) == "Unknown" {
                        unknown.push((format!("{} — {}", pl.name, name), s.damage));
                    }
                }
            }
            unknown.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
            if unknown.is_empty() { muted(ui, "None — every player power categorized".into()); }
            for (name, d) in unknown.iter().take(15) {
                ui.horizontal(|ui| {
                    trunc_label(ui, name.clone(), 12.0, INK, false);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        nowrap(ui, fmt_short(*d), 12.0, INK, true);
                    });
                });
            }
            ui.add_space(12.0);
            heading(ui, "About");
            muted(ui, "DPSPULSE native Rust dashboard. Icons: Official Neverwinter Wiki game art (Cryptic/Gearbox), unofficial fan tool. Browser dashboard remains optional secondary (Open Web Sync).".into());
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn snap_with(players: Vec<PlayerStats>) -> Snap {
        Snap { players, encounters: vec![], parsed: 10, dropped: 1,
            types: vec![("Damage".into(), 9)], flags: vec![],
            dropped_samples: vec!["bad \"line\"".into()], pets: vec![],
            first_t: 0.0, last_t: 83.0 }
    }
    fn player(name: &str, damage: f64) -> PlayerStats {
        let mut p = PlayerStats::default();
        p.name = name.into(); p.damage = damage; p.first_t = 0.0; p.last_t = 83.0;
        p.hits = 100; p.crits = 40; p.flanks = 70;
        p.power_stats.insert("Rapid Strike".into(), nw_core::PowerStats {
            damage: damage * 0.6, base: damage * 0.3, hits: 60, ..Default::default() });
        p.power_stats.insert("Forest Ghost".into(), nw_core::PowerStats {
            damage: damage * 0.4, base: damage * 0.2, hits: 5, ..Default::default() });
        p
    }
    #[test]
    fn fmt_and_norm() {
        assert_eq!(fmt_short(5_084_690_794.0), "5.1B");
        assert_eq!(fmt_full(13548.0), "13,548");
        assert_eq!(norm("Split the Sky"), "splitthesky");
        assert_eq!(fmt_dur(4061.0), "67m 41s");
    }
    #[test]
    fn combat_dps_dummy_fallback_not_zero() {
        let snap = snap_with(vec![player("DummyTester", 26_600_000.0)]);
        assert!((snap.combat_dps(26_600_000.0) - 320_481.0).abs() < 1000.0);
    }
    #[test]
    fn icon_pack_decodes() {
        let png = crate::icons::icon_png("classes-ranger").expect("ranger icon");
        assert!(decode_png(png).is_some());
        assert!(crate::icons::INDEX.len() >= 128);
    }
    #[test]
    fn build_in_staggers_and_finishes() {
        assert_eq!(stagger_progress(0.0, 0), 0.0);
        assert!(stagger_progress(0.2, 0) > stagger_progress(0.2, 3));
        assert_eq!(stagger_progress(5.0, 9), 1.0);
        assert_eq!(ease_out_cubic(2.0), 1.0);
    }
    #[test]
    fn kpi_tween_converges_without_overshoot() {
        let mut v = 0.0;
        for _ in 0..600 { v = tween_step(v, 1_000_000.0, 1.0 / 60.0); assert!(v <= 1_000_000.0); }
        assert_eq!(v, 1_000_000.0);
        assert_eq!(tween_step(5.0, 5.0, 0.016), 5.0);
    }
    #[test]
    fn shares_sum_to_one() {
        let s = share_fractions(&[50.0, 30.0, 20.0]);
        assert!((s.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        assert_eq!(share_fractions(&[0.0, 0.0]), vec![0.0, 0.0]);
    }
    #[test]
    fn category_totals_grouped() {
        let cats = category_totals(&player("A", 1000.0));
        assert_eq!(cats[0], ("At-Will", 600.0));
        assert!(cats.contains(&("Daily", 400.0)));
    }
    #[test]
    fn timing_potential_and_missed() {
        let mut p = player("A", 1000.0);
        let act = |t: f64, damage: f64, base: f64| nw_core::Activation {
            t, power: "Rapid Strike".into(), category: "At-Will",
            damage, base, crit: false, flank: true, deflected: false };
        p.activations = vec![act(0.0, 200.0, 100.0), act(10.0, 100.0, 100.0)];
        let rows = timing_rows(&p);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].casts, 2);
        assert_eq!(rows[0].avg_interval_s, 10.0);
        assert_eq!(rows[0].best_mult, 2.0);
        assert_eq!(rows[0].potential, 400.0);
        assert_eq!(rows[0].missed, 100.0);
    }
    #[test]
    fn positioning_from_activations() {
        let mut p = player("A", 1000.0);
        let act = |flank: bool, crit: bool, damage: f64| nw_core::Activation {
            t: 0.0, power: "Rapid Strike".into(), category: "At-Will",
            damage, base: damage, crit, flank, deflected: false };
        p.activations = vec![act(true, true, 300.0), act(false, false, 100.0)];
        let pos = positioning(&p);
        assert_eq!(pos.ca_damage_share, 0.75);
        assert_eq!(pos.ca_crit_rate, 1.0);
        assert_eq!(pos.non_ca_crit_rate, 0.0);
        assert_eq!(pos.by_category, vec![("At-Will", 0.5)]);
    }
    #[test]
    fn exports_csv_and_json() {
        let snap = snap_with(vec![player("Alpha, One", 1000.0), player("Beta", 500.0)]);
        let csv = players_csv(&snap);
        assert!(csv.starts_with(PLAYERS_CSV_HEADER));
        assert!(csv.contains("\"Alpha, One\""), "csv escapes commas: {csv}");
        let sel: HashSet<String> = ["Alpha, One".to_string(), "Beta".to_string()].into();
        let cmp = compare_csv(&snap, &sel);
        assert!(cmp.contains("Category,\"Alpha, One\",Beta"));
        assert!(cmp.contains("At-Will,600,300"));
        let json = diagnostics_json(&snap);
        assert!(json.contains("\"parsed\": 10"));
        assert!(json.contains("bad \\\"line\\\""), "json escapes quotes: {json}");
        assert!(player_powers_csv(&snap.players[0]).contains("Rapid Strike,At-Will"));
    }
    #[test]
    fn party_columns_fixed_no_overlap() {
        for w in [760.0f32, 900.0, 1100.0, 1800.0] {
            let cols = party_columns(w);
            let placed = fixed_columns(w - 16.0, &cols);
            for pair in placed.windows(2) { assert!(pair[0].2 <= pair[1].1 + 0.01, "{w} overlap"); }
            let total: f32 = cols.iter().map(|c| c.1).sum();
            assert!(w - 16.0 - total >= 300.0, "{w} name column too narrow: {}", w - 16.0 - total);
            assert!(cols.iter().any(|c| c.0 == "Combat DPS"));
        }
        assert!(party_columns(760.0).len() < party_columns(1800.0).len());
    }
    #[test]
    fn sort_players_by_key() {
        let snap = snap_with(vec![player("A", 100.0), player("B", 300.0)]);
        let mut rows = snap.players.clone();
        sort_players(&mut rows, &snap, "Damage", false);
        assert_eq!(rows[0].name, "B");
        sort_players(&mut rows, &snap, "Damage", true);
        assert_eq!(rows[0].name, "A");
    }
    #[test]
    fn rotation_show_filter() {
        let show: HashSet<&'static str> = ["Encounter"].into();
        assert!(rotation_visible("Encounter", &show));
        assert!(!rotation_visible("Daily", &show));
        assert_eq!(SHOW_CATS.len(), 9);
    }
}
