//! Neverwinter combat-log parser core (M1).
//! Pure Rust, no OS calls, no dependencies — WASM-safe by construction.
//!
//! Line format (verified against real 2026-11-22 log):
//! `YY:MM:DD:HH:MM:SS.t::Owner,OwnerID,SourceEntity,SourceEntityID,Target,TargetID,Power,PowerID,Type,Flags,Applied,Base`
//! Owner first, pet/summon entity second — credit goes to the owner field.
//! Names may contain commas; fields may be empty or quoted. IDs are
//! `P[...]` / `C[...]` / `*` / empty. Numbers may be scientific notation.

use std::collections::{HashMap, HashSet};

/// Power-name database (category + class detection), maintained separately.
pub mod powerdb;

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// Epoch seconds (log-local date+time), 0.1s resolution. Only
    /// differences are meaningful; monotonic across midnight.
    pub t: f64,
    pub owner: String,
    pub owner_id: String,
    pub source: String,
    pub source_id: String,
    pub target: String,
    pub target_id: String,
    pub power: String,
    pub power_id: String,
    pub kind: String,
    pub flags: Vec<String>,
    pub applied: f64,
    pub base: f64,
}

impl Event {
    pub fn has_flag(&self, f: &str) -> bool {
        self.flags.iter().any(|x| x == f)
    }
    pub fn owner_is_player(&self) -> bool {
        self.owner_id.starts_with("P[")
    }
    pub fn target_is_player(&self) -> bool {
        self.target_id.starts_with("P[")
    }
}

/// Days since 1970-01-01 for a civil date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn parse_ts(s: &str) -> Option<f64> {
    // YY:MM:DD:HH:MM:SS.t — full date, monotonic across midnight /
    // month / year rollover (24h+ logs; Strikeglass parser-regression
    // lesson). Previously seconds-since-midnight wrapped at 00:00.
    // Indexed CSV re-imports prefix a row number: "42,26:04:15:...".
    let s = match s.split_once(',') {
        Some((idx, rest)) if !idx.is_empty() && idx.bytes().all(|b| b.is_ascii_digit()) => rest,
        _ => s,
    };
    let p: Vec<&str> = s.split(':').collect();
    if p.len() != 6 {
        return None;
    }
    let yy: i64 = p[0].parse().ok()?;
    let mo: i64 = p[1].parse().ok()?;
    let dd: i64 = p[2].parse().ok()?;
    if !(1..=12).contains(&mo) || !(1..=31).contains(&dd) {
        return None;
    }
    let h: f64 = p[3].parse().ok()?;
    let m: f64 = p[4].parse().ok()?;
    let sec: f64 = p[5].parse().ok()?;
    if !(0.0..24.0).contains(&h) || !(0.0..60.0).contains(&m) || !(0.0..61.0).contains(&sec) {
        return None;
    }
    let days = days_from_civil(2000 + yy, mo, dd) as f64;
    Some(days * 86_400.0 + h * 3600.0 + m * 60.0 + sec)
}

