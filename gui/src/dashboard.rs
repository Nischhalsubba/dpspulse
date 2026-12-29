//! Native egui dashboard — entire NW Hub-style breakdown inside the exe.
//! No browser, no webview: Rust + egui painter, Inter.
//! Approved OpenUI design (openui/design-preview.jsx): enterprise
//! navy/indigo/teal/amber; light page #edf1f7, ink #0f1b2d, accent
//! #4f46e5; dark page #0b1220, surface #111a2e, accent #818cf8.
//! Rectangular segmented controls + radius-8 chips (NO pills), radius-16
//! cards, left tree nav (Overview/Combat/Advanced), breadcrumbs.
use eframe::egui;
use nw_core::{powerdb, Aggregator, EncPlayer, Encounter, EncounterClass, EncounterOutcome, PlayerStats};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

pub const BG: egui::Color32 = egui::Color32::from_rgb(237, 241, 247); // #edf1f7
pub const SURFACE: egui::Color32 = egui::Color32::WHITE;
pub const BORDER: egui::Color32 = egui::Color32::from_rgb(216, 222, 233);
pub const INK: egui::Color32 = egui::Color32::from_rgb(15, 27, 45); // #0f1b2d
pub const MUTED: egui::Color32 = egui::Color32::from_rgb(71, 85, 105); // slate-600, AA on white/page
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(79, 70, 229); // #4f46e5 light accent
pub const EMBER: egui::Color32 = egui::Color32::from_rgb(245, 158, 11); // #f59e0b amber
pub const GOOD: egui::Color32 = egui::Color32::from_rgb(4, 120, 87); // #047857
pub const GOLD: egui::Color32 = egui::Color32::from_rgb(180, 83, 9); // #b45309
pub const CA_BLUE: egui::Color32 = egui::Color32::from_rgb(2, 132, 199);
const HOVER_BG: egui::Color32 = egui::Color32::from_rgb(238, 242, 255);
const ZEBRA: egui::Color32 = egui::Color32::from_rgb(248, 250, 252);
/// OpenUI-ish categorical palette (indigo first).
pub const PALETTE: [egui::Color32; 10] = [
    egui::Color32::from_rgb(79, 70, 229),   // indigo #4f46e5
    egui::Color32::from_rgb(13, 148, 136),  // teal #0d9488
    egui::Color32::from_rgb(245, 158, 11),  // amber #f59e0b
    egui::Color32::from_rgb(225, 29, 99),   // #e11d63
    egui::Color32::from_rgb(2, 132, 199),   // #0284c7
    egui::Color32::from_rgb(234, 88, 12),   // #ea580c
    egui::Color32::from_rgb(124, 58, 237),  // #7c3aed
    egui::Color32::from_rgb(8, 145, 178),   // #0891b2
    egui::Color32::from_rgb(100, 116, 139), // slate
    egui::Color32::from_rgb(180, 83, 9),    // brown/amber-700
];
pub fn palette(i: usize) -> egui::Color32 { PALETTE[i % PALETTE.len()] }

/// Visible keyboard focus ring for painter rows (Tab navigation).
fn focus_ring(ui: &egui::Ui, rect: egui::Rect, resp: &egui::Response) {
    if resp.has_focus() {
        ui.painter().rect_stroke(rect.shrink(1.0), 8.0,
            egui::Stroke::new(2.0_f32, th_accent()),
            egui::StrokeKind::Inside);
    }
}
/// Consistent empty state: icon, title, what-to-do-next (never blank).
fn empty_state(ui: &mut egui::Ui, icon: &str, title: &str, body: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(16.0);
        ui.label(egui::RichText::new(icon).size(28.0).color(th_accent()));
        ui.add_space(8.0);
        ui.label(egui::RichText::new(title).size(16.0).strong().color(th_ink()));
        ui.add_space(8.0);
        ui.label(egui::RichText::new(body).size(14.0).color(th_muted()));
        ui.add_space(16.0);
    });
}

// ---------- theme (OpenUI light default, dark toggle; overlay stays dark) ----------
use std::sync::atomic::{AtomicBool, Ordering};
static DARK: AtomicBool = AtomicBool::new(false);
pub fn set_dark(dark: bool) { DARK.store(dark, Ordering::SeqCst); }
pub fn is_dark() -> bool { DARK.load(Ordering::SeqCst) }
fn rgb(r: u8, g: u8, b: u8) -> egui::Color32 { egui::Color32::from_rgb(r, g, b) }
pub fn th_bg() -> egui::Color32 { if is_dark() { rgb(11, 18, 32) } else { BG } } // dark #0b1220
pub fn th_surface() -> egui::Color32 { if is_dark() { rgb(17, 26, 46) } else { SURFACE } } // dark #111a2e
pub fn th_border() -> egui::Color32 { if is_dark() { rgb(51, 65, 85) } else { BORDER } }
pub fn th_ink() -> egui::Color32 { if is_dark() { rgb(241, 245, 249) } else { INK } } // dark #f1f5f9
pub fn th_muted() -> egui::Color32 { if is_dark() { rgb(148, 163, 184) } else { MUTED } }
#[allow(dead_code)] // theme token, parity with th_accent_ink
pub fn th_on_ink() -> egui::Color32 { if is_dark() { rgb(11, 18, 32) } else { egui::Color32::WHITE } }
/// Theme accent: #4f46e5 light, #818cf8 dark (approved preview tokens).
pub fn th_accent() -> egui::Color32 { if is_dark() { rgb(129, 140, 248) } else { ACCENT } }
pub fn th_accent_ink() -> egui::Color32 { if is_dark() { rgb(11, 18, 32) } else { egui::Color32::WHITE } }
pub fn th_amber() -> egui::Color32 { if is_dark() { rgb(251, 191, 36) } else { EMBER } } // #fbbf24 / #f59e0b
/// Amber as TEXT: #b45309 light (AA on white; #f59e0b is fill/outline only).
pub fn th_amber_text() -> egui::Color32 { if is_dark() { rgb(251, 191, 36) } else { GOLD } }
pub fn th_teal() -> egui::Color32 { if is_dark() { rgb(45, 212, 191) } else { GOOD } } // text-safe teal both modes
pub fn th_hover() -> egui::Color32 { if is_dark() { rgb(30, 41, 59) } else { HOVER_BG } }
pub fn th_zebra() -> egui::Color32 { if is_dark() { rgb(15, 23, 42) } else { ZEBRA } }
pub fn th_chart_bg() -> egui::Color32 { if is_dark() { rgb(15, 23, 42) } else { rgb(230, 235, 242) } } // section band / grid #e6ebf2
pub fn th_grid() -> egui::Color32 { if is_dark() { rgb(51, 65, 85) } else { rgb(230, 235, 242) } }
pub fn th_track() -> egui::Color32 { if is_dark() { rgb(51, 65, 85) } else { rgb(226, 232, 240) } }
pub fn th_sel_bg() -> egui::Color32 { if is_dark() { rgb(30, 27, 75) } else { rgb(238, 242, 255) } }
pub fn th_shadow() -> egui::Color32 {
    // BUGFIX 2026-12-28: light branch previously called th_shadow() itself
    // (infinite recursion) — first light-mode frame never finished, window
    // blank + "Not Responding". Must return a concrete color both modes.
    if is_dark() { egui::Color32::from_rgba_unmultiplied(0, 0, 0, 90) }
    else { egui::Color32::from_rgba_unmultiplied(15, 23, 42, 18) }
}
/// THE one Combat DPS denominator label, used everywhere native.
pub const COMBAT_DPS_LABEL: &str = "Combat DPS = damage / player in-combat encounter time";
pub const DEBUFF_APPROX_LABEL: &str = "approx \u{2014} debuffs not in log";


#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tab { Dashboard, Players, Compare, Rotation, Encounters, Diagnostics, Exports }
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
    ("Procs", "Proc"), ("Pets", "Pet"), ("Unknown", "Unknown"),
];

pub struct DashState {
    pub tab: Tab,
    pub segment: SegmentMode,
    pub selected_player: Option<String>,
    pub split_pets: bool,
    textures: HashMap<String, Option<egui::TextureHandle>>,
    icon_decodes_this_frame: usize,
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
    // theme / nav (persist for the session in DashState)
    pub dark: bool,
    pub fewer_tabs: bool,
    pub show_more_tabs: bool,
    pub left_rail: bool,
    // focus rescope (player detail / compare) + encounter multi-filter
    pub focus_enc: Option<usize>,
    pub show_non_boss: bool,
    pub compare_focus_enc: Option<usize>,
    pub compare_show_non_boss: bool,
    pub enc_filter: HashSet<usize>,
    pub selected_pet: Option<(String, String)>,
    // rotation
    pub rot_pan: f32,
    pub show_dot: bool,
    // compare subtabs
    pub compare_subtab: CompareSubtab,
    pub compare_act_cat: Option<&'static str>,
    // player detail
    pub detail_more: bool,
    pub timeline_buffs: bool,
    pub timeline_chip: &'static str,
    pub dmg_cat_filter: Option<&'static str>,
    pub drill_power: Option<String>,
    pub timing_include_encounter: bool,
    // encounters: class filter + mob-type search + expanded breakdown
    pub enc_class_filter: Option<&'static str>,
    pub mob_query: String,
    pub expanded_enc: Option<usize>,
    // left-nav accordion open groups + player-detail section filter
    pub nav_open: HashSet<&'static str>,
    pub detail_section: Option<&'static str>,
    // NW Hub sweep: debuff engine + positioning + encounters + a11y
    pub debuff: nw_core::DebuffSettings,
    pub ca_mult: f64,
    pub enc_combined: HashSet<usize>,
    pub enc_split: HashMap<usize, (f64, f64)>, // idx -> (split t, damage before)
    pub enc_window_filter: Option<(f64, f64, String)>,
    pub compare_act_power: Option<String>,
    pub ui_scale: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CompareSubtab { Timeline, Category, Activations, Powers, PerEncounter }
impl CompareSubtab {
    pub fn label(self) -> &'static str {
        match self { Self::Timeline => "DPS Timeline", Self::Category => "Category Totals",
            Self::Activations => "Activations", Self::Powers => "Powers",
            Self::PerEncounter => "Per-Encounter" }
    }
    pub const ALL: [CompareSubtab; 5] = [Self::Timeline, Self::Category,
        Self::Activations, Self::Powers, Self::PerEncounter];
}