/// Split on commas not inside `[...]` or `"..."`.
fn split_fields(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut in_q = false;
    for c in s.chars() {
        match c {
            '"' => {
                in_q = !in_q;
                cur.push(c);
            }
            '[' if !in_q => {
                depth += 1;
                cur.push(c);
            }
            ']' if !in_q => {
                depth -= 1;
                cur.push(c);
            }
            ',' if !in_q && depth == 0 => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

fn is_id(f: &str) -> bool {
    f == "*" || f.is_empty() || ((f.starts_with("P[") || f.starts_with("C[")) && f.ends_with(']'))
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        s[1..s.len() - 1].to_string()
    } else {
        s.to_string()
    }
}

/// Parse one physical line. `None` = dropped (counted in parse health).
/// Multiline records (literal newline inside a quoted power name, e.g.
/// `"Heartfelt Barrier\n"`) arrive as two halves; both fail here and are
/// drop-counted, matching NW Hub's 22 dropped on the golden log.
pub fn parse_line(line: &str) -> Option<Event> {
    let line = line.trim_end_matches(['\r', '\n']);
    let (ts, rest) = line.split_once("::")?;
    let t = parse_ts(ts)?;
    let f = split_fields(rest);
    // Minimum 12 fields; extra commas belong to names/power.
    if f.len() < 12 {
        return None;
    }
    // Tail is fixed: power_id, type, flags, applied, base.
    let n = f.len();
    let applied: f64 = f[n - 2].parse().ok()?;
    let base: f64 = f[n - 1].parse().ok()?;
    let power_id = f[n - 5].clone();
    if !(power_id.starts_with("Pn.") || power_id.starts_with("Autodesc.")) {
        return None;
    }
    let kind = f[n - 4].clone();
    let flags: Vec<String> = f[n - 3]
        .split('|')
        .filter(|x| !x.is_empty())
        .map(|x| x.to_string())
        .collect();
    // Head: owner, owner_id, source, source_id, target, target_id, power...
    // Locate the three ID fields in order; names between them may span
    // multiple comma fields.
    let head = &f[..n - 5]; // last head field(s) = power
    let mut ids: Vec<usize> = Vec::new();
    for (i, field) in head.iter().enumerate() {
        if ids.len() < 3 && is_id(field) {
            // ID must leave room for remaining IDs + power.
            let remaining_ids = 3 - ids.len();
            if head.len() - i >= remaining_ids * 2 {
                // Prefer bracketed/star IDs; empty only if nothing better
                // at the expected position.
                if !field.is_empty() || i == ids.last().map(|x| x + 2).unwrap_or(1) {
                    ids.push(i);
                }
            }
        }
        if ids.len() == 3 {
            break;
        }
    }
    if ids.len() != 3 {
        return None;
    }
    let join = |a: usize, b: usize| -> String {
        if a >= b {
            String::new()
        } else {
            unquote(&head[a..b].join(","))
        }
    };
    Some(Event {
        t,
        owner: join(0, ids[0]),
        owner_id: head[ids[0]].clone(),
        source: join(ids[0] + 1, ids[1]),
        source_id: head[ids[1]].clone(),
        target: join(ids[1] + 1, ids[2]),
        target_id: head[ids[2]].clone(),
        power: join(ids[2] + 1, head.len()),
        power_id,
        kind,
        flags,
        applied,
        base,
    })
}

const DAMAGE_TYPES: &[&str] = &[
    "Physical", "Poison", "Arcane", "Cold", "Radiant", "Necrotic", "Fire", "Lightning",
    "Psychic", "Force", "Acid", "Thunder",
];

/// Counted damage hit (NW Hub rules, verified on golden log):
/// applied magnitude, damage type, not display-only, not falling,
/// no-target Infection/Modifiers procs excluded; no-target
/// Power at Any Cost included.
pub fn is_counted_damage(e: &Event) -> bool {
    if e.applied <= 0.0 || e.has_flag("ShowPowerDisplayName") || e.has_flag("Immune") {
        // Immune rows carry 0 applied on the golden log; guard anyway
        // (Strikeglass accuracy contract) so a positive Immune row can
        // never inflate totals.
        return false;
    }
    if e.power == "falling" || e.power_id.starts_with("Autodesc.") {
        return false;
    }
    if !DAMAGE_TYPES.contains(&e.kind.as_str()) {
        return false;
    }
    let no_target = e.target.is_empty() || e.target_id == "*";
    if no_target && (e.power == "Infection" || e.power == "Modifiers") {
        return false;
    }
    // Power-DB exclude: Retaliate (reflected) — excluding it reconciles
    // Thibbledorf Pwent 174.9M -> 157.7M exactly vs NW Hub.
    if e.power == "Retaliate" {
        return false;
    }
    true
}

/// Companion/summon entity acting for the owner: source entity whose ID
/// carries a `Pet_` template (e.g. `C[1522 Pet_Black_Scorpion]`). Class
/// entities (Thorn Ward, Split the Sky, ...) are not pets.
pub fn is_pet_source(e: &Event) -> bool {
    !e.source.is_empty() && e.source_id.contains(" Pet_")
}

/// Explicit cast marker (Strikeglass legacy): a negative `Power`-type
/// row is the resource spend of casting. Only cast-slot categories
/// (At-Will/Encounter/Daily/Artifact/Mount/Belt) count — Proc rows
/// like Block drain are resource ticks, not casts.
pub fn is_cast_marker(e: &Event) -> bool {
    e.kind == "Power" && e.applied < 0.0 && e.owner_is_player() && !e.owner.is_empty()
        && matches!(powerdb::category(&e.power, false),
            "At-Will" | "Encounter" | "Daily" | "Artifact" | "Mount" | "Belt")
}

/// `@handle` from a player ID `P[<id>@<acct> Name@handle]`; "" if absent.
fn handle_from_id(id: &str) -> String {
    let inner = id.strip_prefix("P[").and_then(|s| s.strip_suffix(']')).unwrap_or("");
    let Some((_, name_handle)) = inner.split_once(' ') else { return String::new() };
    match name_handle.rsplit_once('@') {
        Some((_, handle)) if !handle.is_empty() => format!("@{handle}"),
        _ => String::new(),
    }
}

/// Per-power counted-damage aggregate (detail snapshot).
#[derive(Debug, Default, Clone)]
pub struct PowerStats {
    pub damage: f64,
    pub base: f64,
    pub hits: u64,
    pub crits: u64,
    pub flanks: u64,
    pub max: f64,
    pub pet_damage: f64,
    pub pet_hits: u64,
}

impl PowerStats {
    /// Paw flag: majority of damage came through a companion entity.
    pub fn pet(&self) -> bool {
        self.pet_damage * 2.0 > self.damage
    }
    fn add(&mut self, applied: f64, base: f64, crit: bool, flank: bool, pet: bool) {
        self.damage += applied;
        self.base += base;
        self.hits += 1;
        if crit { self.crits += 1; }
        if flank { self.flanks += 1; }
        if applied > self.max { self.max = applied; }
        if pet {
            self.pet_damage += applied;
            self.pet_hits += 1;
        }
    }
}

/// Healing / shielding amount aggregate by power.
#[derive(Debug, Default, Clone)]
pub struct AmountStats {
    pub amount: f64,
    pub hits: u64,
    pub max: f64,
}

impl AmountStats {
    fn add(&mut self, amount: f64) {
        self.amount += amount;
        self.hits += 1;
        if amount > self.max { self.max = amount; }
    }
}

/// Damage-taken aggregate (by source+power, or by type).
#[derive(Debug, Default, Clone)]
pub struct TakenStats {
    pub damage: f64,
    pub hits: u64,
    pub max: f64,
}

impl TakenStats {
    fn add(&mut self, applied: f64) {
        self.damage += applied;
        self.hits += 1;
        if applied > self.max { self.max = applied; }
    }
}

/// Bounded-RAM caps per player (raised 2026-12-28; golden log peaks at
/// 17,423 hits / ~9.6k activations for one player, so a full raid parse
/// stays exact). Overflow drains the oldest entries in batches and is
/// counted on `PlayerStats` (`*_dropped`) so the UI can label rescopes
/// approx only when a cap actually overflowed. Worst-case ceiling is
/// finite: 25k raw hits + 30k activations + 3x25k amount events per
/// player; archived-encounter aggregates stay exact regardless.
pub const RAW_HIT_CAP: usize = 25_000;
pub const ACTIVATION_CAP: usize = 30_000;
pub const AMOUNT_EVENT_CAP: usize = 25_000;

/// Composite player identity: character name + account handle.
/// Two characters sharing a name on different accounts are distinct
/// players; the same name+handle merges. `\u{1}` cannot appear in log
/// names/handles, so the key splits unambiguously.
pub fn player_key(name: &str, handle: &str) -> String {
    format!("{name}\u{1}{handle}")
}
/// (name, handle) back out of a `player_key`.
pub fn split_player_key(key: &str) -> (&str, &str) {
    key.split_once('\u{1}').unwrap_or((key, ""))
}

/// One grouped activation: same power+category hits within 1.0s of the
/// group's first hit. All categories are kept, including Proc and
/// Unknown (rotation proc chips), capped at ACTIVATION_CAP per player.
#[derive(Debug, Clone)]
pub struct Activation {
    pub t: f64,
    pub power: String,
    pub category: &'static str,
    pub damage: f64,
    pub base: f64,
    pub crit: bool,
    pub flank: bool,
    pub deflected: bool,
    /// Counted hits folded into this group.
    pub hits: u64,
    /// Any hit in the group carried the `DoT` flag.
    pub dot: bool,
    /// Target of the group's first hit (debuff-engine target scope).
    pub target: String,
    /// True when an explicit resource-spend cast marker (negative
    /// `Power`-type row, Strikeglass legacy) opened/upgraded this group:
    /// rotation timing is recorded, not inferred from hits.
    pub cast: bool,
    /// Resource spent at the cast marker (0 when inferred).
    pub resource: f64,
}

/// One counted-damage hit dealt by a player (raw hit table / tooltip).
/// `PlayerStats::raw_hits` keeps only the last RAW_HIT_CAP.
#[derive(Debug, Clone)]
pub struct RawHit {
    pub t: f64,
    pub power: String,
    pub target: String,
    pub applied: f64,
    pub base: f64,
    pub crit: bool,
    pub flank: bool,
    pub deflected: bool,
}

/// One timestamped healing/shielding amount (focus rescope source).
#[derive(Debug, Clone)]
pub struct AmountEvent {
    pub t: f64,
    pub power: String,
    pub amount: f64,
}
/// One timestamped counted-damage hit taken (focus rescope source).
#[derive(Debug, Clone)]
pub struct TakenEvent {
    pub t: f64,
    pub source: String,
    pub power: String,
    pub kind: String,
    pub amount: f64,
}

#[derive(Debug, Default, Clone)]
pub struct PlayerStats {
    pub name: String,
    pub handle: String,
    pub damage: f64,
    pub healing: f64,
    pub incoming: f64,
    pub shielded: f64,
    pub hits: u64,
    pub crits: u64,
    pub flanks: u64,
    pub deaths: u64,
    pub kills: u64,
    pub max_hit: f64,
    pub max_hit_power: String,
    pub first_t: f64,
    pub last_t: f64,
    pub powers: HashMap<String, f64>,
    // --- detail (snapshot v2) ---
    /// Sum/count of applied/base over counted hits with base > 0.
    pub mult_sum: f64,
    pub mult_n: u64,
    pub power_stats: HashMap<String, PowerStats>,
    pub healing_powers: HashMap<String, AmountStats>,
    pub shielding_powers: HashMap<String, AmountStats>,
    /// (source label, power) -> taken aggregate.
    pub taken_by_source: HashMap<(String, String), TakenStats>,
    pub taken_by_type: HashMap<String, TakenStats>,
    /// (t, killer label) per death, chronological.
    pub death_log: Vec<(f64, String)>,
    /// Counted damage per 5s bucket from the log's first event.
    pub timeline: Vec<f64>,
    /// Counted damage taken per 5s bucket, same bucket origin as
    /// `timeline` (the log's first event, `Aggregator::first_t`).
    pub incoming_timeline: Vec<f64>,
    /// Last <=RAW_HIT_CAP counted hits dealt, chronological.
    pub raw_hits: Vec<RawHit>,
    pub activations: Vec<Activation>,
    /// Timestamped healing / shielding / taken events so focus and
    /// encounter-filter rescopes of those breakdowns are exact (not
    /// whole-parse). Each capped at AMOUNT_EVENT_CAP, oldest drained.
    pub heal_events: Vec<AmountEvent>,
    pub shield_events: Vec<AmountEvent>,
    pub taken_events: Vec<TakenEvent>,
    /// Cap-overflow counters: >0 means the matching rescope is approx
    /// for the drained prefix (archived aggregates remain exact).
    pub raw_hits_dropped: u64,
    pub activations_dropped: u64,
    /// Explicit cast markers seen (negative Power rows, cast slots).
    pub cast_markers: u64,
    pub amount_events_dropped: u64,
    /// Open activation group index by (power, category).
    open_activation: HashMap<(String, &'static str), usize>,
}

impl PlayerStats {
    /// Composite identity key (name + handle); see `player_key`.
    pub fn key(&self) -> String { player_key(&self.name, &self.handle) }
    /// True when no cap overflowed: window rescopes are exact.
    pub fn rescope_exact(&self) -> bool {
        self.raw_hits_dropped == 0 && self.activations_dropped == 0
            && self.amount_events_dropped == 0
    }
    pub fn avg_mult(&self) -> f64 {
        if self.mult_n == 0 { 0.0 } else { self.mult_sum / self.mult_n as f64 }
    }
}

impl PlayerStats {
    pub fn crit_rate(&self) -> f64 {
        if self.hits == 0 { 0.0 } else { self.crits as f64 / self.hits as f64 }
    }
    pub fn ca_rate(&self) -> f64 {
        if self.hits == 0 { 0.0 } else { self.flanks as f64 / self.hits as f64 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum EncounterClass {
    Boss,
    Medium,
    Trash,
}

/// How an encounter segment appears to have ended, from `Kill`-flag
/// events in `[start, end + 5]`. Heuristic: the log has no explicit
/// encounter-end record.
#[derive(Debug, Clone, PartialEq)]
pub enum EncounterOutcome {
    /// A Boss-ID target was killed in the window.
    KillDetected,
    /// No boss kill, but >=3 player deaths in the window
    /// (>=2 for Boss-class segments).
    WipeDetected,
    Unknown,
}

impl EncounterOutcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            EncounterOutcome::KillDetected => "KillDetected",
            EncounterOutcome::WipeDetected => "WipeDetected",
            EncounterOutcome::Unknown => "Unknown",
        }
    }
}

/// Result of the production dual-engine verification (`Aggregator::verify`).
#[derive(Debug, Clone)]
pub struct Verification {
    pub ok: bool,
    pub checks: u64,
    pub mismatches: Vec<String>,
}

/// One mob/enemy type inside an encounter: damage taken by that type.
/// `internal` is the log's internal creature name (C[<id> Internal_Name]),
/// `name` the display name; boss = internal id contains "Boss".
#[derive(Debug, Clone, Default)]
pub struct EncounterTarget {
    pub name: String,
    pub internal: String,
    pub damage: f64,
    pub hits: u64,
    pub boss: bool,
}
impl EncounterTarget {
    /// Mob-type label: display name, with internal type when it differs.
    pub fn type_label(&self) -> String {
        if self.internal.is_empty() || self.internal == self.name { self.name.clone() }
        else { format!("{} ({})", self.name, self.internal) }
    }
}
/// Internal creature type from a target id `C[<id> Internal_Name]`.
pub fn internal_type(target_id: &str) -> String {
    let t = target_id.trim();
    if let Some(rest) = t.strip_prefix("C[") {
        let rest = rest.strip_suffix(']').unwrap_or(rest);
        // "<numeric id> <Internal_Name>" (name may itself contain spaces)
        if let Some((_, name)) = rest.split_once(' ') { return name.trim().to_string(); }
    }
    String::new()
}

#[derive(Debug, Clone)]
pub struct Encounter {
    pub start: f64,
    pub end: f64,
    pub damage: f64,
    pub top_target: String,
    /// Distinct enemy target types beyond the named top target (`+N`).
    pub extra: usize,
    pub class: EncounterClass,
    pub outcome: EncounterOutcome,
    /// Player deaths (`Kill` flag on a player target) in
    /// `[start, end + 5]`.
    pub player_deaths: u64,
    /// A Boss-ID target was killed in `[start, end + 5]`.
    pub boss_killed: bool,
    /// Mob/enemy-type breakdown, damage desc (boss types first on ties).
    pub targets: Vec<EncounterTarget>,
}
impl Encounter {
    pub fn class_label(&self) -> &'static str {
        match self.class { EncounterClass::Boss => "Boss",
            EncounterClass::Medium => "Medium", EncounterClass::Trash => "Trash" }
    }
    /// Boss mob types in this encounter (empty for trash/medium).
    pub fn boss_targets(&self) -> Vec<&EncounterTarget> {
        self.targets.iter().filter(|t| t.boss).collect()
    }
    /// True when any mob type matches `q` (case-insensitive substring
    /// over display + internal type names).
    pub fn matches_mob(&self, q: &str) -> bool {
        let q = q.trim().to_lowercase();
        q.is_empty() || self.top_target.to_lowercase().contains(&q)
            || self.targets.iter().any(|t| t.name.to_lowercase().contains(&q)
                || t.internal.to_lowercase().contains(&q))
    }
}

/// Split-pet row aggregate, keyed (owner, pet name) in the aggregator.
#[derive(Debug, Default, Clone)]
pub struct PetStats {
    /// Owner display name/handle (map key carries the composite key).
    pub owner_name: String,
    pub owner_handle: String,
    pub damage: f64,
    pub hits: u64,
    pub crits: u64,
    pub flanks: u64,
    pub first_t: f64,
    pub last_t: f64,
    /// Per-power breakdown for clickable pet detail.
    pub powers: HashMap<String, PowerStats>,
    pub max_hit: f64,
}

/// One counted-damage event, kept for encounter segmentation and the
/// per-encounter detail breakdown.
#[derive(Debug, Clone)]
struct DmgEvent {
    t: f64,
    applied: f64,
    base: f64,
    owner: String,
    owner_is_player: bool,
    target: String,
    target_id: String,
    power: String,
    pet: bool,
    crit: bool,
    flank: bool,
}

impl Encounter {
    pub fn duration(&self) -> f64 {
        self.end - self.start
    }
}

/// Per-encounter per-player aggregate (bounded: players x powers, not raw events).
#[derive(Debug, Default, Clone)]
pub struct EncPlayer {
    pub name: String, pub handle: String,
    pub damage: f64, pub hits: u64, pub crits: u64, pub flanks: u64,
    pub healing: f64, pub shielded: f64, pub incoming: f64, pub deaths: u64,
    pub powers: HashMap<String, PowerStats>,
    pub healing_powers: HashMap<String, AmountStats>,
    pub shielding_powers: HashMap<String, AmountStats>,
    pub taken_by_source: HashMap<(String, String), TakenStats>,
    pub taken_by_type: HashMap<String, TakenStats>,
}
impl EncPlayer {
    fn named(key: &str) -> Self {
        let (name, handle) = split_player_key(key);
        Self { name: name.to_string(), handle: handle.to_string(), ..Default::default() }
    }
}

#[derive(Debug, Default)]
pub struct Aggregator {
    pub parsed: u64,
    pub dropped: u64,
    /// Keyed by composite `player_key(name, handle)`.
    pub players: HashMap<String, PlayerStats>,
    /// Counted-damage events for encounters / per-encounter detail.
    damage_events: Vec<DmgEvent>,
    pub encounter_gap_s: f64,
    // --- detail (snapshot v2) ---
    pub first_t: f64,
    pub last_t: f64,
    has_span: bool,
    /// Record-type counts over all parsed events.
    pub types: HashMap<String, u64>,
    /// Flag counts over all parsed events.
    pub flags: HashMap<String, u64>,
    /// First <=20 dropped lines, truncated to 160 chars.
    pub dropped_samples: Vec<String>,
    /// (owner composite key, pet name) -> split-pet aggregate.
    pub pets: HashMap<(String, String), PetStats>,
    /// (t, owner composite key, amount) healing, per-encounter assignment.
    heal_events: Vec<(f64, String, f64)>,
    /// Closed encounters folded from raw events (24h bounded memory):
    /// aggregates only, raw damage/heal events dropped after compaction.
    pub archived_encounters: Vec<Encounter>,
    pub archived_enc_players: Vec<HashMap<String, EncPlayer>>,
    archived_until: f64,
    /// Counted-damage hits per target (creature) name, for diagnostics.
    /// Distinct names capped at 4096 so memory stays bounded.
    pub entity_counts: HashMap<String, u64>,
    /// (t, target_is_player, target_id contains "Boss") per `Kill`-flag
    /// event; drives encounter outcome. Pruned on compaction once the
    /// encounters they belong to are archived (outcome preserved there).
    kill_events: Vec<(f64, bool, bool)>,
    /// Dual-engine verifier shadow totals (Strikeglass legacy): keyed by
    /// owner display name, accumulated with independently written rules
    /// in `shadow_feed`; `verify()` compares against the aggregates.
    shadow_damage: HashMap<String, (f64, u64)>,
    shadow_healing: HashMap<String, f64>,
}

/// Push with AMOUNT_EVENT_CAP bound: oldest batch-drained + counted.
fn push_amount_event(v: &mut Vec<AmountEvent>, dropped: &mut u64, ev: AmountEvent) {
    if v.len() >= AMOUNT_EVENT_CAP {
        let drain = 4096.min(v.len());
        v.drain(..drain);
        *dropped += drain as u64;
    }
    v.push(ev);
}

impl Aggregator {
    pub fn new() -> Self {
        Self { encounter_gap_s: 5.0, ..Default::default() }
    }

    /// Resolve (creating if needed) the composite key for name+handle
    /// from a log ID. A name first seen without a handle is rekeyed
    /// (with its pets / pending events / archived rows migrated) when
    /// the handle arrives; a handle-less sighting joins the sole
    /// same-name player when unambiguous, else its own entry.
    fn resolve_key(&mut self, name: &str, t: f64, id: &str) -> String {
        let handle = handle_from_id(id);
        let exact = player_key(name, &handle);
        if self.players.contains_key(&exact) {
            return exact;
        }
        if !handle.is_empty() {
            let bare = player_key(name, "");
            if self.players.contains_key(&bare) {
                // Upgrade the handle-less entry in place + migrate refs.
                let mut p = self.players.remove(&bare).unwrap();
                p.handle = handle.clone();
                self.players.insert(exact.clone(), p);
                self.migrate_key(&bare, &exact);
                return exact;
            }
        } else {
            let same: Vec<String> = self.players.values()
                .filter(|p| p.name == name).map(|p| p.key()).collect();
            if same.len() == 1 {
                return same.into_iter().next().unwrap();
            }
        }
        self.players.insert(exact.clone(), PlayerStats {
            name: name.to_string(), handle, first_t: t, last_t: t,
            ..Default::default()
        });
        exact
    }
    fn migrate_key(&mut self, old: &str, new: &str) {
        for ev in &mut self.damage_events {
            if ev.owner == old { ev.owner = new.to_string(); }
        }
        for (_, owner, _) in &mut self.heal_events {
            if owner == old { *owner = new.to_string(); }
        }
        let pet_keys: Vec<(String, String)> = self.pets.keys()
            .filter(|(o, _)| o == old).cloned().collect();
        for k in pet_keys {
            if let Some(mut v) = self.pets.remove(&k) {
                let (n, h) = split_player_key(new);
                v.owner_name = n.to_string();
                v.owner_handle = h.to_string();
                self.pets.insert((new.to_string(), k.1), v);
            }
        }
        for m in &mut self.archived_enc_players {
            if let Some(mut v) = m.remove(old) {
                let (n, h) = split_player_key(new);
                v.name = n.to_string();
                v.handle = h.to_string();
                m.insert(new.to_string(), v);
            }
        }
    }
    fn player(&mut self, name: &str, t: f64, id: &str) -> &mut PlayerStats {
        let key = self.resolve_key(name, t, id);
        let p = self.players.get_mut(&key).unwrap();
        if t < p.first_t { p.first_t = t; }
        if t > p.last_t { p.last_t = t; }
        p
    }
    /// First player with this character name (any handle), for callers
    /// that only know the display name.
    pub fn player_by_name(&self, name: &str) -> Option<&PlayerStats> {
        self.players.values().find(|p| p.name == name)
    }

    pub fn feed_line(&mut self, line: &str) {
        match parse_line(line) {
            Some(e) => {
                self.parsed += 1;
                self.feed(&e);
            }
            None => {
                self.dropped += 1;
                if self.dropped_samples.len() < 20 {
                    self.dropped_samples.push(line.chars().take(160).collect());
                }
            }
        }
    }

    pub fn feed(&mut self, e: &Event) {
        if !self.has_span {
            self.first_t = e.t;
            self.last_t = e.t;
            self.has_span = true;
        } else {
            if e.t < self.first_t { self.first_t = e.t; }
            if e.t > self.last_t { self.last_t = e.t; }
        }
        *self.types.entry(e.kind.clone()).or_default() += 1;
        for f in &e.flags {
            *self.flags.entry(f.clone()).or_default() += 1;
        }
        if e.has_flag("Kill") {
            self.kill_events.push((e.t, e.target_is_player(), e.target_id.contains("Boss")));
        }
        // Deaths: Kill flag on a player target (any record type).
        if e.has_flag("Kill") && e.target_is_player() && !e.target.is_empty() {
            let killer = if !e.owner.is_empty() {
                e.owner.clone()
            } else if !e.source.is_empty() {
                e.source.clone()
            } else {
                e.power.clone()
            };
            let p = self.player(&e.target, e.t, &e.target_id);
            p.deaths += 1;
            p.death_log.push((e.t, killer));
            if e.owner_is_player() && !e.owner.is_empty() {
                self.player(&e.owner, e.t, &e.owner_id).kills += 1;
            }
        }
        self.shadow_feed(e);
        if is_cast_marker(e) {
            // Explicit cast: open a cast-flagged activation group that
            // the following damage hits fold into (rotation timing is
            // recorded). A marker landing just after its first hit
            // upgrades that inferred group instead of duplicating it.
            let category = powerdb::category(&e.power, false);
            let p = self.player(&e.owner, e.t, &e.owner_id);
            p.cast_markers += 1;
            let key = (e.power.clone(), category);
            let upgrade = p.open_activation.get(&key).copied().filter(|&i| {
                !p.activations[i].cast && e.t >= p.activations[i].t
                    && e.t - p.activations[i].t <= 0.3
            });
            match upgrade {
                Some(i) => {
                    p.activations[i].cast = true;
                    p.activations[i].resource = -e.applied;
                    p.activations[i].t = e.t;
                }
                None => {
                    if p.activations.len() >= ACTIVATION_CAP {
                        let drain = 4096.min(p.activations.len());
                        p.activations.drain(..drain);
                        p.activations_dropped += drain as u64;
                        p.open_activation.clear();
                    }
                    p.open_activation.insert(key, p.activations.len());
                    p.activations.push(Activation {
                        t: e.t, power: e.power.clone(), category,
                        damage: 0.0, base: 0.0, crit: false, flank: false,
                        deflected: false, hits: 0, dot: false,
                        target: e.target.clone(), cast: true,
                        resource: -e.applied,
                    });
                }
            }
        }
        match e.kind.as_str() {
            "Shield" => {
                if e.target_is_player() && !e.target.is_empty() {
                    let amount = e.applied.abs();
                    let p = self.player(&e.target, e.t, &e.target_id);
                    p.shielded += amount;
                    p.shielding_powers.entry(e.power.clone()).or_default().add(amount);
                    push_amount_event(&mut p.shield_events, &mut p.amount_events_dropped,
                        AmountEvent { t: e.t, power: e.power.clone(), amount });
                }
            }
            "HitPoints" => {
                if e.applied < 0.0 && e.owner_is_player() && !e.owner.is_empty() {
                    let amount = -e.applied;
                    let key = self.resolve_key(&e.owner, e.t, &e.owner_id);
                    self.heal_events.push((e.t, key.clone(), amount));
                    let p = self.player(&e.owner, e.t, &e.owner_id);
                    p.healing += amount;
                    p.healing_powers.entry(e.power.clone()).or_default().add(amount);
                    push_amount_event(&mut p.heal_events, &mut p.amount_events_dropped,
                        AmountEvent { t: e.t, power: e.power.clone(), amount });
                }
            }
            _ if is_counted_damage(e) => {
                if !e.target.is_empty()
                    && (self.entity_counts.len() < 4096 || self.entity_counts.contains_key(&e.target))
                {
                    *self.entity_counts.entry(e.target.clone()).or_default() += 1;
                }
                let pet = is_pet_source(e);
                let crit = e.has_flag("Critical");
                let flank = e.has_flag("Flank");
                let owner_key = if e.owner_is_player() && !e.owner.is_empty() {
                    self.resolve_key(&e.owner, e.t, &e.owner_id)
                } else {
                    e.owner.clone()
                };
                self.damage_events.push(DmgEvent {
                    t: e.t,
                    applied: e.applied,
                    base: e.base,
                    owner: owner_key.clone(),
                    owner_is_player: e.owner_is_player(),
                    target: e.target.clone(),
                    target_id: e.target_id.clone(),
                    power: e.power.clone(),
                    pet,
                    crit,
                    flank,
                });
                if self.damage_events.len() > 120_000 { self.compact_closed_encounters(); }
                if e.owner_is_player() && !e.owner.is_empty() {
                    if pet {
                        let (on, oh) = split_player_key(&owner_key);
                        let pet_stats = self
                            .pets
                            .entry((owner_key.clone(), e.source.clone()))
                            .or_insert_with(|| PetStats {
                                owner_name: on.to_string(), owner_handle: oh.to_string(),
                                first_t: e.t, last_t: e.t, ..Default::default() });
                        pet_stats.damage += e.applied;
                        pet_stats.hits += 1;
                        if crit { pet_stats.crits += 1; }
                        if flank { pet_stats.flanks += 1; }
                        if e.applied > pet_stats.max_hit { pet_stats.max_hit = e.applied; }
                        pet_stats.powers.entry(e.power.clone()).or_default()
                            .add(e.applied, e.base, crit, flank, true);
                        if e.t < pet_stats.first_t { pet_stats.first_t = e.t; }
                        if e.t > pet_stats.last_t { pet_stats.last_t = e.t; }
                    }
                    let bucket = (((e.t - self.first_t) / 5.0).floor().max(0.0)) as usize;
                    let category = powerdb::category(&e.power, pet);
                    let p = self.player(&e.owner, e.t, &e.owner_id);
                    p.damage += e.applied;
                    p.hits += 1;
                    if crit {
                        p.crits += 1;
                    }
                    if flank {
                        p.flanks += 1;
                    }
                    if e.applied > p.max_hit {
                        p.max_hit = e.applied;
                        p.max_hit_power = e.power.clone();
                    }
                    if e.base > 0.0 {
                        p.mult_sum += e.applied / e.base;
                        p.mult_n += 1;
                    }
                    *p.powers.entry(e.power.clone()).or_default() += e.applied;
                    p.power_stats
                        .entry(e.power.clone())
                        .or_default()
                        .add(e.applied, e.base, crit, flank, pet);
                    if bucket >= p.timeline.len() {
                        p.timeline.resize(bucket + 1, 0.0);
                    }
                    p.timeline[bucket] += e.applied;
                    let deflected = e.has_flag("Dodge") || e.has_flag("Deflected");
                    p.raw_hits.push(RawHit {
                        t: e.t,
                        power: e.power.clone(),
                        target: e.target.clone(),
                        applied: e.applied,
                        base: e.base,
                        crit,
                        flank,
                        deflected,
                    });
                    if p.raw_hits.len() > RAW_HIT_CAP {
                        // Batch-drain oldest (amortized), count overflow.
                        let drain = (p.raw_hits.len() - RAW_HIT_CAP + 4096)
                            .min(p.raw_hits.len());
                        p.raw_hits.drain(..drain);
                        p.raw_hits_dropped += drain as u64;
                    }
                    // Activations: every category (Proc/Unknown included
                    // for rotation proc chips), same power+category
                    // grouped within 1.0s of the group's first hit,
                    // capped at ACTIVATION_CAP groups per player
                    // (oldest batch-drained, overflow counted).
                    {
                        let dot = e.has_flag("DoT");
                        let key = (e.power.clone(), category);
                        let open = p.open_activation.get(&key).copied().filter(|&i| {
                            e.t >= p.activations[i].t && e.t - p.activations[i].t <= 1.0
                        });
                        match open {
                            Some(i) => {
                                let a = &mut p.activations[i];
                                a.damage += e.applied;
                                a.base += e.base;
                                a.crit |= crit;
                                a.flank |= flank;
                                a.deflected |= deflected;
                                a.hits += 1;
                                a.dot |= dot;
                            }
                            None => {
                                if p.activations.len() >= ACTIVATION_CAP {
                                    let drain = 4096.min(p.activations.len());
                                    p.activations.drain(..drain);
                                    p.activations_dropped += drain as u64;
                                    p.open_activation.clear();
                                }
                                p.open_activation.insert(key, p.activations.len());
                                p.activations.push(Activation {
                                    t: e.t,
                                    power: e.power.clone(),
                                    category,
                                    damage: e.applied,
                                    base: e.base,
                                    crit,
                                    flank,
                                    deflected,
                                    hits: 1,
                                    dot,
                                    target: e.target.clone(),
                                    cast: false,
                                    resource: 0.0,
                                });
                            }
                        }
                    }
                }
                if e.target_is_player() && !e.target.is_empty() {
                    let source_label = if !e.owner.is_empty() {
                        e.owner.clone()
                    } else if !e.source.is_empty() {
                        e.source.clone()
                    } else {
                        "Environment".to_string()
                    };
                    let bucket = (((e.t - self.first_t) / 5.0).floor().max(0.0)) as usize;
                    let p = self.player(&e.target, e.t, &e.target_id);
                    p.incoming += e.applied;
                    if bucket >= p.incoming_timeline.len() {
                        p.incoming_timeline.resize(bucket + 1, 0.0);
                    }
                    p.incoming_timeline[bucket] += e.applied;
                    p.taken_by_source
                        .entry((source_label.clone(), e.power.clone()))
                        .or_default()
                        .add(e.applied);
                    p.taken_by_type.entry(e.kind.clone()).or_default().add(e.applied);
                    if p.taken_events.len() >= AMOUNT_EVENT_CAP {
                        let drain = 4096.min(p.taken_events.len());
                        p.taken_events.drain(..drain);
                        p.amount_events_dropped += drain as u64;
                    }
                    p.taken_events.push(TakenEvent {
                        t: e.t, source: source_label, power: e.power.clone(),
                        kind: e.kind.clone(), amount: e.applied });
                }
            }
            _ => {}
        }
    }

    /// Shadow engine (dual verifier, Strikeglass legacy): deliberately
    /// re-derives counted damage/healing with separately written rules
    /// so an aggregator bug shows up as a mismatch in `verify()`
    /// instead of silently publishing wrong totals. Keyed by display
    /// name (identity resolution is the main engine's job).
    fn shadow_feed(&mut self, e: &Event) {
        if e.kind == "HitPoints" && e.applied < 0.0 && e.owner_is_player()
            && !e.owner.is_empty() {
            *self.shadow_healing.entry(e.owner.clone()).or_default() += -e.applied;
            return;
        }
        let counted = e.applied > 0.0
            && !e.has_flag("ShowPowerDisplayName") && !e.has_flag("Immune")
            && e.power != "falling" && !e.power_id.starts_with("Autodesc.")
            && DAMAGE_TYPES.contains(&e.kind.as_str())
            && e.power != "Retaliate"
            && !((e.target.is_empty() || e.target_id == "*")
                && (e.power == "Infection" || e.power == "Modifiers"));
        if counted && e.owner_is_player() && !e.owner.is_empty() {
            let v = self.shadow_damage.entry(e.owner.clone()).or_default();
            v.0 += e.applied;
            v.1 += 1;
        }
    }

    /// Production dual-engine verification: shadow totals vs aggregates
    /// plus internal consistency (power rows sum to player damage).
    /// Cheap (players x powers); safe on every snapshot.
    pub fn verify(&self) -> Verification {
        let mut mismatches = Vec::new();
        let mut checks = 0u64;
        let tol = |a: f64, b: f64| (a - b).abs() <= (a.abs().max(b.abs()) * 1e-9).max(1.0);
        // Per-name aggregate damage/hits/healing (same-name accounts sum).
        let mut by_name: HashMap<&str, (f64, u64, f64)> = HashMap::new();
        for p in self.players.values() {
            let v = by_name.entry(p.name.as_str()).or_default();
            v.0 += p.damage; v.1 += p.hits; v.2 += p.healing;
            checks += 1;
            let powers_sum: f64 = p.power_stats.values().map(|s| s.damage).sum();
            if !tol(powers_sum, p.damage) {
                mismatches.push(format!("{}: power rows {:.0} != damage {:.0}",
                    p.name, powers_sum, p.damage));
            }
        }
        for (name, (dmg, hits)) in &self.shadow_damage {
            checks += 1;
            let (ad, ah, _) = by_name.get(name.as_str()).copied().unwrap_or_default();
            if !tol(*dmg, ad) || *hits != ah {
                mismatches.push(format!("{name}: shadow damage {dmg:.0}/{hits} hits != aggregate {ad:.0}/{ah} hits"));
            }
        }
        for (name, heal) in &self.shadow_healing {
            checks += 1;
            let ah = by_name.get(name.as_str()).map(|v| v.2).unwrap_or(0.0);
            if !tol(*heal, ah) {
                mismatches.push(format!("{name}: shadow healing {heal:.0} != aggregate {ah:.0}"));
            }
        }
        Verification { ok: mismatches.is_empty(), checks, mismatches }
    }

    /// Fold all but the last (possibly still-active) encounter segment into
    /// per-encounter aggregates and drop raw events. Keeps 24h live RAM
    /// bounded by encounters x players x powers instead of every hit.
    fn compact_closed_encounters(&mut self) {
        let encs = self.current_encounters();
        if encs.len() < 2 { return; }
        let keep_from = encs.last().unwrap().start;
        let closed: Vec<Encounter> = encs[..encs.len()-1].to_vec();
        let mut enc_players: Vec<HashMap<String, EncPlayer>> = (0..closed.len()).map(|_| HashMap::new()).collect();
        for ev in &self.damage_events {
            if ev.t >= keep_from || !ev.owner_is_player || ev.owner.is_empty() { continue; }
            if let Some(i) = encounter_at(&closed, ev.t) {
                let ep = enc_players[i].entry(ev.owner.clone())
                    .or_insert_with(|| EncPlayer::named(&ev.owner));
                ep.damage += ev.applied; ep.hits += 1;
                if ev.crit { ep.crits += 1; }
                if ev.flank { ep.flanks += 1; }
                ep.powers.entry(ev.power.clone()).or_default().add(ev.applied, ev.base, ev.crit, ev.flank, ev.pet);
            }
        }
        for (t, owner, amount) in &self.heal_events {
            if *t < keep_from {
                if let Some(i) = encounter_at(&closed, *t) {
                    enc_players[i].entry(owner.clone())
                        .or_insert_with(|| EncPlayer::named(owner)).healing += amount;
                }
            }
        }
        // Fold timestamped heal/shield/taken breakdowns of closed
        // encounters into the archived aggregates (exact focus rescope
        // even after the per-player event caps drain).
        for p in self.players.values() {
            let key = p.key();
            for ev in &p.heal_events {
                if ev.t < keep_from {
                    if let Some(i) = encounter_at(&closed, ev.t) {
                        enc_players[i].entry(key.clone())
                            .or_insert_with(|| EncPlayer::named(&key))
                            .healing_powers.entry(ev.power.clone()).or_default().add(ev.amount);
                    }
                }
            }
            for ev in &p.shield_events {
                if ev.t < keep_from {
                    if let Some(i) = encounter_at(&closed, ev.t) {
                        let ep = enc_players[i].entry(key.clone())
                            .or_insert_with(|| EncPlayer::named(&key));
                        ep.shielded += ev.amount;
                        ep.shielding_powers.entry(ev.power.clone()).or_default().add(ev.amount);
                    }
                }
            }
            for ev in &p.taken_events {
                if ev.t < keep_from {
                    if let Some(i) = encounter_at(&closed, ev.t) {
                        let ep = enc_players[i].entry(key.clone())
                            .or_insert_with(|| EncPlayer::named(&key));
                        ep.incoming += ev.amount;
                        ep.taken_by_source.entry((ev.source.clone(), ev.power.clone()))
                            .or_default().add(ev.amount);
                        ep.taken_by_type.entry(ev.kind.clone()).or_default().add(ev.amount);
                    }
                }
            }
        }
        // deaths in closed encounters
        let death_rows: Vec<(String, f64)> = self.players.values()
            .flat_map(|p| p.death_log.iter().map(move |(t, _)| (p.key(), *t))).collect();
        for (key, t) in death_rows {
            if t < keep_from {
                if let Some(i) = encounter_at(&closed, t) {
                    enc_players[i].entry(key.clone())
                        .or_insert_with(|| EncPlayer::named(&key)).deaths += 1;
                }
            }
        }
        self.archived_encounters.extend(closed);
        self.archived_enc_players.extend(enc_players);
        self.archived_until = keep_from;
        self.damage_events.retain(|ev| ev.t >= keep_from);
        self.heal_events.retain(|(t, _, _)| *t >= keep_from);
        // Archived encounters already carry their outcome/deaths.
        self.kill_events.retain(|(t, _, _)| *t >= keep_from);
    }

    /// Encounters: counted-damage activity split on idle gap (default 5s,
    /// NW Hub rule). Target-dummy-only segments excluded. Boss = any
    /// target ID containing "Boss"; else Medium >= 5M damage, else Trash.
    /// Outcome from `Kill`-flag events in `[start, end + 5]` (the tail
    /// catches a killing blow / wipe deaths just after the last counted
    /// damage hit; the >5s idle gap means windows never overlap the
    /// next segment).
    fn outcome_for(&self, start: f64, end: f64, class: &EncounterClass)
        -> (EncounterOutcome, u64, bool)
    {
        let mut player_deaths = 0u64;
        let mut boss_killed = false;
        for &(t, target_is_player, target_is_boss) in &self.kill_events {
            if t >= start && t <= end + 5.0 {
                if target_is_player { player_deaths += 1; }
                if target_is_boss { boss_killed = true; }
            }
        }
        let wipe_at = if *class == EncounterClass::Boss { 2 } else { 3 };
        let outcome = if boss_killed {
            EncounterOutcome::KillDetected
        } else if player_deaths >= wipe_at {
            EncounterOutcome::WipeDetected
        } else {
            EncounterOutcome::Unknown
        };
        (outcome, player_deaths, boss_killed)
    }

    pub fn encounters(&self) -> Vec<Encounter> {
        let mut out = self.archived_encounters.clone();
        out.extend(self.current_encounters());
        out
    }
    fn current_encounters(&self) -> Vec<Encounter> {
        // (start, end, damage, target damage, has boss, dummy-only, enemy types)
        let mut segs: Vec<(f64, f64, f64, HashMap<String, f64>, bool, bool, HashSet<String>, HashMap<(String, String), EncounterTarget>)> =
            Vec::new();
        for ev in &self.damage_events {
            let need_new = match segs.last() {
                None => true,
                Some(s) => ev.t - s.1 > self.encounter_gap_s,
            };
            if need_new {
                segs.push((ev.t, ev.t, 0.0, HashMap::new(), false, true, HashSet::new(), HashMap::new()));
            }
            let s = segs.last_mut().unwrap();
            // Out-of-order rows must not move the segment end backwards
            // (messy-log corpus lesson from Strikeglass/Live Parser).
            if ev.t < s.0 { s.0 = ev.t; }
            if ev.t > s.1 { s.1 = ev.t; }
            s.2 += ev.applied;
            if !ev.target.is_empty() {
                *s.3.entry(ev.target.clone()).or_default() += ev.applied;
                // Enemy type: creature target that is not a companion.
                if ev.target_id.starts_with("C[") && !ev.target_id.contains(" Pet_") {
                    s.6.insert(ev.target.clone());
                    let internal = internal_type(&ev.target_id);
                    let boss = ev.target_id.contains("Boss");
                    let t = s.7.entry((ev.target.clone(), internal.clone()))
                        .or_insert_with(|| EncounterTarget {
                            name: ev.target.clone(), internal, boss, ..Default::default() });
                    t.damage += ev.applied; t.hits += 1; t.boss |= boss;
                }
            }
            if ev.target_id.contains("Boss") {
                s.4 = true;
            }
            if !ev.target_id.contains("Targetdummy") && ev.target != "Target Dummy" {
                s.5 = false;
            }
        }
        segs.into_iter()
            .filter(|s| !s.5)
            .map(|s| {
                let top = s
                    .3
                    .iter()
                    .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
                    .map(|(k, _)| k.clone())
                    .unwrap_or_default();
                let extra = if s.6.contains(&top) {
                    s.6.len() - 1
                } else {
                    s.6.len()
                };
                let class = if s.4 {
                    EncounterClass::Boss
                } else if s.2 >= 5_000_000.0 {
                    EncounterClass::Medium
                } else {
                    EncounterClass::Trash
                };
                let (outcome, player_deaths, boss_killed) =
                    self.outcome_for(s.0, s.1, &class);
                let mut targets: Vec<EncounterTarget> = s.7.into_values().collect();
                targets.sort_by(|a, b| b.boss.cmp(&a.boss)
                    .then(b.damage.partial_cmp(&a.damage).unwrap_or(std::cmp::Ordering::Equal)));
                Encounter {
                    start: s.0, end: s.1, damage: s.2, top_target: top, extra, class,
                    outcome, player_deaths, boss_killed, targets,
                }
            })
            .collect()
    }

    pub fn sorted_players(&self) -> Vec<&PlayerStats> {
        let mut v: Vec<_> = self.players.values().filter(|p| p.damage > 0.0 || p.healing > 0.0).collect();
        v.sort_by(|a, b| b.damage.partial_cmp(&a.damage).unwrap());
        v
    }
}

/// APPROXIMATE debuff engine settings. Debuffs are NOT recorded in the
/// combat log; every window/glow derived here is a multiplier heuristic
/// and must be labelled approximate wherever shown.
///
/// Baseline = a low percentile (default p10) of per-cast multipliers
/// (damage/base) inside the chosen scope, NOT the weighted mean: a mean
/// baseline is dragged up by the very debuff windows it should detect
/// (and by crit/CA mix), shrinking windows. p10 approximates the
/// un-debuffed multiplier floor for that scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebuffScope { Player, Party, Target, Power }
impl DebuffScope {
    pub fn label(self) -> &'static str {
        match self { Self::Player => "Player", Self::Party => "Party",
                     Self::Target => "Target", Self::Power => "Power" }
    }
    pub const ALL: [DebuffScope; 4] =
        [Self::Player, Self::Party, Self::Target, Self::Power];
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DebuffSettings {
    /// Baseline percentile of cast multipliers (default 10 = p10).
    pub baseline_percentile: f64,
    pub scope: DebuffScope,
    /// Cast/bucket multiplier >= baseline * this glows / is a window.
    pub glow_threshold: f64,
    /// Window bucket width in seconds (adjacent hot buckets merge).
    pub window_s: f64,
    /// Timing analysis reach: nearest window within +/- this many sec.
    pub timing_window_s: f64,
}
impl Default for DebuffSettings {
    fn default() -> Self { Self { baseline_percentile: 10.0,
        scope: DebuffScope::Party, glow_threshold: 1.25,
        window_s: 5.0, timing_window_s: 15.0 } }
}
impl DebuffSettings {
    pub fn clamped(self) -> Self { Self {
        baseline_percentile: self.baseline_percentile.clamp(0.0, 90.0),
        scope: self.scope,
        glow_threshold: self.glow_threshold.clamp(1.0, 4.0),
        window_s: self.window_s.clamp(1.0, 30.0),
        timing_window_s: self.timing_window_s.clamp(1.0, 60.0) } }
}

/// Linear-interpolated percentile (0..=100) of a copy-sorted sample.
pub fn percentile(values: &[f64], pct: f64) -> Option<f64> {
    let mut v: Vec<f64> = values.iter().cloned().filter(|x| x.is_finite()).collect();
    if v.is_empty() { return None; }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let rank = pct.clamp(0.0, 100.0) / 100.0 * (v.len() - 1) as f64;
    let (lo, hi) = (rank.floor() as usize, rank.ceil() as usize);
    Some(v[lo] + (v[hi] - v[lo]) * (rank - lo as f64))
}
/// p-baseline multiplier of casts with base > 0 (None if none).
pub fn baseline_mult(acts: &[Activation], pct: f64) -> Option<f64> {
    let mults: Vec<f64> = acts.iter().filter(|a| a.base > 0.0)
        .map(|a| a.damage / a.base).collect();
    percentile(&mults, pct).filter(|b| *b > 0.0)
}
fn scope_key<'a>(player: &'a str, a: &'a Activation, scope: DebuffScope) -> &'a str {
    match scope { DebuffScope::Player => player, DebuffScope::Party => "",
                  DebuffScope::Target => a.target.as_str(),
                  DebuffScope::Power => a.power.as_str() }
}
/// Group (player, activation) pairs by the settings' scope.
fn scoped_groups<'a>(acts: &[(&'a str, &'a Activation)], scope: DebuffScope)
    -> HashMap<&'a str, Vec<&'a Activation>> {
    let mut g: HashMap<&str, Vec<&Activation>> = HashMap::new();
    for (player, a) in acts { g.entry(scope_key(player, a, scope)).or_default().push(a); }
    g
}
/// Approx debuff windows under `settings`: per scope group, buckets of
/// `window_s` whose weighted multiplier >= baseline(p) * glow_threshold
/// are hot; adjacent hot buckets merge. Groups with <3 base>0 casts are
/// skipped (a p10 of 1-2 casts is noise, not a baseline).
pub fn debuff_windows_scoped(acts: &[(&str, &Activation)],
                             settings: DebuffSettings) -> Vec<(f64, f64)> {
    let st = settings.clamped();
    let mut hot: Vec<i64> = Vec::new();
    for group in scoped_groups(acts, st.scope).into_values() {
        let owned: Vec<Activation> = group.iter().map(|a| (*a).clone()).collect();
        if owned.iter().filter(|a| a.base > 0.0).count() < 3 { continue; }
        let Some(base) = baseline_mult(&owned, st.baseline_percentile) else { continue };
        let threshold = base * st.glow_threshold;
        let mut buckets: HashMap<i64, (f64, f64)> = HashMap::new();
        for a in &owned {
            if a.base <= 0.0 { continue; }
            let b = buckets.entry((a.t / st.window_s).floor() as i64).or_default();
            b.0 += a.damage; b.1 += a.base;
        }
        for (idx, (dmg, b)) in buckets {
            if b > 0.0 && dmg / b >= threshold { hot.push(idx); }
        }
    }
    hot.sort_unstable(); hot.dedup();
    let mut out: Vec<(f64, f64)> = Vec::new();
    for idx in hot {
        let start = idx as f64 * st.window_s;
        match out.last_mut() {
            Some((_, end)) if (start - *end).abs() < 1e-9 => *end = start + st.window_s,
            _ => out.push((start, start + st.window_s)),
        }
    }
    out
}
/// Per-cast glow flags aligned with `acts`: cast multiplier >= its scope
/// group's baseline(p) * glow_threshold. Same approx labelling applies.
pub fn debuff_glow_scoped(acts: &[(&str, &Activation)],
                          settings: DebuffSettings) -> Vec<bool> {
    let st = settings.clamped();
    let mut thresholds: HashMap<&str, f64> = HashMap::new();
    for (key, group) in scoped_groups(acts, st.scope) {
        let owned: Vec<Activation> = group.iter().map(|a| (*a).clone()).collect();
        if owned.iter().filter(|a| a.base > 0.0).count() >= 3 {
            if let Some(base) = baseline_mult(&owned, st.baseline_percentile) {
                thresholds.insert(key, base * st.glow_threshold);
            }
        }
    }
    acts.iter().map(|(player, a)| {
        a.base > 0.0 && thresholds.get(scope_key(player, a, st.scope))
            .map(|t| a.damage / a.base >= *t).unwrap_or(false)
    }).collect()
}
/// Back-compat party-scope windows with default settings (p10 baseline).
pub fn debuff_windows_approx(acts: &[Activation]) -> Vec<(f64, f64)> {
    let refs: Vec<(&str, &Activation)> = acts.iter().map(|a| ("", a)).collect();
    debuff_windows_scoped(&refs, DebuffSettings::default())
}

/// One power's cooldown-efficiency row. Cooldowns are NOT in the log:
/// `est_cooldown_s` is the p10 cast interval (the cadence the player
/// demonstrably sustains when pressing on time), efficiency =
/// est_cooldown / avg_interval capped at 1. Label estimated in UI.
#[derive(Debug, Clone, PartialEq)]
pub struct CooldownRow {
    pub power: String, pub category: &'static str, pub casts: usize,
    pub est_cooldown_s: f64, pub avg_interval_s: f64,
    pub efficiency: f64, pub idle_s: f64, pub missed_casts: f64,
    pub damage: f64,
}
pub fn cooldown_rows(acts: &[Activation]) -> Vec<CooldownRow> {
    let mut by: HashMap<&str, Vec<&Activation>> = HashMap::new();
    for a in acts {
        if matches!(a.category, "Encounter" | "Daily" | "Artifact" | "Mount" | "Belt") {
            by.entry(a.power.as_str()).or_default().push(a);
        }
    }
    let mut rows: Vec<CooldownRow> = by.into_iter().filter_map(|(power, mut v)| {
        if v.len() < 3 { return None; }
        v.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal));
        let intervals: Vec<f64> = v.windows(2).map(|w| w[1].t - w[0].t)
            .filter(|i| *i > 0.5).collect();
        if intervals.len() < 2 { return None; }
        let est = percentile(&intervals, 10.0)?;
        if est <= 0.0 { return None; }
        let span = v[v.len() - 1].t - v[0].t;
        let avg = span / (v.len() - 1) as f64;
        Some(CooldownRow { power: power.to_string(), category: v[0].category,
            casts: v.len(), est_cooldown_s: est, avg_interval_s: avg,
            efficiency: (est / avg).min(1.0), idle_s: (avg - est).max(0.0),
            missed_casts: (span / est - (v.len() - 1) as f64).max(0.0),
            damage: v.iter().map(|a| a.damage).sum() })
    }).collect();
    rows.sort_by(|a, b| a.efficiency.partial_cmp(&b.efficiency)
        .unwrap_or(std::cmp::Ordering::Equal));
    rows
}

/// Combine encounters into one virtual encounter (Ctrl+click): span =
/// min start..max end (idle between pulls included, labelled), damage
/// and mob targets summed/merged, boss if any part is boss.
pub fn combine_encounters(encs: &[Encounter]) -> Option<Encounter> {
    let first = encs.first()?;
    let mut targets: HashMap<String, EncounterTarget> = HashMap::new();
    for e in encs { for t in &e.targets {
        let key = if t.internal.is_empty() { t.name.clone() } else { t.internal.clone() };
        let m = targets.entry(key).or_insert_with(|| EncounterTarget {
            name: t.name.clone(), internal: t.internal.clone(), ..Default::default() });
        m.damage += t.damage; m.hits += t.hits; m.boss |= t.boss;
    } }
    let mut targets: Vec<EncounterTarget> = targets.into_values().collect();
    targets.sort_by(|a, b| b.boss.cmp(&a.boss)
        .then(b.damage.partial_cmp(&a.damage).unwrap_or(std::cmp::Ordering::Equal)));
    let top = targets.iter().max_by(|a, b|
        a.damage.partial_cmp(&b.damage).unwrap_or(std::cmp::Ordering::Equal))
        .map(|t| t.name.clone()).unwrap_or_else(|| first.top_target.clone());
    let extra = targets.len().saturating_sub(1);
    Some(Encounter {
        start: encs.iter().map(|e| e.start).fold(f64::INFINITY, f64::min),
        end: encs.iter().map(|e| e.end).fold(f64::NEG_INFINITY, f64::max),
        damage: encs.iter().map(|e| e.damage).sum(),
        top_target: top, extra,
        class: if encs.iter().any(|e| e.class == EncounterClass::Boss) {
            EncounterClass::Boss
        } else if encs.iter().any(|e| e.class == EncounterClass::Medium) {
            EncounterClass::Medium
        } else { EncounterClass::Trash },
        outcome: if encs.iter().any(|e| e.outcome == EncounterOutcome::KillDetected) {
            EncounterOutcome::KillDetected
        } else if encs.iter().any(|e| e.outcome == EncounterOutcome::WipeDetected) {
            EncounterOutcome::WipeDetected
        } else { EncounterOutcome::Unknown },
        player_deaths: encs.iter().map(|e| e.player_deaths).sum(),
        boss_killed: encs.iter().any(|e| e.boss_killed),
        targets,
    })
}
/// Split one encounter at `at` (Shift+click): `damage_before` is the
/// exact party damage before `at` from timestamped hits; mob targets
/// split proportionally (labelled approx in UI). None outside span.
pub fn split_encounter(e: &Encounter, at: f64, damage_before: f64)
    -> Option<(Encounter, Encounter)> {
    if at <= e.start || at >= e.end { return None; }
    let before = damage_before.clamp(0.0, e.damage);
    let frac = if e.damage > 0.0 { before / e.damage } else { 0.5 };
    let part = |start: f64, end: f64, damage: f64, f: f64| Encounter {
        start, end, damage, top_target: e.top_target.clone(), extra: e.extra,
        class: e.class.clone(), outcome: e.outcome.clone(),
        player_deaths: e.player_deaths, boss_killed: e.boss_killed,
        targets: e.targets.iter().map(|t| EncounterTarget {
            damage: t.damage * f, hits: (t.hits as f64 * f).round() as u64,
            ..t.clone() }).collect(),
    };
    Some((part(e.start, at, before, frac),
          part(at, e.end, e.damage - before, 1.0 - frac)))
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn owner_first_pet_second() {
        let e = parse_line("26:11:22:10:37:11.6::Gal,P[1 Gal@x],Flapjack,C[2 Pet_Flapjack],Herleifr,C[3 Boss],Lashing Blade,Pn.abc,Physical,Critical|Flank,1234.5,2000").unwrap();
        assert_eq!(e.owner, "Gal");
        assert_eq!(e.source, "Flapjack");
        assert_eq!(e.target, "Herleifr");
        assert!(e.has_flag("Critical"));
    }

    #[test]
    fn commas_in_names_and_quoted_power() {
        let e = parse_line("26:11:22:10:37:11.6::PlayerA,P[1 PlayerA@x],,*,Valkariel, the Corrupted,C[3 Boss],\"Mark of the Giant Slayer, Rank 2\",Pn.abc,Physical,,1.33681e+06,2e6").unwrap();
        assert_eq!(e.target, "Valkariel, the Corrupted");
        assert_eq!(e.power, "Mark of the Giant Slayer, Rank 2");
        assert!((e.applied - 1_336_810.0).abs() < 1.0);
    }

    #[test]
    fn multiline_half_dropped() {
        assert!(parse_line("26:11:22:10:37:11.6::Gal,P[1 Gal@x],,*,Gal,P[1 Gal@x],\"Heartfelt Barrier").is_none());
        assert!(parse_line("\",Pn.abc,Shield,ShowPowerDisplayName,0,0").is_none());
    }

    #[test]
    fn falling_and_procs_excluded_paac_included() {
        let fall = parse_line("26:11:22:10:39:12.6::,,,,Etrien,C[1736 Pet_Etrien],falling,Autodesc.Combatevent.Falling,Physical,,83881.1,0").unwrap();
        assert!(!is_counted_damage(&fall));
        let inf = parse_line("26:11:22:10:37:42.9::Gal,P[1 Gal@x],,*,,*,Infection,Pn.E2zmhr,Physical,,2082.55,0").unwrap();
        assert!(!is_counted_damage(&inf));
        let paac = parse_line("26:11:22:10:37:42.9::Thibbledorf Pwent,P[1 T@x],,*,,*,Power at Any Cost,Pn.xyz,Physical,,2082.55,0").unwrap();
        assert!(is_counted_damage(&paac));
    }
    #[test]
    fn timestamp_rollover_indexed_and_immune() {
        // Learned from Strikeglass parser-regression: full-date
        // timestamps stay monotonic across midnight/month/year.
        let line = |ts: &str| format!("{ts}::Gal,P[1 Gal@x],,*,,*,Rapid Strike,Pn.abc,Physical,,100,100");
        let a = parse_line(&line("26:04:30:23:59:59.0")).unwrap().t;
        let b = parse_line(&line("26:05:01:00:00:01.0")).unwrap().t;
        assert_eq!(b - a, 2.0);
        let c = parse_line(&line("26:12:31:23:59:59.0")).unwrap().t;
        let d = parse_line(&line("27:01:01:00:00:01.0")).unwrap().t;
        assert_eq!(d - c, 2.0);
        // Indexed CSV re-import prefix.
        let idx = parse_line(&format!("42,{}", line("26:04:15:00:00:02.0"))).unwrap();
        assert_eq!(idx.owner, "Gal");
        // Immune never counts, even with positive applied.
        let imm = parse_line("26:11:22:10:37:11.6::Gal,P[1 Gal@x],,*,,*,Smash,Pn.abc,Physical,Immune,500,500").unwrap();
        assert!(!is_counted_damage(&imm));
        // Invalid date/time rejected, not guessed.
        assert!(parse_line(&line("26:13:40:25:61:61.0")).is_none());
    }

    #[test]
    fn out_of_order_rows_and_independent_recompute() {
        // Messy-log lesson (Strikeglass corpus / Live Parser matrix):
        // out-of-order timestamps must not shrink an encounter, and an
        // independent recomputation from raw lines (Strikeglass
        // dual-engine verifier idea, test-side) must match aggregates.
        let lines = [
            "26:11:22:10:00:10.0::Gal,P[1 Gal@x],,*,,*,Rapid Strike,Pn.a,Physical,Critical,300,300",
            "26:11:22:10:00:00.0::Gal,P[1 Gal@x],,*,,*,Rapid Strike,Pn.a,Physical,,100,100",
            "26:11:22:10:00:05.0::Gal,P[1 Gal@x],,*,,*,Rapid Strike,Pn.a,Physical,,200,200",
            "26:11:22:10:00:06.0::Gal,P[1 Gal@x],,*,,*,Display,Pn.b,Physical,ShowPowerDisplayName,9999,9999",
        ];
        let mut agg = Aggregator::new();
        for l in lines { agg.feed_line(l); }
        let enc = agg.encounters();
        assert_eq!(enc.len(), 1);
        assert_eq!(enc[0].end - enc[0].start, 10.0);
        assert_eq!(enc[0].damage, 600.0);
        // Independent shadow recompute straight from raw lines.
        let shadow: f64 = lines.iter()
            .filter_map(|l| parse_line(l))
            .filter(|e| is_counted_damage(e) && e.owner_is_player())
            .map(|e| e.applied).sum();
        assert_eq!(shadow, agg.player_by_name("Gal").unwrap().damage);
        assert_eq!(agg.player_by_name("Gal").unwrap().hits, 3);
    }

    // --- synthetic helpers for outcome/activation/etc tests ---
    fn ev(t: f64, owner: &str, owner_id: &str, target: &str, target_id: &str,
          power: &str, flags: &[&str], applied: f64, base: f64) -> Event {
        Event {
            t, owner: owner.into(), owner_id: owner_id.into(),
            source: String::new(), source_id: "*".into(),
            target: target.into(), target_id: target_id.into(),
            power: power.into(), power_id: "Pn.test".into(),
            kind: "Physical".into(),
            flags: flags.iter().map(|f| f.to_string()).collect(),
            applied, base,
        }
    }
    fn hit(t: f64, target: &str, target_id: &str) -> Event {
        ev(t, "Hero", "P[1 Hero@synthetic]", target, target_id, "Rapid Strike", &[], 100.0, 100.0)
    }
    fn kill(t: f64, target: &str, target_id: &str) -> Event {
        ev(t, "Mob", "C[7 Mob]", target, target_id, "Smash", &["Kill"], 0.0, 0.0)
    }

    #[test]
    fn outcome_kill_wipe_unknown() {
        // Boss killed just after last damage hit -> KillDetected.
        let mut a = Aggregator::new();
        a.feed(&hit(100.0, "Big Boss", "C[9 Boss_Big]"));
        a.feed(&hit(105.0, "Big Boss", "C[9 Boss_Big]"));
        a.feed(&kill(108.0, "Big Boss", "C[9 Boss_Big]"));
        let enc = a.encounters();
        assert_eq!(enc.len(), 1);
        assert_eq!(enc[0].outcome, EncounterOutcome::KillDetected);
        assert!(enc[0].boss_killed);
        assert_eq!(enc[0].player_deaths, 0);

        // Boss segment, 2 player deaths, no boss kill -> WipeDetected.
        let mut a = Aggregator::new();
        a.feed(&hit(100.0, "Big Boss", "C[9 Boss_Big]"));
        a.feed(&hit(105.0, "Big Boss", "C[9 Boss_Big]"));
        a.feed(&kill(102.0, "Hero", "P[1 Hero@synthetic]"));
        a.feed(&kill(104.0, "Ally", "P[2 Ally@synthetic]"));
        let enc = a.encounters();
        assert_eq!(enc[0].outcome, EncounterOutcome::WipeDetected);
        assert_eq!(enc[0].player_deaths, 2);
        assert!(!enc[0].boss_killed);

        // Trash needs 3 deaths; 2 is Unknown, 3 is WipeDetected.
        let mut a = Aggregator::new();
        a.feed(&hit(100.0, "Mob", "C[7 Mob]"));
        a.feed(&hit(105.0, "Mob", "C[7 Mob]"));
        a.feed(&kill(101.0, "Hero", "P[1 Hero@synthetic]"));
        a.feed(&kill(103.0, "Ally", "P[2 Ally@synthetic]"));
        assert_eq!(a.encounters()[0].outcome, EncounterOutcome::Unknown);
        a.feed(&kill(104.0, "Third", "P[3 Third@synthetic]"));
        let enc = a.encounters();
        assert_eq!(enc[0].outcome, EncounterOutcome::WipeDetected);
        assert_eq!(enc[0].player_deaths, 3);
        // JSON carries outcome + player_deaths in v1 and detailed.
        let v1 = snapshot_json(&a, 1, 0.0);
        let v2 = snapshot_detailed_json(&a, 1, 0.0);
        for j in [&v1, &v2] {
            assert!(j.contains("\"outcome\":\"WipeDetected\""), "{j}");
            assert!(j.contains("\"player_deaths\":3"), "{j}");
        }
    }

    #[test]
    fn activations_include_proc_unknown_hits_dot() {
        let mut a = Aggregator::new();
        a.feed(&ev(100.0, "Hero", "P[1 Hero@synthetic]", "Mob", "C[7 Mob]",
                   "Smolder", &["DoT"], 50.0, 40.0));
        a.feed(&ev(100.5, "Hero", "P[1 Hero@synthetic]", "Mob", "C[7 Mob]",
                   "Smolder", &[], 60.0, 40.0));
        a.feed(&ev(102.0, "Hero", "P[1 Hero@synthetic]", "Mob", "C[7 Mob]",
                   "Mystery Power", &[], 70.0, 40.0));
        let acts = &a.player_by_name("Hero").unwrap().activations;
        assert_eq!(acts.len(), 2);
        assert_eq!(acts[0].category, "Proc");
        assert_eq!(acts[0].hits, 2);
        assert!(acts[0].dot);
        assert_eq!(acts[1].category, "Unknown");
        assert_eq!(acts[1].hits, 1);
        assert!(!acts[1].dot);
    }

    #[test]
    fn incoming_timeline_raw_hits_and_cap() {
        let mut a = Aggregator::new();
        a.feed(&hit(1000.0, "Mob", "C[7 Mob]")); // sets first_t
        a.feed(&ev(1002.0, "Mob", "C[7 Mob]", "Hero", "P[1 Hero@synthetic]",
                   "Smash", &[], 30.0, 30.0));
        a.feed(&ev(1007.0, "Mob", "C[7 Mob]", "Hero", "P[1 Hero@synthetic]",
                   "Smash", &[], 40.0, 40.0));
        let hero = a.player_by_name("Hero").unwrap();
        assert_eq!(hero.incoming_timeline, vec![30.0, 40.0]);
        assert_eq!(hero.raw_hits.len(), 1);
        assert_eq!(hero.raw_hits[0].power, "Rapid Strike");
        assert_eq!(hero.raw_hits[0].target, "Mob");

        let mut a = Aggregator::new();
        for i in 0..(RAW_HIT_CAP + 5) {
            a.feed(&hit(2000.0 + i as f64, "Mob", "C[7 Mob]"));
        }
        let hero = a.player_by_name("Hero").unwrap();
        assert!(hero.raw_hits.len() <= RAW_HIT_CAP);
        assert!(hero.raw_hits_dropped >= 5);
        assert!(hero.raw_hits[0].t > 2000.0); // oldest batch-drained
        assert!(!hero.rescope_exact());
    }

    #[test]
    fn pet_powers_and_max_hit() {
        let mut a = Aggregator::new();
        let mut e = ev(100.0, "Hero", "P[1 Hero@synthetic]", "Mob", "C[7 Mob]",
                       "Tail Sting", &[], 500.0, 400.0);
        e.source = "Scorpion".into();
        e.source_id = "C[8 Pet_Scorpion]".into();
        a.feed(&e);
        let mut e2 = e.clone();
        e2.t = 101.0;
        e2.applied = 900.0;
        a.feed(&e2);
        let pet = &a.pets[&(player_key("Hero", "@synthetic"), "Scorpion".to_string())];
        assert_eq!(pet.owner_name, "Hero");
        assert_eq!(pet.owner_handle, "@synthetic");
        assert_eq!(pet.max_hit, 900.0);
        assert_eq!(pet.powers["Tail Sting"].hits, 2);
        assert_eq!(pet.powers["Tail Sting"].damage, 1400.0);
    }

    #[test]
    fn debuff_windows_approx_merges_hot_buckets() {
        let mk = |t: f64, damage: f64| Activation {
            t, power: "P".into(), category: "Encounter", damage, base: 100.0,
            crit: false, flank: false, deflected: false, hits: 1, dot: false,
            target: "Mob".into(), cast: false, resource: 0.0,
        };
        let mut acts: Vec<Activation> =
            (0..6).map(|i| mk(i as f64 * 5.0, 100.0)).collect(); // mult 1.0
        acts.push(mk(30.0, 200.0)); // mult 2.0
        acts.push(mk(35.0, 200.0));
        // overall weighted mult = 1000/800 = 1.25, threshold 1.5625
        assert_eq!(debuff_windows_approx(&acts), vec![(30.0, 40.0)]);
        assert!(debuff_windows_approx(&[]).is_empty());
    }

    #[test]
    fn debuff_engine_scopes_baseline_glow() {
        let mk = |t: f64, power: &str, target: &str, mult: f64| Activation {
            t, power: power.into(), category: "Encounter",
            damage: 100.0 * mult, base: 100.0, crit: false, flank: false,
            deflected: false, hits: 1, dot: false, target: target.into(), cast: false, resource: 0.0 };
        // Boss casts: floor 2.0, debuffed 3.0. Trash: floor 1.0.
        let mut acts: Vec<Activation> = (0..8)
            .map(|i| mk(i as f64 * 5.0, "A", "Boss", 2.0)).collect();
        acts.push(mk(40.0, "A", "Boss", 3.0));
        acts.push(mk(45.0, "A", "Boss", 3.0));
        for i in 0..8 { acts.push(mk(i as f64 * 5.0, "B", "Trash", 1.0)); }
        let refs: Vec<(&str, &Activation)> =
            acts.iter().map(|a| ("Hero", a)).collect();
        // Target scope: p10 Boss baseline 2.0, glow >= 2.5 -> 40..50 hot.
        let st = DebuffSettings { scope: DebuffScope::Target, ..Default::default() };
        assert_eq!(debuff_windows_scoped(&refs, st), vec![(40.0, 50.0)]);
        let glow = debuff_glow_scoped(&refs, st);
        assert_eq!(glow.iter().filter(|g| **g).count(), 2);
        // Party scope p10 mixes floors (1.0) -> boss floor itself glows:
        // scope choice matters, which is why it is a setting.
        let party = DebuffSettings::default();
        assert!(debuff_glow_scoped(&refs, party).iter().filter(|g| **g).count() > 2);
        // Higher glow threshold kills the window; wider bucket merges.
        let strict = DebuffSettings { glow_threshold: 1.6, ..st };
        assert!(debuff_windows_scoped(&refs, strict).is_empty());
        assert_eq!(percentile(&[1.0, 2.0, 3.0, 4.0], 10.0), Some(1.3));
        assert_eq!(DebuffSettings::default().baseline_percentile, 10.0);
    }

    #[test]
    fn cooldown_efficiency_estimated() {
        let mk = |t: f64| Activation { t, power: "Hindering Strike".into(),
            category: "Encounter", damage: 100.0, base: 100.0, crit: false,
            flank: false, deflected: false, hits: 1, dot: false,
            target: "Mob".into(), cast: false, resource: 0.0 };
        // Casts every 10s, one 30s gap: p10 interval 10, avg 14.
        let acts: Vec<Activation> = [0.0, 10.0, 20.0, 50.0, 60.0, 70.0]
            .iter().map(|t| mk(*t)).collect();
        let rows = cooldown_rows(&acts);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].est_cooldown_s, 10.0);
        assert!((rows[0].efficiency - 10.0 / 14.0).abs() < 1e-9);
        assert!((rows[0].missed_casts - 2.0).abs() < 1e-9);
        assert!(cooldown_rows(&acts[..2]).is_empty());
    }

    #[test]
    fn combine_and_split_encounters() {
        let enc = |start: f64, end: f64, dmg: f64, boss: bool| Encounter {
            start, end, damage: dmg, top_target: "Boss".into(), extra: 0,
            class: if boss { EncounterClass::Boss } else { EncounterClass::Trash },
            outcome: EncounterOutcome::Unknown, player_deaths: 1,
            boss_killed: boss,
            targets: vec![EncounterTarget { name: "Boss".into(),
                internal: "Boss_X".into(), damage: dmg, hits: 10, boss }] };
        let merged = combine_encounters(&[enc(0.0, 60.0, 100.0, true),
                                          enc(120.0, 180.0, 50.0, false)]).unwrap();
        assert_eq!((merged.start, merged.end, merged.damage), (0.0, 180.0, 150.0));
        assert_eq!(merged.class, EncounterClass::Boss);
        assert_eq!(merged.targets[0].damage, 150.0);
        assert_eq!(merged.player_deaths, 2);
        assert!(combine_encounters(&[]).is_none());
        let (a, b) = split_encounter(&merged, 60.0, 100.0).unwrap();
        assert_eq!((a.damage, b.damage), (100.0, 50.0));
        assert_eq!(a.targets[0].damage + b.targets[0].damage, 150.0);
        assert!(split_encounter(&merged, 999.0, 0.0).is_none());
    }

    #[test]
    fn combat_dps_denominator_unified_and_dummy_fallback() {
        // Encounter 100..110 (10s), 300 damage -> combat_dps 30 in v1+v2.
        let mut a = Aggregator::new();
        for t in [100.0, 105.0, 110.0] {
            a.feed(&hit(t, "Mob", "C[7 Mob]"));
        }
        let v1 = snapshot_json(&a, 1, 0.0);
        let v2 = snapshot_detailed_json(&a, 1, 0.0);
        assert!(v1.contains("\"combat_dps\":30"), "{v1}");
        assert!(v2.contains("\"combat_dps\":30"), "{v2}");
        // Dummy-only: no encounters, span fallback 200/10 = 20.
        let mut a = Aggregator::new();
        a.feed(&hit(100.0, "Target Dummy", "C[9 Targetdummy]"));
        a.feed(&hit(110.0, "Target Dummy", "C[9 Targetdummy]"));
        assert!(a.encounters().is_empty());
        let v1 = snapshot_json(&a, 1, 0.0);
        assert!(v1.contains("\"combat_dps\":20"), "{v1}");
    }

    #[test]
    fn encounter_mob_breakdown_boss_and_trash() {
        let mut a = Aggregator::new();
        a.feed(&hit(100.0, "Herleifr", "C[1 Boss_Herleifr]"));
        a.feed(&hit(101.0, "Herleifr", "C[1 Boss_Herleifr]"));
        a.feed(&hit(102.0, "Frost Giant", "C[2 Giant_Frost]"));
        a.feed(&hit(200.0, "Wolf", "C[3 Wolf]"));
        let encs = a.encounters();
        assert_eq!(encs.len(), 2);
        assert_eq!(encs[0].class, EncounterClass::Boss);
        assert_eq!(encs[0].targets.len(), 2);
        assert!(encs[0].targets[0].boss, "boss type first");
        assert_eq!(encs[0].targets[0].internal, "Boss_Herleifr");
        assert_eq!(encs[0].boss_targets().len(), 1);
        assert!(encs[0].matches_mob("frost"));
        assert!(encs[0].matches_mob("Giant_Frost"));
        assert!(!encs[0].matches_mob("wolf"));
        assert_eq!(encs[1].class_label(), "Trash");
        assert_eq!(internal_type("C[42 Boss_X Y]"), "Boss_X Y");
        assert_eq!(internal_type("P[1 A@b]"), "");
        let j = snapshot_detailed_json(&a, 1, 0.0);
        assert!(j.contains("\"targets\":[{\"name\":\"Herleifr\""), "{j}");
    }

    #[test]
    fn entity_counts_and_diagnostics_bundle() {
        let mut a = Aggregator::new();
        a.feed(&hit(100.0, "Mob", "C[7 Mob]"));
        a.feed(&hit(101.0, "Mob", "C[7 Mob]"));
        a.feed(&hit(102.0, "Other Mob", "C[8 Other]"));
        assert_eq!(a.entity_counts["Mob"], 2);
        assert_eq!(a.entity_counts["Other Mob"], 1);
        let bundle = diagnostics_bundle_json(&a);
        assert!(bundle.starts_with("{\"kind\":\"dpspulse-diagnostics-bundle\",\"snapshot\":{"));
        assert!(bundle.contains("\"entities\":{"));
        assert!(bundle.contains("\"diagnostics\":{\"unmapped_powers\":["));
        assert!(bundle.contains("\"class_detection\":["));
        assert!(bundle.contains("\"registry_note\":\""));
        assert!(bundle.ends_with("}"));
    }
    #[test]
    fn player_key_name_plus_handle() {
        // Same character name, two accounts -> two players.
        let mut a = Aggregator::new();
        a.feed(&ev(100.0, "Hero", "P[1 Hero@one]", "Mob", "C[7 Mob]", "Rapid Strike", &[], 100.0, 100.0));
        a.feed(&ev(101.0, "Hero", "P[2 Hero@two]", "Mob", "C[7 Mob]", "Rapid Strike", &[], 300.0, 100.0));
        assert_eq!(a.players.len(), 2);
        assert_eq!(a.players[&player_key("Hero", "@one")].damage, 100.0);
        assert_eq!(a.players[&player_key("Hero", "@two")].damage, 300.0);
        // Bare sighting first, handle later -> merged + rekeyed, pets too.
        let mut a = Aggregator::new();
        a.feed(&ev(100.0, "Hero", "P[1 Hero]", "Mob", "C[7 Mob]", "Rapid Strike", &[], 100.0, 100.0));
        let mut pet_ev = ev(101.0, "Hero", "P[1 Hero]", "Mob", "C[7 Mob]", "Tail Sting", &[], 50.0, 40.0);
        pet_ev.source = "Scorpion".into(); pet_ev.source_id = "C[8 Pet_Scorpion]".into();
        a.feed(&pet_ev);
        a.feed(&ev(102.0, "Hero", "P[1 Hero@one]", "Mob", "C[7 Mob]", "Rapid Strike", &[], 200.0, 100.0));
        assert_eq!(a.players.len(), 1);
        let hero = &a.players[&player_key("Hero", "@one")];
        assert_eq!(hero.damage, 350.0);
        assert!(a.pets.contains_key(&(player_key("Hero", "@one"), "Scorpion".to_string())));
        assert_eq!(split_player_key(&hero.key()), ("Hero", "@one"));
    }

    #[test]
    fn timestamped_heal_shield_taken_and_enc_breakdowns() {
        let mut a = Aggregator::new();
        a.feed(&hit(100.0, "Mob", "C[7 Mob]"));
        let mut heal = ev(101.0, "Hero", "P[1 Hero@synthetic]", "Ally", "P[2 Ally@synthetic]", "Healing Word", &[], -500.0, 0.0);
        heal.kind = "HitPoints".into(); a.feed(&heal);
        let mut shield = ev(102.0, "Ally", "P[2 Ally@synthetic]", "Hero", "P[1 Hero@synthetic]", "Astral Shield", &[], 250.0, 0.0);
        shield.kind = "Shield".into(); a.feed(&shield);
        a.feed(&ev(103.0, "Mob", "C[7 Mob]", "Hero", "P[1 Hero@synthetic]", "Smash", &[], 80.0, 80.0));
        let hero = a.player_by_name("Hero").unwrap();
        assert_eq!(hero.heal_events.len(), 1);
        assert_eq!(hero.heal_events[0].t, 101.0);
        assert_eq!(hero.shield_events[0].amount, 250.0);
        assert_eq!(hero.taken_events[0].source, "Mob");
        assert!(hero.rescope_exact());
        let j = snapshot_detailed_json(&a, 1, 0.0);
        for k in ["\"heal_events\"", "\"shield_events\"", "\"taken_events\"",
                  "\"rescope_exact\":true", "\"shielded\":250", "\"incoming\":80"] {
            assert!(j.contains(k), "missing {k}");
        }
    }
}