/// Top tabs visible under the fewer-tabs toggle. Fewer = Players/Encounters
/// (+ Compare/Rotation/Diagnostics/Dashboard behind the "+N more" chip);
/// the 7 hidden NW Hub tabs are Diagnostics + Healing/Damage Taken/
/// Shielding/Timing/Positioning/Other in player detail (see detail_more).
pub fn visible_top_tabs(fewer: bool, expanded: bool) -> Vec<Tab> {
    if fewer && !expanded { vec![Tab::Dashboard, Tab::Players, Tab::Encounters] }
    else { vec![Tab::Dashboard, Tab::Players, Tab::Encounters, Tab::Compare,
                Tab::Rotation, Tab::Diagnostics, Tab::Exports] }
}
pub fn hidden_tab_count(fewer: bool, expanded: bool) -> usize {
    if fewer && !expanded { 4 } else { 0 }
}
impl Default for DashState {
    fn default() -> Self { Self { tab: Tab::Dashboard, segment: SegmentMode::Encounter,
        selected_player: None, split_pets: false, textures: HashMap::new(), icon_decodes_this_frame: 0,
        compare: HashSet::new(),
        show_cats: ["Encounter", "Daily", "Artifact", "Mount", "Belt"].into_iter().collect(),
        rot_zoom: 1.0, anim_start: Instant::now(), last_tab: Tab::Dashboard,
        had_data: false, card_idx: 0, tweens: HashMap::new(),
        last_frame: Instant::now(), dt: 0.016, export_msg: None,
        sort_key: "Damage", sort_asc: false, pets_included: true,
        dark: false, fewer_tabs: false, show_more_tabs: false, left_rail: true,
        focus_enc: None, show_non_boss: false, compare_focus_enc: None,
        compare_show_non_boss: false, enc_filter: HashSet::new(), selected_pet: None,
        rot_pan: 0.0, show_dot: false, compare_subtab: CompareSubtab::Timeline,
        compare_act_cat: None, detail_more: false, timeline_buffs: false,
        timeline_chip: "All", dmg_cat_filter: None, drill_power: None,
        timing_include_encounter: false, enc_class_filter: None,
        mob_query: String::new(), expanded_enc: None,
        nav_open: ["Overview", "Combat", "Advanced"].into_iter().collect(),
        detail_section: None, debuff: nw_core::DebuffSettings::default(),
        ca_mult: 1.15, enc_combined: HashSet::new(), enc_split: HashMap::new(),
        enc_window_filter: None, compare_act_power: None, ui_scale: 1.0 } }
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
    /// Diagnostics: entity counts + precomputed improvement bundle
    /// (Snap clones fields, it does not hold the Aggregator).
    pub entity_counts: Vec<(String, u64)>,
    pub bundle_json: String,
    /// Archived per-encounter per-player aggregates (exact focus rescope
    /// for archived encounters; live encounters rescope by time window).
    pub enc_players: Vec<HashMap<String, EncPlayer>>,
    /// Player in-combat encounter time (the Combat DPS denominator).
    pub combat_time_by_player: HashMap<String, f64>,
}
impl Snap {
    pub fn empty() -> Self {
        Self { players: vec![], encounters: vec![], parsed: 0, dropped: 0,
            types: vec![], flags: vec![], dropped_samples: vec![], pets: vec![],
            first_t: 0.0, last_t: 0.0, entity_counts: vec![], bundle_json: String::new(),
            enc_players: vec![], combat_time_by_player: HashMap::new() }
    }
    #[allow(dead_code)] // convenience for tests/tools; worker uses from_agg_bundle
    pub fn from_agg(agg: &Aggregator) -> Self { Self::from_agg_bundle(agg, false) }
    /// Bundle JSON is diagnostics-only and comparatively expensive: build it
    /// only when the Diagnostics tab asks (background snapshot worker).
    pub fn from_agg_bundle(agg: &Aggregator, include_bundle: bool) -> Self {
        let mut players: Vec<PlayerStats> = agg.sorted_players().into_iter().cloned().collect();
        players.retain(|p| p.damage > 0.0 || p.healing > 0.0);
        let mut types: Vec<_> = agg.types.iter().map(|(k, v)| (k.clone(), *v)).collect();
        types.sort_by(|a, b| b.1.cmp(&a.1));
        let mut flags: Vec<_> = agg.flags.iter().map(|(k, v)| (k.clone(), *v)).collect();
        flags.sort_by(|a, b| b.1.cmp(&a.1));
        let mut pets: Vec<_> = agg.pets.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        pets.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
        let encounters = agg.encounters();
        let mut entity_counts: Vec<_> = agg.entity_counts.iter()
            .map(|(k, v)| (k.clone(), *v)).collect();
        entity_counts.sort_by(|a, b| b.1.cmp(&a.1));
        let combat_time_by_player = players.iter().map(|pl| {
            (pl.key(), player_combat_time(pl, &encounters))
        }).collect();
        Self { players, encounters, parsed: agg.parsed, dropped: agg.dropped,
            types, flags, dropped_samples: agg.dropped_samples.clone(), pets,
            first_t: agg.first_t, last_t: agg.last_t, entity_counts,
            bundle_json: if include_bundle { nw_core::diagnostics_bundle_json(agg) } else { String::new() },
            enc_players: agg.archived_enc_players.clone(),
            combat_time_by_player }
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
    /// Combat DPS for one player: damage / that player's in-combat
    /// encounter time (COMBAT_DPS_LABEL everywhere).
    pub fn combat_dps_player(&self, p: &PlayerStats) -> f64 {
        let t = self.combat_time_by_player.get(&p.key()).cloned()
            .filter(|t| *t > 0.0).unwrap_or_else(|| self.combat_time());
        if t > 0.0 { p.damage / t } else { 0.0 }
    }
    pub fn player_combat_time_of(&self, name: &str) -> f64 {
        self.combat_time_by_player.get(name).cloned()
            .filter(|t| *t > 0.0).unwrap_or_else(|| self.combat_time())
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
/// Streaming build-in: card `idx` starts 40ms after the previous,
/// 320ms ease-out (motion budget 200-400ms everywhere).
pub fn stagger_progress(elapsed_s: f32, idx: usize) -> f32 {
    ease_out_cubic((elapsed_s - idx as f32 * 0.04) / 0.32)
}
/// Exponential KPI number tween toward target (frame-rate independent).
pub fn tween_step(cur: f64, target: f64, dt: f32) -> f64 {
    if (target - cur).abs() <= target.abs().max(1.0) * 0.0005 { return target; }
    cur + (target - cur) * (1.0 - (-dt.max(0.0) * 9.0).exp() as f64) // ~95% in 330ms
}
pub fn share_fractions(values: &[f64]) -> Vec<f64> {
    let total: f64 = values.iter().map(|v| v.max(0.0)).sum();
    if total <= 0.0 { return vec![0.0; values.len()]; }
    values.iter().map(|v| v.max(0.0) / total).collect()
}


// ---------- focus windows / rescope (pure, tested) ----------
pub fn in_windows(t: f64, windows: &[(f64, f64)]) -> bool {
    windows.iter().any(|(a, b)| t >= *a && t <= *b)
}
/// Sum of durations of encounters the player actually dealt damage in
/// (raw hits, falling back to activations, then all encounters).
/// Dummy/no-encounter fallback: active span, so Combat DPS is never 0
/// while damage exists.
pub fn player_combat_time(p: &PlayerStats, encounters: &[Encounter]) -> f64 {
    if encounters.is_empty() { return (p.last_t - p.first_t).max(0.0); }
    let active: Vec<&Encounter> = encounters.iter().filter(|e| {
        p.raw_hits.iter().any(|h| h.t >= e.start && h.t <= e.end)
            || p.activations.iter().any(|a| a.t >= e.start && a.t <= e.end)
    }).collect();
    if active.is_empty() {
        // No timed hits (e.g. healing-only / capped): all encounter time.
        return encounters.iter().map(|e| e.duration()).sum();
    }
    active.iter().map(|e| e.duration()).sum()
}
/// Windows for a focus selection; None = whole parse. Encounter
/// multi-filter (enc_filter) wins when non-empty.
pub fn focus_windows(snap: &Snap, focus_enc: Option<usize>,
                     enc_filter: &HashSet<usize>) -> Option<Vec<(f64, f64)>> {
    focus_windows_custom(snap, focus_enc, enc_filter, None)
}
pub fn focus_windows_custom(snap: &Snap, focus_enc: Option<usize>,
                     enc_filter: &HashSet<usize>,
                     custom: Option<(f64, f64)>) -> Option<Vec<(f64, f64)>> {
    if let Some((a, b)) = custom { return Some(vec![(a, b)]); }
    if !enc_filter.is_empty() {
        let mut idx: Vec<usize> = enc_filter.iter().cloned().collect();
        idx.sort();
        return Some(idx.iter().filter_map(|i| snap.encounters.get(*i))
            .map(|e| (e.start, e.end)).collect());
    }
    focus_enc.and_then(|i| snap.encounters.get(i)).map(|e| vec![(e.start, e.end)])
}
/// THE Combat DPS denominator for a scope: whole parse = player's
/// in-combat encounter time; focused/filtered = sum of the exact time
/// windows the damage was rescoped to. Never mix the two (NW Hub bug:
/// focused damage over whole-parse time, or vice versa).
pub fn scoped_combat_time(snap: &Snap, p: &PlayerStats,
                          windows: Option<&[(f64, f64)]>) -> f64 {
    match windows {
        Some(w) => w.iter().map(|(a, b)| (b - a).max(0.0)).sum::<f64>().max(1.0),
        None => snap.player_combat_time_of(&p.key()).max(1.0),
    }
}
/// Rescope one player to time windows. Exact for damage/powers/hits/
/// deaths/timeline from raw hits + activations AND for healing/
/// shielding/taken totals + breakdowns from timestamped core events
/// (approx only when a per-player cap overflowed — see
/// `PlayerStats::rescope_exact`). `enc` (archived EncPlayer) overrides
/// every aggregate exactly when present.
pub fn scope_player(p: &PlayerStats, windows: Option<&[(f64, f64)]>,
                    enc: Option<&EncPlayer>) -> PlayerStats {
    let Some(windows) = windows else { return p.clone() };
    let mut out = p.clone();
    out.activations.retain(|a| in_windows(a.t, windows));
    out.raw_hits.retain(|h| in_windows(h.t, windows));
    out.death_log.retain(|(t, _)| in_windows(*t, windows));
    out.deaths = out.death_log.len() as u64;
    out.heal_events.retain(|e| in_windows(e.t, windows));
    out.shield_events.retain(|e| in_windows(e.t, windows));
    out.taken_events.retain(|e| in_windows(e.t, windows));
    out.healing = out.heal_events.iter().map(|e| e.amount).sum();
    out.shielded = out.shield_events.iter().map(|e| e.amount).sum();
    out.incoming = out.taken_events.iter().map(|e| e.amount).sum();
    out.healing_powers.clear();
    for e in &out.heal_events {
        let st = out.healing_powers.entry(e.power.clone()).or_default();
        st.amount += e.amount; st.hits += 1; st.max = st.max.max(e.amount);
    }
    out.shielding_powers.clear();
    for e in &out.shield_events {
        let st = out.shielding_powers.entry(e.power.clone()).or_default();
        st.amount += e.amount; st.hits += 1; st.max = st.max.max(e.amount);
    }
    out.taken_by_source.clear();
    out.taken_by_type.clear();
    for e in &out.taken_events {
        let st = out.taken_by_source.entry((e.source.clone(), e.power.clone())).or_default();
        st.damage += e.amount; st.hits += 1; st.max = st.max.max(e.amount);
        let st = out.taken_by_type.entry(e.kind.clone()).or_default();
        st.damage += e.amount; st.hits += 1; st.max = st.max.max(e.amount);
    }
    // timeline/incoming buckets are rescoped by the caller via
    // scope_timeline (bucket origin = snap.first_t).
    if let Some(enc) = enc {
        out.damage = enc.damage; out.hits = enc.hits;
        out.crits = enc.crits; out.flanks = enc.flanks;
        out.healing = enc.healing; out.deaths = enc.deaths;
        out.shielded = enc.shielded; out.incoming = enc.incoming;
        out.healing_powers = enc.healing_powers.clone();
        out.shielding_powers = enc.shielding_powers.clone();
        out.taken_by_source = enc.taken_by_source.clone();
        out.taken_by_type = enc.taken_by_type.clone();
        out.power_stats = enc.powers.clone();
        out.max_hit = enc.powers.values().map(|s| s.max).fold(0.0, f64::max);
        return out;
    }
    if !p.raw_hits.is_empty() {
        out.damage = 0.0; out.hits = 0; out.crits = 0; out.flanks = 0;
        out.max_hit = 0.0; out.max_hit_power = String::new();
        out.power_stats.clear();
        let (mut mult_sum, mut mult_n) = (0.0, 0u64);
        for h in &out.raw_hits {
            out.damage += h.applied; out.hits += 1;
            if h.crit { out.crits += 1; }
            if h.flank { out.flanks += 1; }
            if h.applied > out.max_hit {
                out.max_hit = h.applied; out.max_hit_power = h.power.clone();
            }
            if h.base > 0.0 { mult_sum += h.applied / h.base; mult_n += 1; }
            let pet_majority = p.power_stats.get(&h.power).map(|s| s.pet()).unwrap_or(false);
            let st = out.power_stats.entry(h.power.clone()).or_default();
            st.damage += h.applied; st.base += h.base; st.hits += 1;
            if h.crit { st.crits += 1; }
            if h.flank { st.flanks += 1; }
            if h.applied > st.max { st.max = h.applied; }
            if pet_majority { st.pet_damage += h.applied; st.pet_hits += 1; }
        }
        out.mult_sum = mult_sum; out.mult_n = mult_n;
    } else {
        // No raw hits: rescope from activations (categorized only, approx).
        out.damage = out.activations.iter().map(|a| a.damage).sum();
        out.hits = out.activations.iter().map(|a| a.hits).sum();
        out.crits = out.activations.iter().filter(|a| a.crit).count() as u64;
        out.flanks = out.activations.iter().filter(|a| a.flank).count() as u64;
        out.power_stats.clear();
        for a in &out.activations {
            let st = out.power_stats.entry(a.power.clone()).or_default();
            st.damage += a.damage; st.base += a.base; st.hits += a.hits.max(1);
            if a.crit { st.crits += 1; }
            if a.flank { st.flanks += 1; }
            if a.damage > st.max { st.max = a.damage; }
        }
    }
    out
}
/// Zero 5s timeline buckets outside windows (bucket i starts first_t+5i).
pub fn scope_timeline(buckets: &[f64], first_t: f64, windows: &[(f64, f64)]) -> Vec<f64> {
    buckets.iter().enumerate().map(|(i, v)| {
        let t = first_t + i as f64 * 5.0;
        if windows.iter().any(|(a, b)| t + 5.0 > *a && t < *b) { *v } else { 0.0 }
    }).collect()
}
pub fn outcome_label(e: &Encounter) -> &'static str {
    match e.outcome {
        EncounterOutcome::KillDetected => "Kill detected",
        EncounterOutcome::WipeDetected => "Wipe detected",
        EncounterOutcome::Unknown => "Outcome unknown",
    }
}
/// Split Pets: owner rows reduced by their pets' damage/hits/crits/CA,
/// pet rows interleaved, all sorted by damage desc.
/// Row = (is_pet, owner, display name, damage, hits).
pub fn split_pet_rows(snap: &Snap) -> Vec<(bool, String, String, f64, u64)> {
    let mut pet_by_owner: HashMap<&str, (f64, u64)> = HashMap::new();
    for ((owner, _), s) in &snap.pets {
        let e = pet_by_owner.entry(owner.as_str()).or_default();
        e.0 += s.damage; e.1 += s.hits;
    }
    let mut rows: Vec<(bool, String, String, f64, u64)> = snap.players.iter().map(|p| {
        let (pd, ph) = pet_by_owner.get(p.key().as_str()).cloned().unwrap_or((0.0, 0));
        (false, p.key(), p.name.clone(),
         (p.damage - pd).max(0.0), p.hits.saturating_sub(ph))
    }).collect();
    for ((owner, pet), s) in &snap.pets {
        rows.push((true, owner.clone(), pet.clone(), s.damage, s.hits));
    }
    rows.sort_by(|a, b| b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal));
    rows
}
/// Signed offset from t to the nearest approx debuff window:
/// 0 inside, negative = window starts in |x|s, positive = ended xs ago.
/// None when no window within +/-15s (NW Hub timing window).
pub fn nearest_window_offset(t: f64, windows: &[(f64, f64)]) -> Option<f64> {
    nearest_window_offset_w(t, windows, 15.0)
}
pub fn nearest_window_offset_w(t: f64, windows: &[(f64, f64)], reach_s: f64) -> Option<f64> {
    let mut best: Option<f64> = None;
    for (a, b) in windows {
        let off = if t >= *a && t <= *b { 0.0 }
                  else if t < *a { t - *a } else { t - *b };
        if off.abs() <= reach_s
            && best.map(|x: f64| off.abs() < x.abs()).unwrap_or(true) {
            best = Some(off);
        }
    }
    best
}
pub fn amount_csv(map: &HashMap<String, nw_core::AmountStats>, total: f64) -> String {
    let mut rows: Vec<_> = map.iter().collect();
    rows.sort_by(|a, b| b.1.amount.partial_cmp(&a.1.amount).unwrap());
    let mut s = String::from("Power,Hits,Amount,Share%,Avg,Max\n");
    for (name, st) in rows {
        s.push_str(&format!("{},{},{:.0},{:.1},{:.0},{:.0}\n", csv_escape(name), st.hits,
            st.amount, if total > 0.0 { st.amount / total * 100.0 } else { 0.0 },
            if st.hits > 0 { st.amount / st.hits as f64 } else { 0.0 }, st.max));
    }
    s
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
    /// Mean signed offset to nearest approx debuff window (casts within
    /// +/-15s only); None when no cast had a window that close.
    pub avg_offset_s: Option<f64>,
    pub in_window_casts: usize,
}
/// Timing: per-power cast cadence + +/-15s approx debuff-window analysis.
/// Potential re-prices base damage at the power's best in-window
/// multiplier (fallback: best observed). Approx — debuffs not in log,
/// not the NW Hub model. Encounter powers excluded unless included
/// (NW Hub "Include Encounter powers" unchecked by default).
pub fn timing_rows_windowed(p: &PlayerStats, windows: &[(f64, f64)],
                            include_encounter: bool) -> Vec<TimingRow> {
    timing_rows_settings(p, windows, include_encounter, 15.0)
}
pub fn timing_rows_settings(p: &PlayerStats, windows: &[(f64, f64)],
                            include_encounter: bool, reach_s: f64) -> Vec<TimingRow> {
    let mut by: HashMap<&str, Vec<&nw_core::Activation>> = HashMap::new();
    for a in &p.activations {
        if a.category == "Encounter" && !include_encounter { continue; }
        by.entry(a.power.as_str()).or_default().push(a);
    }
    let mut rows: Vec<TimingRow> = by.into_iter().map(|(power, mut acts)| {
        acts.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap());
        let casts = acts.len();
        let avg_interval_s = if casts > 1 {
            (acts[casts - 1].t - acts[0].t) / (casts - 1) as f64
        } else { 0.0 };
        let (mut dmg, mut base, mut best, mut best_in) = (0.0, 0.0, 0.0f64, 0.0f64);
        let (mut off_sum, mut off_n, mut in_window) = (0.0, 0usize, 0usize);
        for a in &acts {
            dmg += a.damage; base += a.base;
            if a.base > 0.0 { best = best.max(a.damage / a.base); }
            if let Some(off) = nearest_window_offset_w(a.t, windows, reach_s) {
                off_sum += off; off_n += 1;
                if off == 0.0 {
                    in_window += 1;
                    if a.base > 0.0 { best_in = best_in.max(a.damage / a.base); }
                }
            }
        }
        let avg_mult = if base > 0.0 { dmg / base } else { 0.0 };
        let price = if best_in > 0.0 { best_in } else { best };
        let potential = if price > 0.0 { base * price } else { dmg };
        TimingRow { power: power.to_string(), category: acts[0].category, casts,
            avg_interval_s, avg_mult, best_mult: price, damage: dmg,
            potential, missed: (potential - dmg).max(0.0),
            avg_offset_s: if off_n > 0 { Some(off_sum / off_n as f64) } else { None },
            in_window_casts: in_window }
    }).collect();
    rows.sort_by(|a, b| b.missed.partial_cmp(&a.missed).unwrap());
    rows
}
/// Back-compat: no windows, encounter powers included (tests).
#[allow(dead_code)]
pub fn timing_rows(p: &PlayerStats) -> Vec<TimingRow> {
    timing_rows_windowed(p, &[], true)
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

/// Positioning potential at an editable CA multiplier (default 1.15,
/// NW Hub): non-CA cast damage re-priced as if it had Combat Advantage.
/// (actual, potential, missed, ca_attributable) over activations.
pub fn positioning_potential(p: &PlayerStats, ca_mult: f64) -> (f64, f64, f64, f64) {
    let m = ca_mult.clamp(1.0, 2.0);
    let (mut actual, mut potential, mut attributable) = (0.0, 0.0, 0.0);
    for a in &p.activations {
        actual += a.damage;
        if a.flank {
            potential += a.damage;
            attributable += a.damage - a.damage / m;
        } else {
            potential += a.damage * m;
        }
    }
    (actual, potential, (potential - actual).max(0.0), attributable)
}
/// Party sort (NW Hub sortable columns), pure + tested.
pub fn sort_players(players: &mut [PlayerStats], snap: &Snap, key: &str, asc: bool) {
    let val = |p: &PlayerStats| -> f64 {
        let span = (p.last_t - p.first_t).max(1.0);
        match key {
            "DPS" => p.damage / span,
            "Combat DPS" => snap.combat_dps_player(p),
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
pub fn visible_activations<'a>(pl: &'a PlayerStats, show: &HashSet<&'static str>,
                               show_dot: bool) -> Vec<&'a nw_core::Activation> {
    pl.activations.iter().filter(|a|
        rotation_visible(a.category, show) && (show_dot || !a.dot)).collect()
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
        p.damage / span, snap.combat_dps_player(p), p.hits,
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
    let chosen: Vec<&PlayerStats> = snap.players.iter().filter(|p| selected.contains(&p.key())).collect();
    let mut s = String::from(PLAYERS_CSV_HEADER); s.push('\n');
    for p in &chosen { s.push_str(&player_csv_row(snap, p)); s.push('\n'); }
    s.push_str("\nCategory");
    for p in &chosen { s.push(','); s.push_str(&csv_escape(&p.name)); }
    s.push('\n');
    let mut cats: Vec<&'static str> = Vec::new();
    for p in &chosen { for (c, _) in category_totals(p) { if !cats.contains(&c) { cats.push(c); } } }
    for c in &cats {
        s.push_str(c);
        for p in &chosen {
            let v = category_totals(p).iter().find(|(k, _)| k == c).map(|(_, v)| *v).unwrap_or(0.0);
            s.push_str(&format!(",{v:.0}"));
        }
        s.push('\n');
    }
    // Powers side-by-side (same rows as the Powers subtab).
    s.push_str("\nPower");
    for p in &chosen { s.push(','); s.push_str(&csv_escape(&p.name)); }
    s.push('\n');
    let mut names: Vec<String> = Vec::new();
    for p in &chosen { for n in p.power_stats.keys() {
        if !names.contains(n) { names.push(n.clone()); } } }
    names.sort_by(|a, b| {
        let sum = |n: &String| chosen.iter().filter_map(|p| p.power_stats.get(n))
            .map(|x| x.damage).sum::<f64>();
        sum(b).partial_cmp(&sum(a)).unwrap_or(std::cmp::Ordering::Equal) });
    for n in &names {
        s.push_str(&csv_escape(n));
        for p in &chosen {
            s.push_str(&format!(",{:.0}",
                p.power_stats.get(n).map(|x| x.damage).unwrap_or(0.0)));
        }
        s.push('\n');
    }
    // Per-encounter damage (raw hits in window, activations fallback).
    s.push_str("\nEncounter,Outcome,DurationSec");
    for p in &chosen { s.push(','); s.push_str(&csv_escape(&p.name)); }
    s.push('\n');
    for (i, e) in snap.encounters.iter().enumerate() {
        s.push_str(&format!("#{},{},{:.0}", i + 1,
            csv_escape(&format!("{} {}", e.top_target, outcome_label(e))),
            e.duration()));
        for p in &chosen {
            let dmg: f64 = if !p.raw_hits.is_empty() {
                p.raw_hits.iter().filter(|h| h.t >= e.start && h.t <= e.end)
                    .map(|h| h.applied).sum()
            } else {
                p.activations.iter().filter(|a| a.t >= e.start && a.t <= e.end)
                    .map(|a| a.damage).sum()
            };
            s.push_str(&format!(",{dmg:.0}"));
        }
        s.push('\n');
    }
    s
}
/// Encounters CSV export (cards incl. outcome/deaths/mob types).
pub fn encounters_csv(snap: &Snap) -> String {
    let mut s = String::from("Encounter,Class,Outcome,DurationSec,Damage,DPS,PlayerDeaths,BossKilled,TopTarget,ExtraMobTypes,MobTypes\n");
    for (i, e) in snap.encounters.iter().enumerate() {
        let mobs = e.targets.iter().map(|t| t.type_label()).collect::<Vec<_>>().join("; ");
        s.push_str(&format!("{},{},{},{:.0},{:.0},{:.0},{},{},{},{},{}\n",
            i + 1, e.class_label(), outcome_label(e), e.duration(), e.damage,
            if e.duration() > 0.0 { e.damage / e.duration() } else { 0.0 },
            e.player_deaths, e.boss_killed, csv_escape(&e.top_target),
            e.extra, csv_escape(&mobs)));
    }
    s
}
/// Timing + cooldown-efficiency CSV for one player.
pub fn timing_csv(p: &PlayerStats, windows: &[(f64, f64)],
                  include_encounter: bool, reach_s: f64) -> String {
    let mut s = String::from("Power,Category,Casts,AvgIntervalSec,AvgMult,BestMult,AvgOffsetSec,InWindow,Damage,Potential,Missed\n");
    for r in timing_rows_settings(p, windows, include_encounter, reach_s) {
        s.push_str(&format!("{},{},{},{:.1},{:.2},{:.2},{},{}/{},{:.0},{:.0},{:.0}\n",
            csv_escape(&r.power), r.category, r.casts, r.avg_interval_s,
            r.avg_mult, r.best_mult,
            r.avg_offset_s.map(|o| format!("{o:+.1}")).unwrap_or_default(),
            r.in_window_casts, r.casts, r.damage, r.potential, r.missed));
    }
    s.push_str("\nCooldown efficiency (estimated: cooldown not in log, est = p10 cast interval)\n");
    s.push_str("Power,Category,Casts,EstCooldownSec,AvgIntervalSec,Efficiency%,IdleSec,MissedCasts,Damage\n");
    for r in nw_core::cooldown_rows(&p.activations) {
        s.push_str(&format!("{},{},{},{:.1},{:.1},{:.1},{:.1},{:.1},{:.0}\n",
            csv_escape(&r.power), r.category, r.casts, r.est_cooldown_s,
            r.avg_interval_s, r.efficiency * 100.0, r.idle_s, r.missed_casts,
            r.damage));
    }
    s
}
/// Simulator handoff: human steps + machine-readable JSON + powers CSV.
/// No deep link exists in NW Hub; this is the complete paste payload.
pub fn simulator_handoff(p: &PlayerStats, class: &str) -> String {
    let mut powers: Vec<_> = p.power_stats.iter().collect();
    powers.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
    let pj = powers.iter().map(|(n, st)| format!(
        "{{\"power\":\"{}\",\"category\":\"{}\",\"hits\":{},\"damage\":{:.0},\"critPct\":{:.1},\"caPct\":{:.1},\"avgMult\":{:.2},\"pet\":{}}}",
        json_escape(n), powerdb::category(n, st.pet()), st.hits, st.damage,
        if st.hits > 0 { st.crits as f64 / st.hits as f64 * 100.0 } else { 0.0 },
        if st.hits > 0 { st.flanks as f64 / st.hits as f64 * 100.0 } else { 0.0 },
        if st.base > 0.0 { st.damage / st.base } else { 0.0 }, st.pet()))
        .collect::<Vec<_>>().join(",");
    format!("DPSPULSE \u{2192} NW Hub Simulator (Power Matching)\n\
Player: {} {} ({})\n\
1. Open the NW Hub Rotation Simulator.\n\
2. Choose Power Matching / import and paste the CSV below (or match powers by name from the JSON).\n\
3. Check pet powers (pet=true) and any Unknown category by hand \u{2014} they have no simulator id in the log.\n\n\
JSON:\n{{\"player\":\"{}\",\"handle\":\"{}\",\"class\":\"{}\",\"damage\":{:.0},\"hits\":{},\"critPct\":{:.1},\"caPct\":{:.1},\"powers\":[{}]}}\n\n\
CSV:\n{}",
        p.name, p.handle, class, json_escape(&p.name), json_escape(&p.handle),
        class, p.damage, p.hits, p.crit_rate() * 100.0, p.ca_rate() * 100.0,
        pj, player_powers_csv(p))
}
/// Diagnostics detail computed from a Snap (native): unmapped powers /
/// targets, pet attribution, class evidence. Used by Diagnostics UI and
/// by the improvement-bundle export so the bundle ALWAYS works, even
/// before the background worker built the core bundle.
pub struct DiagDetail {
    pub unmapped_powers: Vec<(String, u64, f64)>, // power, hits, damage
    pub unmapped_targets: Vec<(String, u64)>,
    pub class_rows: Vec<(String, &'static str, Vec<(&'static str, f64, Vec<&'static str>)>)>,
}
pub fn diagnostics_detail(snap: &Snap) -> DiagDetail {
    let mut un: HashMap<String, (u64, f64)> = HashMap::new();
    for pl in &snap.players { for (name, st) in &pl.power_stats {
        if powerdb::category(name, st.pet()) == "Unknown" {
            let e = un.entry(name.clone()).or_default();
            e.0 += st.hits; e.1 += st.damage;
        } } }
    let mut unmapped_powers: Vec<_> = un.into_iter()
        .map(|(n, (h, d))| (n, h, d)).collect();
    unmapped_powers.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    let known: HashSet<String> = snap.encounters.iter()
        .flat_map(|e| e.targets.iter().map(|t| t.name.clone())).collect();
    let unmapped_targets: Vec<_> = snap.entity_counts.iter()
        .filter(|(n, _)| !known.contains(n)).cloned().collect();
    let class_rows = snap.players.iter().map(|pl| {
        let powers: Vec<(String, f64)> = pl.power_stats.iter()
            .map(|(n, st)| (n.clone(), st.damage)).collect();
        (format!("{} {}", pl.name, pl.handle).trim().to_string(),
         powerdb::class_for_powers(&powers), powerdb::class_evidence(&powers))
    }).collect();
    DiagDetail { unmapped_powers, unmapped_targets, class_rows }
}
/// Improvement bundle from a Snap: always valid JSON, never the plain
/// diagnostics file mislabelled as a bundle (NW Hub export bug avoided).
pub fn bundle_json_from_snap(snap: &Snap) -> String {
    if !snap.bundle_json.is_empty() { return snap.bundle_json.clone(); }
    let d = diagnostics_detail(snap);
    let un = d.unmapped_powers.iter().map(|(n, h, dmg)| format!(
        "{{\"power\":\"{}\",\"hits\":{},\"damage\":{:.0}}}", json_escape(n), h, dmg))
        .collect::<Vec<_>>().join(",");
    let ut = d.unmapped_targets.iter().map(|(n, h)| format!(
        "{{\"target\":\"{}\",\"hits\":{}}}", json_escape(n), h))
        .collect::<Vec<_>>().join(",");
    let pets = snap.pets.iter().map(|((owner, pet), st)| format!(
        "{{\"pet\":\"{}\",\"owner\":\"{}\",\"owner_handle\":\"{}\",\"owner_key\":\"{}\",\"damage\":{:.0},\"hits\":{}}}",
        json_escape(pet), json_escape(&st.owner_name),
        json_escape(&st.owner_handle), json_escape(owner), st.damage, st.hits))
        .collect::<Vec<_>>().join(",");
    let class = d.class_rows.iter().map(|(name, cls, ev)| {
        let evj = ev.iter().map(|(c, score, sig)| format!(
            "{{\"class\":\"{}\",\"score\":{:.2},\"signatures\":[{}]}}", c, score,
            sig.iter().map(|x| format!("\"{}\"", json_escape(x)))
                .collect::<Vec<_>>().join(","))).collect::<Vec<_>>().join(",");
        format!("{{\"player\":\"{}\",\"class\":\"{}\",\"evidence\":[{}]}}",
            json_escape(name), cls, evj)
    }).collect::<Vec<_>>().join(",");
    format!("{{\"kind\":\"dpspulse-diagnostics-bundle\",\"snapshot\":{},\"diagnostics\":{{\"unmapped_powers\":[{}],\"unmapped_targets\":[{}],\"pet_attribution\":[{}],\"class_detection\":[{}]}},\"registry_note\":\"combat_dps = damage / player in-combat encounter time (focused: window sum); debuff windows approx (p10 baseline, scope setting); cooldowns estimated (not in log).\"}}",
        diagnostics_json(snap), un, ut, pets, class)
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
        json_escape(&p.name), class_of(p), p.damage, snap.combat_dps_player(p),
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

/// Two-letter initials for the icon fallback tile.
pub fn initials(label: &str) -> String {
    let mut words = label.split_whitespace().filter(|w| w.chars().next().is_some_and(|c| c.is_alphanumeric()));
    match (words.next(), words.next()) {
        (Some(a), Some(b)) => format!("{}{}",
            a.chars().next().unwrap().to_uppercase(),
            b.chars().next().unwrap().to_uppercase()),
        (Some(a), None) => a.chars().take(2).collect::<String>().to_uppercase(),
        _ => "?".to_string(),
    }
}
/// Powers present in the parse with no icon art in the pack (initials
/// fallback), damage-desc: (power, category, hits, damage). The explicit
/// fallback list Diagnostics shows; empty = full icon coverage.
pub fn power_icon_fallbacks(snap: &Snap) -> Vec<(String, &'static str, u64, f64)> {
    let mut m: HashMap<String, (&'static str, u64, f64)> = HashMap::new();
    for pl in &snap.players {
        for (name, st) in &pl.power_stats {
            if crate::icons::has_icon(&format!("powers-{}", norm(name))) { continue; }
            let e = m.entry(name.clone())
                .or_insert((powerdb::category(name, st.pet()), 0, 0.0));
            e.1 += st.hits; e.2 += st.damage;
        }
    }
    let mut v: Vec<_> = m.into_iter().map(|(n, (c, h, d))| (n, c, h, d)).collect();
    v.sort_by(|a, b| b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal));
    v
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
            // Lazy + budgeted: at most 6 PNG decodes per frame, placeholder
            // otherwise (retried next frame) — icon pack decode can never
            // stall a frame. Pack b64 decode also happens on first use here,
            // after the shell has painted.
            if self.icon_decodes_this_frame >= 6 {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
                return None;
            }
            self.icon_decodes_this_frame += 1;
            let tex = crate::icons::icon_png(key)
                .and_then(decode_png)
                .map(|img| ui.ctx().load_texture(key.to_string(), img, egui::TextureOptions::LINEAR));
            self.textures.insert(key.to_string(), tex);
        }
        self.textures.get(key).and_then(|t| t.as_ref()).map(|t| t.id())
    }
    fn icon(&mut self, ui: &mut egui::Ui, key: &str, size: f32, label: &str) {
        let _ = self.icon_texture(ui, key);
        match self.textures.get(key).and_then(|t| t.as_ref()) {
            Some(t) => { ui.add(egui::Image::new((t.id(), egui::vec2(size, size))).corner_radius(8)); }
            None => {
                // Initials fallback (no wiki art in pack for this power):
                // honest placeholder, listed in Diagnostics fallback list.
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
                ui.painter().rect_filled(rect, 6.0, th_sel_bg());
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER,
                    initials(label), egui::FontId::proportional(size * 0.38), th_muted());
                resp.on_hover_text(format!("{label} (initials fallback — no icon in pack)"));
            }
        }
    }
    fn power_icon(&mut self, ui: &mut egui::Ui, power: &str) {
        let key = format!("powers-{}", norm(power));
        self.icon(ui, &key, 28.0, power);
    }
    fn class_icon(&mut self, ui: &mut egui::Ui, class: &str) {
        let key = format!("classes-{}", norm(class));
        self.icon(ui, &key, 28.0, class);
    }

    /// Streaming build-in progress for the next card (staggered).
    fn card_progress(&mut self) -> f32 {
        let idx = self.card_idx; self.card_idx += 1;
        stagger_progress(self.anim_start.elapsed().as_secs_f32(), idx)
    }
    fn progress(&self) -> f32 {
        ease_out_cubic(self.anim_start.elapsed().as_secs_f32() / 0.36)
    }
    /// Animated KPI number: tweens toward target, repaints while moving.
    fn tween(&mut self, ui: &egui::Ui, key: &str, target: f64) -> f64 {
        let cur = *self.tweens.entry(key.to_string()).or_insert(0.0);
        let next = tween_step(cur, target, self.dt);
        if next != target { ui.ctx().request_repaint_after(std::time::Duration::from_millis(16)); }
        self.tweens.insert(key.to_string(), next);
        next
    }
    fn kpi(&mut self, ui: &mut egui::Ui, key: &str, label: &str, target: f64,
           fmt: impl Fn(f64) -> String, hint: &str) {
        let shown = self.tween(ui, key, target);
        card_frame(ui, self.card_progress(), |ui| {
            caption(ui, label);
            ui.add_space(8.0);
            ui.label(egui::RichText::new(fmt(shown)).size(28.0).strong().color(th_ink()))
                .on_hover_text(format!("{label}: {} (exact from log) · {hint}",
                    fmt_full(target)));
            ui.add_space(8.0);
            muted(ui, hint.to_string());
        });
    }
}


/// OpenUI card frame: white, radius 16, soft shadow, fade/slide by progress.
fn card_frame(ui: &mut egui::Ui, p: f32, add: impl FnOnce(&mut egui::Ui)) {
    if p < 1.0 { ui.ctx().request_repaint_after(std::time::Duration::from_millis(16)); ui.add_space((1.0 - p) * 12.0); }
    ui.scope(|ui| {
        ui.set_opacity(p.max(0.02));
        egui::Frame::new().fill(th_surface()).corner_radius(16)
            .stroke(egui::Stroke::new(1.0_f32, th_border()))
            .shadow(egui::Shadow { offset: [0, 2], blur: 12, spread: 0,
                color: th_shadow() })
            .inner_margin(egui::Margin::same(24)).show(ui, add);
    });
}

// Inter type scale (OpenUI): caption 11 / small 12 / body 14 / heading 16 / KPI 28.
fn heading(ui: &mut egui::Ui, t: &str) { ui.label(egui::RichText::new(t).size(16.0).strong().color(th_ink())); }
fn caption(ui: &mut egui::Ui, t: &str) {
    ui.label(egui::RichText::new(t.to_uppercase()).size(12.5).strong().color(th_muted()));
}
fn muted(ui: &mut egui::Ui, t: String) { ui.label(egui::RichText::new(t).size(12.0).color(th_muted())); }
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
    p.rect_filled(rect, 3.0, th_track());
    let mut f = rect; f.set_width(rect.width() * frac.clamp(0.0, 1.0) as f32);
    p.rect_filled(f, 3.0, color);
}
/// Rectangular chip (radius 8, NO pill) with hover state; returns clicked.
fn chip(ui: &mut egui::Ui, label: &str, selected: bool) -> bool {
    let btn = egui::Button::new(egui::RichText::new(label).size(12.5).strong()
        .color(if selected { th_accent_ink() } else { th_ink() }))
        .fill(if selected { th_accent() } else { th_surface() }).corner_radius(8)
        .stroke(egui::Stroke::new(1.0_f32, if selected { th_accent() } else { th_border() }))
        .min_size(egui::vec2(0.0, 32.0));
    ui.add(btn).on_hover_text(label).clicked()
}
/// Joined rectangular segmented control (radius 8 outer corners only).
/// Returns clicked index. Used for Compare subtabs / section switches —
/// never a row of pills.
fn segmented(ui: &mut egui::Ui, labels: &[&str], selected: usize) -> Option<usize> {
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, label) in labels.iter().enumerate() {
            let sel = i == selected;
            let radius = egui::CornerRadius {
                nw: if i == 0 { 8 } else { 0 }, sw: if i == 0 { 8 } else { 0 },
                ne: if i + 1 == labels.len() { 8 } else { 0 },
                se: if i + 1 == labels.len() { 8 } else { 0 } };
            let btn = egui::Button::new(egui::RichText::new(*label).size(13.0).strong()
                .color(if sel { th_accent_ink() } else { th_muted() }))
                .fill(if sel { th_accent() } else { th_chart_bg() })
                .corner_radius(radius)
                .stroke(egui::Stroke::new(1.0_f32, th_border()))
                .min_size(egui::vec2(0.0, 36.0));
            if ui.add(btn).on_hover_text(*label).clicked() { clicked = Some(i); }
        }
    });
    clicked
}
/// OpenUI section band (preview: grey-blue strip above each section).
fn section_band(ui: &mut egui::Ui, label: &str) {
    egui::Frame::new().fill(th_chart_bg()).corner_radius(12)
        .inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| {
            ui.label(egui::RichText::new(label).size(15.0).strong().color(th_ink()));
        });
    ui.add_space(12.0);
}
fn ghost_button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(egui::Button::new(egui::RichText::new(label).size(12.5).strong().color(th_ink()))
        .fill(th_surface()).corner_radius(8)
        .stroke(egui::Stroke::new(1.0_f32, th_border()))
        .min_size(egui::vec2(0.0, 32.0))).on_hover_text(label).clicked()
}

// ---------- custom-painter charts (hover tooltips) ----------
struct ChartItem { label: String, value: f64, color: egui::Color32 }

/// Indigo area chart over 5s buckets, gridlines, hover crosshair + tooltip.
fn area_chart(ui: &mut egui::Ui, series: &[(String, Vec<f64>, egui::Color32)], height: f32, progress: f32) {
    let n = series.iter().map(|(_, v, _)| v.len()).max().unwrap_or(0);
    if n == 0 { empty_state(ui, "*", "No timeline yet", "Fight with /combatlog 1 on, or Open Past Log — DPS buckets appear here."); return; }
    let max = series.iter().flat_map(|(_, v, _)| v.iter()).cloned().fold(1.0, f64::max);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 12.0, th_chart_bg());
    let plot = rect.shrink2(egui::vec2(10.0, 18.0));
    for i in 0..=3 {
        let y = plot.bottom() - plot.height() * i as f32 / 3.0;
        painter.line_segment([egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)],
            egui::Stroke::new(1.0_f32, th_grid()));
        painter.text(egui::pos2(plot.left(), y - 2.0), egui::Align2::LEFT_BOTTOM,
            fmt_short(max * i as f64 / 3.0), egui::FontId::proportional(12.5), th_muted());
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
                egui::Stroke::new(1.0_f32, th_muted()));
            for (_, values, color) in series {
                if let Some(v) = values.get(i) { painter.circle_filled(egui::pos2(x_at(i), y_at(*v)), 4.0, *color); }
            }
            let lines: Vec<String> = series.iter()
                .map(|(label, values, _)| format!("{label}: {} DPS", fmt_short(values.get(i).cloned().unwrap_or(0.0))))
                .collect();
            resp.clone().on_hover_ui_at_pointer(|ui| {
                ui.label(egui::RichText::new(format!("t +{}", fmt_dur(i as f64 * 5.0))).size(12.5).color(th_muted()));
                for l in &lines { ui.label(egui::RichText::new(l).size(12.0).strong()); }
            });
        }
    }
}