fn json_esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o
}

/// Snapshot JSON v1 — same schema as companion WebSocket snapshots, plus
/// `encounters` list for upload results. Combat DPS denominator (same
/// as detailed v2): the player's in-combat encounter time — sum of
/// durations of encounters the player dealt counted damage in —
/// falling back to the player's first-to-last span when they were in
/// no encounter (e.g. target-dummy only, where encounters is empty).
pub fn snapshot_json(agg: &Aggregator, seq: u64, lines_per_sec: f64) -> String {
    let encs = agg.encounters();
    let in_combat = in_combat_map(&encs, &enc_players_for(agg, &encs, false));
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
            .map(|(n, d)| format!("{{\"name\":\"{}\",\"damage\":{:.0}}}", json_esc(n), d)).collect();
        players.push_str(&format!(
            "{{\"name\":\"{}\",\"damage\":{:.0},\"dps\":{:.0},\"combat_dps\":{:.0},\"healing\":{:.0},\"hps\":{:.0},\"incoming\":{:.0},\"shielded\":{:.0},\"hits\":{},\"crit_rate\":{:.4},\"ca_rate\":{:.4},\"deaths\":{},\"share\":{:.4},\"top_powers\":[{}]}}",
            json_esc(&p.name), p.damage, p.damage / span,
            combat_dps_for(p, in_combat.get(&p.key()).map(|v| v.0).unwrap_or(0.0)),
            p.healing, p.healing / span, p.incoming, p.shielded, p.hits,
            p.crit_rate(), p.ca_rate(), p.deaths,
            if total_dmg > 0.0 { p.damage / total_dmg } else { 0.0 }, top.join(",")));
    }
    let mut enc_list = String::new();
    for (i, e) in encs.iter().enumerate() {
        if i > 0 { enc_list.push(','); }
        let class = match e.class { EncounterClass::Boss => "Boss", EncounterClass::Medium => "Medium", EncounterClass::Trash => "Trash" };
        enc_list.push_str(&format!(
            "{{\"id\":{},\"name\":\"{}\",\"duration_s\":{:.1},\"damage\":{:.0},\"class\":\"{}\",\"outcome\":\"{}\",\"player_deaths\":{},\"boss_killed\":{}}}",
            i + 1, json_esc(&e.top_target), e.duration(), e.damage, class,
            e.outcome.as_str(), e.player_deaths, e.boss_killed));
    }
    format!("{{\"v\":1,\"seq\":{},\"type\":\"snapshot\",\"encounter\":{{\"id\":{},\"name\":\"{}\",\"elapsed_s\":{:.1},\"state\":\"{}\",\"count\":{}}},\"encounters\":[{}],\"combat_time_s\":{:.1},\"players\":[{}],\"parse_health\":{{\"lines_per_sec\":{:.1},\"parsed\":{},\"dropped\":{}}}}}",
        seq, eid, json_esc(&ename), elapsed, estate, encs.len(), enc_list, combat_time, players,
        lines_per_sec, agg.parsed, agg.dropped)
}

fn rate(n: u64, d: u64) -> f64 {
    if d == 0 { 0.0 } else { n as f64 / d as f64 }
}

fn counts_json(counts: &HashMap<String, u64>) -> String {
    let mut v: Vec<_> = counts.iter().collect();
    v.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    let parts: Vec<String> = v
        .iter()
        .map(|(k, c)| format!("\"{}\":{}", json_esc(k), c))
        .collect();
    format!("{{{}}}", parts.join(","))
}

fn amount_powers_json(map: &HashMap<String, AmountStats>) -> String {
    let mut v: Vec<_> = map.iter().collect();
    v.sort_by(|a, b| b.1.amount.partial_cmp(&a.1.amount).unwrap());
    let parts: Vec<String> = v
        .iter()
        .map(|(n, s)| {
            format!(
                "{{\"name\":\"{}\",\"amount\":{:.0},\"hits\":{},\"max\":{:.0}}}",
                json_esc(n), s.amount, s.hits, s.max
            )
        })
        .collect();
    format!("[{}]", parts.join(","))
}

fn powers_json(map: &HashMap<String, PowerStats>, with_base: bool) -> String {
    let mut v: Vec<_> = map.iter().collect();
    v.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
    let mut out = String::from("[");
    for (i, (n, s)) in v.iter().enumerate() {
        if i > 0 { out.push(','); }
        out.push_str(&format!(
            "{{\"name\":\"{}\",\"category\":\"{}\",\"pet\":{},\"damage\":{:.0},\"hits\":{},\"crit_rate\":{:.4},\"ca_rate\":{:.4},\"avg\":{:.0},\"max\":{:.0}",
            json_esc(n),
            powerdb::category(n, s.pet()),
            s.pet(),
            s.damage,
            s.hits,
            rate(s.crits, s.hits),
            rate(s.flanks, s.hits),
            if s.hits > 0 { s.damage / s.hits as f64 } else { 0.0 },
            s.max
        ));
        if with_base {
            out.push_str(&format!(",\"base\":{:.0}", s.base));
        }
        out.push('}');
    }
    out.push(']');
    out
}