/// Vertical bar chart, animated grow, hover tooltip per bar.
fn bar_chart(ui: &mut egui::Ui, items: &[ChartItem], height: f32, progress: f32) {
    if items.is_empty() { empty_state(ui, "*", "No data yet", "No counted damage in this view yet — fight, or clear the encounter filter."); return; }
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
            fmt_short(item.value), egui::FontId::proportional(12.5), th_muted());
        let label: String = item.label.chars().take(12).collect();
        painter.text(egui::pos2(cx, plot.bottom() + 4.0), egui::Align2::CENTER_TOP,
            label, egui::FontId::proportional(12.5), th_muted());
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
    if items.is_empty() { empty_state(ui, "*", "No data yet", "No counted damage in this view yet — fight, or clear the encounter filter."); return; }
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
            fmt_short(total), egui::FontId::proportional(16.0), th_ink());
        painter.text(center + egui::vec2(0.0, 10.0), egui::Align2::CENTER_CENTER,
            "total", egui::FontId::proportional(12.5), th_muted());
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
    if items.is_empty() { empty_state(ui, "*", "No data yet", "No counted damage in this view yet — fight, or clear the encounter filter."); return; }
    let total: f64 = items.iter().map(|i| i.value.max(0.0)).sum();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 11.0, th_track());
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
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        for item in items {
            let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
            ui.painter().rect_filled(r, 3.0, item.color);
            ui.label(egui::RichText::new(format!("{} {:.1}%", item.label,
                if total > 0.0 { item.value / total * 100.0 } else { 0.0 })).size(12.5).color(th_muted()));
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

/// Debuff engine settings: baseline percentile (p10 default), scope,
/// glow threshold, window bucket, timing reach. Plain labels + hover
/// help for every age; approx warning always visible.
pub fn debuff_settings_ui(ui: &mut egui::Ui, st: &mut DashState) {
    ui.horizontal_wrapped(|ui| {
        caption(ui, "Debuff guess settings (approx — debuffs are not in the log)");
        for scope in nw_core::DebuffScope::ALL {
            let c = chip(ui, scope.label(), st.debuff.scope == scope);
            if c { st.debuff.scope = scope; }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Baseline").size(13.0).color(th_muted()))
            .on_hover_text("Low percentile of cast multipliers = the un-debuffed floor. p10 is the NW Hub-style default.");
        ui.add(egui::Slider::new(&mut st.debuff.baseline_percentile, 0.0..=50.0)
            .text("p").fixed_decimals(0));
        ui.label(egui::RichText::new("Glow at").size(13.0).color(th_muted()))
            .on_hover_text("A cast glows purple when its multiplier is this many times the baseline.");
        ui.add(egui::Slider::new(&mut st.debuff.glow_threshold, 1.0..=2.0)
            .text("× baseline").fixed_decimals(2));
        ui.label(egui::RichText::new("Window").size(13.0).color(th_muted()))
            .on_hover_text("Green debuff-window bucket width in seconds.");
        ui.add(egui::Slider::new(&mut st.debuff.window_s, 1.0..=15.0)
            .text("s").fixed_decimals(0));
        ui.label(egui::RichText::new("Timing reach").size(13.0).color(th_muted()))
            .on_hover_text("Timing looks for the nearest window within this many seconds (NW Hub: ±15s).");
        ui.add(egui::Slider::new(&mut st.debuff.timing_window_s, 5.0..=30.0)
            .text("±s").fixed_decimals(0));
        if ghost_button(ui, "Reset debuff settings") {
            st.debuff = nw_core::DebuffSettings::default();
        }
    });
    st.debuff = st.debuff.clamped();
}
// ---------- click state transitions (pure + regression-tested) ----------
// Every clickable row/chip/nav item funnels through one of these, so a
// click can never be silently shadowed by a stale filter/window/focus
// (focus_windows_custom precedence: window > multi-filter > focus).
// Rows are real egui buttons/checkboxes side by side — never a painter
// row with child widgets overlaid on it (children steal the row click
// and a discarded local checkbox copy makes the checkbox itself dead).

/// Any encounter scoping active (multi-filter, window, or focus)?
pub fn enc_scope_active(st: &DashState) -> bool {
    !st.enc_filter.is_empty() || st.enc_window_filter.is_some()
        || st.focus_enc.is_some() || st.compare_focus_enc.is_some()
}
/// Clear ALL encounter scoping: multi-filter, split/segment window and
/// both focuses. (Clearing only enc_filter left focus/window rescoping
/// detail/Compare invisibly — the banner said cleared, numbers didn't.)
pub fn clear_enc_filter(st: &mut DashState) {
    st.enc_filter.clear();
    st.enc_window_filter = None;
    st.focus_enc = None;
    st.compare_focus_enc = None;
}
/// Keep both focuses in sync with the multi-filter: sole fight = that
/// focus everywhere; none/multi = no single focus (filter speaks).
fn sync_focus_to_filter(st: &mut DashState) {
    let sole = if st.enc_filter.len() == 1 {
        st.enc_filter.iter().next().cloned()
    } else { None };
    st.focus_enc = sole;
    st.compare_focus_enc = sole;
}
/// NW Hub plain encounter/boss click: filter everything to this one
/// fight and land on the Players list (banner names the fight).
pub fn apply_encounter_click(st: &mut DashState, i: usize) {
    st.enc_filter = [i].into_iter().collect();
    st.enc_window_filter = None;
    st.focus_enc = Some(i);
    st.compare_focus_enc = Some(i);
    st.tab = Tab::Players;
    st.selected_player = None;
    st.selected_pet = None;
    st.detail_section = None;
}
/// Checkbox: multi-filter toggle, stays on Encounters.
pub fn apply_encounter_checkbox(st: &mut DashState, i: usize) {
    if !st.enc_filter.remove(&i) { st.enc_filter.insert(i); }
    st.enc_window_filter = None;
    sync_focus_to_filter(st);
}
/// Separate Mobs button: expand/collapse the mob breakdown only.
pub fn apply_encounter_mobs(st: &mut DashState, i: usize) {
    st.expanded_enc = if st.expanded_enc == Some(i) { None } else { Some(i) };
}
/// Ctrl+click: toggle into/out of the combined-fights group.
pub fn apply_encounter_ctrl(st: &mut DashState, i: usize) {
    if !st.enc_combined.remove(&i) { st.enc_combined.insert(i); }
    st.expanded_enc = Some(i);
}
/// Shift+click: un-combine a combined fight, un-split a split fight,
/// else record the caller-computed split point (t, damage before).
pub fn apply_encounter_shift(st: &mut DashState, i: usize,
                             split: Option<(f64, f64)>) {
    if st.enc_combined.contains(&i) {
        st.enc_combined.clear();
    } else if st.enc_split.contains_key(&i) {
        st.enc_split.remove(&i);
    } else if let Some(s) = split {
        st.enc_split.insert(i, s);
    }
    st.expanded_enc = Some(i);
}
/// "Filter to combined": multi-filter = the combined group.
pub fn apply_combined_filter(st: &mut DashState) {
    st.enc_filter = st.enc_combined.clone();
    st.enc_window_filter = None;
    sync_focus_to_filter(st);
}
/// Split-half / time-segment window filter. `navigate` = land on
/// Players (segment click); split A/B stay on Encounters.
pub fn apply_window_filter(st: &mut DashState,
                           window: (f64, f64, String), navigate: bool) {
    st.enc_window_filter = Some(window);
    st.enc_filter.clear();
    st.focus_enc = None;
    st.compare_focus_enc = None;
    if navigate {
        st.tab = Tab::Players;
        st.selected_player = None;
        st.selected_pet = None;
        st.detail_section = None;
    }
}
/// Focus chip click (player detail or Compare — one shared focus, so
/// neither page can keep a stale hidden focus). None = All. Clicking
/// the active fight again toggles scoping off. Always clears the
/// multi-filter/window that would otherwise shadow the chip.
pub fn apply_focus_chip(st: &mut DashState, target: Option<usize>) {
    match target {
        None => clear_enc_filter(st),
        Some(i) => {
            let sole_filter = st.enc_filter.len() == 1
                && st.enc_filter.contains(&i);
            let active = st.enc_window_filter.is_none()
                && (st.enc_filter.is_empty() || sole_filter)
                && (sole_filter
                    || (st.focus_enc == Some(i)
                        && st.compare_focus_enc == Some(i)));
            if active {
                clear_enc_filter(st);
            } else {
                st.enc_filter.clear();
                st.enc_window_filter = None;
                st.focus_enc = Some(i);
                st.compare_focus_enc = Some(i);
            }
        }
    }
}
/// Banner label naming the filtered fight(s), e.g. "#3 Boss Name".
pub fn enc_filter_banner_label(snap: &Snap, filter: &HashSet<usize>) -> String {
    let mut idx: Vec<usize> = filter.iter().cloned().collect();
    idx.sort();
    let names: Vec<String> = idx.iter().take(3).map(|i| {
        match snap.encounters.get(*i) {
            Some(e) => format!("#{} {}", i + 1, e.top_target),
            None => format!("#{}", i + 1),
        }
    }).collect();
    if idx.len() > 3 {
        format!("{} +{} more", names.join(", "), idx.len() - 3)
    } else { names.join(", ") }
}
/// Top-level section click (tree, tab bar, Ctrl+1..7). Always lands on
/// the section list — clicking Players from a player detail must not
/// look dead by staying in the detail.
pub fn apply_tab_click(st: &mut DashState, tab: Tab) {
    st.tab = tab;
    st.selected_player = None;
    st.selected_pet = None;
    st.detail_section = None;
}
pub fn apply_player_click(st: &mut DashState, key: String) {
    st.tab = Tab::Players;
    st.selected_pet = None;
    st.selected_player = Some(key);
    st.nav_open.insert("Combat");
}
pub fn apply_pet_click(st: &mut DashState, owner: String, pet: String) {
    st.tab = Tab::Players;
    st.selected_player = None;
    st.selected_pet = Some((owner, pet));
}
pub fn apply_detail_section(st: &mut DashState, sec: Option<&'static str>) {
    st.detail_section = sec;
    if sec.is_some() { st.detail_more = true; }
}
/// Power click = raw-hits drilldown, which lives in Timeline & Powers:
/// navigate there or the click looks dead from Damage Out.
pub fn apply_drill_click(st: &mut DashState, power: String) {
    st.drill_power = Some(power);
    st.detail_section = Some("Timeline & Powers");
    st.detail_more = true;
}
pub fn apply_compare_toggle(st: &mut DashState, key: String) {
    if !st.compare.remove(&key) { st.compare.insert(key); }
}
pub fn apply_compare_act_cat(st: &mut DashState, cat: &'static str) {
    st.compare_act_cat =
        if st.compare_act_cat == Some(cat) { None } else { Some(cat) };
}
pub fn apply_sort_click(st: &mut DashState, key: &'static str) {
    if st.sort_key == key { st.sort_asc = !st.sort_asc; }
    else { st.sort_key = key; st.sort_asc = false; }
}
pub fn apply_enc_class_filter(st: &mut DashState, label: &'static str) {
    st.enc_class_filter =
        if st.enc_class_filter == Some(label) { None } else { Some(label) };
}
pub fn apply_show_cat_toggle(st: &mut DashState, cat: &'static str) {
    if !st.show_cats.remove(cat) { st.show_cats.insert(cat); }
}
/// Rotation zoom buttons: factor >1 zooms in, <1 out, clamped.
pub fn apply_rot_zoom(st: &mut DashState, factor: f32) {
    st.rot_zoom = (st.rot_zoom * factor).clamp(0.5, 24.0);
}
pub fn apply_rot_fit(st: &mut DashState) {
    st.rot_zoom = 1.0;
    st.rot_pan = 0.0;
}

/// Fallback section nav when Left navigation is off in Settings:
/// one joined rectangular segmented row. Theme/fewer/left-nav/text-size/
/// overlay/exports deliberately do NOT live here — single Settings menu
/// (top-right) + Advanced > Exports in the tree own them.
pub fn tab_bar(ui: &mut egui::Ui, st: &mut DashState, snap: Option<&Snap>) {
    set_dark(st.dark);
    let (np, ne) = snap.map(|s| (s.players.len(), s.encounters.len())).unwrap_or((0, 0));
    let tabs = visible_top_tabs(st.fewer_tabs, st.show_more_tabs);
    let labels: Vec<String> = tabs.iter().map(|tab| match tab {
        Tab::Players => format!("Players ({np})"),
        Tab::Compare => "Compare".to_string(),
        Tab::Rotation => "Party Rotation".to_string(),
        Tab::Encounters => format!("Encounters ({ne})"),
        Tab::Diagnostics => "Diagnostics".to_string(),
        Tab::Exports => "Exports".to_string(),
        Tab::Dashboard => "Home".to_string(),
    }).collect();
    let refs: Vec<&str> = labels.iter().map(|l| l.as_str()).collect();
    let sel = tabs.iter().position(|t| *t == st.tab).unwrap_or(0);
    ui.horizontal_wrapped(|ui| {
        if let Some(i) = segmented(ui, &refs, sel) {
            apply_tab_click(st, tabs[i]);
        }
        let hidden = hidden_tab_count(st.fewer_tabs, st.show_more_tabs);
        if hidden > 0 && chip(ui, &format!("+{hidden} more sections"), false) {
            st.show_more_tabs = true;
        }
        if st.fewer_tabs && st.show_more_tabs && chip(ui, "Show fewer", false) {
            st.show_more_tabs = false;
        }
    });
}

/// NW Hub focus chips: All + boss encounters (+ non-boss behind a toggle).
/// Orange = focus/boss. `compare` picks which page's non-boss toggle to
/// show; the focus itself is shared (apply_focus_chip), and All/chip
/// selected state accounts for an active multi-filter/window so a chip
/// never looks selected while something else is scoping the page.
fn focus_chips(ui: &mut egui::Ui, snap: &Snap, st: &mut DashState,
               compare: bool) {
    let focus = if compare { st.compare_focus_enc } else { st.focus_enc };
    let mut show_non_boss =
        if compare { st.compare_show_non_boss } else { st.show_non_boss };
    let sole_filter = if st.enc_filter.len() == 1 {
        st.enc_filter.iter().next().cloned()
    } else { None };
    let mut clicked: Option<Option<usize>> = None;
    ui.horizontal_wrapped(|ui| {
        caption(ui, "Focus");
        let all_sel = focus.is_none() && st.enc_filter.is_empty()
            && st.enc_window_filter.is_none();
        if chip(ui, "All", all_sel) { clicked = Some(None); }
        for (i, e) in snap.encounters.iter().enumerate() {
            let boss = e.class == EncounterClass::Boss;
            if !boss && !show_non_boss { continue; }
            let name = if e.extra > 0 { format!("#{} {} +{}", i + 1, e.top_target, e.extra) }
                       else { format!("#{} {}", i + 1, e.top_target) };
            let label = if boss { format!("\u{1f525} {name}") } else { name };
            let sel = focus == Some(i) || sole_filter == Some(i);
            let btn = egui::Button::new(egui::RichText::new(label).size(12.0).strong()
                .color(if sel { egui::Color32::from_rgb(15, 27, 45) } else { th_amber_text() }))
                .fill(if sel { th_amber() } else { th_surface() }).corner_radius(8)
                .stroke(egui::Stroke::new(1.0_f32, th_amber()))
                .min_size(egui::vec2(0.0, 32.0));
            if ui.add(btn).clicked() { clicked = Some(Some(i)); }
        }
        let non_boss = snap.encounters.iter()
            .filter(|e| e.class != EncounterClass::Boss).count();
        if non_boss > 0 {
            let label = if show_non_boss { "Hide non-boss".to_string() }
                        else { format!("Show {non_boss} non-boss") };
            if chip(ui, &label, show_non_boss) { show_non_boss = !show_non_boss; }
        }
    });
    if compare { st.compare_show_non_boss = show_non_boss; }
    else { st.show_non_boss = show_non_boss; }
    if let Some(target) = clicked { apply_focus_chip(st, target); }
}

// ---------- left tree nav (approved OpenUI hierarchy) ----------
// Overview > Home; Combat > Players / Encounters / Compare / Party
// Rotation (drill-down children: players + their sections, boss
// encounter filters, compare subtabs); Advanced > Diagnostics / Exports.
// Fewer-sections hides Compare/Rotation/Advanced behind "+N more".
pub const DETAIL_SECTIONS: [&str; 10] = ["Overview", "Timeline & Powers",
    "Damage Out", "Deaths", "Healing", "Damage Taken", "Shielding",
    "Timing", "Positioning", "Other"];
pub fn detail_visible(selected: Option<&str>, section: &str) -> bool {
    selected.is_none() || selected == Some(section)
}
pub fn detail_any_visible(selected: Option<&str>, sections: &[&str]) -> bool {
    selected.is_none() || sections.contains(&selected.unwrap())
}
#[derive(Debug, Clone, PartialEq)]
pub enum NavAction {
    Tab(Tab), Player(String), Section(Option<&'static str>),
    EncounterFilter(usize), ToggleSplitPets, ClearEncFilter,
    CompareSubtab(CompareSubtab), ShowMore, ShowFewer,
}
#[derive(Debug, Clone, PartialEq)]
pub struct NavItem { pub label: String, pub action: NavAction,
                     pub selected: bool, pub depth: u8 }
#[derive(Debug, Clone, PartialEq)]
pub struct NavGroup { pub title: &'static str, pub items: Vec<NavItem> }
/// Pure + tested tree model; render only applies actions. Drill-down
/// children appear under the active section (preview behaviour), so the
/// tree stays short until you open Players/Encounters/Compare.
pub fn nav_model(snap: &Snap, st: &DashState) -> Vec<NavGroup> {
    let item = |label: String, action: NavAction, selected: bool|
        NavItem { label, action, selected, depth: 0 };
    let child = |label: String, action: NavAction, selected: bool, depth: u8|
        NavItem { label, action, selected, depth };
    let fewer = st.fewer_tabs && !st.show_more_tabs;
    let mut combat = vec![
        item(format!("Players ({})", snap.players.len()),
             NavAction::Tab(Tab::Players),
             st.tab == Tab::Players && st.selected_player.is_none()
                 && st.selected_pet.is_none())];
    if st.tab == Tab::Players || st.selected_player.is_some() {
        for pl in &snap.players {
            let label = if pl.handle.is_empty() { pl.name.clone() }
                        else { format!("{} {}", pl.name, pl.handle) };
            let is_sel = st.selected_player.as_deref() == Some(pl.key().as_str());
            combat.push(child(format!("{label} · {}", fmt_short(pl.damage)),
                NavAction::Player(pl.key()), is_sel, 1));
            if is_sel {
                // player sections: vertical subnav in the tree
                combat.push(child(format!("{} — all sections", pl.name),
                    NavAction::Section(None), st.detail_section.is_none(), 2));
                for sec in DETAIL_SECTIONS {
                    combat.push(child(sec.to_string(),
                        NavAction::Section(Some(sec)),
                        st.detail_section == Some(sec), 2));
                }
            }
        }
        combat.push(child(format!("{} Split Pets",
            if st.split_pets { "[x]" } else { "[ ]" }),
            NavAction::ToggleSplitPets, st.split_pets, 1));
    }
    combat.push(item(format!("Encounters ({})", snap.encounters.len()),
        NavAction::Tab(Tab::Encounters), st.tab == Tab::Encounters));
    if st.tab == Tab::Encounters || !st.enc_filter.is_empty() {
        for (i, e) in snap.encounters.iter().enumerate() {
            if e.class != EncounterClass::Boss { continue; }
            combat.push(child(
                format!("{} Boss · #{} {}{}",
                    if st.enc_filter.contains(&i) { "[x]" } else { "[ ]" },
                    i + 1, e.top_target,
                    if e.extra > 0 { format!(" +{}", e.extra) } else { String::new() }),
                NavAction::EncounterFilter(i), st.enc_filter.contains(&i), 1));
        }
        if !st.enc_filter.is_empty() {
            combat.push(child("Clear encounter filter".into(),
                NavAction::ClearEncFilter, false, 1));
        }
    }
    if !fewer {
        combat.push(item("Compare".into(), NavAction::Tab(Tab::Compare),
                         st.tab == Tab::Compare));
        if st.tab == Tab::Compare {
            for sub in CompareSubtab::ALL {
                combat.push(child(sub.label().to_string(),
                    NavAction::CompareSubtab(sub),
                    st.compare_subtab == sub, 1));
            }
        }
        combat.push(item("Party Rotation".into(),
            NavAction::Tab(Tab::Rotation), st.tab == Tab::Rotation));
    } else {
        combat.push(item(format!("+{} more sections…",
            hidden_tab_count(true, false)), NavAction::ShowMore, false));
    }
    if st.fewer_tabs && st.show_more_tabs {
        combat.push(item("Show fewer sections".into(),
            NavAction::ShowFewer, false));
    }
    let mut groups = vec![
        NavGroup { title: "Overview", items: vec![
            item("Home".into(), NavAction::Tab(Tab::Dashboard),
                 st.tab == Tab::Dashboard)] },
        NavGroup { title: "Combat", items: combat },
    ];
    if !fewer {
        groups.push(NavGroup { title: "Advanced", items: vec![
            item("Diagnostics".into(), NavAction::Tab(Tab::Diagnostics),
                 st.tab == Tab::Diagnostics),
            item("Exports".into(), NavAction::Tab(Tab::Exports),
                 st.tab == Tab::Exports),
        ]});
    }
    groups
}
pub fn nav_toggle(open: &mut HashSet<&'static str>, title: &'static str) {
    if !open.remove(title) { open.insert(title); }
}
fn apply_nav(st: &mut DashState, action: NavAction) {
    match action {
        NavAction::Tab(tab) => apply_tab_click(st, tab),
        NavAction::Player(key) => apply_player_click(st, key),
        NavAction::Section(sec) => apply_detail_section(st, sec),
        // Tree boss child = checkbox multi-filter (syncs focus, clears
        // any window that would shadow it); stays on the current page.
        NavAction::EncounterFilter(i) => apply_encounter_checkbox(st, i),
        NavAction::ToggleSplitPets => {
            st.split_pets = !st.split_pets;
            // Land on the Players list or the toggle looks dead from
            // inside a player detail.
            apply_tab_click(st, Tab::Players);
        }
        NavAction::ClearEncFilter => clear_enc_filter(st),
        NavAction::CompareSubtab(sub) => {
            st.tab = Tab::Compare; st.compare_subtab = sub;
        }
        NavAction::ShowMore => st.show_more_tabs = true,
        NavAction::ShowFewer => st.show_more_tabs = false,
    }
}
/// Breadcrumb segments (source added by caller): Home > section > drill.
pub fn breadcrumb(st: &DashState) -> Vec<String> {
    let mut crumbs = vec!["Home".to_string()];
    match st.tab {
        Tab::Dashboard => {}
        Tab::Players => {
            crumbs.push("Players".into());
            if let Some((_, pet)) = &st.selected_pet {
                crumbs.push(format!("Pet: {pet}"));
            } else if let Some(n) = &st.selected_player {
                crumbs.push(n.split(['|', '\u{1}']).next().unwrap_or(n).to_string());
                if let Some(sec) = st.detail_section { crumbs.push(sec.into()); }
            }
        }
        Tab::Encounters => crumbs.push("Encounters".into()),
        Tab::Compare => {
            crumbs.push("Compare".into());
            crumbs.push(st.compare_subtab.label().into());
        }
        Tab::Rotation => crumbs.push("Party Rotation".into()),
        Tab::Diagnostics => crumbs.push("Diagnostics".into()),
        Tab::Exports => crumbs.push("Exports".into()),
    }
    crumbs
}
pub fn left_nav(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap, source: &str) {
    // Vertical tree only: pin width + top-down layout. (Bug 2026-12-28:
    // allocate_ui inherited the parent's left-to-right layout, so the
    // tree rendered as a horizontal strip and squeezed main to ~30%.)
    ui.set_width(ui.available_width().min(240.0));
    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
    egui::Frame::new().fill(th_surface()).corner_radius(12)
        .stroke(egui::Stroke::new(1.0_f32, th_border()))
        .inner_margin(egui::Margin::same(16)).show(ui, |ui| {
        for group in nav_model(snap, st) {
            let open = st.nav_open.contains(group.title);
            let header = egui::Button::new(egui::RichText::new(
                format!("{}  {}", if open { "v" } else { ">" },
                        group.title.to_uppercase()))
                .size(11.5).strong().color(th_muted())).frame(false);
            if ui.add(header).clicked() { nav_toggle(&mut st.nav_open, group.title); }
            ui.add_space(8.0);
            if open {
                for it in group.items {
                    let width = ui.available_width();
                    let h = if it.depth == 0 { 38.0 } else { 32.0 };
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(width, h), egui::Sense::click());
                    let painter = ui.painter_at(rect);
                    if it.selected {
                        painter.rect_filled(rect, 8.0, th_sel_bg());
                        let mut bar = rect; bar.set_width(3.0);
                        painter.rect_filled(bar, 2.0, th_accent());
                    } else if resp.hovered() {
                        painter.rect_filled(rect, 8.0, th_hover());
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let clip = painter.with_clip_rect(rect.shrink2(egui::vec2(6.0, 0.0)));
                    clip.text(
                        egui::pos2(rect.left() + 12.0 + it.depth as f32 * 18.0,
                                   rect.center().y),
                        egui::Align2::LEFT_CENTER, &it.label,
                        egui::FontId::proportional(
                            if it.depth == 0 { 15.0 } else { 13.0 }),
                        if it.selected { th_ink() } else { th_muted() });
                    focus_ring(ui, rect, &resp);
                    if resp.on_hover_text(&it.label).clicked() {
                        apply_nav(st, it.action);
                    }
                    ui.add_space(8.0);
                }
            }
            ui.add_space(16.0);
        }
        // "Where am I?" card (preview sidebar footer)
        egui::Frame::new().fill(th_sel_bg()).corner_radius(12)
            .inner_margin(egui::Margin::same(16)).show(ui, |ui| {
            ui.label(egui::RichText::new("Where am I?").size(13.0).strong()
                .color(th_ink()));
            ui.label(egui::RichText::new(format!("{} › {}. Pick Players or \
                Encounters on the left; click a name to drill into its detail.",
                source, breadcrumb(st).join(" › ")))
                .size(13.0).color(th_muted()));
        });
    });
    });
}

/// `source` = "Live" or "Past Log" (top segmented control in main.rs);
/// breadcrumb = source › Home › section › drill-down, with parse-health
/// accuracy label top-right (preview header).
pub fn show(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap,
            live_status: &str, source: &str) {
    begin_frame(ui, st, snap);
    show_layout(ui, st, snap, live_status, source);
}
/// Per-frame state (animation clock, keyboard sections). Called once
/// by the shell (main.rs panels) before SidePanel/CentralPanel render.
pub fn begin_frame(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap) {
    set_dark(st.dark);
    let now = Instant::now();
    st.dt = now.duration_since(st.last_frame).as_secs_f32().clamp(0.001, 0.1);
    st.last_frame = now;
    let has_data = !snap.players.is_empty();
    if st.tab != st.last_tab || (has_data && !st.had_data) {
        st.anim_start = now;
        st.last_tab = st.tab;
    }
    st.had_data = has_data;
    let tab_key = ui.ctx().input(|i| {
        if !i.modifiers.ctrl { return None; }
        [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4,
         egui::Key::Num5, egui::Key::Num6, egui::Key::Num7]
            .iter().position(|k| i.key_pressed(*k))
    });
    if let Some(i) = tab_key {
        apply_tab_click(st, [Tab::Dashboard, Tab::Players, Tab::Encounters,
                  Tab::Compare, Tab::Rotation, Tab::Diagnostics,
                  Tab::Exports][i]);
    }
    st.card_idx = 0;
    st.icon_decodes_this_frame = 0;
}
fn show_layout(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap,
               live_status: &str, source: &str) {
    ui.spacing_mut().item_spacing = egui::vec2(12.0, 8.0);
    if st.left_rail {
        // Explicit layouts: allocate_ui alone inherits left-to-right,
        // which turned the tree horizontal (screenshot bug).
        let total = ui.available_width();
        let nav_w = 240.0f32.min(total * 0.35);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(nav_w, ui.available_height()),
                egui::Layout::top_down(egui::Align::Min),
                |ui| left_nav(ui, st, snap, source));
            ui.add_space(16.0);
            let main_w = (total - nav_w - 16.0).max(320.0);
            ui.allocate_ui_with_layout(egui::vec2(main_w, ui.available_height()),
                egui::Layout::top_down(egui::Align::Min),
                |ui| show_main(ui, st, snap, live_status, source));
        });
    } else {
        show_main(ui, st, snap, live_status, source);
    }
}

pub fn show_main(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap,
             live_status: &str, source: &str) {
    let past = source == "Past Log";
    let (title, desc): (String, &str) = match st.tab {
        Tab::Dashboard => (
            if past { "Past Log — session summary".into() }
            else { "Live combat".into() },
            "Party first, then players, rotation and encounters — in that order, every time."),
        Tab::Players => (
            st.selected_player.as_ref()
                .map(|n| n.split(['|', '\u{1}']).next().unwrap_or(n).to_string())
                .unwrap_or_else(|| "Players".into()),
            "Everyone ranked. Click a player for powers, healing, shielding, deaths and timing — sections in the left subnav."),
        Tab::Encounters => ("Encounters".into(),
            "Every fight (boss / medium / trash). Click a fight to filter Players to it; checkbox ticks several; Mobs shows its breakdown. Kill / wipe is detected from the log, labelled as such."),
        Tab::Compare => ("Compare".into(),
            "Tick 2+ players; subtabs (timeline / category / activations / powers / per-encounter) in the segmented control and left tree."),
        Tab::Rotation => ("Party Rotation".into(),
            "When each power was cast, one lane per player. Debuff windows are approx — debuffs are not in the log."),
        Tab::Diagnostics => ("Diagnostics".into(),
            "Parse health for power users: dropped lines, unknown powers, pets, class detection (guessed from signature powers). Safe to ignore day-to-day."),
        Tab::Exports => ("Exports".into(),
            "CSV / JSON / improvement bundle. Per-player and compare exports also stay on their pages."),
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(format!("{} {}  ›  {}",
            if past { "Past:" } else { "●" }, source,
            breadcrumb(st).join("  ›  ")))
            .size(13.5).color(th_muted()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(format!(
                "Parse health: {} parsed · {} dropped · exact",
                fmt_full(snap.parsed as f64), fmt_full(snap.dropped as f64)))
                .size(13.0).color(th_muted()))
                .on_hover_text("Every dropped line is counted, never silently \
                    ignored. Damage/healing from the log are exact; debuff \
                    windows and kill/wipe are detected/approx and labelled.");
        });
    });
    ui.label(egui::RichText::new(title).size(28.0).strong().color(th_ink()));
    ui.label(egui::RichText::new(desc).size(15.0).color(th_muted()));
    ui.add_space(16.0);
    if let Some(msg) = st.export_msg.clone() {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(msg).size(12.0).color(th_teal()).strong());
            if ui.small_button("x").clicked() { st.export_msg = None; }
        });
        ui.add_space(8.0);
    }
    if let Some((_, _, label)) = st.enc_window_filter.clone() {
        egui::Frame::new().fill(th_sel_bg()).corner_radius(12)
            .stroke(egui::Stroke::new(1.0_f32, th_amber()))
            .inner_margin(egui::Margin::symmetric(16, 8)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!(
                    "Filtered to {label} \u{2014} Players/detail/Compare rescoped to that exact time window"))
                    .size(13.0).strong().color(th_ink()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ghost_button(ui, "Clear filter") { clear_enc_filter(st); }
                });
            });
        });
        ui.add_space(12.0);
    }
    if !st.enc_filter.is_empty() {
        egui::Frame::new().fill(th_sel_bg()).corner_radius(12)
            .stroke(egui::Stroke::new(1.0_f32, th_amber()))
            .inner_margin(egui::Margin::symmetric(16, 8)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!(
                    "Filtered to {} \u{2014} Players/detail/Compare rescoped to {} encounter(s) by time window (exact from timestamped events; approx only past per-player caps)",
                    enc_filter_banner_label(snap, &st.enc_filter),
                    st.enc_filter.len())).size(12.0).strong().color(th_ink()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ghost_button(ui, "Clear filter") { clear_enc_filter(st); }
                });
            });
        });
        ui.add_space(12.0);
    }
    show_tab(ui, st, snap, live_status);
}

fn show_tab(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap, live_status: &str) {
    match st.tab {
        Tab::Dashboard => dashboard(ui, st, snap, live_status),
        Tab::Players => {
            if let Some((owner, pet)) = st.selected_pet.clone() {
                pet_detail(ui, st, snap, &owner, &pet);
            } else if let Some(name) = st.selected_player.clone() {
                if let Some(p) = snap.players.iter().find(|p| p.key() == name).cloned() {
                    player_detail(ui, st, snap, &p);
                } else { st.selected_player = None; players(ui, st, snap); }
            } else { players(ui, st, snap); }
        }
        Tab::Compare => compare(ui, st, snap),
        Tab::Rotation => rotation(ui, st, snap),
        Tab::Encounters => encounters(ui, st, snap),
        Tab::Diagnostics => diagnostics(ui, st, snap),
        Tab::Exports => exports(ui, st, snap),
    }
}

fn party_series(snap: &Snap) -> Vec<f64> {
    let n = snap.players.iter().map(|p| p.timeline.len()).max().unwrap_or(0);
    let mut buckets = vec![0.0f64; n];
    for p in &snap.players { for (i, v) in p.timeline.iter().enumerate() { buckets[i] += v / 5.0; } }
    buckets
}

/// KPI columns by available width (pure + tested).
pub fn kpi_columns(width: f32) -> usize {
    if width >= 900.0 { 4 } else if width >= 560.0 { 2 } else { 1 }
}
fn dashboard(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap, live_status: &str) {
    let combat = snap.combat_time();
    let top_dps = snap.players.iter().map(|p| snap.combat_dps_player(p)).fold(0.0, f64::max);
    let top_healer = snap.players.iter()
        .max_by(|a, b| a.healing.partial_cmp(&b.healing).unwrap());
    let boss_n = snap.encounters.iter()
        .filter(|e| e.class == EncounterClass::Boss).count();
    let latest = snap.encounters.last()
        .map(|e| e.top_target.clone()).unwrap_or_default();
    section_band(ui, &if latest.is_empty() {
        format!("{} encounters · {} boss", snap.encounters.len(), boss_n)
    } else {
        format!("{} — {} encounters · {} boss", latest,
                snap.encounters.len(), boss_n)
    });
    // One KPI card, four divided columns (preview), numbers tween.
    let kpis: [(&str, &str, f64, fn(f64) -> String, String); 4] = [
        ("party-damage", "Party damage", snap.party_damage(), fmt_short,
         format!("{} encounters · {} boss", snap.encounters.len(), boss_n)),
        ("combat-time", "Combat time", combat, fmt_dur,
         format!("of {} logged", fmt_dur((snap.last_t - snap.first_t).max(0.0)))),
        ("top-dps", "Top Combat DPS", top_dps, fmt_short,
         "damage / in-combat time (exact)".into()),
        ("healing", "Top healing",
         top_healer.map(|p| p.healing).unwrap_or(0.0), fmt_short,
         top_healer.map(|p| format!("{} · {} · shields counted apart",
             p.name, class_of(p)))
             .unwrap_or_else(|| "shields counted apart".into())),
    ];
    let shown: Vec<f64> = kpis.iter()
        .map(|(key, _, target, _, _)| st.tween(ui, key, *target)).collect();
    card_frame(ui, st.card_progress(), |ui| {
        // Responsive KPI grid: 4 across wide, 2 medium, 1 narrow.
        let ncols = kpi_columns(ui.available_width());
        for row in (0..4).step_by(ncols) {
            ui.columns(ncols, |cols| {
                for (j, col) in cols.iter_mut().enumerate() {
                    let i = row + j;
                    if i >= 4 { continue; }
                    let (_, label, target, fmt, hint) = &kpis[i];
                    col.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        caption(ui, label);
                        ui.add_space(8.0);
                        ui.add(egui::Label::new(egui::RichText::new(fmt(shown[i]))
                            .size(28.0).strong().color(th_ink()))
                            .wrap_mode(egui::TextWrapMode::Extend))
                            .on_hover_text(format!("{label}: {} (exact from log) · {hint}",
                                fmt_full(*target)));
                        ui.add_space(8.0);
                        ui.add(egui::Label::new(egui::RichText::new(hint.clone())
                            .size(12.0).color(th_muted())).wrap());
                    });
                }
            });
            ui.add_space(12.0);
        }
    });
    ui.add_space(8.0);
    muted(ui, live_status.to_string());
    ui.add_space(16.0);
    if snap.players.is_empty() {
        card_frame(ui, st.card_progress(), |ui| {
            empty_state(ui, "*", "Waiting for combat",
                "Live: type /combatlog 1 in game, then fight. Past Log: Open Past Log (amber, top right). Everything stays inside the app — no browser needed.");
        });
        return;
    }
    let progress = st.progress();
    section_band(ui, "Players");
    ui.columns(2, |cols| {
        card_frame(&mut cols[0], st.card_progress(), |ui| {
            heading(ui, "Party ranking");
            muted(ui, "Pets folded into owner · click a player to drill down".into());
            ui.add_space(8.0);
            let top = snap.players[0].damage.max(1.0);
            let party = snap.party_damage().max(1.0);
            for (i, p) in snap.players.iter().take(10).enumerate() {
                let class = class_of(p);
                ui.horizontal(|ui| {
                    st.class_icon(ui, class);
                    if ui.add(egui::Button::new(egui::RichText::new(&p.name)
                        .size(14.0).strong().color(th_ink())).frame(false))
                        .on_hover_text(format!("Open {} detail", p.name)).clicked() {
                        apply_player_click(st, p.key());
                    }
                    if ui.available_width() > 180.0 { muted(ui, class.to_string()); }
                    ui.with_layout(egui::Layout::right_to_left(
                        egui::Align::Center), |ui| {
                        muted(ui, format!("{:.1}%", p.damage / party * 100.0));
                        ui.label(egui::RichText::new(fmt_short(p.damage))
                            .size(14.0).strong().color(th_ink()))
                            .on_hover_text(format!("{} damage · {} Combat DPS",
                                fmt_full(p.damage),
                                fmt_short(snap.combat_dps_player(p))));
                    });
                });
                bar(ui, p.damage / top * progress as f64, palette(i));
                ui.add_space(8.0);
            }
        });
        card_frame(&mut cols[1], st.card_progress(), |ui| {
            heading(ui, "Damage leaderboard");
            muted(ui, "Total damage".into());
            ui.add_space(8.0);
            let items: Vec<ChartItem> = snap.players.iter().take(8).enumerate()
                .map(|(i, p)| ChartItem { label: p.name.clone(),
                    value: p.damage, color: palette(i) }).collect();
            bar_chart(ui, &items, 170.0, progress);
            ui.add_space(12.0);
            heading(ui, "Damage share");
            ui.add_space(8.0);
            segmented_bar(ui, &items, progress);
        });
    });
    ui.add_space(16.0);
    section_band(ui, "Party Rotation");
    ui.columns(2, |cols| {
        card_frame(&mut cols[0], st.card_progress(), |ui| {
            heading(ui, "Party DPS over time");
            muted(ui, "5s buckets from log timestamps (exact). Artifact/debuff windows are detected/approx, labelled in Party Rotation.".into());
            ui.add_space(8.0);
            area_chart(ui, &[("Party".into(), party_series(snap), th_accent())],
                       190.0, progress);
            ui.add_space(12.0);
            heading(ui, "Parse health");
            muted(ui, format!("Parsed {} · Dropped {} · Span {} · exact — every dropped line counted",
                fmt_full(snap.parsed as f64), fmt_full(snap.dropped as f64),
                fmt_dur((snap.last_t - snap.first_t).max(0.0))));
        });
        card_frame(&mut cols[1], st.card_progress(), |ui| {
            heading(ui, "Damage by category");
            ui.add_space(8.0);
            let items: Vec<ChartItem> = party_category_totals(snap)
                .into_iter().take(8).enumerate()
                .map(|(i, (c, v))| ChartItem { label: c.to_string(),
                    value: v, color: palette(i) }).collect();
            donut_chart(ui, &items, 170.0, progress);
            ui.add_space(12.0);
            heading(ui, "Recent segments");
            for (name, s0, e, d, boss, _gap) in
                segments(snap, st.segment).iter().rev().take(6) {
                // Real button: opens Encounters (was display-only text
                // that looked clickable next to the ranking names).
                let label = format!("{}{} \u{b7} {} \u{b7} {}",
                    if *boss { "Boss \u{b7} " } else { "" }, name,
                    fmt_dur(e - s0), fmt_short(*d));
                let btn = egui::Button::new(egui::RichText::new(label)
                        .size(12.0).color(th_ink())).frame(false).truncate();
                if ui.add_sized([ui.available_width(), 24.0], btn)
                    .on_hover_text("Open Encounters — click a fight there to filter Players to it")
                    .clicked() {
                    apply_tab_click(st, Tab::Encounters);
                }
            }
        });
    });
}

/// One hoverable player row (NW Hub Party Overview); true when clicked.
/// FIXED painter columns — no egui flow layout, so headers/numbers can
/// never collapse into vertical letters or overflow the card (screenshot bug).
fn player_row(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap, i: usize, p: &PlayerStats,
              windows: Option<&[(f64, f64)]>) -> bool {
    let class = class_of(p);
    let span = (p.last_t - p.first_t).max(1.0);
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 56.0), egui::Sense::click());
    let bg = if resp.hovered() { th_hover() } else if i % 2 == 1 { th_zebra() } else { th_surface() };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0, bg);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    let cols = fixed_columns(rect.right() - 16.0, &party_columns(width));
    let name_right = cols.first().map(|c| c.1 - 16.0).unwrap_or(rect.right() - 16.0);
    // rank + class icon + name/handle, clipped to the name column
    painter.text(egui::pos2(rect.left() + 16.0, rect.center().y),
        egui::Align2::LEFT_CENTER, format!("{}", i + 1),
        egui::FontId::proportional(12.5), th_muted());
    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 44.0, rect.center().y - 16.0), egui::vec2(32.0, 32.0));
    match st.icon_texture(ui, &format!("classes-{}", norm(class))) {
        Some(id) => { painter.image(id, icon_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE); }
        None => { painter.rect_filled(icon_rect, 6.0, th_sel_bg()); }
    }
    let name_x = rect.left() + 88.0;
    let clip = egui::Rect::from_min_max(egui::pos2(name_x, rect.top()),
        egui::pos2(name_right.max(name_x + 40.0), rect.bottom()));
    let np = painter.with_clip_rect(clip);
    np.text(egui::pos2(name_x, rect.top() + 18.0), egui::Align2::LEFT_CENTER,
        &p.name, egui::FontId::proportional(15.0), th_accent());
    let sub = if p.handle.is_empty() { class.to_string() }
              else { format!("{class} · {}", p.handle) };
    np.text(egui::pos2(name_x, rect.top() + 38.0), egui::Align2::LEFT_CENTER,
        sub, egui::FontId::proportional(12.5), th_muted());
    // numeric columns: caption above value, right-aligned in fixed slots
    let value = |label: &str| -> (String, bool) {
        match label {
            "Damage" => (fmt_short(p.damage), true),
            "DPS" => (fmt_short(p.damage / span), false),
            "Combat DPS" => (fmt_short(p.damage / scoped_combat_time(snap, p, windows)), true),
            "Hits" => (fmt_full(p.hits as f64), false),
            "Crit" => (format!("{:.1}%", p.crit_rate() * 100.0), false),
            "CA" => (format!("{:.1}%", p.ca_rate() * 100.0), false),
            "Deaths" => (format!("{}", p.deaths), false),
            _ => (fmt_dur(p.last_t - p.first_t), false),
        }
    };
    for (label, _x0, x1) in &cols {
        painter.text(egui::pos2(x1 - 8.0, rect.top() + 16.0), egui::Align2::RIGHT_CENTER,
            label.to_uppercase(), egui::FontId::proportional(12.5), th_muted());
        let (v, strong) = value(label);
        painter.text(egui::pos2(x1 - 8.0, rect.top() + 38.0), egui::Align2::RIGHT_CENTER,
            v, egui::FontId::proportional(if strong { 16.0 } else { 14.0 }), th_ink());
    }
    focus_ring(ui, rect, &resp);
    resp.on_hover_text(format!("Open {} detail — powers, healing, deaths, timing", p.name)).clicked()
}

fn players(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap) {
    // Encounter multi-filter rescopes the whole list by time windows.
    let windows = focus_windows_custom(snap, None, &st.enc_filter,
        st.enc_window_filter.as_ref().map(|(a, b, _)| (*a, *b)));
    let scoped: Vec<PlayerStats> = snap.players.iter()
        .map(|pl| scope_player(pl, windows.as_deref(), None)).collect();
    let party_damage: f64 = scoped.iter().map(|pl| pl.damage).sum();
    let fill_h = (ui.available_height() - 4.0).clamp(320.0, 2400.0);
    card_frame(ui, st.card_progress(), |ui| {
        ui.set_min_height(fill_h);
        ui.horizontal(|ui| {
            heading(ui, &format!("Party Overview ({})", scoped.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.checkbox(&mut st.split_pets, "Split Pets");
                if ghost_button(ui, "Compare Players") { apply_tab_click(st, Tab::Compare); }
            });
        });
        muted(ui, format!("{COMBAT_DPS_LABEL} (one denominator everywhere native). DPS = damage / wall-clock span incl. idle. Click a player for full attack breakdown.{}",
            if windows.is_some() { " Encounter filter active: rescoped by time windows (exact; approx only past caps)." } else { "" }));
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            caption(ui, "Sort");
            for key in ["Damage", "DPS", "Combat DPS", "Hits", "Crit", "CA", "Deaths", "Duration"] {
                let sel = st.sort_key == key;
                let label = if sel { format!("{key} {}", if st.sort_asc { "\u{2191}" } else { "\u{2193}" }) } else { key.to_string() };
                if chip(ui, &label, sel) {
                    apply_sort_click(st, key);
                }
            }
        });
        ui.add_space(12.0);
        if scoped.is_empty() {
            empty_state(ui, "*", "No players yet", "Live: type /combatlog 1 in game, then fight — players appear automatically. Past fight: Open Past Log (amber, top right) or drag & drop a .log.");
        }
        let mut clicked: Option<String> = None;
        let mut clicked_pet: Option<(String, String)> = None;
        if st.split_pets {
            // Owners reduced by pet damage, pet rows interleaved + clickable.
            muted(ui, "Split Pets: owner damage excludes companions; click a companion row for its breakdown.".into());
            ui.add_space(8.0);
            for (i, (is_pet, owner, name, damage, hits)) in
                split_pet_rows(snap).into_iter().enumerate() {
                if is_pet {
                    let width = ui.available_width();
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(width, 48.0), egui::Sense::click());
                    ui.painter().rect_filled(rect, 8.0,
                        if resp.hovered() { th_hover() } else if i % 2 == 1 { th_zebra() } else { th_surface() });
                    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                    let cols = fixed_columns(rect.right() - 16.0, &party_columns(width));
                    let painter = ui.painter_at(rect);
                    painter.text(egui::pos2(rect.left() + 16.0, rect.center().y),
                        egui::Align2::LEFT_CENTER, format!("{}", i + 1),
                        egui::FontId::proportional(12.5), th_muted());
                    let name_x = rect.left() + 44.0;
                    let name_right = cols.first().map(|c| c.1 - 16.0)
                        .unwrap_or(rect.right() - 16.0);
                    let np = painter.with_clip_rect(egui::Rect::from_min_max(
                        egui::pos2(name_x, rect.top()),
                        egui::pos2(name_right.max(name_x + 40.0), rect.bottom())));
                    np.text(egui::pos2(name_x, rect.top() + 15.0),
                        egui::Align2::LEFT_CENTER, format!("\u{1f43e} {name}"),
                        egui::FontId::proportional(14.0), th_ink());
                    np.text(egui::pos2(name_x, rect.top() + 33.0),
                        egui::Align2::LEFT_CENTER, format!("companion of {}", nw_core::split_player_key(&owner).0),
                        egui::FontId::proportional(12.5), th_muted());
                    for (label, _x0, x1) in &cols {
                        painter.text(egui::pos2(x1 - 8.0, rect.top() + 13.0),
                            egui::Align2::RIGHT_CENTER, label.to_uppercase(),
                            egui::FontId::proportional(12.5), th_muted());
                        let v = match label.as_str() {
                            "Damage" => fmt_short(damage),
                            "Hits" => fmt_full(hits as f64),
                            "Combat DPS" => fmt_short(
                                damage / snap.player_combat_time_of(&owner).max(1.0)),
                            _ => "\u{2014}".to_string(),
                        };
                        painter.text(egui::pos2(x1 - 8.0, rect.top() + 33.0),
                            egui::Align2::RIGHT_CENTER, v,
                            egui::FontId::proportional(14.0), th_ink());
                    }
                    if resp.on_hover_text(format!("Open companion {name} detail")).clicked() {
                        clicked_pet = Some((owner.clone(), name.clone()));
                    }
                } else if let Some(pl) = scoped.iter().find(|pl| pl.key() == *owner) {
                    // reduced owner clone for display; click opens the player
                    let mut reduced = pl.clone();
                    let pet_dmg: f64 = snap.pets.iter()
                        .filter(|((o, _), _)| o == &owner).map(|(_, ps)| ps.damage).sum();
                    let pet_hits: u64 = snap.pets.iter()
                        .filter(|((o, _), _)| o == &owner).map(|(_, ps)| ps.hits).sum();
                    let pet_crits: u64 = snap.pets.iter()
                        .filter(|((o, _), _)| o == &owner).map(|(_, ps)| ps.crits).sum();
                    let pet_flanks: u64 = snap.pets.iter()
                        .filter(|((o, _), _)| o == &owner).map(|(_, ps)| ps.flanks).sum();
                    reduced.damage = (pl.damage - pet_dmg).max(0.0);
                    reduced.hits = pl.hits.saturating_sub(pet_hits);
                    reduced.crits = pl.crits.saturating_sub(pet_crits);
                    reduced.flanks = pl.flanks.saturating_sub(pet_flanks);
                    if player_row(ui, st, snap, i, &reduced, windows.as_deref()) {
                        clicked = Some(owner.clone());
                    }
                }
                ui.add_space(8.0);
            }
        } else {
            let mut rows: Vec<PlayerStats> = scoped.clone();
            sort_players(&mut rows, snap, st.sort_key, st.sort_asc);
            for (i, pl) in rows.iter().enumerate() {
                if player_row(ui, st, snap, i, pl, windows.as_deref()) { clicked = Some(pl.key()); }
                ui.add_space(8.0);
            }
        }
        if !scoped.is_empty() {
            ui.add_space(8.0);
            ui.separator();
            ui.horizontal(|ui| {
                nowrap(ui, format!("Party total \u{b7} {} players", scoped.len()), 13.0, th_ink(), true);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    nowrap(ui, format!("{} hits", fmt_full(scoped.iter().map(|pl| pl.hits).sum::<u64>() as f64)), 12.0, th_muted(), false);
                    nowrap(ui, format!("{} party Combat DPS", fmt_short(snap.combat_dps(party_damage))), 13.0, th_ink(), true);
                    nowrap(ui, fmt_short(party_damage), 14.0, th_ink(), true);
                });
            });
        }
        if let Some(name) = clicked { apply_player_click(st, name); }
        if let Some((owner, pet)) = clicked_pet { apply_pet_click(st, owner, pet); }
    });
}

/// Companion detail (Split Pets row click): powers, hits/crit/CA/max.
fn pet_detail(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap,
              owner: &str, pet: &str) {
    ui.horizontal(|ui| {
        if ghost_button(ui, "\u{2190} Players") { apply_tab_click(st, Tab::Players); }
        ui.label(egui::RichText::new(format!("\u{1f43e} {pet}")).size(22.0).strong());
        muted(ui, format!("companion of {}", nw_core::split_player_key(&owner).0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ghost_button(ui, "Open owner") {
apply_player_click(st, owner.to_string());
            }
        });
    });
    ui.add_space(12.0);
    let Some((_, ps)) = snap.pets.iter()
        .find(|((o, pn), _)| o == owner && pn == pet) else {
        card_frame(ui, st.card_progress(), |ui| {
            muted(ui, "Companion not in current parse.".into());
        });
        return;
    };
    let ps = ps.clone();
    ui.columns(5, |cols| {
        st.kpi(&mut cols[0], &format!("pet-dmg-{pet}"), "Damage", ps.damage, fmt_short, "companion total");
        st.kpi(&mut cols[1], &format!("pet-cdps-{pet}"), "Combat DPS",
               ps.damage / snap.player_combat_time_of(owner).max(1.0), fmt_short, COMBAT_DPS_LABEL);
        st.kpi(&mut cols[2], &format!("pet-hits-{pet}"), "Hits", ps.hits as f64, fmt_full,
               &format!("max hit {}", fmt_short(ps.max_hit)));
        card_frame(&mut cols[3], st.card_progress(), |ui| {
            caption(ui, "Crit / CA");
            ui.add_space(8.0);
            ui.label(egui::RichText::new(format!("{:.1}% / {:.1}%",
                if ps.hits > 0 { ps.crits as f64 / ps.hits as f64 * 100.0 } else { 0.0 },
                if ps.hits > 0 { ps.flanks as f64 / ps.hits as f64 * 100.0 } else { 0.0 }))
                .size(24.0).strong().color(th_ink()));
            muted(ui, format!("{} crits \u{b7} {} CA", ps.crits, ps.flanks));
        });
        st.kpi(&mut cols[4], &format!("pet-dur-{pet}"), "Duration",
               (ps.last_t - ps.first_t).max(0.0), fmt_dur, "first to last hit");
    });
    ui.add_space(16.0);
    card_frame(ui, st.card_progress(), |ui| {
        heading(ui, "Companion powers");
        ui.add_space(8.0);
        let mut powers: Vec<_> = ps.powers.iter().collect();
        powers.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
        if powers.is_empty() { muted(ui, "No per-power companion data yet".into()); }
        egui::ScrollArea::horizontal().id_salt("pet-powers-scroll").show(ui, |ui| {
        egui::Grid::new("pet-powers").striped(true).spacing([18.0, 12.0]).show(ui, |ui| {
            for h in ["Power", "Hits", "Damage", "%", "Avg", "Max", "Crit%", "CA%"] {
                nowrap(ui, h, 11.0, th_muted(), true);
            }
            ui.end_row();
            for (name, s) in &powers {
                ui.horizontal(|ui| {
                    st.power_icon(ui, name);
                    nowrap(ui, (*name).clone(), 12.0, th_ink(), false);
                });
                nowrap(ui, fmt_full(s.hits as f64), 13.0, th_ink(), false);
                nowrap(ui, fmt_short(s.damage), 13.0, th_ink(), true);
                nowrap(ui, format!("{:.1}%", if ps.damage > 0.0 { s.damage / ps.damage * 100.0 } else { 0.0 }), 13.0, th_ink(), false);
                nowrap(ui, fmt_short(if s.hits > 0 { s.damage / s.hits as f64 } else { 0.0 }), 13.0, th_ink(), false);
                nowrap(ui, fmt_short(s.max), 13.0, th_ink(), false);
                nowrap(ui, format!("{:.1}%", if s.hits > 0 { s.crits as f64 / s.hits as f64 * 100.0 } else { 0.0 }), 13.0, th_ink(), false);
                nowrap(ui, format!("{:.1}%", if s.hits > 0 { s.flanks as f64 / s.hits as f64 * 100.0 } else { 0.0 }), 13.0, th_ink(), false);
                ui.end_row();
            }
        }); });
    });
}

fn compare(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap) {
    // Focus chips + encounter multi-filter rescope KPI/category/timeline
    // by encounter time windows (exact from timestamped events).
    let windows = focus_windows_custom(snap, st.compare_focus_enc, &st.enc_filter,
        st.enc_window_filter.as_ref().map(|(a, b, _)| (*a, *b)));
    let (cmp_focus, cmp_filter_empty) = (st.compare_focus_enc, st.enc_filter.is_empty());
    let scoped_of = |pl: &PlayerStats| -> PlayerStats {
        let enc = if cmp_filter_empty {
            cmp_focus.and_then(|i| snap.enc_players.get(i))
                .and_then(|m| m.get(&pl.key()))
        } else { None };
        let mut out = scope_player(pl, windows.as_deref(), enc);
        if let Some(w) = &windows {
            out.timeline = scope_timeline(&pl.timeline, snap.first_t, w);
        }
        out
    };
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
                ui.checkbox(&mut st.pets_included, "Pets Included");
            });
        });
        ui.add_space(8.0);
        focus_chips(ui, snap, st, true);
        if windows.is_some() {
            muted(ui, "Focus active: KPI / category / timeline / healing / taken / shielding rescoped by encounter time windows (exact from timestamped events; approx only past per-player caps).".into());
        }
        muted(ui, COMBAT_DPS_LABEL.into());
        ui.add_space(12.0);
        for (i, pl) in snap.players.iter().enumerate() {
            let p = scoped_of(pl);
            let selected = st.compare.contains(&pl.key());
            // Real checkbox + real button side by side. (Was a painter
            // row with a child checkbox/labels overlaid: the checkbox
            // stole the row click and its local copy was discarded, so
            // clicking the checkbox itself did nothing.)
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let mut checked = selected;
                if ui.checkbox(&mut checked, "")
                    .on_hover_text(format!("{} {} for comparison",
                        if selected { "Remove" } else { "Tick" }, pl.name))
                    .changed() {
                    apply_compare_toggle(st, pl.key());
                }
                st.class_icon(ui, class_of(&p));
                let label = format!("{} \u{b7} {} \u{b7} {} \u{b7} {} Combat DPS \u{b7} Crit {:.1}% \u{b7} CA {:.1}%",
                    p.name, class_of(&p), fmt_short(p.damage),
                    fmt_short(p.damage / scoped_combat_time(snap, &p, windows.as_deref())),
                    p.crit_rate() * 100.0, p.ca_rate() * 100.0);
                let btn_w = ui.available_width().max(220.0);
                let btn = egui::Button::new(egui::RichText::new(label)
                        .size(13.5).strong().color(th_ink()))
                    .fill(if selected { th_sel_bg() }
                          else if i % 2 == 1 { th_zebra() } else { th_surface() })
                    .corner_radius(8)
                    .stroke(egui::Stroke::new(1.0_f32,
                        if selected { th_accent() } else { th_border() }))
                    .truncate();
                if ui.add_sized([btn_w, 46.0], btn)
                    .on_hover_text(format!("{} {} for comparison",
                        if selected { "Remove" } else { "Tick" }, pl.name))
                    .clicked() {
                    apply_compare_toggle(st, pl.key());
                }
            });
            ui.add_space(8.0);
        }
        if snap.players.is_empty() { empty_state(ui, "<>", "Waiting for combat", "Players appear here live once damage is recorded, or open a Past Log."); }
    });
    let chosen: Vec<PlayerStats> = snap.players.iter()
        .filter(|pl| st.compare.contains(&pl.key())).map(|pl| scoped_of(pl)).collect();
    if chosen.len() < 2 {
        ui.add_space(16.0);
        card_frame(ui, st.card_progress(), |ui| {
            empty_state(ui, "<>", "Select 2 or more players",
                "Tick players above — KPI cards, DPS timeline, category totals, activations, powers and per-encounter tables appear here.");
        });
        return;
    }
    ui.add_space(16.0);
    egui::ScrollArea::horizontal().id_salt("compare-kpis").show(ui, |ui| {
        ui.horizontal(|ui| {
            for (i, p) in chosen.iter().enumerate() {
                let span = (p.last_t - p.first_t).max(1.0);
                let shown = st.tween(ui, &format!("cmp-{}", p.name), p.damage);
                ui.allocate_ui_with_layout(egui::vec2(250.0, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min), |ui| {
                    card_frame(ui, st.card_progress(), |ui| {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                            ui.painter().rect_filled(r, 3.0, palette(i));
                            st.class_icon(ui, class_of(p));
                            ui.label(egui::RichText::new(&p.name).size(15.0).strong().color(th_ink()));
                        });
                        muted(ui, class_of(p).to_string());
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new(fmt_short(shown)).size(26.0).strong().color(th_ink()));
                        caption(ui, "Total damage");
                        ui.add_space(8.0);
                        for (label, value) in [
                            ("DPS", fmt_short(p.damage / span)),
                            ("Combat DPS", fmt_short(p.damage / scoped_combat_time(snap, &p, windows.as_deref()))),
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
                                    ui.label(egui::RichText::new(value).size(13.0).strong().color(th_ink()));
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
        {
            let labels: Vec<&str> = CompareSubtab::ALL.iter()
                .map(|s| s.label()).collect();
            let sel = CompareSubtab::ALL.iter()
                .position(|s| *s == st.compare_subtab).unwrap_or(0);
            if let Some(i) = segmented(ui, &labels, sel) {
                st.compare_subtab = CompareSubtab::ALL[i];
            }
        }
        ui.add_space(12.0);
        match st.compare_subtab {
            CompareSubtab::Timeline => {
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
                        let peak = p.timeline.iter().map(|v| v / 5.0).fold(0.0, f64::max);
                        ui.label(egui::RichText::new(format!("{} · peak {} DPS", p.name, fmt_short(peak)))
                            .size(12.0).color(th_muted()));
                        ui.add_space(8.0);
                    }
                });
            }
            CompareSubtab::Category => {
                heading(ui, "Category Totals");
                ui.add_space(8.0);
                let mut cats: Vec<&'static str> = Vec::new();
                for p in &chosen { for (c, _) in category_totals(p) { if !cats.contains(&c) { cats.push(c); } } }
                egui::ScrollArea::horizontal().id_salt("compare-cats-scroll").show(ui, |ui| {
                egui::Grid::new("compare-cats").striped(true).spacing([24.0, 12.0]).show(ui, |ui| {
                    nowrap(ui, "Category", 11.0, th_muted(), true);
                    for p in &chosen { nowrap(ui, p.name.clone(), 11.0, th_muted(), true); }
                    ui.end_row();
                    for c in &cats {
                        nowrap(ui, *c, 13.0, th_ink(), true);
                        for p in &chosen {
                            let v = category_totals(p).iter().find(|(k, _)| k == c).map(|(_, v)| *v).unwrap_or(0.0);
                            nowrap(ui, format!("{} ({:.1}%)", fmt_short(v),
                                if p.damage > 0.0 { v / p.damage * 100.0 } else { 0.0 }), 13.0, th_ink(), false);
                        }
                        ui.end_row();
                    }
                }); });
                ui.add_space(12.0);
                heading(ui, "Category damage — first selected vs rest");
                ui.add_space(8.0);
                let items: Vec<ChartItem> = cats.iter().enumerate().map(|(i, c)| ChartItem {
                    label: c.to_string(),
                    value: category_totals(&chosen[0]).iter().find(|(k, _)| k == c).map(|(_, v)| *v).unwrap_or(0.0),
                    color: palette(i),
                }).collect();
                bar_chart(ui, &items, 170.0, progress);
            }
            CompareSubtab::Activations => {
                heading(ui, "Activations — bar per cast");
                muted(ui, "Gold outline = crit cast. Pick one category.".into());
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if chip(ui, "All categories", st.compare_act_cat.is_none()) {
                        st.compare_act_cat = None;
                    }
                    for (_, cat) in SHOW_CATS {
                        if chip(ui, cat, st.compare_act_cat == Some(cat)) {
                            apply_compare_act_cat(st, cat);
                        }
                    }
                });
                // Per-Skill dropdown (NW Hub): one skill across all chosen.
                let mut skill_names: Vec<String> = Vec::new();
                for p in &chosen { for a in &p.activations {
                    if st.compare_act_cat.map(|c| a.category == c).unwrap_or(true)
                        && !skill_names.contains(&a.power) {
                        skill_names.push(a.power.clone());
                    } } }
                skill_names.sort();
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Per-Skill").size(13.0).color(th_muted()))
                        .on_hover_text("Show casts of one skill only, for every selected player.");
                    egui::ComboBox::from_id_salt("compare-per-skill")
                        .selected_text(st.compare_act_power.as_deref().unwrap_or("All skills"))
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(st.compare_act_power.is_none(), "All skills").clicked() {
                                st.compare_act_power = None;
                            }
                            for n in &skill_names {
                                if ui.selectable_label(
                                    st.compare_act_power.as_deref() == Some(n.as_str()), n).clicked() {
                                    st.compare_act_power = Some(n.clone());
                                }
                            }
                        });
                    if st.compare_act_power.is_some() && ghost_button(ui, "Clear skill") {
                        st.compare_act_power = None;
                    }
                });
                ui.add_space(12.0);
                for (i, p) in chosen.iter().enumerate() {
                    let acts: Vec<&nw_core::Activation> = p.activations.iter()
                        .filter(|a| st.compare_act_cat.map(|c| a.category == c).unwrap_or(true))
                        .filter(|a| st.compare_act_power.as_deref()
                            .map(|n| a.power == n).unwrap_or(true))
                        .collect();
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                        ui.painter().rect_filled(r, 3.0, palette(i));
                        ui.label(egui::RichText::new(format!("{} — {} casts", p.name, acts.len()))
                            .size(13.0).strong().color(th_ink()));
                    });
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 84.0), egui::Sense::hover());
                    let painter = ui.painter_at(rect);
                    painter.rect_filled(rect, 8.0, th_chart_bg());
                    if !acts.is_empty() {
                        let max_d = acts.iter().map(|a| a.damage).fold(1.0, f64::max);
                        let (t0, t1) = (acts.first().unwrap().t, acts.last().unwrap().t.max(acts.first().unwrap().t + 1.0));
                        let stride = (acts.len() / 1200).max(1);
                        for a in acts.iter().step_by(stride) {
                            let x = rect.left() + 8.0 + (rect.width() - 16.0)
                                * ((a.t - t0) / (t1 - t0)) as f32;
                            let h = (rect.height() - 16.0) * (a.damage / max_d) as f32;
                            let bar = egui::Rect::from_min_max(
                                egui::pos2(x - 1.5, rect.bottom() - 8.0 - h),
                                egui::pos2(x + 1.5, rect.bottom() - 8.0));
                            painter.rect_filled(bar, 1.0, palette(i));
                            if a.crit {
                                painter.rect_stroke(bar.expand(1.0), 1.0,
                                    egui::Stroke::new(1.0_f32, GOLD),
                                    egui::StrokeKind::Outside);
                            }
                        }
                        if let Some(pos) = resp.hover_pos() {
                            if let Some(a) = acts.iter().min_by(|a, b| {
                                let xa = rect.left() + 8.0 + (rect.width() - 16.0) * ((a.t - t0) / (t1 - t0)) as f32;
                                let xb = rect.left() + 8.0 + (rect.width() - 16.0) * ((b.t - t0) / (t1 - t0)) as f32;
                                (xa - pos.x).abs().partial_cmp(&(xb - pos.x).abs()).unwrap()
                            }) {
                                let (power, cat, t, dmg, crit) =
                                    (a.power.clone(), a.category, a.t, a.damage, a.crit);
                                resp.clone().on_hover_ui_at_pointer(|ui| {
                                    ui.label(egui::RichText::new(power).size(12.0).strong());
                                    ui.label(format!("{cat} · t +{} · {}{}",
                                        fmt_dur(t - snap.first_t), fmt_full(dmg),
                                        if crit { " · CRIT" } else { "" }));
                                });
                            }
                        }
                    }
                    // Per-Skill dropdowns
                    let mut by_power: HashMap<&str, (usize, f64)> = HashMap::new();
                    for a in &acts {
                        let e = by_power.entry(a.power.as_str()).or_default();
                        e.0 += 1; e.1 += a.damage;
                    }
                    let mut skills: Vec<_> = by_power.into_iter().collect();
                    skills.sort_by(|a, b| b.1.1.partial_cmp(&a.1.1).unwrap());
                    egui::CollapsingHeader::new(format!("Per-Skill — {}", p.name))
                        .id_salt(format!("cmp-skills-{}", p.name)).show(ui, |ui| {
                        for (power, (casts, dmg)) in skills.iter().take(20) {
                            ui.horizontal(|ui| {
                                st.power_icon(ui, power);
                                trunc_label(ui, (*power).to_string(), 12.0, th_ink(), false);
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    muted(ui, format!("{casts} casts"));
                                    ui.label(egui::RichText::new(fmt_short(*dmg)).size(12.0).strong().color(th_ink()));
                                });
                            });
                        }
                    });
                    ui.add_space(12.0);
                }
            }
            CompareSubtab::Powers => {
                heading(ui, "Powers — side by side");
                ui.add_space(8.0);
                let mut names: Vec<String> = Vec::new();
                for p in &chosen {
                    let mut top: Vec<_> = p.power_stats.iter().collect();
                    top.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
                    for (name, _) in top.iter().take(15) {
                        if !names.contains(name) { names.push((*name).clone()); }
                    }
                }
                names.sort_by(|a, b| {
                    let sum = |n: &String| chosen.iter()
                        .filter_map(|p| p.power_stats.get(n)).map(|s| s.damage).sum::<f64>();
                    sum(b).partial_cmp(&sum(a)).unwrap()
                });
                egui::ScrollArea::horizontal().id_salt("compare-powers-scroll").show(ui, |ui| {
                egui::Grid::new("compare-powers").striped(true).spacing([24.0, 12.0]).show(ui, |ui| {
                    nowrap(ui, "Power", 11.0, th_muted(), true);
                    for p in &chosen { nowrap(ui, p.name.clone(), 11.0, th_muted(), true); }
                    ui.end_row();
                    for name in names.iter().take(30) {
                        ui.horizontal(|ui| {
                            st.power_icon(ui, name);
                            nowrap(ui, name.clone(), 12.0, th_ink(), false);
                        });
                        for p in &chosen {
                            match p.power_stats.get(name) {
                                Some(s) => nowrap(ui, format!("{} · {} hits · {:.1}% crit",
                                    fmt_short(s.damage), s.hits,
                                    if s.hits > 0 { s.crits as f64 / s.hits as f64 * 100.0 } else { 0.0 }),
                                    13.0, th_ink(), false),
                                None => nowrap(ui, "—", 13.0, th_muted(), false),
                            }
                        }
                        ui.end_row();
                    }
                }); });
            }
            CompareSubtab::PerEncounter => {
                heading(ui, "Per-Encounter");
                muted(ui, "Damage per encounter from raw hits in each encounter window.".into());
                ui.add_space(8.0);
                egui::ScrollArea::horizontal().id_salt("compare-enc-scroll").show(ui, |ui| {
                egui::Grid::new("compare-enc").striped(true).spacing([24.0, 12.0]).show(ui, |ui| {
                    nowrap(ui, "Encounter", 11.0, th_muted(), true);
                    nowrap(ui, "Outcome", 11.0, th_muted(), true);
                    nowrap(ui, "Duration", 11.0, th_muted(), true);
                    for p in &chosen { nowrap(ui, format!("{} (Combat DPS)", p.name), 11.0, th_muted(), true); }
                    ui.end_row();
                    for (i, e) in snap.encounters.iter().enumerate() {
                        let boss = e.class == EncounterClass::Boss;
                        nowrap(ui, format!("{}#{} {}{}", if boss { "Boss · " } else { "" },
                            i + 1, e.top_target,
                            if e.extra > 0 { format!(" +{}", e.extra) } else { String::new() }),
                            13.0, th_ink(), true);
                        nowrap(ui, outcome_label(e), 12.0, th_muted(), false);
                        nowrap(ui, fmt_dur(e.duration()), 13.0, th_ink(), false);
                        for p in &chosen {
                            let dmg: f64 = if !p.raw_hits.is_empty() {
                                p.raw_hits.iter()
                                    .filter(|h| h.t >= e.start && h.t <= e.end)
                                    .map(|h| h.applied).sum()
                            } else {
                                p.activations.iter()
                                    .filter(|a| a.t >= e.start && a.t <= e.end)
                                    .map(|a| a.damage).sum()
                            };
                            nowrap(ui, format!("{} ({})", fmt_short(dmg),
                                fmt_short(if e.duration() > 0.0 { dmg / e.duration() } else { 0.0 })),
                                13.0, th_ink(), false);
                        }
                        ui.end_row();
                    }
                }); });
                if snap.encounters.is_empty() { empty_state(ui, "*", "No encounters yet", "Encounters close after a 5s combat gap; boss pulls are detected and labelled."); }
            }
        }
    });
}