/// Index of the encounter whose [start, end] contains `t`, if any.
/// Encounters are chronological and non-overlapping.
fn encounter_at(encs: &[Encounter], t: f64) -> Option<usize> {
    let i = encs.partition_point(|e| e.start <= t);
    if i == 0 {
        return None;
    }
    let e = &encs[i - 1];
    if t <= e.end { Some(i - 1) } else { None }
}

/// Per-encounter per-player aggregates for `encs` (archived folds plus
/// live damage/heal/death events assigned by time).
fn enc_players_for(agg: &Aggregator, encs: &[Encounter], detail: bool)
    -> Vec<HashMap<String, EncPlayer>> {
    let mut enc_players: Vec<HashMap<String, EncPlayer>> = agg.archived_enc_players.clone();
    while enc_players.len() < encs.len() { enc_players.push(HashMap::new()); }
    for ev in &agg.damage_events {
        if !ev.owner_is_player || ev.owner.is_empty() {
            continue;
        }
        if let Some(i) = encounter_at(encs, ev.t) {
            let ep = enc_players[i].entry(ev.owner.clone())
                .or_insert_with(|| EncPlayer::named(&ev.owner));
            ep.damage += ev.applied;
            ep.hits += 1;
            if ev.crit { ep.crits += 1; }
            if ev.flank { ep.flanks += 1; }
            ep.powers
                .entry(ev.power.clone())
                .or_default()
                .add(ev.applied, ev.base, ev.crit, ev.flank, ev.pet);
        }
    }
    for (t, owner, amount) in &agg.heal_events {
        if let Some(i) = encounter_at(encs, *t) {
            enc_players[i].entry(owner.clone())
                .or_insert_with(|| EncPlayer::named(owner)).healing += amount;
        }
    }
    if detail {
        // Live (non-archived) heal/shield/taken breakdowns by timestamp.
        // Archived encounters already carry theirs from compaction;
        // skip events before archived_until to avoid double counting.
        for p in agg.players.values() {
            let key = p.key();
            for ev in &p.heal_events {
                if ev.t >= agg.archived_until {
                    if let Some(i) = encounter_at(encs, ev.t) {
                        enc_players[i].entry(key.clone())
                            .or_insert_with(|| EncPlayer::named(&key))
                            .healing_powers.entry(ev.power.clone()).or_default().add(ev.amount);
                    }
                }
            }
            for ev in &p.shield_events {
                if ev.t >= agg.archived_until {
                    if let Some(i) = encounter_at(encs, ev.t) {
                        let ep = enc_players[i].entry(key.clone())
                            .or_insert_with(|| EncPlayer::named(&key));
                        ep.shielded += ev.amount;
                        ep.shielding_powers.entry(ev.power.clone()).or_default().add(ev.amount);
                    }
                }
            }
            for ev in &p.taken_events {
                if ev.t >= agg.archived_until {
                    if let Some(i) = encounter_at(encs, ev.t) {
                        let ep = enc_players[i].entry(key.clone())
                            .or_insert_with(|| EncPlayer::named(&key));
                        ep.incoming += ev.amount;
                        ep.taken_by_source.entry((ev.source.clone(), ev.power.clone()))
                            .or_default().add(ev.amount);
                        ep.taken_by_type.entry(ev.kind.clone()).or_default().add(ev.amount);
                    }
                }
            }
        }
    }
    for p in agg.players.values() {
        for (t, _) in &p.death_log {
            if *t < agg.archived_until { continue; } // already in archived aggregates
            if let Some(i) = encounter_at(encs, *t) {
                let key = p.key();
                enc_players[i].entry(key.clone())
                    .or_insert_with(|| EncPlayer::named(&key)).deaths += 1;
            }
        }
    }
    enc_players
}