fn rotation(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap) {
    // Approx debuff windows/glow from the debuff engine settings
    // (p10 baseline, scope player/party/target/power). Refs only —
    // no per-frame activation clones (perf).
    let keys: Vec<String> = snap.players.iter().map(|pl| pl.key()).collect();
    let all_refs: Vec<(&str, &nw_core::Activation)> = snap.players.iter()
        .zip(&keys).flat_map(|(pl, k)|
            pl.activations.iter().map(move |a| (k.as_str(), a))).collect();
    let debuff_windows = nw_core::debuff_windows_scoped(&all_refs, st.debuff);
    let glow_flags = nw_core::debuff_glow_scoped(&all_refs, st.debuff);
    let glow_set: HashSet<(String, i64, String)> = all_refs.iter()
        .zip(&glow_flags).filter(|(_, g)| **g)
        .map(|((k, a), _)| (k.to_string(), (a.t * 10.0) as i64, a.power.clone()))
        .collect();
    card_frame(ui, st.card_progress(), |ui| {
        ui.horizontal(|ui| {
            heading(ui, "Party Rotation");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if chip(ui, "Fit", (st.rot_zoom - 1.0).abs() < 0.01 && st.rot_pan == 0.0) {
                    apply_rot_fit(st);
                }
                if ghost_button(ui, "+") { apply_rot_zoom(st, 1.5); }
                ui.label(egui::RichText::new(format!("{:.0}%", st.rot_zoom * 100.0)).size(12.0).strong().color(th_ink()));
                if ghost_button(ui, "−") { apply_rot_zoom(st, 1.0 / 1.5); }
                muted(ui, "Zoom".into());
            });
        });
        muted(ui, format!("One lane per player, shared time axis. Each cast shows its power icon (bigger = more damage; gold ring = crit, blue ring = Combat Advantage). Drag a lane to pan, Ctrl+wheel to zoom, Shift+wheel to pan. Green bands = debuff windows ({DEBUFF_APPROX_LABEL}); purple glow = cast inside a window. Hover a cast for details."));
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            for (label, color) in [("CA", CA_BLUE), ("Crit", GOLD),
                ("Deflected", egui::Color32::from_rgb(203, 213, 225)),
                ("Debuff glow (approx)", egui::Color32::from_rgb(147, 51, 234)),
                ("Debuff window (approx)", egui::Color32::from_rgb(34, 197, 94)),
                ("Other", th_accent())] {
                let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 5.0, color);
                ui.label(egui::RichText::new(label).size(12.5).color(th_muted()));
                ui.add_space(8.0);
            }
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            caption(ui, "Show");
            for (label, cat) in SHOW_CATS {
                let on = st.show_cats.contains(cat);
                if chip(ui, label, on) {
                    apply_show_cat_toggle(st, cat);
                }
            }
            if chip(ui, "DoT ticks", st.show_dot) { st.show_dot = !st.show_dot; }
            if ghost_button(ui, "NW Hub defaults") {
                st.show_cats = ["Encounter", "Daily", "Artifact", "Mount", "Belt"]
                    .into_iter().collect();
                st.show_dot = false;
            }
        });
        muted(ui, "NW Hub default: Encounters, Dailies, Artifacts, Mount and Belt on; At-Wills, Procs, Pets, Unknown and DoT ticks off.".into());
        ui.add_space(8.0);
        debuff_settings_ui(ui, st);
    });
    ui.add_space(16.0);
    if snap.players.is_empty() {
        card_frame(ui, st.card_progress(), |ui| { empty_state(ui, "*", "Waiting for combat", "Rotation lanes appear once activations are recorded — /combatlog 1, then fight, or Open Past Log."); });
        return;
    }
    let t0 = snap.first_t;
    let t1 = snap.last_t.max(t0 + 1.0);
    let (show_cats, show_dot) = (st.show_cats.clone(), st.show_dot);
    let total_visible: usize = snap.players.iter().map(|pl| visible_activations(pl, &show_cats, show_dot).len()).sum();
    // Embedded power icons for every distinct visible cast (cached
    // textures; budgeted decode fills over a few frames, dot fallback).
    let mut power_tex: HashMap<String, egui::TextureId> = HashMap::new();
    {
        let mut distinct: Vec<String> = Vec::new();
        for pl in &snap.players {
            for a in visible_activations(pl, &show_cats, show_dot) {
                if !distinct.contains(&a.power) { distinct.push(a.power.clone()); }
            }
        }
        for power in distinct {
            let key = format!("powers-{}", norm(&power));
            if let Some(id) = st.icon_texture(ui, &key) { power_tex.insert(power, id); }
        }
    }
    card_frame(ui, st.card_progress(), |ui| {
        muted(ui, format!("{} activations shown · span {} · {} approx debuff windows",
            fmt_full(total_visible as f64), fmt_dur(t1 - t0), debuff_windows.len()));
        ui.add_space(8.0);
        let view_w = (ui.available_width() - 170.0).max(300.0);
        let lane_w = view_w * st.rot_zoom;
        let max_pan = (lane_w - view_w).max(0.0);
        st.rot_pan = st.rot_pan.clamp(0.0, max_pan);
        let pan = st.rot_pan;
        // time axis (panned with lanes)
        ui.horizontal(|ui| {
            ui.allocate_exact_size(egui::vec2(160.0, 16.0), egui::Sense::hover());
            let (rect, _) = ui.allocate_exact_size(egui::vec2(view_w, 16.0), egui::Sense::hover());
            let painter = ui.painter_at(rect).with_clip_rect(rect);
            for i in 0..=12 {
                let x = rect.left() - pan + lane_w * i as f32 / 12.0;
                if x >= rect.left() - 30.0 && x <= rect.right() + 30.0 {
                    painter.text(egui::pos2(x, rect.top()), egui::Align2::CENTER_TOP,
                        fmt_dur((t1 - t0) * i as f64 / 12.0), egui::FontId::proportional(12.5), th_muted());
                }
            }
        });
        let mut drag_dx = 0.0f32;
        let mut wheel_zoom = 1.0f32;
        let mut wheel_pan = 0.0f32;
        for (pi, pl) in snap.players.iter().take(12).enumerate() {
            let visible = visible_activations(pl, &show_cats, show_dot);
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(egui::vec2(160.0, 56.0),
                    egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.horizontal(|ui| {
                        st.class_icon(ui, class_of(pl));
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&pl.name).size(12.0).strong().color(th_ink()));
                            muted(ui, format!("{} casts", visible.len()));
                        });
                    });
                });
                let (rect, resp) = ui.allocate_exact_size(
                    egui::vec2(view_w, 56.0), egui::Sense::click_and_drag());
                if resp.dragged() {
                    drag_dx += resp.drag_delta().x;
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                } else if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                    let (scroll, ctrl, shift) = ui.ctx().input(|i| {
                        (i.smooth_scroll_delta, i.modifiers.ctrl, i.modifiers.shift)
                    });
                    if ctrl && scroll.y != 0.0 {
                        wheel_zoom *= (scroll.y * 0.002).exp();
                    } else if shift && scroll.y != 0.0 {
                        wheel_pan += scroll.y;
                    }
                }
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 8.0,
                    if pi % 2 == 1 { th_zebra() } else { th_chart_bg() });
                if resp.hovered() {
                    painter.rect_stroke(rect, 8.0, egui::Stroke::new(1.0_f32, th_border()),
                        egui::StrokeKind::Inside);
                }
                let lane = painter.with_clip_rect(rect);
                let x_at = |t: f64| rect.left() - pan
                    + lane_w * ((t - t0) / (t1 - t0)) as f32;
                // encounter bands (faint) under approx debuff windows (green)
                for e in &snap.encounters {
                    let (x0, x1) = (x_at(e.start), x_at(e.end));
                    if x1 < rect.left() || x0 > rect.right() { continue; }
                    lane.rect_filled(egui::Rect::from_min_max(
                        egui::pos2(x0, rect.top()), egui::pos2(x1.max(x0 + 1.0), rect.bottom())),
                        0.0, egui::Color32::from_rgba_unmultiplied(34, 197, 94, 14));
                }
                for (a, b) in &debuff_windows {
                    let (x0, x1) = (x_at(*a), x_at(*b));
                    if x1 < rect.left() || x0 > rect.right() { continue; }
                    lane.rect_filled(egui::Rect::from_min_max(
                        egui::pos2(x0, rect.top()), egui::pos2(x1.max(x0 + 1.0), rect.bottom())),
                        0.0, egui::Color32::from_rgba_unmultiplied(34, 197, 94, 52));
                }
                let max_d = visible.iter().map(|a| a.damage).fold(1.0, f64::max);
                let stride = (visible.len() / 2500).max(1);
                for a in visible.iter().step_by(stride) {
                    let x = x_at(a.t);
                    if x < rect.left() - 10.0 || x > rect.right() + 10.0 { continue; }
                    let r = 2.5 + 5.5 * (a.damage / max_d).sqrt() as f32;
                    if glow_set.contains(&(pl.key(), (a.t * 10.0) as i64, a.power.clone()))
                        || in_windows(a.t, &debuff_windows) {
                        lane.circle_filled(egui::pos2(x, rect.center().y), r + 9.0,
                            egui::Color32::from_rgba_unmultiplied(147, 51, 234, 110));
                    }
                    let color = if a.deflected { egui::Color32::from_rgb(203, 213, 225) }
                        else if a.crit { GOLD } else if a.flank { CA_BLUE } else { th_accent() };
                    match power_tex.get(&a.power) {
                        Some(tex) => {
                            // Power icon per cast, sized by damage.
                            let size = 16.0 + 14.0 * (a.damage / max_d).sqrt() as f32;
                            let icon_rect = egui::Rect::from_center_size(
                                egui::pos2(x, rect.center().y), egui::vec2(size, size));
                            lane.image(*tex, icon_rect,
                                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                if a.deflected {
                                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 110)
                                } else { egui::Color32::WHITE });
                            if a.crit || a.flank {
                                lane.rect_stroke(icon_rect.expand(1.5), 5.0,
                                    egui::Stroke::new(1.8_f32, color),
                                    egui::StrokeKind::Outside);
                            }
                        }
                        None => {
                            // No wiki art for this power: honest dot fallback.
                            lane.circle_filled(egui::pos2(x, rect.center().y), r, color);
                        }
                    }
                }
                if let Some(pos) = resp.hover_pos() {
                    if let Some(a) = visible.iter().min_by(|a, b| {
                        (x_at(a.t) - pos.x).abs().partial_cmp(&(x_at(b.t) - pos.x).abs()).unwrap()
                    }) {
                        let x = x_at(a.t);
                        if (x - pos.x).abs() < 14.0 {
                            lane.circle_stroke(egui::pos2(x, rect.center().y), 17.0,
                                egui::Stroke::new(1.5_f32, th_ink()));
                            let (power, cat, t, dmg, base, crit, flank, hits, dot) =
                                (a.power.clone(), a.category, a.t, a.damage, a.base,
                                 a.crit, a.flank, a.hits, a.dot);
                            let in_window = in_windows(t, &debuff_windows);
                            let hover_tex = power_tex.get(&power).copied();
                            resp.clone().on_hover_ui_at_pointer(|ui| {
                                ui.horizontal(|ui| {
                                    if let Some(tex) = hover_tex {
                                        ui.add(egui::Image::new((tex, egui::vec2(28.0, 28.0)))
                                            .corner_radius(8));
                                    }
                                    ui.label(egui::RichText::new(power).size(12.0).strong());
                                });
                                ui.label(format!("{cat} · t +{} · {hits} hits{}", fmt_dur(t - t0),
                                    if dot { " · DoT" } else { "" }));
                                ui.label(format!("This cast {} · {:.2}× base{}",
                                    fmt_full(dmg), if base > 0.0 { dmg / base } else { 0.0 },
                                    if crit { " · CRIT" } else { "" }));
                                if flank { ui.label("Combat Advantage"); }
                                ui.label(if in_window {
                                    format!("Inside approx debuff window ({DEBUFF_APPROX_LABEL})")
                                } else {
                                    format!("Below/outside approx window ({DEBUFF_APPROX_LABEL})")
                                });
                            });
                        }
                    }
                }
            });
            ui.add_space(8.0);
        }
        if drag_dx != 0.0 { st.rot_pan = (st.rot_pan - drag_dx).clamp(0.0, max_pan); }
        if wheel_pan != 0.0 { st.rot_pan = (st.rot_pan - wheel_pan).clamp(0.0, max_pan); }
        if wheel_zoom != 1.0 {
            st.rot_zoom = (st.rot_zoom * wheel_zoom).clamp(0.5, 24.0);
        }
    });
}

/// Heatmap: top-15 powers x 5s buckets (aggregated wider on long logs).
fn heatmap(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap, p: &PlayerStats) {
    let mut totals: HashMap<&str, f64> = HashMap::new();
    for h in &p.raw_hits { *totals.entry(h.power.as_str()).or_default() += h.applied; }
    let mut powers: Vec<(&str, f64)> = totals.into_iter().collect();
    powers.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    powers.truncate(15);
    if powers.is_empty() { muted(ui, "No raw hits yet for heatmap".into()); return; }
    let span = (snap.last_t - snap.first_t).max(5.0);
    let bucket_s = if span / 5.0 > 120.0 { (span / 120.0 / 5.0).ceil() * 5.0 } else { 5.0 };
    let n_buckets = ((span / bucket_s).ceil() as usize).max(1);
    let mut grid: HashMap<(&str, usize), f64> = HashMap::new();
    let mut max_v = 1.0f64;
    for h in &p.raw_hits {
        let b = (((h.t - snap.first_t) / bucket_s).floor() as usize).min(n_buckets - 1);
        let v = grid.entry((h.power.as_str(), b)).or_default();
        *v += h.applied;
        if *v > max_v { max_v = *v; }
    }
    muted(ui, format!("Top {} powers × {}s buckets (raw hits)", powers.len(), bucket_s as u64));
    ui.add_space(8.0);
    let label_w = 170.0f32;
    let cell_w = ((ui.available_width() - label_w) / n_buckets as f32).max(3.0);
    let cell_h = 20.0f32;
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(label_w + cell_w * n_buckets as f32, cell_h * powers.len() as f32),
        egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let mut hovered: Option<(String, usize, f64)> = None;
    for (row, (power, _)) in powers.iter().enumerate() {
        let y = rect.top() + row as f32 * cell_h;
        let clip = egui::Rect::from_min_max(
            egui::pos2(rect.left(), y), egui::pos2(rect.left() + label_w - 8.0, y + cell_h));
        painter.with_clip_rect(clip).text(
            egui::pos2(rect.left(), y + cell_h / 2.0), egui::Align2::LEFT_CENTER,
            *power, egui::FontId::proportional(11.0), th_muted());
        for b in 0..n_buckets {
            let v = grid.get(&(*power, b)).cloned().unwrap_or(0.0);
            let cell = egui::Rect::from_min_size(
                egui::pos2(rect.left() + label_w + b as f32 * cell_w, y + 1.0),
                egui::vec2((cell_w - 1.0).max(1.0), cell_h - 2.0));
            let alpha = if v > 0.0 { 40 + (215.0 * (v / max_v).sqrt()) as u8 } else { 0 };
            painter.rect_filled(cell, 2.0,
                if v > 0.0 { egui::Color32::from_rgba_unmultiplied(79, 70, 229, alpha) }
                else { th_track() });
            if let Some(pos) = resp.hover_pos() {
                if cell.contains(pos) { hovered = Some((power.to_string(), b, v)); }
            }
        }
    }
    let _ = st;
    if let Some((power, b, v)) = hovered {
        resp.clone().on_hover_ui_at_pointer(|ui| {
            ui.label(egui::RichText::new(power).size(12.0).strong());
            ui.label(format!("t +{} · {}", fmt_dur(b as f64 * bucket_s), fmt_full(v)));
        });
    }
}

/// Incoming-damage timeline (5s buckets) with red death markers.
fn incoming_chart(ui: &mut egui::Ui, snap: &Snap, p: &PlayerStats) {
    if p.incoming_timeline.is_empty() {
        muted(ui, "No incoming timeline yet".into());
        return;
    }
    let series = vec![("Incoming".to_string(),
        p.incoming_timeline.iter().map(|v| v / 5.0).collect::<Vec<f64>>(),
        egui::Color32::from_rgb(220, 38, 38))];
    area_chart(ui, &series, 150.0, 1.0);
    if !p.death_log.is_empty() {
        muted(ui, format!("Deaths · {} death(s) at: {}", p.death_log.len(),
            p.death_log.iter().map(|(t, _)| fmt_dur(t - snap.first_t))
                .collect::<Vec<_>>().join(", ")));
    }
}

/// Healing/Shielding: full table + chart + copy/export CSV.
fn amount_section(ui: &mut egui::Ui, st: &mut DashState, title: &str,
                  map: &HashMap<String, nw_core::AmountStats>, total: f64,
                  progress: f32) {
    ui.horizontal(|ui| {
        heading(ui, title);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ghost_button(ui, &format!("Export {title} CSV")) {
                let c = amount_csv(map, total);
                do_export(st, &format!("dpspulse-{}.csv", title.to_lowercase()), &c);
            }
            if ghost_button(ui, &format!("Copy {title} CSV")) {
                ui.ctx().copy_text(amount_csv(map, total));
                st.export_msg = Some(format!("{title} CSV copied to clipboard"));
            }
        });
    });
    ui.add_space(8.0);
    let mut rows: Vec<_> = map.iter().collect();
    rows.sort_by(|a, b| b.1.amount.partial_cmp(&a.1.amount).unwrap());
    if rows.is_empty() { muted(ui, "None".into()); return; }
    let items: Vec<ChartItem> = rows.iter().take(8).enumerate()
        .map(|(i, (name, s))| ChartItem {
            label: (*name).clone(), value: s.amount, color: palette(i) }).collect();
    bar_chart(ui, &items, 150.0, progress);
    ui.add_space(12.0);
    egui::ScrollArea::horizontal().id_salt(format!("amount-{title}")).show(ui, |ui| {
    egui::Grid::new(format!("amount-grid-{title}")).striped(true)
        .spacing([18.0, 12.0]).show(ui, |ui| {
        for h in ["Power", "Hits", "Amount", "%", "Avg", "Max"] {
            nowrap(ui, h, 11.0, th_muted(), true);
        }
        ui.end_row();
        for (name, s) in &rows {
            ui.horizontal(|ui| {
                st.power_icon(ui, name);
                nowrap(ui, (*name).clone(), 12.0, th_ink(), false);
            });
            nowrap(ui, fmt_full(s.hits as f64), 13.0, th_ink(), false);
            nowrap(ui, fmt_short(s.amount), 13.0, th_ink(), true);
            nowrap(ui, format!("{:.1}%", if total > 0.0 { s.amount / total * 100.0 } else { 0.0 }), 13.0, th_ink(), false);
            nowrap(ui, fmt_short(if s.hits > 0 { s.amount / s.hits as f64 } else { 0.0 }), 13.0, th_ink(), false);
            nowrap(ui, fmt_short(s.max), 13.0, th_ink(), false);
            ui.end_row();
        }
    }); });
}

/// Drill-down: vertical section subnav (left) + detail content (right).
/// Same sections as the tree children under the selected player.
fn player_detail(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap, orig: &PlayerStats) {
    // Explicit layouts both sides: allocate_ui inherited horizontal_top's
    // left-to-right layout, so the section subnav stacked sideways and
    // its rows were squeezed/off-target (same bug class as left_nav).
    let total = ui.available_width();
    let side_w = 196.0f32.min(total * 0.35);
    let main_w = (total - side_w - 8.0).max(320.0);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(side_w, ui.available_height()),
            egui::Layout::top_down(egui::Align::Min), |ui| {
            egui::Frame::new().fill(th_surface()).corner_radius(12)
                .stroke(egui::Stroke::new(1.0_f32, th_border()))
                .inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                caption(ui, "Player sections");
                ui.add_space(8.0);
                let mut rows: Vec<(String, Option<&'static str>)> =
                    vec![("All sections".into(), None)];
                for sec in DETAIL_SECTIONS {
                    rows.push((sec.to_string(), Some(sec)));
                }
                for (label, sec) in rows {
                    let sel = st.detail_section == sec;
                    let width = ui.available_width();
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(width, 34.0), egui::Sense::click());
                    let painter = ui.painter_at(rect);
                    if sel {
                        painter.rect_filled(rect, 8.0, th_sel_bg());
                        let mut bar = rect; bar.set_width(3.0);
                        painter.rect_filled(bar, 2.0, th_accent());
                    } else if resp.hovered() {
                        painter.rect_filled(rect, 8.0, th_hover());
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    painter.with_clip_rect(rect.shrink2(egui::vec2(6.0, 0.0)))
                        .text(egui::pos2(rect.left() + 12.0, rect.center().y),
                            egui::Align2::LEFT_CENTER, &label,
                            egui::FontId::proportional(13.5),
                            if sel { th_ink() } else { th_muted() });
                    focus_ring(ui, rect, &resp);
                    if resp.on_hover_text(&label).clicked() {
                        apply_detail_section(st, sec);
                    }
                    ui.add_space(8.0);
                }
            });
        });
        ui.add_space(8.0);
        ui.allocate_ui_with_layout(egui::vec2(main_w, ui.available_height()),
            egui::Layout::top_down(egui::Align::Min),
            |ui| player_detail_content(ui, st, snap, orig));
    });
}