/// Player name -> (in-combat seconds, damage-active encounter count):
/// sum of durations of encounters the player dealt counted damage in.
/// THE combat-DPS denominator, shared by v1 and detailed v2.
fn in_combat_map(
    encs: &[Encounter],
    enc_players: &[HashMap<String, EncPlayer>],
) -> HashMap<String, (f64, usize)> {
    let mut in_combat: HashMap<String, (f64, usize)> = HashMap::new();
    for (i, players) in enc_players.iter().enumerate() {
        for (name, ep) in players {
            if ep.damage > 0.0 {
                let entry = in_combat.entry(name.clone()).or_default();
                entry.0 += encs[i].duration();
                entry.1 += 1;
            }
        }
    }
    in_combat
}

/// Combat DPS on the one denominator: damage / in-combat encounter
/// time, falling back to first-to-last span when the player was in no
/// encounter (target-dummy sessions have no encounters at all).
fn combat_dps_for(p: &PlayerStats, in_combat_s: f64) -> f64 {
    if in_combat_s > 0.0 {
        p.damage / in_combat_s
    } else {
        p.damage / (p.last_t - p.first_t).max(1.0)
    }
}

/// Detailed snapshot JSON v2 (CLONE-SCHEMA): every v1 field plus `detail`.
/// Upload/WASM only — the companion live snapshot stays compact v1
/// (`snapshot_json`). Combat DPS uses ONE denominator everywhere here:
/// damage / in_combat_s, where in_combat_s is the sum of durations of
/// encounters the player dealt counted damage in (span fallback when
/// in no encounter, e.g. dummy-only). DPS is wall-clock
/// (damage / first-to-last-hit duration). Detail players are damage > 0
/// (17 on the golden log; v1 also lists heal-only players).
pub fn snapshot_detailed_json(agg: &Aggregator, seq: u64, lines_per_sec: f64) -> String {
    snapshot_detailed_json_opts(agg, seq, lines_per_sec, true)
}
/// Light snapshot (events=false): identical aggregates/powers/encounters/
/// timeline/diagnostics, but per-event arrays (raw_hits/activations/
/// heal/shield/taken events — ~95% of bytes on a long log: 17MB golden)
/// are empty and `detail.events=false`. Sent at 1Hz; full detail is
/// lazy/on-demand for detail/compare/rotation views. No feature loss:
/// aggregates stay exact, events arrive with the detail snapshot.
pub fn snapshot_detailed_json_opts(agg: &Aggregator, seq: u64, lines_per_sec: f64, events: bool) -> String {
    let encs = agg.encounters();
    let combat_time: f64 = encs.iter().map(|e| e.duration()).sum();
    let (first_t, last_t) = if agg.has_span { (agg.first_t, agg.last_t) } else { (0.0, 0.0) };
    let span = (last_t - first_t).max(0.0);
    let n_buckets = if agg.has_span { (span / 5.0).floor() as usize + 1 } else { 0 };

    // Per-encounter per-player breakdown, assigned by event time.
    let enc_players = enc_players_for(agg, &encs, true);
    // in_combat_s + encounter count per player (damage-active encounters).
    let in_combat = in_combat_map(&encs, &enc_players);

    let players: Vec<&PlayerStats> =
        agg.sorted_players().into_iter().filter(|p| p.damage > 0.0).collect();
    let total_dmg: f64 = agg.players.values().map(|p| p.damage).sum();

    // --- v1-shaped top level (combat_dps on the one v2 denominator) ---
    let (eid, ename, elapsed, estate) = match encs.last() {
        Some(e) => (encs.len(), e.top_target.clone(), e.duration(), "active"),
        None => (0, String::new(), 0.0, "idle"),
    };
    let mut top_players = String::new();
    for (i, p) in players.iter().enumerate() {
        if i > 0 { top_players.push(','); }
        let span_p = (p.last_t - p.first_t).max(1.0);
        let (ic, _) = in_combat.get(&p.key()).copied().unwrap_or((0.0, 0));
        let mut powers: Vec<_> = p.powers.iter().collect();
        powers.sort_by(|a, b| b.1.partial_cmp(a.1).unwrap());
        let top: Vec<String> = powers.iter().take(5)
            .map(|(n, d)| format!("{{\"name\":\"{}\",\"damage\":{:.0}}}", json_esc(n), d)).collect();
        top_players.push_str(&format!(
            "{{\"name\":\"{}\",\"damage\":{:.0},\"dps\":{:.0},\"combat_dps\":{:.0},\"healing\":{:.0},\"hps\":{:.0},\"incoming\":{:.0},\"shielded\":{:.0},\"hits\":{},\"crit_rate\":{:.4},\"ca_rate\":{:.4},\"deaths\":{},\"share\":{:.4},\"top_powers\":[{}]}}",
            json_esc(&p.name), p.damage, p.damage / span_p,
            combat_dps_for(p, ic),
            p.healing, p.healing / span_p, p.incoming, p.shielded, p.hits,
            p.crit_rate(), p.ca_rate(), p.deaths,
            if total_dmg > 0.0 { p.damage / total_dmg } else { 0.0 }, top.join(",")));
    }
    let mut top_encs = String::new();
    for (i, e) in encs.iter().enumerate() {
        if i > 0 { top_encs.push(','); }
        let class = match e.class { EncounterClass::Boss => "Boss", EncounterClass::Medium => "Medium", EncounterClass::Trash => "Trash" };
        top_encs.push_str(&format!(
            "{{\"id\":{},\"name\":\"{}\",\"duration_s\":{:.1},\"damage\":{:.0},\"class\":\"{}\",\"outcome\":\"{}\",\"player_deaths\":{},\"boss_killed\":{}}}",
            i + 1, json_esc(&e.top_target), e.duration(), e.damage, class,
            e.outcome.as_str(), e.player_deaths, e.boss_killed));
    }

    // --- detail.players ---
    let mut detail_players = String::new();
    for (i, p) in players.iter().enumerate() {
        if i > 0 { detail_players.push(','); }
        let duration = (p.last_t - p.first_t).max(0.0);
        let (ic, enc_count) = in_combat.get(&p.key()).copied().unwrap_or((0.0, 0));
        let mut class_input: Vec<(String, f64)> =
            p.power_stats.iter().map(|(n, s)| (n.clone(), s.damage)).collect();
        class_input.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

        let mut taken_source: Vec<_> = p.taken_by_source.iter().collect();
        taken_source.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
        let taken_source_json: Vec<String> = taken_source
            .iter()
            .map(|((source, power), s)| {
                format!(
                    "{{\"source\":\"{}\",\"power\":\"{}\",\"hits\":{},\"damage\":{:.0},\"max\":{:.0}}}",
                    json_esc(source), json_esc(power), s.hits, s.damage, s.max
                )
            })
            .collect();
        let mut taken_type: Vec<_> = p.taken_by_type.iter().collect();
        taken_type.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
        let taken_type_json: Vec<String> = taken_type
            .iter()
            .map(|(kind, s)| {
                format!(
                    "{{\"type\":\"{}\",\"hits\":{},\"damage\":{:.0},\"max\":{:.0}}}",
                    json_esc(kind), s.hits, s.damage, s.max
                )
            })
            .collect();
        let death_json: Vec<String> = p
            .death_log
            .iter()
            .map(|(t, killer)| {
                format!(
                    "{{\"t_rel\":{:.1},\"encounter\":{},\"killer\":\"{}\"}}",
                    t - first_t,
                    encounter_at(&encs, *t).map(|i| i + 1).unwrap_or(0),
                    json_esc(killer)
                )
            })
            .collect();
        let timeline_json: Vec<String> = (0..n_buckets)
            .map(|b| format!("{:.0}", p.timeline.get(b).copied().unwrap_or(0.0) / 5.0))
            .collect();
        let incoming_timeline_json: Vec<String> = (0..n_buckets)
            .map(|b| format!("{:.0}", p.incoming_timeline.get(b).copied().unwrap_or(0.0) / 5.0))
            .collect();
        let raw_hits_json: Vec<String> = if !events { Vec::new() } else { p
            .raw_hits
            .iter()
            .map(|h| {
                format!(
                    "{{\"t_rel\":{:.1},\"power\":\"{}\",\"target\":\"{}\",\"damage\":{:.0},\"base\":{:.0},\"crit\":{},\"flank\":{},\"deflected\":{}}}",
                    h.t - first_t, json_esc(&h.power), json_esc(&h.target), h.applied, h.base,
                    h.crit, h.flank, h.deflected
                )
            })
            .collect() };
        let activations_json: Vec<String> = if !events { Vec::new() } else { p
            .activations
            .iter()
            .map(|a| {
                format!(
                    "{{\"t_rel\":{:.1},\"power\":\"{}\",\"category\":\"{}\",\"damage\":{:.0},\"base\":{:.0},\"crit\":{},\"flank\":{},\"deflected\":{},\"hits\":{},\"dot\":{}{}}}",
                    a.t - first_t, json_esc(&a.power), a.category, a.damage, a.base,
                    a.crit, a.flank, a.deflected, a.hits, a.dot,
                    // cast/resource only when recorded (payload stays lean)
                    if a.cast { format!(",\"cast\":true,\"resource\":{:.1}", a.resource) }
                    else { String::new() }
                )
            })
            .collect() };

        let amount_json = |evs: &[AmountEvent]| -> Vec<String> {
            evs.iter().map(|e| format!(
                "{{\"t_rel\":{:.1},\"power\":\"{}\",\"amount\":{:.0}}}",
                e.t - first_t, json_esc(&e.power), e.amount)).collect()
        };
        let heal_events_json = if events { amount_json(&p.heal_events) } else { Vec::new() };
        let shield_events_json = if events { amount_json(&p.shield_events) } else { Vec::new() };
        let taken_events_json: Vec<String> = if !events { Vec::new() } else { p.taken_events.iter().map(|e| format!(
            "{{\"t_rel\":{:.1},\"source\":\"{}\",\"power\":\"{}\",\"type\":\"{}\",\"amount\":{:.0}}}",
            e.t - first_t, json_esc(&e.source), json_esc(&e.power),
            json_esc(&e.kind), e.amount)).collect() };
        detail_players.push_str(&format!(
            "{{\"name\":\"{}\",\"handle\":\"{}\",\"class\":\"{}\",\"damage\":{:.0},\"dps\":{:.0},\"combat_dps\":{:.0},\"duration_s\":{:.1},\"in_combat_s\":{:.1},\"hits\":{},\"crit_rate\":{:.4},\"ca_rate\":{:.4},\"avg_mult\":{:.4},\"max_hit\":{:.0},\"max_hit_power\":\"{}\",\"healing\":{:.0},\"incoming\":{:.0},\"shielded\":{:.0},\"deaths\":{},\"kills\":{},\"encounters\":{},\"powers\":{},\"healing_powers\":{},\"taken_by_source\":[{}],\"taken_by_type\":[{}],\"shielding_powers\":{},\"death_log\":[{}],\"timeline\":[{}],\"incoming_timeline\":[{}],\"raw_hits\":[{}],\"activations\":[{}],\"heal_events\":[{}],\"shield_events\":[{}],\"taken_events\":[{}],\"cast_markers\":{},\"rescope_exact\":{},\"dropped_events\":{{\"raw_hits\":{},\"activations\":{},\"amount\":{}}}}}",
            json_esc(&p.name),
            json_esc(&p.handle),
            powerdb::class_for_powers(&class_input),
            p.damage,
            p.damage / duration.max(1.0),
            combat_dps_for(p, ic),
            duration,
            ic,
            p.hits,
            p.crit_rate(),
            p.ca_rate(),
            p.avg_mult(),
            p.max_hit,
            json_esc(&p.max_hit_power),
            p.healing,
            p.incoming,
            p.shielded,
            p.deaths,
            p.kills,
            enc_count,
            powers_json(&p.power_stats, true),
            amount_powers_json(&p.healing_powers),
            taken_source_json.join(","),
            taken_type_json.join(","),
            amount_powers_json(&p.shielding_powers),
            death_json.join(","),
            timeline_json.join(","),
            incoming_timeline_json.join(","),
            raw_hits_json.join(","),
            activations_json.join(","),
            heal_events_json.join(","),
            shield_events_json.join(","),
            taken_events_json.join(","),
            p.cast_markers, p.rescope_exact(), p.raw_hits_dropped, p.activations_dropped,
            p.amount_events_dropped
        ));
    }

    // --- detail.pets + pet_attribution (same rows, damage desc) ---
    let mut pet_rows: Vec<_> = agg.pets.iter().collect();
    pet_rows.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
    let pets_json: Vec<String> = pet_rows
        .iter()
        .map(|((_owner, name), s)| {
            format!(
                "{{\"owner\":\"{}\",\"owner_handle\":\"{}\",\"name\":\"{}\",\"damage\":{:.0},\"hits\":{},\"crit_rate\":{:.4},\"ca_rate\":{:.4},\"duration_s\":{:.1},\"max_hit\":{:.0},\"powers\":{}}}",
                json_esc(&s.owner_name), json_esc(&s.owner_handle), json_esc(name), s.damage, s.hits,
                rate(s.crits, s.hits), rate(s.flanks, s.hits),
                (s.last_t - s.first_t).max(0.0), s.max_hit,
                powers_json(&s.powers, true)
            )
        })
        .collect();
    let pet_attr_json: Vec<String> = pet_rows
        .iter()
        .map(|((_owner, name), s)| {
            format!(
                "{{\"owner\":\"{}\",\"owner_handle\":\"{}\",\"pet\":\"{}\",\"damage\":{:.0},\"hits\":{}}}",
                json_esc(&s.owner_name), json_esc(&s.owner_handle), json_esc(name), s.damage, s.hits
            )
        })
        .collect();

    // --- detail.unknown_powers (counted player hits, category Unknown) ---
    let mut unknown: HashMap<String, u64> = HashMap::new();
    for p in agg.players.values() {
        for (name, s) in &p.power_stats {
            let mut hits = 0u64;
            if powerdb::category(name, false) == "Unknown" {
                hits += s.hits - s.pet_hits;
            }
            if powerdb::category(name, true) == "Unknown" {
                hits += s.pet_hits;
            }
            if hits > 0 {
                *unknown.entry(name.clone()).or_default() += hits;
            }
        }
    }
    let mut unknown_rows: Vec<_> = unknown.iter().collect();
    unknown_rows.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    let unknown_json: Vec<String> = unknown_rows
        .iter()
        .map(|(n, h)| format!("{{\"name\":\"{}\",\"hits\":{}}}", json_esc(n), h))
        .collect();

    // --- detail.encounters ---
    let mut detail_encs = String::new();
    for (i, e) in encs.iter().enumerate() {
        if i > 0 { detail_encs.push(','); }
        let class = match e.class { EncounterClass::Boss => "Boss", EncounterClass::Medium => "Medium", EncounterClass::Trash => "Trash" };
        let mut rows: Vec<_> = enc_players[i].iter().collect();
        rows.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
        let rows_json: Vec<String> = rows
            .iter()
            .map(|(_key, ep)| {
                let mut ts: Vec<_> = ep.taken_by_source.iter().collect();
                ts.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
                let ts_json: Vec<String> = ts.iter().map(|((source, power), st)| format!(
                    "{{\"source\":\"{}\",\"power\":\"{}\",\"hits\":{},\"damage\":{:.0},\"max\":{:.0}}}",
                    json_esc(source), json_esc(power), st.hits, st.damage, st.max)).collect();
                let mut tt: Vec<_> = ep.taken_by_type.iter().collect();
                tt.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
                let tt_json: Vec<String> = tt.iter().map(|(kind, st)| format!(
                    "{{\"type\":\"{}\",\"hits\":{},\"damage\":{:.0},\"max\":{:.0}}}",
                    json_esc(kind), st.hits, st.damage, st.max)).collect();
                format!(
                    "{{\"name\":\"{}\",\"handle\":\"{}\",\"damage\":{:.0},\"hits\":{},\"crits\":{},\"flanks\":{},\"healing\":{:.0},\"shielded\":{:.0},\"incoming\":{:.0},\"deaths\":{},\"powers\":{},\"healing_powers\":{},\"shielding_powers\":{},\"taken_by_source\":[{}],\"taken_by_type\":[{}]}}",
                    json_esc(&ep.name), json_esc(&ep.handle), ep.damage, ep.hits,
                    ep.crits, ep.flanks, ep.healing, ep.shielded, ep.incoming,
                    ep.deaths, powers_json(&ep.powers, false),
                    amount_powers_json(&ep.healing_powers),
                    amount_powers_json(&ep.shielding_powers),
                    ts_json.join(","), tt_json.join(",")
                )
            })
            .collect();
        let targets_json: Vec<String> = e.targets.iter().map(|t| format!(
            "{{\"name\":\"{}\",\"internal\":\"{}\",\"damage\":{:.0},\"hits\":{},\"boss\":{}}}",
            json_esc(&t.name), json_esc(&t.internal), t.damage, t.hits, t.boss)).collect();
        detail_encs.push_str(&format!(
            "{{\"id\":{},\"name\":\"{}\",\"extra\":{},\"class\":\"{}\",\"outcome\":\"{}\",\"player_deaths\":{},\"boss_killed\":{},\"start_rel\":{:.1},\"duration_s\":{:.1},\"damage\":{:.0},\"dps\":{:.0},\"targets\":[{}],\"players\":[{}]}}",
            i + 1,
            json_esc(&e.top_target),
            e.extra,
            class,
            e.outcome.as_str(),
            e.player_deaths,
            e.boss_killed,
            e.start - first_t,
            e.duration(),
            e.damage,
            e.damage / e.duration().max(1.0),
            targets_json.join(","),
            rows_json.join(",")
        ));
    }

    let dropped_json: Vec<String> =
        agg.dropped_samples.iter().map(|s| format!("\"{}\"", json_esc(s))).collect();

    format!(
        "{{\"v\":2,\"seq\":{},\"type\":\"snapshot\",\"encounter\":{{\"id\":{},\"name\":\"{}\",\"elapsed_s\":{:.1},\"state\":\"{}\",\"count\":{}}},\"encounters\":[{}],\"combat_time_s\":{:.1},\"players\":[{}],\"parse_health\":{{\"lines_per_sec\":{:.1},\"parsed\":{},\"dropped\":{}}},\"detail\":{{\"events\":{},\"span_s\":{:.1},\"combat_time_s\":{:.1},\"idle_s\":{:.1},\"first_t\":{:.1},\"last_t\":{:.1},\"types\":{},\"flags\":{},\"dropped_samples\":[{}],\"unknown_powers\":[{}],\"entities\":{},\"pet_attribution\":[{}],\"players\":[{}],\"pets\":[{}],\"encounters\":[{}],\"evidence\":{},\"verification\":{},\"bucket_s\":5}}}}",
        seq, eid, json_esc(&ename), elapsed, estate, encs.len(), top_encs, combat_time,
        top_players, lines_per_sec, agg.parsed, agg.dropped,
        events, span, combat_time, (span - combat_time).max(0.0), first_t, last_t,
        counts_json(&agg.types), counts_json(&agg.flags), dropped_json.join(","),
        unknown_json.join(","), counts_json(&agg.entity_counts),
        pet_attr_json.join(","), detail_players,
        pets_json.join(","), detail_encs, evidence_json(agg), verification_json(agg)
    )
}

/// Single-file diagnostics bundle: the detailed v2 snapshot plus a
/// note on what is inferred vs recorded. Valid JSON; safe to attach to
/// a bug report (contains player names/handles from the log — the UI
/// should warn before sharing).
/// Diagnostics detail for the bundle/UI: unmapped powers, unmapped
/// targets, pet attribution, class-detection evidence. Pure JSON.
/// Evidence states (Strikeglass accuracy contract): every headline
/// metric labelled Exact / Derived / Inferred / Partial / Unknown with
/// a plain "Why this number?" — computed from this parse, not static.
pub fn evidence_json(agg: &Aggregator) -> String {
    let total_acts: u64 = agg.players.values().map(|p| p.activations.len() as u64).sum();
    let cast_acts: u64 = agg.players.values()
        .map(|p| p.activations.iter().filter(|a| a.cast).count() as u64).sum();
    let markers: u64 = agg.players.values().map(|p| p.cast_markers).sum();
    let caps = agg.players.values().any(|p| !p.rescope_exact());
    let (known, unknown) = {
        let (mut k, mut u) = (0u64, 0u64);
        for p in agg.players.values() {
            for (name, st) in &p.power_stats {
                if powerdb::category(name, st.pet()) == "Unknown" { u += st.hits; }
                else { k += st.hits; }
            }
        }
        (k, u)
    };
    let coverage = if known + unknown > 0 {
        100.0 * known as f64 / (known + unknown) as f64
    } else { 100.0 };
    let rotation_state = if markers > 0 { "Derived" } else { "Inferred" };
    let rows: Vec<(String, &str, String)> = vec![
        ("Damage / hits / crit / CA".into(), "Exact",
         "Counted directly from applied magnitudes on damage rows (NW Hub rules).".into()),
        ("Healing / shielding / taken".into(), "Exact",
         "Summed from HitPoints / Shield / counted-damage rows as recorded.".into()),
        ("Combat DPS".into(), "Derived",
         "Damage divided by the player's in-combat encounter time (span fallback on dummy-only logs).".into()),
        ("Encounters".into(), "Derived",
         "Counted-damage activity split on a 5s idle gap; boss from Boss target IDs.".into()),
        ("Kill / Wipe outcome".into(), "Inferred",
         "From Kill-flag events in [start, end+5s]; the log has no encounter-end record.".into()),
        ("Rotation casts".into(), rotation_state,
         format!("{markers} explicit resource-spend cast markers recorded; {cast_acts} of {total_acts} activations are cast-flagged, the rest grouped from hits within 1s.")),
        ("Class".into(), "Inferred",
         "Signature-power evidence per player; class/role are not in the log.".into()),
        ("Power categories".into(), if unknown > 0 { "Partial" } else { "Derived" },
         format!("{coverage:.1}% of counted hits map to a known category; {unknown} hits unmapped (listed in Diagnostics).")),
        ("Debuff windows / glow".into(), "Inferred",
         "Multiplier-vs-baseline approximation; debuffs are not in the log.".into()),
        ("Cooldown efficiency".into(), "Inferred",
         "Interval statistics vs an assumed cooldown; cooldowns are not in the log.".into()),
        ("Focus / window rescope".into(), if caps { "Partial" } else { "Exact" },
         if caps { "A per-player event cap overflowed; oldest events drained (counts shown per player), archived aggregates stay exact.".into() }
         else { "Timestamped events retained; rescopes recompute exactly.".into() }),
        ("Boss HP %".into(), "Unknown",
         "Boss health is not in the log; never shown.".into()),
    ];
    let parts: Vec<String> = rows.iter().map(|(m, st, why)| format!(
        "{{\"metric\":\"{}\",\"state\":\"{}\",\"why\":\"{}\"}}",
        json_esc(m), st, json_esc(why))).collect();
    format!("[{}]", parts.join(","))
}

/// Dual-engine verification as JSON for snapshot/diagnostics.
pub fn verification_json(agg: &Aggregator) -> String {
    let v = agg.verify();
    let mm: Vec<String> = v.mismatches.iter()
        .map(|m| format!("\"{}\"", json_esc(m))).collect();
    format!("{{\"ok\":{},\"checks\":{},\"mismatches\":[{}]}}",
        v.ok, v.checks, mm.join(","))
}

pub fn diagnostics_detail_json(agg: &Aggregator) -> String {
    // Unmapped powers: category Unknown, aggregated across players.
    let mut unmapped: HashMap<String, (u64, f64)> = HashMap::new();
    for p in agg.players.values() {
        for (name, st) in &p.power_stats {
            if powerdb::category(name, st.pet()) == "Unknown" {
                let e = unmapped.entry(name.clone()).or_default();
                e.0 += st.hits; e.1 += st.damage;
            }
        }
    }
    let mut unmapped: Vec<_> = unmapped.into_iter().collect();
    unmapped.sort_by(|a, b| b.1.1.partial_cmp(&a.1.1).unwrap_or(std::cmp::Ordering::Equal));
    let unmapped_json = unmapped.iter().map(|(n, (h, d))| format!(
        "{{\"power\":\"{}\",\"hits\":{},\"damage\":{:.0}}}", json_esc(n), h, d))
        .collect::<Vec<_>>().join(",");
    // Targets: every counted-damage target name with hit count; a target
    // is "unmapped" when no encounter mob type carries its display name
    // (e.g. capped/archived) — listed separately, never dropped silently.
    let encs = agg.encounters();
    let known_names: std::collections::HashSet<String> = encs.iter()
        .flat_map(|e| e.targets.iter().map(|t| t.name.clone())).collect();
    let mut targets: Vec<_> = agg.entity_counts.iter().collect();
    targets.sort_by(|a, b| b.1.cmp(a.1));
    let targets_json = targets.iter().take(200).map(|(n, h)| format!(
        "{{\"target\":\"{}\",\"hits\":{},\"mapped\":{}}}",
        json_esc(n), h, known_names.contains(*n))).collect::<Vec<_>>().join(",");
    let unmapped_targets = targets.iter()
        .filter(|(n, _)| !known_names.contains(*n)).count();
    // Pet attribution.
    let mut pets: Vec<_> = agg.pets.iter().collect();
    pets.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap_or(std::cmp::Ordering::Equal));
    let pets_json = pets.iter().map(|((owner, pet), st)| format!(
        "{{\"pet\":\"{}\",\"owner\":\"{}\",\"owner_handle\":\"{}\",\"owner_key\":\"{}\",\"damage\":{:.0},\"hits\":{}}}",
        json_esc(pet), json_esc(&st.owner_name), json_esc(&st.owner_handle),
        json_esc(owner), st.damage, st.hits)).collect::<Vec<_>>().join(",");
    // Class detection evidence per player.
    let class_json = agg.sorted_players().iter().map(|p| {
        let powers: Vec<(String, f64)> = p.power_stats.iter()
            .map(|(n, st)| (n.clone(), st.damage)).collect();
        let ev = powerdb::class_evidence(&powers);
        let ev_json = ev.iter().map(|(class, score, sig)| format!(
            "{{\"class\":\"{}\",\"score\":{:.2},\"signatures\":[{}]}}",
            class, score, sig.iter().map(|s| format!("\"{}\"", json_esc(s)))
                .collect::<Vec<_>>().join(","))).collect::<Vec<_>>().join(",");
        format!("{{\"player\":\"{}\",\"handle\":\"{}\",\"class\":\"{}\",\"evidence\":[{}]}}",
            json_esc(&p.name), json_esc(&p.handle),
            powerdb::class_for_powers(&powers), ev_json)
    }).collect::<Vec<_>>().join(",");
    format!("{{\"unmapped_powers\":[{}],\"targets\":[{}],\"unmapped_target_count\":{},\"pet_attribution\":[{}],\"class_detection\":[{}],\"evidence\":{},\"verification\":{}}}",
        unmapped_json, targets_json, unmapped_targets, pets_json, class_json,
        evidence_json(agg), verification_json(agg))
}
pub fn diagnostics_bundle_json(agg: &Aggregator) -> String {
    format!(
        "{{\"kind\":\"dpspulse-diagnostics-bundle\",\"snapshot\":{},\"diagnostics\":{},\"registry_note\":\"{}\"}}",
        snapshot_detailed_json(agg, 0, 0.0),
        diagnostics_detail_json(agg),
        json_esc(
            "detail.entities counts counted-damage hits per target name;              encounter outcome/player_deaths/boss_killed are inferred from Kill-flag              events in [start, end+5s] (no explicit encounter-end record in the log);              player identity is name+handle; healing/taken/shielding carry timestamps for exact focus rescope until per-player caps overflow (dropped_events); debuff windows are not in the log and any shown are a multiplier              approximation (debuff_windows_approx); combat_dps = damage / player              in-combat encounter time, span fallback when in no encounter."
        )
    )
}

/// Raw C ABI for WASM (zero deps, no wasm-bindgen). JS: nw_alloc/write
/// bytes/nw_feed chunks (partial lines buffered)/nw_finish, then read
/// nw_snapshot_ptr/len as UTF-8 JSON. nw_reset clears state.
#[cfg(target_arch = "wasm32")]
mod wasm_abi {
    use super::{snapshot_detailed_json, Aggregator};
    use std::cell::RefCell;

    struct State {
        agg: Aggregator,
        partial: Vec<u8>,
        snapshot: Vec<u8>,
        seq: u64,
    }
    thread_local! {
        static STATE: RefCell<State> = RefCell::new(State {
            agg: Aggregator::new(), partial: Vec::new(), snapshot: Vec::new(), seq: 0,
        });
    }

    #[no_mangle]
    pub extern "C" fn nw_alloc(len: usize) -> *mut u8 {
        let mut v = Vec::with_capacity(len);
        let p = v.as_mut_ptr();
        std::mem::forget(v);
        p
    }
    #[no_mangle]
    pub extern "C" fn nw_free(ptr: *mut u8, len: usize) {
        if !ptr.is_null() && len > 0 {
            unsafe { drop(Vec::from_raw_parts(ptr, 0, len)); }
        }
    }
    #[no_mangle]
    pub extern "C" fn nw_reset() {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.agg = Aggregator::new();
            s.partial.clear();
            s.snapshot.clear();
            s.seq = 0;
        });
    }
    /// Feed a chunk; complete lines parsed, tail buffered. Returns parsed total.
    #[no_mangle]
    pub extern "C" fn nw_feed(ptr: *const u8, len: usize) -> u64 {
        let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.partial.extend_from_slice(bytes);
            let mut start = 0usize;
            for i in 0..s.partial.len() {
                if s.partial[i] == b'\n' {
                    let line = String::from_utf8_lossy(&s.partial[start..i]).into_owned();
                    s.agg.feed_line(&line);
                    start = i + 1;
                }
            }
            s.partial.drain(..start);
            s.agg.parsed
        })
    }
    /// Flush trailing partial line (if any) as a final line.
    #[no_mangle]
    pub extern "C" fn nw_finish() -> u64 {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            if !s.partial.is_empty() {
                let line = String::from_utf8_lossy(&s.partial).into_owned();
                s.agg.feed_line(&line);
                s.partial.clear();
            }
            s.agg.parsed
        })
    }
    #[no_mangle]
    pub extern "C" fn nw_snapshot_ptr() -> *const u8 {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.seq += 1;
            let seq = s.seq;
            // WASM upload snapshot is the detailed v2 superset; the
            // companion live snapshot stays compact v1.
            s.snapshot = snapshot_detailed_json(&s.agg, seq, 0.0).into_bytes();
            s.snapshot.as_ptr()
        })
    }
    #[no_mangle]
    pub extern "C" fn nw_snapshot_len() -> usize {
        STATE.with(|s| s.borrow().snapshot.len())
    }
}