fn player_detail_content(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap, orig: &PlayerStats) {
    // Focus rescope: All + boss encounters (+ non-boss), or the encounter
    // multi-filter. Powers/deaths/timeline/healing/taken/shielding exact
    // from timestamped core events; archived encounters exact via
    // EncPlayer aggregates even past the per-player caps.
    let windows = focus_windows_custom(snap, st.focus_enc, &st.enc_filter,
        st.enc_window_filter.as_ref().map(|(a, b, _)| (*a, *b)));
    let enc = if st.enc_filter.is_empty() {
        st.focus_enc.and_then(|i| snap.enc_players.get(i))
            .and_then(|m| m.get(&orig.key()))
    } else { None };
    let mut scoped = scope_player(orig, windows.as_deref(), enc);
    if let Some(w) = &windows {
        scoped.timeline = scope_timeline(&orig.timeline, snap.first_t, w);
        scoped.incoming_timeline =
            scope_timeline(&orig.incoming_timeline, snap.first_t, w);
    }
    let p = &scoped;
    let class = class_of(orig);
    let combat_t = scoped_combat_time(snap, orig, windows.as_deref());
    ui.horizontal(|ui| {
        if ghost_button(ui, "← Players") { apply_tab_click(st, Tab::Players); }
        st.class_icon(ui, class);
        ui.label(egui::RichText::new(&p.name).size(22.0).strong().color(th_ink()));
        ui.label(egui::RichText::new(class).size(12.0).color(th_accent()).strong());
        if !p.handle.is_empty() { muted(ui, p.handle.clone()); }
        if p.deaths > 0 {
            egui::Frame::new().fill(egui::Color32::from_rgb(220, 38, 38))
                .corner_radius(8).inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(format!("Deaths · {}", p.deaths))
                        .size(12.5).color(egui::Color32::WHITE).strong());
                });
        }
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
                ui.ctx().copy_text(simulator_handoff(p, class));
                st.export_msg = Some("Simulator handoff copied — steps + JSON + CSV, paste into NW Hub Simulator Power Matching".into());
            }
            if ghost_button(ui, "Simulator handoff (file)") {
                let c = simulator_handoff(p, class);
                do_export(st, "dpspulse-simulator-handoff.txt", &c);
            }
            ui.checkbox(&mut st.pets_included, "Pets Included");
        });
    });
    ui.add_space(12.0);
    focus_chips(ui, snap, st, false);
    if windows.is_some() {
        muted(ui, if enc.is_some() {
            "Focus active: exact per-encounter aggregates (archived encounter).".into()
        } else if orig.rescope_exact() {
            "Focus active: exact rescope by encounter time window (damage, healing, taken, shielding from timestamped events).".into()
        } else {
            format!("Focus active: rescope approx for drained prefix (cap overflow: {} raw hits, {} activations, {} amount events dropped; archived encounters stay exact).",
                orig.raw_hits_dropped, orig.activations_dropped, orig.amount_events_dropped)
        });
    }
    ui.add_space(12.0);
    let progress = st.progress();
    if detail_visible(st.detail_section, "Overview") {
    ui.columns(5, |cols| {
        st.kpi(&mut cols[0], &format!("pd-dmg-{}", p.name), "Damage", p.damage, fmt_short, "total");
        st.kpi(&mut cols[1], &format!("pd-cdps-{}", p.name), "Combat DPS",
               p.damage / combat_t, fmt_short, COMBAT_DPS_LABEL);
        st.kpi(&mut cols[2], &format!("pd-hits-{}", p.name), "Hits", p.hits as f64, fmt_full,
               &format!("max {} ({})", fmt_short(p.max_hit), p.max_hit_power));
        card_frame(&mut cols[3], st.card_progress(), |ui| {
            caption(ui, "Crit / CA");
            ui.add_space(8.0);
            ui.label(egui::RichText::new(format!("{:.1}% / {:.1}%",
                p.crit_rate() * 100.0, p.ca_rate() * 100.0)).size(24.0).strong().color(th_ink()));
            muted(ui, format!("avg mult {:.2}×", p.avg_mult()));
        });
        st.kpi(&mut cols[4], &format!("pd-deaths-{}", p.name), "Deaths", p.deaths as f64,
               |v| format!("{v:.0}"), &format!("{} kills", p.kills));
    });
    ui.add_space(16.0);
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
    card_frame(ui, st.card_progress(), |ui| {
        heading(ui, "Overview — Top 8 powers");
        ui.add_space(8.0);
        let mut top: Vec<_> = p.power_stats.iter().collect();
        top.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
        let top_d = top.first().map(|(_, s)| s.damage).unwrap_or(1.0).max(1.0);
        for (name, s) in top.iter().take(8) {
            ui.horizontal(|ui| {
                st.power_icon(ui, name);
                trunc_label(ui, if s.pet() { format!("{name} Pet") } else { name.to_string() }, 13.0, th_ink(), false);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    nowrap(ui, format!("{:.1}%", if p.damage > 0.0 { s.damage / p.damage * 100.0 } else { 0.0 }), 12.0, th_muted(), false);
                    nowrap(ui, fmt_short(s.damage), 13.0, th_ink(), true);
                });
            });
            bar(ui, s.damage / top_d * progress as f64, th_accent());
            ui.add_space(8.0);
        }
        if top.is_empty() { muted(ui, "No powers yet".into()); }
    });
    }
    if detail_visible(st.detail_section, "Damage Out") {
    ui.add_space(16.0);
    // Damage Out — category click-filter, row tooltip, raw-hits drilldown
    card_frame(ui, st.card_progress(), |ui| {
        heading(ui, "Damage Out — attack breakdown");
        muted(ui, "Click a category to filter; click a power for raw hits; hover a power for details.".into());
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if chip(ui, "All categories", st.dmg_cat_filter.is_none()) {
                st.dmg_cat_filter = None;
            }
            for (cat, dmg) in category_totals(p) {
                if chip(ui, &format!("{cat} {}", fmt_short(dmg)),
                        st.dmg_cat_filter == Some(cat)) {
                    st.dmg_cat_filter = if st.dmg_cat_filter == Some(cat) { None } else { Some(cat) };
                }
            }
        });
        ui.add_space(8.0);
        let mut powers: Vec<_> = p.power_stats.iter()
            .filter(|(_, s)| st.pets_included || !s.pet())
            .filter(|(name, s)| st.dmg_cat_filter
                .map(|c| powerdb::category(name, s.pet()) == c).unwrap_or(true))
            .collect();
        powers.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
        egui::ScrollArea::horizontal().id_salt("powers-scroll").show(ui, |ui| {
        egui::Grid::new("powers").striped(true).spacing([18.0, 12.0]).show(ui, |ui| {
            for h in ["Power", "Category", "Hits", "Damage", "%", "Avg", "Max", "Crit%", "CA%", "Base", "Mult"] {
                nowrap(ui, h, 11.0, th_muted(), true);
            }
            ui.end_row();
            for (name, s) in &powers {
                let cat = powerdb::category(name, s.pet());
                let (avg, mult, pet, hits) = (
                    if s.hits > 0 { s.damage / s.hits as f64 } else { 0.0 },
                    if s.base > 0.0 { s.damage / s.base } else { 0.0 },
                    s.pet(), s.hits);
                ui.horizontal(|ui| {
                    st.power_icon(ui, name);
                    let resp = ui.add(egui::Button::new(
                        egui::RichText::new(if pet { format!("{name} Pet") } else { name.to_string() })
                            .size(12.0).color(th_ink())).frame(false));
                    let resp = resp.on_hover_ui(|ui| {
                        ui.label(egui::RichText::new((*name).clone()).size(12.0).strong());
                        ui.label(format!("Category: {cat}"));
                        ui.label("Cooldown: unknown (not in log)");
                        ui.label(format!("Magnitude avg (avg hit): {}", fmt_full(avg)));
                        ui.label(format!("Avg multiplier: {mult:.2}× · {hits} hits"));
                        ui.label(if pet { "Pet/companion power Pet" } else { "Player power" });
                        ui.label("Click for raw hits");
                    });
                    if resp.clicked() { apply_drill_click(st, (*name).clone()); }
                });
                nowrap(ui, cat, 13.0, th_ink(), false);
                nowrap(ui, fmt_full(s.hits as f64), 13.0, th_ink(), false);
                nowrap(ui, fmt_short(s.damage), 13.0, th_ink(), true);
                nowrap(ui, format!("{:.1}%", if p.damage > 0.0 { s.damage / p.damage * 100.0 } else { 0.0 }), 13.0, th_ink(), false);
                nowrap(ui, fmt_short(avg), 13.0, th_ink(), false);
                nowrap(ui, fmt_short(s.max), 13.0, th_ink(), false);
                nowrap(ui, format!("{:.1}%", if s.hits > 0 { s.crits as f64 / s.hits as f64 * 100.0 } else { 0.0 }), 13.0, th_ink(), false);
                nowrap(ui, format!("{:.1}%", if s.hits > 0 { s.flanks as f64 / s.hits as f64 * 100.0 } else { 0.0 }), 13.0, th_ink(), false);
                nowrap(ui, fmt_short(s.base), 13.0, th_ink(), false);
                nowrap(ui, format!("{mult:.2}×"), 13.0, th_ink(), false);
                ui.end_row();
            }
        }); });
        muted(ui, format!("Total {} hits · {} damage · {:.1}% crit · {:.1}% CA · max hit {} ({})",
            fmt_full(p.hits as f64), fmt_short(p.damage), p.crit_rate() * 100.0,
            p.ca_rate() * 100.0, fmt_short(p.max_hit), p.max_hit_power));
    });
    }
    if detail_visible(st.detail_section, "Timeline & Powers") {
    ui.add_space(16.0);
    // Timeline & Powers: DPS|Buffs(approx), full activations, heatmap,
    // usage frequency, raw-hits drilldown.
    card_frame(ui, st.card_progress(), |ui| {
        ui.horizontal(|ui| {
            heading(ui, "Timeline & Powers");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if chip(ui, &format!("Buffs ({DEBUFF_APPROX_LABEL})"), st.timeline_buffs) {
                    st.timeline_buffs = true;
                }
                if chip(ui, "DPS", !st.timeline_buffs) { st.timeline_buffs = false; }
            });
        });
        ui.add_space(8.0);
        if st.timeline_buffs {
            let pkey = p.key();
            let refs: Vec<(&str, &nw_core::Activation)> =
                p.activations.iter().map(|a| (pkey.as_str(), a)).collect();
            let windows_approx = nw_core::debuff_windows_scoped(&refs, st.debuff);
            // multiplier per 5s bucket + approx window bands
            let n = p.timeline.len().max(1);
            let mut mult = vec![0.0f64; n];
            let mut cnt = vec![0.0f64; n];
            for a in &p.activations {
                if a.base > 0.0 {
                    let b = (((a.t - snap.first_t) / 5.0).floor() as usize).min(n - 1);
                    mult[b] += a.damage / a.base; cnt[b] += 1.0;
                }
            }
            for i in 0..n { if cnt[i] > 0.0 { mult[i] /= cnt[i]; } }
            area_chart(ui, &[("Avg multiplier".into(), mult,
                egui::Color32::from_rgb(147, 51, 234))], 170.0, progress);
            muted(ui, format!("{} approx debuff windows ({DEBUFF_APPROX_LABEL}): {}",
                windows_approx.len(),
                windows_approx.iter().take(12)
                    .map(|(a, b)| format!("{}–{}", fmt_dur(a - snap.first_t), fmt_dur(b - snap.first_t)))
                    .collect::<Vec<_>>().join(", ")));
        } else {
            area_chart(ui, &[("DPS".into(),
                p.timeline.iter().map(|v| v / 5.0).collect(), th_accent())], 170.0, progress);
        }
        ui.add_space(12.0);
        heading(ui, "Heatmap");
        heatmap(ui, st, snap, p);
        ui.add_space(12.0);
        heading(ui, "Usage frequency");
        ui.add_space(8.0);
        let mut usage: HashMap<&str, (usize, f64, f64, u64)> = HashMap::new();
        for a in &p.activations {
            let e = usage.entry(a.power.as_str()).or_insert((0, a.t, a.t, 0));
            e.0 += 1; e.1 = e.1.min(a.t); e.2 = e.2.max(a.t); e.3 += a.hits;
        }
        let mut usage: Vec<_> = usage.into_iter().collect();
        usage.sort_by(|a, b| b.1.0.cmp(&a.1.0));
        egui::ScrollArea::horizontal().id_salt("usage-scroll").show(ui, |ui| {
        egui::Grid::new("usage").striped(true).spacing([18.0, 12.0]).show(ui, |ui| {
            for h in ["Power", "Casts", "Hits", "Avg interval", "Casts/min"] {
                nowrap(ui, h, 11.0, th_muted(), true);
            }
            ui.end_row();
            for (power, (casts, first, last, hits)) in usage.iter().take(20) {
                ui.horizontal(|ui| {
                    st.power_icon(ui, power);
                    if ui.add(egui::Button::new(egui::RichText::new(*power)
                        .size(12.0).color(th_ink())).frame(false)).clicked() {
                        apply_drill_click(st, power.to_string());
                    }
                });
                nowrap(ui, format!("{casts}"), 13.0, th_ink(), false);
                nowrap(ui, fmt_full(*hits as f64), 13.0, th_ink(), false);
                nowrap(ui, if *casts > 1 {
                    format!("{:.1}s", (last - first) / (*casts - 1) as f64)
                } else { "—".into() }, 13.0, th_ink(), false);
                nowrap(ui, format!("{:.1}", *casts as f64 / combat_t.max(1.0) * 60.0), 13.0, th_ink(), false);
                ui.end_row();
            }
        }); });
        if usage.is_empty() { muted(ui, "No activations yet".into()); }
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            caption(ui, "Activations");
            for label in ["All", "Activated", "Class", "Procs", "Pets"] {
                if chip(ui, label, st.timeline_chip == label) {
                    st.timeline_chip = label;
                }
            }
        });
        let mut acts: Vec<&nw_core::Activation> = p.activations.iter().filter(|a| {
            match st.timeline_chip {
                "Activated" => !a.dot && a.category != "Proc" && a.category != "Pet",
                "Class" => ["At-Will", "Encounter", "Daily"].contains(&a.category),
                "Procs" => a.category == "Proc" || a.dot,
                "Pets" => a.category == "Pet",
                _ => true,
            }
        }).collect();
        acts.sort_by(|a, b| b.t.partial_cmp(&a.t).unwrap());
        muted(ui, format!("{} activations (full list, scroll) — click one for raw hits", acts.len()));
        ui.add_space(8.0);
        if acts.is_empty() { muted(ui, "No activations match".into()); }
        egui::ScrollArea::vertical().id_salt("acts-scroll").max_height(420.0)
            .show_rows(ui, 30.0, acts.len(), |ui, range| {
            for idx in range {
                let a = acts[idx];
                ui.horizontal(|ui| {
                    muted(ui, fmt_dur(a.t - snap.first_t));
                    st.power_icon(ui, &a.power);
                    if ui.add(egui::Button::new(egui::RichText::new(&a.power)
                        .size(12.0).color(th_ink())).frame(false)).clicked() {
                        apply_drill_click(st, a.power.clone());
                    }
                    muted(ui, a.category.to_string());
                    if a.dot { ui.label(egui::RichText::new("DoT").size(12.0).color(th_muted())); }
                    if a.crit { ui.label(egui::RichText::new("CRIT").size(12.0).strong().color(GOLD)); }
                    if a.flank { ui.label(egui::RichText::new("CA").size(12.0).strong().color(CA_BLUE)); }
                    if a.deflected { ui.label(egui::RichText::new("DEFL").size(12.0).color(th_muted())); }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        muted(ui, format!("{:.2}×", if a.base > 0.0 { a.damage / a.base } else { 0.0 }));
                        muted(ui, format!("{} hits", a.hits));
                        ui.label(egui::RichText::new(fmt_short(a.damage)).color(th_ink()));
                    });
                });
            }
        });
        if let Some(drill) = st.drill_power.clone() {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                heading(ui, &format!("Raw hits — {drill}"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ghost_button(ui, "Clear drilldown") { st.drill_power = None; }
                });
            });
            let mut hits: Vec<&nw_core::RawHit> = p.raw_hits.iter()
                .filter(|h| h.power == drill).collect();
            hits.sort_by(|a, b| b.t.partial_cmp(&a.t).unwrap());
            muted(ui, format!("{} raw hits", hits.len()));
            ui.add_space(8.0);
            egui::ScrollArea::vertical().id_salt("raw-hits-scroll").max_height(360.0)
                .show_rows(ui, 26.0, hits.len(), |ui, range| {
                for idx in range {
                    let h = hits[idx];
                    ui.horizontal(|ui| {
                        muted(ui, fmt_dur(h.t - snap.first_t));
                        trunc_label(ui, h.target.clone(), 12.0, th_ink(), false);
                        if h.crit { ui.label(egui::RichText::new("CRIT").size(12.0).strong().color(GOLD)); }
                        if h.flank { ui.label(egui::RichText::new("CA").size(12.0).strong().color(CA_BLUE)); }
                        if h.deflected { ui.label(egui::RichText::new("DEFL").size(12.0).color(th_muted())); }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            muted(ui, format!("base {}", fmt_short(h.base)));
                            muted(ui, format!("{:.2}×", if h.base > 0.0 { h.applied / h.base } else { 0.0 }));
                            ui.label(egui::RichText::new(fmt_short(h.applied)).strong().color(th_ink()));
                        });
                    });
                }
            });
            if hits.is_empty() { muted(ui, "No raw hits for this power in scope".into()); }
        }
    });
    }
    if detail_visible(st.detail_section, "Deaths") {
    ui.add_space(16.0);
    // Deaths (core section, always visible): badge + incoming + log
    card_frame(ui, st.card_progress(), |ui| {
        ui.horizontal(|ui| {
            heading(ui, "Deaths");
            if p.deaths > 0 {
                egui::Frame::new().fill(egui::Color32::from_rgb(220, 38, 38))
                    .corner_radius(8).inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(format!("{}", p.deaths))
                            .size(12.5).color(egui::Color32::WHITE).strong());
                    });
            }
        });
        ui.add_space(8.0);
        heading(ui, "Incoming damage timeline");
        incoming_chart(ui, snap, p);
        ui.add_space(12.0);
        heading(ui, "Death log");
        if p.death_log.is_empty() { muted(ui, "No deaths *".into()); }
        for (t, killer) in p.death_log.iter().rev() {
            muted(ui, format!("Deaths · {} — killed by {}", fmt_dur(t - snap.first_t), killer));
        }
    });
    }
    // Fewer-tabs: Healing/Taken/Shielding/Timing/Positioning/Other hide
    // behind "+7 more" (with Diagnostics, the 7 hidden NW Hub tabs).
    if st.fewer_tabs && !st.detail_more && st.detail_section.is_none() {
        ui.add_space(16.0);
        if chip(ui, "+7 more (Healing, Damage Taken, Shielding, Timing, Positioning, Other, Diagnostics)", false) {
            st.detail_more = true;
        }
        return;
    }
    if detail_visible(st.detail_section, "Timing") {
    ui.add_space(16.0);
    // Timing: approx debuff-window analysis (engine settings)
    let pkey = p.key();
    let refs: Vec<(&str, &nw_core::Activation)> =
        p.activations.iter().map(|a| (pkey.as_str(), a)).collect();
    let debuff_windows = nw_core::debuff_windows_scoped(&refs, st.debuff);
    let rows = timing_rows_settings(p, &debuff_windows,
        st.timing_include_encounter, st.debuff.timing_window_s);
    let (actual, potential): (f64, f64) = rows.iter()
        .fold((0.0, 0.0), |(a, b), r| (a + r.damage, b + r.potential));
    ui.columns(3, |cols| {
        st.kpi(&mut cols[0], &format!("timing-eff-{}", p.name), "Timing efficiency",
               if potential > 0.0 { actual / potential * 100.0 } else { 0.0 },
               |v| format!("{v:.1}%"), "actual / potential (approx)");
        st.kpi(&mut cols[1], &format!("timing-pot-{}", p.name), "Potential",
               potential, fmt_short, "base at best in-window multiplier (approx)");
        st.kpi(&mut cols[2], &format!("timing-missed-{}", p.name), "Missed",
               (potential - actual).max(0.0), fmt_short, "potential − actual (approx)");
    });
    ui.add_space(16.0);
    card_frame(ui, st.card_progress(), |ui| {
        ui.horizontal(|ui| {
            heading(ui, &format!("Timing — ±{:.0}s debuff-window analysis", st.debuff.timing_window_s));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ghost_button(ui, "Export Timing CSV") {
                    let c = timing_csv(p, &debuff_windows,
                        st.timing_include_encounter, st.debuff.timing_window_s);
                    do_export(st, "dpspulse-timing.csv", &c);
                }
                ui.checkbox(&mut st.timing_include_encounter, "Include Encounter powers");
            });
        });
        debuff_settings_ui(ui, st);
        muted(ui, format!("Offset = mean signed distance to the nearest approx debuff window within ±{:.0}s (0 = inside). Baseline p{:.0}, scope {}, glow {:.2}×. Potential/missed are approx ({DEBUFF_APPROX_LABEL}). Sorted by missed damage.",
            st.debuff.timing_window_s, st.debuff.baseline_percentile,
            st.debuff.scope.label(), st.debuff.glow_threshold));
        ui.add_space(8.0);
        if rows.is_empty() { muted(ui, "No activations in scope (Encounter powers excluded — toggle Include to show them)".into()); }
        egui::ScrollArea::horizontal().id_salt("timing-scroll").show(ui, |ui| {
        egui::Grid::new("timing").striped(true).spacing([18.0, 12.0]).show(ui, |ui| {
            for h in ["Power", "Category", "Casts", "Time (avg interval)", "Mult", "Best", "Offset ±15s", "In-window", "Damage", "Potential", "Missed"] {
                nowrap(ui, h, 11.0, th_muted(), true);
            }
            ui.end_row();
            for r in rows.iter().take(25) {
                ui.horizontal(|ui| {
                    st.power_icon(ui, &r.power);
                    nowrap(ui, r.power.clone(), 12.0, th_ink(), false);
                });
                nowrap(ui, r.category, 13.0, th_ink(), false);
                nowrap(ui, format!("{}", r.casts), 13.0, th_ink(), false);
                nowrap(ui, if r.avg_interval_s > 0.0 { format!("{:.1}s", r.avg_interval_s) } else { "—".into() }, 13.0, th_ink(), false);
                nowrap(ui, format!("{:.2}×", r.avg_mult), 13.0, th_ink(), false);
                nowrap(ui, format!("{:.2}×", r.best_mult), 13.0, th_ink(), false);
                nowrap(ui, match r.avg_offset_s {
                    Some(o) if o == 0.0 => "in window".to_string(),
                    Some(o) => format!("{o:+.1}s"),
                    None => "no window ±15s".to_string(),
                }, 13.0, th_ink(), false);
                nowrap(ui, format!("{}/{}", r.in_window_casts, r.casts), 13.0, th_ink(), false);
                nowrap(ui, fmt_short(r.damage), 13.0, th_ink(), false);
                nowrap(ui, fmt_short(r.potential), 13.0, th_ink(), false);
                ui.label(egui::RichText::new(fmt_short(r.missed)).strong()
                    .color(if r.missed > 0.0 { GOLD } else { th_muted() }));
                ui.end_row();
            }
        }); });
    });
    ui.add_space(16.0);
    card_frame(ui, st.card_progress(), |ui| {
        heading(ui, "Cooldown efficiency (estimated)");
        muted(ui, "Cooldowns are not in the log. Estimated cooldown = p10 cast interval (the cadence you demonstrably sustain); efficiency = estimated cooldown / average interval. Worst first — these powers sat ready longest.".into());
        ui.add_space(8.0);
        let cd = nw_core::cooldown_rows(&p.activations);
        if cd.is_empty() { muted(ui, "Need 3+ casts of an Encounter/Daily/Artifact/Mount/Belt power.".into()); }
        egui::ScrollArea::horizontal().id_salt("cooldown-scroll").show(ui, |ui| {
        egui::Grid::new("cooldown").striped(true).spacing([18.0, 12.0]).show(ui, |ui| {
            for h in ["Power", "Category", "Casts", "Est. cooldown", "Avg interval", "Efficiency", "Idle / cast", "Missed casts", "Damage"] {
                nowrap(ui, h, 12.0, th_muted(), true);
            }
            ui.end_row();
            for r in cd.iter().take(25) {
                ui.horizontal(|ui| {
                    st.power_icon(ui, &r.power);
                    nowrap(ui, r.power.clone(), 13.0, th_ink(), false);
                });
                nowrap(ui, r.category, 13.0, th_ink(), false);
                nowrap(ui, format!("{}", r.casts), 13.0, th_ink(), false);
                nowrap(ui, format!("{:.1}s", r.est_cooldown_s), 13.0, th_ink(), false);
                nowrap(ui, format!("{:.1}s", r.avg_interval_s), 13.0, th_ink(), false);
                ui.label(egui::RichText::new(format!("{:.1}%", r.efficiency * 100.0))
                    .strong().color(if r.efficiency >= 0.9 { th_teal() }
                        else if r.efficiency >= 0.7 { GOLD }
                        else { egui::Color32::from_rgb(220, 38, 38) }));
                nowrap(ui, format!("{:.1}s", r.idle_s), 13.0, th_ink(), false);
                nowrap(ui, format!("{:.1}", r.missed_casts), 13.0, th_ink(), false);
                nowrap(ui, fmt_short(r.damage), 13.0, th_ink(), true);
                ui.end_row();
            }
        }); });
    });
    }
    if detail_visible(st.detail_section, "Positioning") {
    ui.add_space(16.0);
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
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("CA multiplier").size(13.0).color(th_muted()))
                    .on_hover_text("How much extra damage Combat Advantage gives you. NW Hub default 1.15×. Edit it to match your build.");
                ui.add(egui::DragValue::new(&mut st.ca_mult)
                    .range(1.0..=2.0).speed(0.01).fixed_decimals(2).suffix("×"));
                if ghost_button(ui, "Reset 1.15×") { st.ca_mult = 1.15; }
            });
            let (ca_actual, ca_potential, ca_missed, ca_attr) =
                positioning_potential(p, st.ca_mult);
            for (label, value) in [
                ("CA damage share", format!("{:.1}%", pos.ca_damage_share * 100.0)),
                ("Crit rate in CA", format!("{:.1}%", pos.ca_crit_rate * 100.0)),
                ("Crit rate out of CA", format!("{:.1}%", pos.non_ca_crit_rate * 100.0)),
                ("Damage from CA (est.)", fmt_short(ca_attr)),
                ("If always in CA (est.)", fmt_short(ca_potential)),
                ("Missed without CA (est.)", fmt_short(ca_missed)),
                ("Positioning efficiency", format!("{:.1}%",
                    if ca_potential > 0.0 { ca_actual / ca_potential * 100.0 } else { 0.0 })),
            ] {
                ui.horizontal(|ui| {
                    muted(ui, label.to_string());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(value).size(13.0).strong().color(th_ink()));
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
                    ui.label(egui::RichText::new(*cat).size(12.0).color(th_ink()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(format!("{:.1}%", frac * 100.0)).size(12.0).strong().color(th_ink()));
                    });
                });
                bar(ui, frac * progress as f64, CA_BLUE);
                ui.add_space(8.0);
            }
            ui.add_space(8.0);
            heading(ui, "CA vs non-CA damage");
            ui.add_space(8.0);
            let ca_d = pos.ca_damage_share * p.damage;
            donut_chart(ui, &[
                ChartItem { label: "In CA".into(), value: ca_d, color: CA_BLUE },
                ChartItem { label: "Out of CA".into(), value: (p.damage - ca_d).max(0.0),
                    color: egui::Color32::from_rgb(203, 213, 225) },
            ], 140.0, progress);
        });
    });
    }
    ui.add_space(16.0);
    if detail_any_visible(st.detail_section, &["Healing", "Shielding", "Damage Taken", "Other"]) {
    ui.columns(2, |cols| {
        card_frame(&mut cols[0], st.card_progress(), |ui| {
            if detail_visible(st.detail_section, "Healing") {
                amount_section(ui, st, "Healing", &p.healing_powers, p.healing, progress);
                ui.add_space(16.0);
            }
            if detail_visible(st.detail_section, "Shielding") {
                amount_section(ui, st, "Shielding", &p.shielding_powers, p.shielded, progress);
            }
        });
        card_frame(&mut cols[1], st.card_progress(), |ui| {
            heading(ui, "Damage Taken (by source)");
            ui.add_space(8.0);
            let mut taken: Vec<_> = p.taken_by_source.iter().collect();
            taken.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
            if taken.is_empty() { muted(ui, "None".into()); }
            egui::ScrollArea::horizontal().id_salt("taken-src-scroll").show(ui, |ui| {
            egui::Grid::new("taken-src").striped(true).spacing([18.0, 12.0]).show(ui, |ui| {
                for h in ["Source", "Power", "Hits", "Damage", "%", "Max"] {
                    nowrap(ui, h, 11.0, th_muted(), true);
                }
                ui.end_row();
                for ((src, power), s) in taken.iter() {
                    trunc_label(ui, (*src).clone(), 12.0, th_ink(), false);
                    ui.horizontal(|ui| {
                        st.power_icon(ui, power);
                        nowrap(ui, (*power).clone(), 12.0, th_ink(), false);
                    });
                    nowrap(ui, fmt_full(s.hits as f64), 13.0, th_ink(), false);
                    nowrap(ui, fmt_short(s.damage), 13.0, th_ink(), true);
                    nowrap(ui, format!("{:.1}%", if p.incoming > 0.0 { s.damage / p.incoming * 100.0 } else { 0.0 }), 13.0, th_ink(), false);
                    nowrap(ui, fmt_short(s.max), 13.0, th_ink(), false);
                    ui.end_row();
                }
            }); });
            ui.add_space(12.0);
            heading(ui, "Damage Taken (by type)");
            ui.add_space(8.0);
            let mut by_type: Vec<_> = p.taken_by_type.iter().collect();
            by_type.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
            if by_type.is_empty() { muted(ui, "None".into()); }
            for (kind, s) in by_type.iter() {
                ui.horizontal(|ui| {
                    trunc_label(ui, (*kind).clone(), 12.0, th_ink(), false);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        nowrap(ui, format!("{} hits · max {}", s.hits, fmt_short(s.max)), 12.0, th_muted(), false);
                        nowrap(ui, fmt_short(s.damage), 12.0, th_ink(), true);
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
                ("Raw hits", fmt_full(p.raw_hits.len() as f64)),
                ("In-combat time", fmt_dur(combat_t)),
            ] {
                ui.horizontal(|ui| {
                    nowrap(ui, label, 12.0, th_muted(), false);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        trunc_label(ui, value, 12.0, th_ink(), true);
                    });
                });
            }
        });
    });
    }
}

/// Encounter visibility under class filter + mob-type search (tested).
pub fn enc_visible(e: &Encounter, class_filter: Option<&str>, mob_query: &str) -> bool {
    class_filter.map(|c| e.class_label() == c).unwrap_or(true) && e.matches_mob(mob_query)
}
/// (Boss, Medium, Trash) counts for group headers / filter chips.
pub fn enc_class_counts(encs: &[Encounter]) -> (usize, usize, usize) {
    let (mut b, mut m, mut t) = (0, 0, 0);
    for e in encs { match e.class {
        EncounterClass::Boss => b += 1,
        EncounterClass::Medium => m += 1,
        EncounterClass::Trash => t += 1,
    } }
    (b, m, t)
}

fn encounters(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap) {
    let progress = st.progress();
    let fill_h = (ui.available_height() - 4.0).clamp(320.0, 2400.0);
    card_frame(ui, st.card_progress(), |ui| {
        ui.set_min_height(fill_h);
        ui.horizontal_wrapped(|ui| {
            heading(ui, "Encounters");
            ui.label(egui::RichText::new("Segment by").size(12.0).color(th_muted()));
            for mode in [SegmentMode::Encounter, SegmentMode::Boss, SegmentMode::Min1,
                         SegmentMode::Min5, SegmentMode::Min15, SegmentMode::Session] {
                if chip(ui, mode.label(), st.segment == mode) { st.segment = mode; }
            }
            if enc_scope_active(st) && ghost_button(ui, "Clear filter") {
                clear_enc_filter(st);
            }
            if ghost_button(ui, "Export Encounters CSV") {
                let c = encounters_csv(snap);
                do_export(st, "dpspulse-encounters.csv", &c);
            }
            if ghost_button(ui, "Copy Encounters CSV") {
                ui.ctx().copy_text(encounters_csv(snap));
                st.export_msg = Some("Encounters CSV copied to clipboard".into());
            }
        });
        let segs = segments(snap, st.segment);
        muted(ui, format!("{} segments · combat {} · click a fight to filter Players/detail/Compare to it (exact time window) · leave /combatlog 1 on all day, segments stay bounded in RAM",
            segs.len(), fmt_dur(snap.combat_time())));
        ui.add_space(12.0);
        if !segs.is_empty() {
            let items: Vec<ChartItem> = segs.iter().rev().take(12).rev().enumerate()
                .map(|(i, (name, _, _, d, boss, _))| ChartItem {
                    label: name.clone(), value: *d,
                    color: if *boss { th_amber() } else { palette(i) } }).collect();
            bar_chart(ui, &items, 170.0, progress);
            ui.add_space(12.0);
        }
        if matches!(st.segment, SegmentMode::Encounter | SegmentMode::Boss) {
            // Separate by fight type: Boss / Medium / Trash groups, each
            // encounter expandable to its mob-type breakdown.
            let (nb, nm, nt) = enc_class_counts(&snap.encounters);
            ui.horizontal_wrapped(|ui| {
                caption(ui, "Fight type");
                if chip(ui, &format!("All ({})", snap.encounters.len()),
                        st.enc_class_filter.is_none()) { st.enc_class_filter = None; }
                for (label, n) in [("Boss", nb), ("Medium", nm), ("Trash", nt)] {
                    if chip(ui, &format!("{label} ({n})"),
                            st.enc_class_filter == Some(label)) {
                        apply_enc_class_filter(st, label);
                    }
                }
                ui.label(egui::RichText::new("Mob type").size(12.0).color(th_muted()));
                ui.add(egui::TextEdit::singleline(&mut st.mob_query)
                    .hint_text("search boss / mob…").desired_width(180.0));
                if !st.mob_query.is_empty() && ghost_button(ui, "Clear mob") {
                    st.mob_query.clear();
                }
            });
            muted(ui, "Click a fight to filter Players to it · Mobs button = mob breakdown · checkbox = multi-filter · Ctrl+click combines fights into one · Shift+click splits a fight (or un-combines) · Boss · = boss fight".into());
            ui.add_space(8.0);
            if st.enc_combined.len() >= 2 {
                let parts: Vec<Encounter> = st.enc_combined.iter()
                    .filter_map(|i| snap.encounters.get(*i).cloned()).collect();
                if let Some(m) = nw_core::combine_encounters(&parts) {
                    egui::Frame::new().fill(th_sel_bg()).corner_radius(12)
                        .stroke(egui::Stroke::new(1.0_f32, th_amber()))
                        .inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new(format!(
                                "Combined {} fights: {} · {} damage · {} (incl. idle between pulls) · {} Combat DPS",
                                parts.len(), m.top_target, fmt_short(m.damage),
                                fmt_dur(m.duration()),
                                fmt_short(if m.duration() > 0.0 { m.damage / m.duration() } else { 0.0 })))
                                .size(13.0).strong().color(th_ink()));
                            if ghost_button(ui, "Filter to combined") {
                                apply_combined_filter(st);
                            }
                            if ghost_button(ui, "Split combined (un-combine)") {
                                st.enc_combined.clear();
                            }
                        });
                        muted(ui, format!("Mob types merged: {}",
                            m.targets.iter().take(6).map(|t| t.type_label())
                                .collect::<Vec<_>>().join(", ")));
                    });
                    ui.add_space(8.0);
                }
            }
            let mut prev_end: Option<f64> = None;
            let rows: Vec<(usize, Encounter, f64)> = snap.encounters.iter()
                .enumerate().filter_map(|(i, e)| {
                    let gap = prev_end.map(|p| (e.start - p).max(0.0)).unwrap_or(0.0);
                    prev_end = Some(e.end);
                    if st.segment == SegmentMode::Boss
                        && e.class != EncounterClass::Boss { return None; }
                    if !enc_visible(e, st.enc_class_filter, &st.mob_query) { return None; }
                    Some((i, e.clone(), gap))
                }).collect();
            if rows.is_empty() {
                empty_state(ui, "*", "No fights match", "Clear the fight-type / mob filter above, or fight something with /combatlog 1 on.");
            }
            for (group_label, group_class) in [("Boss · Boss fights", EncounterClass::Boss),
                    ("Medium fights", EncounterClass::Medium),
                    ("Trash / mob packs", EncounterClass::Trash)] {
                let group: Vec<&(usize, Encounter, f64)> = rows.iter()
                    .filter(|(_, e, _)| e.class == group_class).collect();
                if group.is_empty() { continue; }
                let group_dmg: f64 = group.iter().map(|(_, e, _)| e.damage).sum();
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    heading(ui, group_label);
                    muted(ui, format!("{} fights · {} damage", group.len(), fmt_short(group_dmg)));
                });
                ui.add_space(8.0);
                for (row_i, (i, e, gap)) in group.iter().rev().enumerate() {
                    let (i, e, gap) = (*i, e, *gap);
                    let boss = e.class == EncounterClass::Boss;
                    let selected = st.enc_filter.contains(&i);
                    let expanded = st.expanded_enc == Some(i);
                    // Real checkbox + real buttons side by side — no
                    // painter row with child widgets overlaid (children
                    // steal the row click; the old checkbox mutated a
                    // discarded local copy, so it was itself dead, and
                    // plain click only expanded the mob breakdown).
                    // Plain click = NW Hub: single-filter + focus and
                    // land on Players. Mobs = breakdown only.
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let mut checked = selected;
                        if ui.checkbox(&mut checked, "")
                            .on_hover_text("Multi-filter: tick several fights")
                            .changed() {
                            apply_encounter_checkbox(st, i);
                        }
                        let mut label = format!("{}#{} {}{} \u{b7} {} \u{b7} {}",
                            if boss { "Boss \u{b7} " } else { "" },
                            i + 1, e.top_target,
                            if e.extra > 0 { format!(" +{} mob types", e.extra) }
                            else { String::new() },
                            e.class_label(), outcome_label(e));
                        if e.boss_killed { label.push_str(" \u{b7} boss killed"); }
                        if e.player_deaths > 0 {
                            label.push_str(&format!(" \u{b7} Deaths \u{b7} {}", e.player_deaths));
                        }
                        if gap > 5.0 {
                            label.push_str(&format!(" \u{b7} idle {} before", fmt_dur(gap)));
                        }
                        label.push_str(&format!(" \u{b7} {} \u{b7} {} \u{b7} {} DPS",
                            fmt_dur(e.duration()), fmt_short(e.damage),
                            fmt_short(if e.duration() > 0.0 {
                                e.damage / e.duration() } else { 0.0 })));
                        let main_w = (ui.available_width() - 96.0).max(220.0);
                        let btn = egui::Button::new(egui::RichText::new(label)
                                .size(13.0).strong()
                                .color(if boss { th_amber_text() } else { th_ink() }))
                            .fill(if selected { th_sel_bg() }
                                  else if row_i % 2 == 1 { th_zebra() }
                                  else { th_surface() })
                            .corner_radius(8)
                            .stroke(egui::Stroke::new(1.0_f32,
                                if selected { th_amber() } else { th_border() }))
                            .truncate();
                        if ui.add_sized([main_w, 48.0], btn)
                            .on_hover_text("Click: filter Players to this fight · checkbox: multi-filter · Mobs: breakdown · Ctrl+click: combine · Shift+click: split")
                            .clicked() {
                            let (ctrl, shift) = ui.ctx().input(|inp|
                                (inp.modifiers.ctrl || inp.modifiers.command,
                                 inp.modifiers.shift));
                            if ctrl {
                                apply_encounter_ctrl(st, i);
                            } else if shift {
                                // Split point: largest quiet gap inside
                                // the fight (exact damage before from
                                // timestamped raw hits). Un-combine /
                                // un-split need no split point.
                                let split = if st.enc_combined.contains(&i)
                                    || st.enc_split.contains_key(&i) {
                                    None
                                } else {
                                    let mut times: Vec<f64> = snap.players.iter()
                                        .flat_map(|pl| pl.raw_hits.iter()
                                            .filter(|h| h.t >= e.start && h.t <= e.end)
                                            .map(|h| h.t)).collect();
                                    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
                                    let mut best = (e.start + e.duration() / 2.0, 0.0f64);
                                    for w in times.windows(2) {
                                        if w[1] - w[0] > best.1 {
                                            best = ((w[0] + w[1]) / 2.0, w[1] - w[0]);
                                        }
                                    }
                                    let dmg_before: f64 = snap.players.iter()
                                        .flat_map(|pl| pl.raw_hits.iter())
                                        .filter(|h| h.t >= e.start && h.t < best.0)
                                        .map(|h| h.applied).sum();
                                    Some((best.0, dmg_before))
                                };
                                apply_encounter_shift(st, i, split);
                            } else {
                                apply_encounter_click(st, i);
                            }
                        }
                        let mobs = egui::Button::new(egui::RichText::new(
                                if expanded { "Mobs \u{25be}" } else { "Mobs \u{25b8}" })
                                .size(12.5).strong().color(th_ink()))
                            .fill(if expanded { th_sel_bg() } else { th_surface() })
                            .corner_radius(8)
                            .stroke(egui::Stroke::new(1.0_f32, th_border()));
                        if ui.add_sized([88.0, 48.0], mobs)
                            .on_hover_text("Mob breakdown for this fight")
                            .clicked() {
                            apply_encounter_mobs(st, i);
                        }
                    });
                    if st.enc_combined.contains(&i) {
                        muted(ui, "* in combined group (Shift+click to split the group)".into());
                    }
                    if let Some((at, dmg_before)) = st.enc_split.get(&i).cloned() {
                        if let Some((a, b)) = nw_core::split_encounter(e, at, dmg_before) {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(egui::RichText::new(format!(
                                    "Split at +{}: A {} dmg / {} · B {} dmg / {} (mob split approx)",
                                    fmt_dur(at - e.start), fmt_short(a.damage),
                                    fmt_dur(a.duration()), fmt_short(b.damage),
                                    fmt_dur(b.duration())))
                                    .size(13.0).color(th_ink()));
                                if ghost_button(ui, "Filter A") {
                                    apply_window_filter(st, (a.start, a.end,
                                        format!("#{} {} part A", i + 1, e.top_target)), false);
                                }
                                if ghost_button(ui, "Filter B") {
                                    apply_window_filter(st, (b.start, b.end,
                                        format!("#{} {} part B", i + 1, e.top_target)), false);
                                }
                                if ghost_button(ui, "Un-split") { st.enc_split.remove(&i); }
                            });
                        }
                    }
                    if expanded {
                        // Mob-type breakdown for this fight.
                        egui::Frame::new().fill(th_chart_bg()).corner_radius(10)
                            .inner_margin(egui::Margin::symmetric(16, 12))
                            .show(ui, |ui| {
                                caption(ui, "Mob breakdown — damage taken by enemy type");
                                if e.targets.is_empty() {
                                    muted(ui, "No mob types recorded for this fight.".into());
                                }
                                for t in &e.targets {
                                    let share = if e.damage > 0.0 { t.damage / e.damage } else { 0.0 };
                                    ui.horizontal(|ui| {
                                        if t.boss { ui.label("Boss"); }
                                        trunc_label(ui, t.type_label(), 12.0, th_ink(), t.boss);
                                        if t.boss {
                                            ui.label(egui::RichText::new("BOSS").size(12.0)
                                                .strong().color(th_amber()));
                                        }
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            muted(ui, format!("{} hits", fmt_full(t.hits as f64)));
                                            muted(ui, format!("{:.1}%", share * 100.0));
                                            ui.label(egui::RichText::new(fmt_short(t.damage))
                                                .strong().color(th_ink()));
                                        });
                                    });
                                    let (bar, _) = ui.allocate_exact_size(
                                        egui::vec2(ui.available_width(), 4.0), egui::Sense::hover());
                                    ui.painter().rect_filled(bar, 2.0, th_track());
                                    let mut fill = bar;
                                    fill.set_width(bar.width() * share as f32);
                                    ui.painter().rect_filled(fill, 2.0,
                                        if t.boss { th_amber() } else { th_accent() });
                                    ui.add_space(8.0);
                                }
                            });
                    }
                    ui.add_space(8.0);
                }
            }
        } else {
            for (i, (name, s0, e0, d, boss, gap)) in segs.iter().rev().enumerate() {
                // Real button (was a hover-only painter row): click
                // filters Players/detail/Compare to this exact window.
                let label = format!("{}{}{} \u{b7} {} \u{b7} {} \u{b7} {} DPS",
                    if *boss { "Boss \u{b7} " } else { "" }, name,
                    if *gap > 5.0 { format!(" \u{b7} idle {} before", fmt_dur(*gap)) }
                    else { String::new() },
                    fmt_dur(e0 - s0), fmt_short(*d),
                    fmt_short(if e0 > s0 { d / (e0 - s0) } else { 0.0 }));
                let btn = egui::Button::new(egui::RichText::new(label)
                        .size(13.0).strong().color(th_ink()))
                    .fill(if i % 2 == 1 { th_zebra() } else { th_surface() })
                    .corner_radius(8)
                    .stroke(egui::Stroke::new(1.0_f32, th_border()))
                    .truncate();
                if ui.add_sized([ui.available_width(), 44.0], btn)
                    .on_hover_text("Click: filter Players to this segment window")
                    .clicked() {
                    apply_window_filter(st, (*s0, *e0, name.clone()), true);
                }
                ui.add_space(8.0);
            }
            if segs.is_empty() { muted(ui, "No encounters yet — fight something.".into()); }
            muted(ui, "Click a segment to filter Players to its window. Encounter / Boss pull modes add checkbox multi-filter + Mobs breakdown.".into());
        }
    });
}

/// Advanced > Exports: every export in one place (also kept in-context
/// on Players/Compare/Encounters/player detail/diagnostics pages).
fn exports(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap) {
    card_frame(ui, st.card_progress(), |ui| {
        heading(ui, "Exports");
        muted(ui, format!("{} players · {} encounters · {} parsed · {} dropped (exact). Files save next to DPSPULSE.exe; copy puts CSV/JSON on the clipboard.",
            snap.players.len(), snap.encounters.len(),
            fmt_full(snap.parsed as f64), fmt_full(snap.dropped as f64)));
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            if ghost_button(ui, "Export Players CSV") {
                let c = players_csv(snap); do_export(st, "dpspulse-players.csv", &c);
            }
            if ghost_button(ui, "Copy Players CSV") {
                ui.ctx().copy_text(players_csv(snap));
                st.export_msg = Some("Players CSV copied to clipboard".into());
            }
            if ghost_button(ui, "Export Encounters CSV") {
                let c = encounters_csv(snap); do_export(st, "dpspulse-encounters.csv", &c);
            }
            if ghost_button(ui, "Copy Encounters CSV") {
                ui.ctx().copy_text(encounters_csv(snap));
                st.export_msg = Some("Encounters CSV copied to clipboard".into());
            }
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ghost_button(ui, "Export Compare CSV") {
                let c = compare_csv(snap, &st.compare);
                do_export(st, "dpspulse-compare.csv", &c);
            }
            if ghost_button(ui, "Export Diagnostics JSON") {
                let c = diagnostics_json(snap);
                do_export(st, "dpspulse-diagnostics.json", &c);
            }
            if ghost_button(ui, "Copy Diagnostics JSON") {
                ui.ctx().copy_text(diagnostics_json(snap));
                st.export_msg = Some("Diagnostics JSON copied to clipboard".into());
            }
            if ghost_button(ui, "Export improvement bundle") {
                let c = bundle_json_from_snap(snap);
                do_export(st, "dpspulse-improvement-bundle.json", &c);
            }
            if ghost_button(ui, "Copy bundle") {
                ui.ctx().copy_text(bundle_json_from_snap(snap));
                st.export_msg = Some("Improvement bundle copied to clipboard".into());
            }
        });
        ui.add_space(12.0);
        muted(ui, "Per-player powers CSV + NW Hub simulator handoff: open a player (Players → name). Timing CSV: player → Timing section.".into());
    });
}

fn diagnostics(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap) {
    let progress = st.progress();
    card_frame(ui, st.card_progress(), |ui| {
        ui.horizontal(|ui| {
            heading(ui, "Diagnostics");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ghost_button(ui, "Export improvement bundle") {
                    // Always a real bundle (core bundle if the worker
                    // built one, else built from the snapshot here).
                    let c = bundle_json_from_snap(snap);
                    do_export(st, "dpspulse-improvement-bundle.json", &c);
                }
                if ghost_button(ui, "Copy bundle") {
                    ui.ctx().copy_text(bundle_json_from_snap(snap));
                    st.export_msg = Some("Improvement bundle copied to clipboard".into());
                }
                if ghost_button(ui, "Export JSON") {
                    let c = diagnostics_json(snap);
                    do_export(st, "dpspulse-diagnostics.json", &c);
                }
                if ghost_button(ui, "Copy JSON") {
                    ui.ctx().copy_text(diagnostics_json(snap));
                    st.export_msg = Some("Diagnostics JSON copied to clipboard".into());
                }
                if ghost_button(ui, "Export CSV") {
                    let c = players_csv(snap);
                    do_export(st, "dpspulse-players.csv", &c);
                }
            });
        });
        muted(ui, format!("Parsed {} · Dropped {} · Players {} · Encounters {} · {}",
            fmt_full(snap.parsed as f64), fmt_full(snap.dropped as f64),
            snap.players.len(), snap.encounters.len(), COMBAT_DPS_LABEL));
        ui.add_space(12.0);

        // 1 · Parse Stats
        egui::CollapsingHeader::new("Parse Stats").default_open(true).show(ui, |ui| {
            for (label, value) in [
                ("Parsed lines", fmt_full(snap.parsed as f64)),
                ("Dropped lines", fmt_full(snap.dropped as f64)),
                ("Players", format!("{}", snap.players.len())),
                ("Encounters", format!("{}", snap.encounters.len())),
                ("Party damage", fmt_short(snap.party_damage())),
                ("Combat time", fmt_dur(snap.combat_time())),
                ("Log span", fmt_dur((snap.last_t - snap.first_t).max(0.0))),
                ("Entities tracked", format!("{}", snap.entity_counts.len())),
            ] {
                ui.horizontal(|ui| {
                    muted(ui, label.to_string());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(value).size(13.0).strong().color(th_ink()));
                    });
                });
            }
        });
        // 2 · Encounter Summary
        egui::CollapsingHeader::new("Encounter Summary").default_open(true).show(ui, |ui| {
            if snap.encounters.is_empty() { muted(ui, "No encounters yet".into()); }
            for (i, e) in snap.encounters.iter().enumerate() {
                ui.horizontal(|ui| {
                    if e.class == EncounterClass::Boss { ui.label("Boss"); }
                    trunc_label(ui, format!("#{} {}{}", i + 1, e.top_target,
                        if e.extra > 0 { format!(" +{}", e.extra) } else { String::new() }),
                        12.0, th_ink(), false);
                    muted(ui, outcome_label(e).to_string());
                    if e.player_deaths > 0 {
                        muted(ui, format!("Deaths · {}", e.player_deaths));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        muted(ui, format!("{} DPS", fmt_short(
                            if e.duration() > 0.0 { e.damage / e.duration() } else { 0.0 })));
                        ui.label(egui::RichText::new(fmt_short(e.damage)).size(12.0).strong().color(th_ink()));
                        muted(ui, fmt_dur(e.duration()));
                    });
                });
            }
        });
        // 3 · Record Types
        egui::CollapsingHeader::new("Record Types").show(ui, |ui| {
            let items: Vec<ChartItem> = snap.types.iter().take(8).enumerate()
                .map(|(i, (k, v))| ChartItem { label: k.clone(), value: *v as f64, color: palette(i) }).collect();
            bar_chart(ui, &items, 160.0, progress);
            for (k, v) in &snap.types {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(k).color(th_ink()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),
                        |ui| { ui.label(egui::RichText::new(fmt_full(*v as f64)).color(th_ink())); });
                });
            }
        });
        // 4 · Flags
        egui::CollapsingHeader::new("Flags").show(ui, |ui| {
            if snap.flags.is_empty() { muted(ui, "No flags seen".into()); }
            for (k, v) in &snap.flags {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(k).color(th_ink()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),
                        |ui| { ui.label(egui::RichText::new(fmt_full(*v as f64)).color(th_ink())); });
                });
            }
        });
        // 5 · Dropped Lines
        egui::CollapsingHeader::new("Dropped Lines").show(ui, |ui| {
            if snap.dropped_samples.is_empty() { muted(ui, "None dropped *".into()); }
            for s in &snap.dropped_samples {
                ui.label(egui::RichText::new(s).size(12.0).color(th_muted()).monospace());
            }
        });
        // 6 · Unmapped Powers (aggregated across players)
        let detail = diagnostics_detail(snap);
        egui::CollapsingHeader::new(format!(
            "Unmapped Powers ({})", detail.unmapped_powers.len())).show(ui, |ui| {
            muted(ui, "Powers with no category in the power database. Their damage still counts; only the category is unknown.".into());
            if detail.unmapped_powers.is_empty() {
                muted(ui, "None — every player power categorized".into());
            }
            for (name, hits, d) in detail.unmapped_powers.iter().take(30) {
                ui.horizontal(|ui| {
                    trunc_label(ui, name.clone(), 13.0, th_ink(), false);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        muted(ui, format!("{} hits", fmt_full(*hits as f64)));
                        nowrap(ui, fmt_short(*d), 13.0, th_ink(), true);
                    });
                });
            }
        });
        // 7 · Entities / targets (+ unmapped targets)
        egui::CollapsingHeader::new(format!(
            "Targets / Entities ({} unmapped)", detail.unmapped_targets.len()))
            .show(ui, |ui| {
            muted(ui, "Every target that took counted damage. Unmapped = not in any encounter mob list (archived/capped) — shown, never silently dropped.".into());
            if !detail.unmapped_targets.is_empty() {
                heading(ui, "Unmapped targets");
                for (name, n) in detail.unmapped_targets.iter().take(30) {
                    ui.horizontal(|ui| {
                        trunc_label(ui, name.clone(), 13.0, th_ink(), false);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            nowrap(ui, format!("{} hits", fmt_full(*n as f64)), 13.0, th_muted(), false);
                        });
                    });
                }
                ui.add_space(8.0);
            }
            heading(ui, "All targets");
            if snap.entity_counts.is_empty() { muted(ui, "No entities counted yet".into()); }
            for (name, n) in snap.entity_counts.iter().take(50) {
                ui.horizontal(|ui| {
                    trunc_label(ui, name.clone(), 13.0, th_ink(), false);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        nowrap(ui, fmt_full(*n as f64), 13.0, th_ink(), true);
                    });
                });
            }
        });
        // 7b · Class Detection evidence
        egui::CollapsingHeader::new("Class Detection").show(ui, |ui| {
            muted(ui, "Class is not in the log — it is guessed from signature powers. Score and the exact powers used are shown so a wrong guess is easy to spot.".into());
            for (name, class, ev) in &detail.class_rows {
                ui.horizontal(|ui| {
                    st.class_icon(ui, class);
                    trunc_label(ui, name.clone(), 13.0, th_ink(), true);
                    ui.label(egui::RichText::new(*class).size(13.0).strong()
                        .color(if *class == "?" { GOLD } else { th_accent() }));
                });
                if ev.is_empty() {
                    muted(ui, "    no signature powers seen".into());
                }
                for (c, score, sig) in ev.iter().take(3) {
                    muted(ui, format!("    {c} score {score:.2} — {}", sig.join(", ")));
                }
            }
        });
        // 8 · Pet Attribution
        egui::CollapsingHeader::new("Pet Attribution").show(ui, |ui| {
            if snap.pets.is_empty() { muted(ui, "No companion damage attributed".into()); }
            for ((owner, pet), s) in &snap.pets {
                let owner_dmg = snap.players.iter().find(|pl| &pl.key() == owner)
                    .map(|pl| pl.damage).unwrap_or(0.0);
                ui.horizontal(|ui| {
                    trunc_label(ui, format!("Pet: {pet} → {} {}", s.owner_name, s.owner_handle), 13.0, th_ink(), false);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        muted(ui, format!("{:.1}% of owner · {} hits",
                            if owner_dmg > 0.0 { s.damage / owner_dmg * 100.0 } else { 0.0 },
                            fmt_full(s.hits as f64)));
                        ui.label(egui::RichText::new(fmt_short(s.damage)).size(12.0).strong().color(th_ink()));
                    });
                });
            }
        });
        // 9 · Icon / Power-DB Fallbacks
        egui::CollapsingHeader::new("Icon / Power-DB Fallbacks").show(ui, |ui| {
            let fallbacks = power_icon_fallbacks(snap);
            muted(ui, format!("{} icon(s) in pack · {} power(s) in this parse use the initials fallback",
                crate::icons::INDEX.len(), fallbacks.len()));
            if fallbacks.is_empty() { muted(ui, "Full icon coverage for this parse".into()); }
            for (name, cat, hits, dmg) in fallbacks.iter().take(40) {
                ui.horizontal(|ui| {
                    st.power_icon(ui, name);
                    trunc_label(ui, format!("{name} · {cat}"), 12.0, th_ink(), false);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        nowrap(ui, format!("{} hits · {}", fmt_full(*hits as f64), fmt_short(*dmg)),
                               12.0, th_muted(), false);
                    });
                });
            }
            let (mut rd, mut ad, mut md) = (0u64, 0u64, 0u64);
            for pl in &snap.players {
                rd += pl.raw_hits_dropped; ad += pl.activations_dropped;
                md += pl.amount_events_dropped;
            }
            muted(ui, format!("Cap overflow (0 = exact rescope): raw hits {rd} · activations {ad} · amount events {md} (caps {}/{}/{} per player)",
                nw_core::RAW_HIT_CAP, nw_core::ACTIVATION_CAP, nw_core::AMOUNT_EVENT_CAP));
        });
        ui.add_space(12.0);
        muted(ui, "DPSPULSE native Rust dashboard. Icons: Official Neverwinter Wiki game art (Cryptic/Gearbox), unofficial fan tool. Browser opens only when you click Open Web Sync.".into());
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn snap_with(players: Vec<PlayerStats>) -> Snap {
        Snap { players, encounters: vec![], parsed: 10, dropped: 1,
            types: vec![("Damage".into(), 9)], flags: vec![],
            dropped_samples: vec!["bad \"line\"".into()], pets: vec![],
            first_t: 0.0, last_t: 83.0, entity_counts: vec![],
            bundle_json: "{}".into(), enc_players: vec![],
            combat_time_by_player: HashMap::new() }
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
    fn shadow_color_both_modes_no_recursion() {
        set_dark(false); assert_eq!(th_shadow(), egui::Color32::from_rgba_unmultiplied(15, 23, 42, 18));
        set_dark(true); assert_eq!(th_shadow(), egui::Color32::from_rgba_unmultiplied(0, 0, 0, 90));
        set_dark(false);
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
            hits: 1, dot: false, target: "Mob".into(),
            t, power: "Rapid Strike".into(), category: "At-Will",
            damage, base, crit: false, flank: true, deflected: false, cast: false, resource: 0.0 };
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
            hits: 1, dot: false, target: "Mob".into(),
            t: 0.0, power: "Rapid Strike".into(), category: "At-Will",
            damage, base: damage, crit, flank, deflected: false, cast: false, resource: 0.0 };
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
        let sel: HashSet<String> = snap.players.iter().map(|p| p.key()).collect();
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

    #[test]
    fn encounter_class_filter_and_mob_search() {
        let mut boss = enc(0.0, 60.0, true);
        boss.top_target = "Herleifr".into();
        boss.targets = vec![nw_core::EncounterTarget {
            name: "Herleifr".into(), internal: "Boss_Herleifr".into(),
            damage: 900.0, hits: 9, boss: true },
            nw_core::EncounterTarget {
            name: "Frost Giant".into(), internal: "Giant_Frost".into(),
            damage: 100.0, hits: 2, boss: false }];
        let trash = enc(100.0, 120.0, false);
        assert_eq!(enc_class_counts(&[boss.clone(), trash.clone()]), (1, 0, 1));
        assert!(enc_visible(&boss, Some("Boss"), ""));
        assert!(!enc_visible(&boss, Some("Trash"), ""));
        assert!(enc_visible(&boss, None, "frost"));
        assert!(enc_visible(&boss, None, "Boss_Herleifr"));
        assert!(!enc_visible(&trash, None, "herleifr"));
    }

    fn enc(start: f64, end: f64, boss: bool) -> Encounter {
        Encounter { start, end, damage: 1000.0, top_target: "Target".into(),
            extra: 0,
            class: if boss { EncounterClass::Boss } else { EncounterClass::Trash },
            outcome: EncounterOutcome::Unknown, player_deaths: 0,
            boss_killed: false, targets: vec![] }
    }
    fn raw(t: f64, power: &str, applied: f64) -> nw_core::RawHit {
        nw_core::RawHit { t, power: power.into(), target: "Target".into(),
            applied, base: applied / 2.0, crit: false, flank: true,
            deflected: false }
    }
    #[test]
    fn focus_window_filter_scopes_player() {
        let mut p = player("A", 1000.0);
        p.raw_hits = vec![raw(5.0, "Rapid Strike", 300.0),
                          raw(50.0, "Rapid Strike", 700.0)];
        p.death_log = vec![(6.0, "X".into()), (55.0, "Y".into())];
        p.deaths = 2;
        p.healing = 900.0; p.shielded = 400.0; p.incoming = 250.0;
        p.heal_events = vec![
            nw_core::AmountEvent { t: 5.0, power: "Healing Word".into(), amount: 600.0 },
            nw_core::AmountEvent { t: 50.0, power: "Healing Word".into(), amount: 300.0 }];
        p.shield_events = vec![
            nw_core::AmountEvent { t: 6.0, power: "Astral Shield".into(), amount: 400.0 }];
        p.taken_events = vec![
            nw_core::TakenEvent { t: 7.0, source: "Mob".into(), power: "Smash".into(),
                kind: "Physical".into(), amount: 100.0 },
            nw_core::TakenEvent { t: 51.0, source: "Mob".into(), power: "Smash".into(),
                kind: "Physical".into(), amount: 150.0 }];
        let scoped = scope_player(&p, Some(&[(0.0, 10.0)]), None);
        assert_eq!(scoped.damage, 300.0);
        assert_eq!(scoped.hits, 1);
        assert_eq!(scoped.deaths, 1);
        assert_eq!(scoped.power_stats["Rapid Strike"].damage, 300.0);
        // timestamped heal/shield/taken rescope exactly, not whole-parse
        assert_eq!(scoped.healing, 600.0);
        assert_eq!(scoped.healing_powers["Healing Word"].hits, 1);
        assert_eq!(scoped.shielded, 400.0);
        assert_eq!(scoped.incoming, 100.0);
        assert_eq!(scoped.taken_by_source[&("Mob".into(), "Smash".into())].damage, 100.0);
        assert_eq!(scoped.taken_by_type["Physical"].hits, 1);
        // no windows = whole parse
        assert_eq!(scope_player(&p, None, None).damage, 1000.0);
        assert!(in_windows(5.0, &[(0.0, 10.0)]));
        assert!(!in_windows(50.0, &[(0.0, 10.0)]));
        // timeline buckets zeroed outside windows
        assert_eq!(scope_timeline(&[10.0, 20.0, 30.0], 0.0, &[(0.0, 5.0)]),
                   vec![10.0, 0.0, 0.0]);
    }
    #[test]
    fn split_pets_reduce_owners_and_interleave() {
        let mut snap = snap_with(vec![player("A", 1000.0), player("B", 500.0)]);
        snap.pets = vec![((snap.players[0].key(), "Companion".into()), nw_core::PetStats {
            owner_name: "A".into(), damage: 400.0, hits: 10, ..Default::default() })];
        let rows = split_pet_rows(&snap);
        // A reduced 1000-400=600, B 500, pet 400 interleaved by damage
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0], (false, snap.players[0].key(), "A".into(), 600.0, 90));
        assert_eq!(rows[1].2, "B");
        assert_eq!(rows[2], (true, snap.players[0].key(), "Companion".into(), 400.0, 10));
    }
    #[test]
    fn nav_accordion_model_full_tree() {
        let mut a = player("Hero", 1000.0); a.handle = "@one".into();
        let mut b = player("Hero", 500.0); b.handle = "@two".into();
        let mut snap = snap_with(vec![a, b]);
        snap.encounters = vec![enc(0.0, 10.0, true), enc(20.0, 30.0, false)];
        let mut st = DashState::default();
        // approved tree: Overview > Home, Combat > Players/Encounters/
        // Compare/Rotation, Advanced > Diagnostics/Exports; left on default
        assert!(st.left_rail);
        let groups = nav_model(&snap, &st);
        let titles: Vec<_> = groups.iter().map(|g| g.title).collect();
        assert_eq!(titles, ["Overview", "Combat", "Advanced"]);
        assert!(groups[0].items[0].label.contains("Home"));
        assert!(groups[2].items.iter().any(|i| i.label.contains("Diagnostics")));
        assert!(groups[2].items.iter().any(|i| i.label.contains("Exports")));
        // drill-down children only under the active section
        assert!(!groups[1].items.iter().any(|i| i.label.contains("Hero @one")));
        apply_nav(&mut st, NavAction::Tab(Tab::Players));
        let groups = nav_model(&snap, &st);
        let players: Vec<_> = groups[1].items.iter()
            .filter(|i| i.depth == 1 && i.label.contains("Hero")).collect();
        // same name, different handles: two distinct nav entries/keys
        assert!(players[0].label.contains("Hero @one"));
        assert!(players[1].label.contains("Hero @two"));
        assert_ne!(players[0].action, players[1].action);
        // boss encounter filter child, trash excluded
        apply_nav(&mut st, NavAction::Tab(Tab::Encounters));
        let groups = nav_model(&snap, &st);
        assert!(groups[1].items.iter().any(|i| i.label.contains("Boss · #1")));
        assert!(!groups[1].items.iter().any(|i| i.label.contains("#2")));
        // compare subtabs are tree children too
        apply_nav(&mut st, NavAction::Tab(Tab::Compare));
        let groups = nav_model(&snap, &st);
        for sub in CompareSubtab::ALL {
            assert!(groups[1].items.iter().any(|i| i.label == sub.label()));
        }
        // open player -> section subnav children (depth 2): all 10 + all
        apply_nav(&mut st, NavAction::Player(snap.players[0].key()));
        assert_eq!(st.selected_player.as_deref(), Some(snap.players[0].key().as_str()));
        let groups = nav_model(&snap, &st);
        let detail: Vec<_> = groups[1].items.iter()
            .filter(|i| i.depth == 2).collect();
        assert_eq!(detail.len(), DETAIL_SECTIONS.len() + 1);
        assert_eq!(breadcrumb(&st),
                   vec!["Home", "Players", snap.players[0].name.as_str()]);
        apply_nav(&mut st, NavAction::Section(Some("Healing")));
        assert_eq!(st.detail_section, Some("Healing"));
        assert!(detail_visible(st.detail_section, "Healing"));
        assert!(!detail_visible(st.detail_section, "Overview"));
        assert!(detail_any_visible(st.detail_section, &["Healing", "Other"]));
        // accordion toggle
        nav_toggle(&mut st.nav_open, "Combat");
        assert!(!st.nav_open.contains("Combat"));
        nav_toggle(&mut st.nav_open, "Combat");
        assert!(st.nav_open.contains("Combat"));
        // encounter filter toggle + clear item appears
        apply_nav(&mut st, NavAction::EncounterFilter(0));
        assert!(st.enc_filter.contains(&0));
        let groups = nav_model(&snap, &st);
        assert!(groups[1].items.iter().any(|i| i.label.contains("Clear")));
        // fewer sections: Advanced + Compare/Rotation hidden, expandable
        st.fewer_tabs = true; st.show_more_tabs = false;
        let groups = nav_model(&snap, &st);
        assert_eq!(groups.len(), 2);
        assert!(groups[1].items.iter().any(|i| i.label.contains("more sections")));
        apply_nav(&mut st, NavAction::ShowMore);
        assert_eq!(nav_model(&snap, &st).len(), 3);
    }
    #[test]
    fn icon_initials_and_fallback_list() {
        assert_eq!(initials("Mark of the Giant Slayer"), "MO");
        assert_eq!(initials("Smolder"), "SM");
        assert_eq!(initials(""), "?");
        let mut p = player("A", 1000.0);
        p.power_stats.insert("Definitely Not A Real Power".into(),
            nw_core::PowerStats { damage: 10.0, hits: 3, ..Default::default() });
        let snap = snap_with(vec![p]);
        let fb = power_icon_fallbacks(&snap);
        assert!(fb.iter().any(|(n, c, h, _)| n == "Definitely Not A Real Power"
            && *c == "Unknown" && *h == 3), "{fb:?}");
        assert!(!fb.iter().any(|(n, ..)| n == "Rapid Strike")
            || !crate::icons::has_icon("powers-rapidstrike"));
    }
    #[test]
    fn fewer_tabs_hides_and_expands() {
        assert_eq!(visible_top_tabs(false, false).len(), 7);
        assert_eq!(visible_top_tabs(true, false),
                   vec![Tab::Dashboard, Tab::Players, Tab::Encounters]);
        assert_eq!(hidden_tab_count(true, false), 4);
        assert_eq!(visible_top_tabs(true, true).len(), 7);
        assert_eq!(hidden_tab_count(true, true), 0);
    }
    #[test]
    fn theme_light_default_dark_differs() {
        set_dark(false);
        assert!(!is_dark());
        // approved tokens: light #edf1f7 / #0f1b2d / #4f46e5
        assert_eq!(th_bg(), egui::Color32::from_rgb(237, 241, 247));
        assert_eq!(th_ink(), egui::Color32::from_rgb(15, 27, 45));
        assert_eq!(th_accent(), egui::Color32::from_rgb(79, 70, 229));
        let light_surface = th_surface();
        set_dark(true);
        assert!(is_dark());
        // dark #0b1220 / #111a2e / #818cf8
        assert_eq!(th_bg(), egui::Color32::from_rgb(11, 18, 32));
        assert_eq!(th_surface(), egui::Color32::from_rgb(17, 26, 46));
        assert_eq!(th_accent(), egui::Color32::from_rgb(129, 140, 248));
        assert_ne!(th_surface(), light_surface);
        set_dark(false); // restore light default for other tests
    }
    #[test]
    fn combat_time_is_player_in_combat_encounters() {
        let mut p = player("A", 1000.0);
        p.raw_hits = vec![raw(5.0, "Rapid Strike", 100.0)];
        let encs = vec![enc(0.0, 10.0, true), enc(100.0, 160.0, false)];
        // only the encounter the player dealt damage in counts
        assert_eq!(player_combat_time(&p, &encs), 10.0);
        // no encounters: active-span fallback, never zero with damage
        assert_eq!(player_combat_time(&p, &[]), 83.0);
    }
    #[test]
    fn timing_offset_nearest_window() {
        let w = vec![(100.0, 110.0)];
        assert_eq!(nearest_window_offset(105.0, &w), Some(0.0));
        assert_eq!(nearest_window_offset(95.0, &w), Some(-5.0));
        assert_eq!(nearest_window_offset(120.0, &w), Some(10.0));
        assert_eq!(nearest_window_offset(200.0, &w), None);
        assert_eq!(nearest_window_offset(105.0, &[]), None);
    }
    #[test]
    fn outcome_labels() {
        let mut e = enc(0.0, 10.0, true);
        assert_eq!(outcome_label(&e), "Outcome unknown");
        e.outcome = EncounterOutcome::KillDetected;
        assert_eq!(outcome_label(&e), "Kill detected");
        e.outcome = EncounterOutcome::WipeDetected;
        assert_eq!(outcome_label(&e), "Wipe detected");
    }
    #[test]
    fn nwhub_defaults_and_settings() {
        let st = DashState::default();
        // NW Hub SHOW defaults: at-wills/procs/pets/unknown/DoT off.
        assert!(!st.show_cats.contains("At-Will"));
        assert!(st.show_cats.contains("Encounter") && st.show_cats.contains("Daily"));
        assert!(!st.show_dot);
        assert_eq!(st.debuff.baseline_percentile, 10.0);
        assert_eq!(st.debuff.scope, nw_core::DebuffScope::Party);
        assert_eq!(st.ca_mult, 1.15);
        assert_eq!(st.ui_scale, 1.0);
    }
    #[test]
    fn bundle_always_works_and_exports_complete() {
        let mut a = player("Alpha", 1000.0);
        a.power_stats.insert("Mystery Zap".into(), nw_core::PowerStats {
            damage: 50.0, hits: 3, ..Default::default() });
        let mut snap = snap_with(vec![a, player("Beta", 500.0)]);
        snap.bundle_json = String::new(); // worker has not built it
        snap.entity_counts = vec![("Ghost Mob".into(), 7)];
        let bundle = bundle_json_from_snap(&snap);
        assert!(bundle.starts_with("{\"kind\":\"dpspulse-diagnostics-bundle\""), "{bundle}");
        assert!(bundle.contains("Mystery Zap") && bundle.contains("Ghost Mob"));
        assert!(bundle.contains("class_detection"));
        let detail = diagnostics_detail(&snap);
        assert_eq!(detail.unmapped_powers.len(), 1);
        assert_eq!(detail.unmapped_targets.len(), 1);
        let sel: HashSet<String> = snap.players.iter().map(|p| p.key()).collect();
        let cmp = compare_csv(&snap, &sel);
        assert!(cmp.contains("Category") && cmp.contains("Power")
            && cmp.contains("Encounter,Outcome"), "{cmp}");
        assert!(encounters_csv(&snap).starts_with("Encounter,Class,Outcome"));
        let hand = simulator_handoff(&snap.players[0], "Ranger");
        assert!(hand.contains("Power Matching") && hand.contains("\"powers\"")
            && hand.contains("Power,Category"));
        assert!(timing_csv(&snap.players[0], &[], true, 15.0)
            .contains("Cooldown efficiency (estimated:"));
    }
    #[test]
    fn positioning_potential_editable_mult() {
        let mut p = player("A", 1000.0);
        let act = |flank: bool, damage: f64| nw_core::Activation {
            hits: 1, dot: false, target: "Mob".into(), t: 0.0,
            power: "Rapid Strike".into(), category: "At-Will",
            damage, base: damage, crit: false, flank, deflected: false, cast: false, resource: 0.0 };
        p.activations = vec![act(true, 115.0), act(false, 100.0)];
        let (actual, potential, missed, attr) = positioning_potential(&p, 1.15);
        assert_eq!(actual, 215.0);
        assert!((potential - 230.0).abs() < 1e-9);
        assert!((missed - 15.0).abs() < 1e-9);
        assert!((attr - 15.0).abs() < 1e-9);
        // Mult 1.0 = no CA bonus, nothing missed.
        assert_eq!(positioning_potential(&p, 1.0).2, 0.0);
    }
    #[test]
    fn scoped_denominator_consistent() {
        let snap = snap_with(vec![player("A", 1000.0)]);
        let p = &snap.players[0];
        // Focused: window sum. Whole parse: player combat time fallback.
        assert_eq!(scoped_combat_time(&snap, p, Some(&[(0.0, 10.0), (20.0, 35.0)])), 25.0);
        assert!(scoped_combat_time(&snap, p, None) > 0.0);
        // Custom split-half window wins over encounter filter.
        let w = focus_windows_custom(&snap, None, &HashSet::new(), Some((5.0, 9.0)));
        assert_eq!(w, Some(vec![(5.0, 9.0)]));
    }


    #[test]
    fn layout_panels_nav_left_main_fills() {
        // Regression 2026-12-28 screenshot: tree horizontal strip,
        // main squeezed right ~30%. Headless egui frame with the same
        // Top/Side(240)/Central panels as main.rs; assert geometry.
        assert_eq!(kpi_columns(1200.0), 4);
        assert_eq!(kpi_columns(700.0), 2);
        assert_eq!(kpi_columns(400.0), 1);
        let snap = snap_with(vec![player("Hero", 1000.0)]);
        // nav labels carry no emoji/icon glyphs (Inter tofu boxes)
        for g in nav_model(&snap, &DashState::default()) {
            for it in g.items {
                assert!(it.label.chars().all(|c| (c as u32) < 0x2500),
                    "tofu-risk glyph in nav label: {}", it.label);
            }
        }
        let ctx = egui::Context::default();
        let mut st = DashState::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO, egui::vec2(1600.0, 1000.0))),
            ..Default::default() };
        let out = ctx.run(input, |ctx| {
            egui::TopBottomPanel::top("h").exact_height(72.0)
                .show(ctx, |ui| { ui.label("DPSPULSE"); });
            egui::SidePanel::left("n").exact_width(240.0).resizable(false)
                .show(ctx, |ui| left_nav(ui, &mut st, &snap, "Live"));
            egui::CentralPanel::default().show(ctx, |ui| {
                show_main(ui, &mut st, &snap, "status", "Live");
            });
        });
        let mut nav_max_x = 0.0f32; let mut main_min_x = f32::MAX;
        for clipped in &out.shapes {
            if let egui::Shape::Text(t) = &clipped.shape {
                let txt = t.galley.text();
                if txt.contains("OVERVIEW") || txt.trim() == "Home" {
                    nav_max_x = nav_max_x.max(t.pos.x + t.galley.size().x);
                }
                if txt.contains("Live combat") {
                    main_min_x = main_min_x.min(t.pos.x);
                }
            }
        }
        assert!(nav_max_x > 0.0 && nav_max_x <= 245.0,
            "nav must stay in left 240 panel, got max_x={nav_max_x}");
        assert!(main_min_x >= 240.0 && main_min_x < 400.0,
            "main must start right of nav and fill, got min_x={main_min_x}");
    }

    // ----- click state transitions (dead-click regressions) -----
    #[test]
    fn encounter_plain_click_filters_and_navigates_players() {
        let mut st = DashState::default();
        st.tab = Tab::Encounters;
        st.enc_filter = [0, 2].into_iter().collect();
        st.enc_window_filter = Some((0.0, 5.0, "old".into()));
        st.focus_enc = Some(2);
        st.selected_player = Some("Someone".into());
        st.selected_pet = Some(("Someone".into(), "Pet".into()));
        st.detail_section = Some("Timing");
        st.expanded_enc = Some(1);
        apply_encounter_click(&mut st, 3);
        // single filter + both focuses, window gone, Players list
        assert_eq!(st.enc_filter, [3].into_iter().collect::<HashSet<_>>());
        assert_eq!(st.focus_enc, Some(3));
        assert_eq!(st.compare_focus_enc, Some(3));
        assert!(st.enc_window_filter.is_none());
        assert_eq!(st.tab, Tab::Players);
        assert!(st.selected_player.is_none() && st.selected_pet.is_none());
        assert!(st.detail_section.is_none());
        // plain click no longer toggles the mob breakdown
        assert_eq!(st.expanded_enc, Some(1));
        assert!(enc_scope_active(&st));
    }
    #[test]
    fn encounter_checkbox_multi_and_mobs_expand_only() {
        let mut st = DashState::default();
        st.tab = Tab::Encounters;
        st.enc_window_filter = Some((0.0, 5.0, "old".into()));
        apply_encounter_checkbox(&mut st, 0);
        assert_eq!(st.enc_filter, [0].into_iter().collect::<HashSet<_>>());
        assert_eq!(st.focus_enc, Some(0));
        assert_eq!(st.compare_focus_enc, Some(0));
        assert!(st.enc_window_filter.is_none(), "window must not shadow checkbox");
        apply_encounter_checkbox(&mut st, 2);
        assert_eq!(st.enc_filter.len(), 2);
        assert_eq!(st.focus_enc, None, "multi-filter speaks, no single focus");
        assert_eq!(st.compare_focus_enc, None);
        assert_eq!(st.tab, Tab::Encounters, "checkbox does not navigate");
        apply_encounter_checkbox(&mut st, 0);
        assert_eq!(st.enc_filter, [2].into_iter().collect::<HashSet<_>>());
        assert_eq!(st.focus_enc, Some(2));
        apply_encounter_checkbox(&mut st, 2);
        assert!(st.enc_filter.is_empty() && !enc_scope_active(&st));
        // Mobs button: breakdown only, filter/tab untouched
        apply_encounter_checkbox(&mut st, 1);
        apply_encounter_mobs(&mut st, 1);
        assert_eq!(st.expanded_enc, Some(1));
        assert_eq!(st.enc_filter, [1].into_iter().collect::<HashSet<_>>());
        assert_eq!(st.tab, Tab::Encounters);
        apply_encounter_mobs(&mut st, 1);
        assert_eq!(st.expanded_enc, None);
        apply_encounter_mobs(&mut st, 4);
        assert_eq!(st.expanded_enc, Some(4));
    }
    #[test]
    fn encounter_ctrl_combine_shift_split_preserved() {
        let mut st = DashState::default();
        st.tab = Tab::Encounters;
        apply_encounter_ctrl(&mut st, 0);
        apply_encounter_ctrl(&mut st, 1);
        assert_eq!(st.enc_combined, [0, 1].into_iter().collect::<HashSet<_>>());
        assert_eq!(st.expanded_enc, Some(1));
        assert!(st.enc_filter.is_empty() && st.tab == Tab::Encounters);
        apply_encounter_ctrl(&mut st, 0);
        assert_eq!(st.enc_combined, [1].into_iter().collect::<HashSet<_>>());
        // Shift on a combined fight un-combines the group
        apply_encounter_ctrl(&mut st, 0);
        apply_encounter_shift(&mut st, 1, Some((30.0, 500.0)));
        assert!(st.enc_combined.is_empty());
        assert!(st.enc_split.is_empty());
        // Shift on a plain fight records the split; again un-splits
        apply_encounter_shift(&mut st, 2, Some((130.0, 700.0)));
        assert_eq!(st.enc_split.get(&2), Some(&(130.0, 700.0)));
        assert_eq!(st.expanded_enc, Some(2));
        apply_encounter_shift(&mut st, 2, None);
        assert!(st.enc_split.is_empty());
        // Filter-to-combined syncs filter/focus and clears window
        st.enc_combined = [0, 1].into_iter().collect();
        st.enc_window_filter = Some((0.0, 5.0, "old".into()));
        st.focus_enc = Some(9);
        apply_combined_filter(&mut st);
        assert_eq!(st.enc_filter, [0, 1].into_iter().collect::<HashSet<_>>());
        assert!(st.enc_window_filter.is_none());
        assert_eq!(st.focus_enc, None);
        assert_eq!(st.compare_focus_enc, None);
    }
    #[test]
    fn focus_chip_unshadows_and_all_clears_everything() {
        let mut st = DashState::default();
        // multi-filter + window would shadow a plain focus set
        st.enc_filter = [0, 1].into_iter().collect();
        st.enc_window_filter = Some((0.0, 5.0, "old".into()));
        apply_focus_chip(&mut st, Some(1));
        assert_eq!(st.focus_enc, Some(1));
        assert_eq!(st.compare_focus_enc, Some(1));
        assert!(st.enc_filter.is_empty() && st.enc_window_filter.is_none());
        // clicking the active chip toggles scoping off
        apply_focus_chip(&mut st, Some(1));
        assert!(!enc_scope_active(&st));
        // sole-filter state (plain encounter click) also toggles off
        apply_encounter_click(&mut st, 2);
        apply_focus_chip(&mut st, Some(2));
        assert!(!enc_scope_active(&st));
        // All clears filter + window + both focuses
        st.enc_filter = [0].into_iter().collect();
        st.enc_window_filter = Some((0.0, 5.0, "old".into()));
        st.focus_enc = Some(0);
        st.compare_focus_enc = Some(0);
        apply_focus_chip(&mut st, None);
        assert!(!enc_scope_active(&st));
        // clear_enc_filter (banner/nav/header) does the same
        apply_encounter_click(&mut st, 0);
        clear_enc_filter(&mut st);
        assert!(!enc_scope_active(&st));
    }
    #[test]
    fn window_filter_segment_navigates_split_stays() {
        let mut st = DashState::default();
        st.tab = Tab::Encounters;
        st.enc_filter = [0].into_iter().collect();
        st.focus_enc = Some(0);
        apply_window_filter(&mut st, (10.0, 70.0, "#1 part A".into()), false);
        assert_eq!(st.tab, Tab::Encounters);
        assert!(st.enc_filter.is_empty() && st.focus_enc.is_none());
        assert_eq!(st.enc_window_filter.as_ref().map(|w| w.2.as_str()),
                   Some("#1 part A"));
        st.selected_player = Some("Someone".into());
        apply_window_filter(&mut st, (0.0, 300.0, "Time 5m window 1".into()), true);
        assert_eq!(st.tab, Tab::Players);
        assert!(st.selected_player.is_none());
    }
    #[test]
    fn nav_and_tab_clicks_never_look_dead() {
        let mut st = DashState::default();
        // Players nav/tab from inside a detail lands on the list
        apply_player_click(&mut st, "Hero|@one".into());
        assert_eq!(st.tab, Tab::Players);
        assert_eq!(st.selected_player.as_deref(), Some("Hero|@one"));
        apply_nav(&mut st, NavAction::Tab(Tab::Players));
        assert!(st.selected_player.is_none() && st.tab == Tab::Players);
        // tree boss child = checkbox multi, window un-shadowed
        st.enc_window_filter = Some((0.0, 5.0, "old".into()));
        apply_nav(&mut st, NavAction::EncounterFilter(0));
        assert_eq!(st.enc_filter, [0].into_iter().collect::<HashSet<_>>());
        assert!(st.enc_window_filter.is_none());
        assert_eq!(st.focus_enc, Some(0));
        apply_nav(&mut st, NavAction::ClearEncFilter);
        assert!(!enc_scope_active(&st));
        // split-pets toggle from a detail lands on the list, toggled
        apply_player_click(&mut st, "Hero|@one".into());
        apply_nav(&mut st, NavAction::ToggleSplitPets);
        assert!(st.split_pets && st.selected_player.is_none());
        // section + compare subtab + pet clicks
        apply_nav(&mut st, NavAction::Section(Some("Healing")));
        assert_eq!(st.detail_section, Some("Healing"));
        assert!(st.detail_more);
        apply_nav(&mut st, NavAction::CompareSubtab(CompareSubtab::Powers));
        assert_eq!(st.tab, Tab::Compare);
        assert_eq!(st.compare_subtab, CompareSubtab::Powers);
        apply_pet_click(&mut st, "Hero|@one".into(), "Companion".into());
        assert_eq!(st.tab, Tab::Players);
        assert!(st.selected_player.is_none());
        assert_eq!(st.selected_pet.as_ref().map(|(_, p)| p.as_str()),
                   Some("Companion"));
    }
    #[test]
    fn player_compare_rotation_drill_click_transitions() {
        let mut st = DashState::default();
        // compare row toggle + category chip toggle
        apply_compare_toggle(&mut st, "A".into());
        apply_compare_toggle(&mut st, "B".into());
        assert_eq!(st.compare.len(), 2);
        apply_compare_toggle(&mut st, "A".into());
        assert_eq!(st.compare, ["B".to_string()].into_iter().collect());
        apply_compare_act_cat(&mut st, "Daily");
        assert_eq!(st.compare_act_cat, Some("Daily"));
        apply_compare_act_cat(&mut st, "Daily");
        assert_eq!(st.compare_act_cat, None);
        // sort chip: new key desc, same key flips
        apply_sort_click(&mut st, "Hits");
        assert_eq!((st.sort_key, st.sort_asc), ("Hits", false));
        apply_sort_click(&mut st, "Hits");
        assert!(st.sort_asc);
        // fight-type chip toggles off
        apply_enc_class_filter(&mut st, "Boss");
        assert_eq!(st.enc_class_filter, Some("Boss"));
        apply_enc_class_filter(&mut st, "Boss");
        assert_eq!(st.enc_class_filter, None);
        // rotation SHOW + zoom clamp + fit
        assert!(!st.show_cats.contains("At-Will"));
        apply_show_cat_toggle(&mut st, "At-Will");
        assert!(st.show_cats.contains("At-Will"));
        apply_show_cat_toggle(&mut st, "At-Will");
        assert!(!st.show_cats.contains("At-Will"));
        apply_rot_zoom(&mut st, 100.0);
        assert_eq!(st.rot_zoom, 24.0);
        apply_rot_zoom(&mut st, 0.001);
        assert_eq!(st.rot_zoom, 0.5);
        st.rot_pan = 120.0;
        apply_rot_fit(&mut st);
        assert_eq!((st.rot_zoom, st.rot_pan), (1.0, 0.0));
        // power drill click navigates to where raw hits render
        st.detail_section = Some("Damage Out");
        apply_drill_click(&mut st, "Rapid Strike".into());
        assert_eq!(st.drill_power.as_deref(), Some("Rapid Strike"));
        assert_eq!(st.detail_section, Some("Timeline & Powers"));
    }
    #[test]
    fn enc_filter_banner_names_fights() {
        let mut snap = snap_with(vec![player("A", 1000.0)]);
        let mut boss = enc(0.0, 60.0, true);
        boss.top_target = "BossOne".into();
        let mut trash = enc(100.0, 160.0, false);
        trash.top_target = "TrashPack".into();
        snap.encounters = vec![boss, trash];
        assert_eq!(enc_filter_banner_label(&snap, &[0].into_iter().collect()),
                   "#1 BossOne");
        assert_eq!(enc_filter_banner_label(&snap, &[1, 0].into_iter().collect()),
                   "#1 BossOne, #2 TrashPack");
    }
    #[test]
    fn player_detail_subnav_stacks_vertically_left_of_content() {
        // Regression: allocate_ui inherited horizontal_top's LTR layout,
        // stacking the section subnav sideways. Headless frame, assert
        // subnav labels share a left column with increasing y and the
        // detail content starts to their right.
        let snap = snap_with(vec![player("Hero", 1000.0)]);
        let mut st = DashState::default();
        st.selected_player = Some(snap.players[0].key());
        let orig = snap.players[0].clone();
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO, egui::vec2(1600.0, 1000.0))),
            ..Default::default() };
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                player_detail(ui, &mut st, &snap, &orig);
            });
        });
        let mut pos: HashMap<String, egui::Pos2> = HashMap::new();
        for clipped in &out.shapes {
            if let egui::Shape::Text(t) = &clipped.shape {
                let txt = t.galley.text().trim().to_string();
                // keep the leftmost occurrence (subnav beats content)
                let e = pos.entry(txt).or_insert(t.pos);
                if t.pos.x < e.x { *e = t.pos; }
            }
        }
        let all = pos["All sections"];
        let overview = pos["Overview"];
        let timeline = pos["Timeline & Powers"];
        let back = pos["\u{2190} Players"];
        assert!(all.x < 240.0 && overview.x < 240.0 && timeline.x < 240.0,
            "subnav must stay in the left column: {all:?} {overview:?} {timeline:?}");
        assert!(all.y < overview.y && overview.y < timeline.y,
            "subnav must stack vertically: {all:?} {overview:?} {timeline:?}");
        assert!((all.x - overview.x).abs() < 4.0,
            "subnav labels share one column x: {all:?} {overview:?}");
        assert!(back.x > 210.0 && back.x > timeline.x + 100.0,
            "detail content must start right of subnav, back at {back:?}");
    }
    #[test]
    fn encounter_and_compare_rows_real_widget_clicks() {
        // Headless egui click simulation: Mobs button, checkbox and main
        // button are separate real widgets (no overlay stealing), and
        // the compare row checkbox/button both toggle.
        fn frame(ctx: &egui::Context, events: Vec<egui::Event>,
                 mut draw: impl FnMut(&mut egui::Ui)) -> egui::FullOutput {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO, egui::vec2(1600.0, 1000.0))),
                events, ..Default::default() };
            ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| draw(ui));
            })
        }
        fn text_center(out: &egui::FullOutput, needle: &str) -> egui::Pos2 {
            for clipped in &out.shapes {
                if let egui::Shape::Text(t) = &clipped.shape {
                    if t.galley.text().contains(needle) {
                        return t.pos + t.galley.size() / 2.0;
                    }
                }
            }
            panic!("text {needle:?} not rendered");
        }
        fn click(ctx: &egui::Context, pos: egui::Pos2,
                 mut draw: impl FnMut(&mut egui::Ui)) {
            let btn = |pressed: bool| egui::Event::PointerButton {
                pos, button: egui::PointerButton::Primary, pressed,
                modifiers: egui::Modifiers::default() };
            frame(ctx, vec![egui::Event::PointerMoved(pos), btn(true)],
                  &mut draw);
            frame(ctx, vec![btn(false)], &mut draw);
        }
        let mut snap = snap_with(vec![player("Alpha", 1000.0),
                                      player("Beta", 500.0)]);
        let mut boss = enc(0.0, 60.0, true);
        boss.top_target = "BossOne".into();
        let mut trash = enc(100.0, 160.0, false);
        trash.top_target = "TrashPack".into();
        snap.encounters = vec![boss, trash];
        let ctx = egui::Context::default();
        let mut st = DashState::default();
        st.tab = Tab::Encounters;
        // settle build-in animation so row geometry is stable
        st.anim_start = Instant::now() - std::time::Duration::from_secs(10);
        for _ in 0..3 { frame(&ctx, vec![], |ui| encounters(ui, &mut st, &snap)); }
        // Mobs button expands only
        let out = frame(&ctx, vec![], |ui| encounters(ui, &mut st, &snap));
        let mobs = text_center(&out, "Mobs \u{25b8}");
        click(&ctx, mobs, |ui| encounters(ui, &mut st, &snap));
        assert_eq!(st.expanded_enc, Some(0), "Mobs click expands boss row");
        assert_eq!(st.tab, Tab::Encounters);
        assert!(st.enc_filter.is_empty());
        // Mobs again collapses
        let out = frame(&ctx, vec![], |ui| encounters(ui, &mut st, &snap));
        let mobs = text_center(&out, "Mobs \u{25be}");
        click(&ctx, mobs, |ui| encounters(ui, &mut st, &snap));
        assert_eq!(st.expanded_enc, None);
        // Checkbox (left of the main button, same row y) multi-filters
        let out = frame(&ctx, vec![], |ui| encounters(ui, &mut st, &snap));
        let row_y = text_center(&out, "Mobs \u{25b8}").y;
        click(&ctx, egui::pos2(42.0, row_y),
              |ui| encounters(ui, &mut st, &snap));
        assert_eq!(st.enc_filter, [0].into_iter().collect::<HashSet<_>>(),
            "checkbox click must toggle the multi-filter");
        assert_eq!(st.tab, Tab::Encounters, "checkbox does not navigate");
        // Main button plain click: single filter + focus + Players
        let out = frame(&ctx, vec![], |ui| encounters(ui, &mut st, &snap));
        let main = text_center(&out, "Boss \u{b7} #1 BossOne");
        click(&ctx, main, |ui| encounters(ui, &mut st, &snap));
        assert_eq!(st.tab, Tab::Players);
        assert_eq!(st.enc_filter, [0].into_iter().collect::<HashSet<_>>());
        assert_eq!(st.focus_enc, Some(0));
        assert_eq!(st.compare_focus_enc, Some(0));
        // Compare row: button toggles on, checkbox toggles off
        let mut st = DashState::default();
        st.tab = Tab::Compare;
        st.anim_start = Instant::now() - std::time::Duration::from_secs(10);
        for _ in 0..3 { frame(&ctx, vec![], |ui| compare(ui, &mut st, &snap)); }
        let out = frame(&ctx, vec![], |ui| compare(ui, &mut st, &snap));
        let alpha = text_center(&out, "Alpha");
        click(&ctx, alpha, |ui| compare(ui, &mut st, &snap));
        assert_eq!(st.compare.len(), 1, "compare button click ticks player");
        let out = frame(&ctx, vec![], |ui| compare(ui, &mut st, &snap));
        let row_y = text_center(&out, "Alpha").y;
        click(&ctx, egui::pos2(42.0, row_y),
              |ui| compare(ui, &mut st, &snap));
        assert!(st.compare.is_empty(), "compare checkbox click unticks player");
    }
}
