//! Neverwinter combat-log parser core (M1).
//! Pure Rust, no OS calls, no dependencies — WASM-safe by construction.
//!
//! Line format (verified against real 2026-11-22 log):
//! `YY:MM:DD:HH:MM:SS.t::Owner,OwnerID,SourceEntity,SourceEntityID,Target,TargetID,Power,PowerID,Type,Flags,Applied,Base`
//! Owner first, pet/summon entity second — credit goes to the owner field.
//! Names may contain commas; fields may be empty or quoted. IDs are
//! `P[...]` / `C[...]` / `*` / empty. Numbers may be scientific notation.

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// Seconds since midnight (log-local), 0.1s resolution.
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

fn parse_ts(s: &str) -> Option<f64> {
    // YY:MM:DD:HH:MM:SS.t
    let p: Vec<&str> = s.split(':').collect();
    if p.len() != 6 {
        return None;
    }
    let h: f64 = p[3].parse().ok()?;
    let m: f64 = p[4].parse().ok()?;
    let sec: f64 = p[5].parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + sec)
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
    if e.applied <= 0.0 || e.has_flag("ShowPowerDisplayName") {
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
    // PlayerFive 174.9M -> 157.7M exactly vs NW Hub.
    if e.power == "Retaliate" {
        return false;
    }
    true
}

#[derive(Debug, Default, Clone)]
pub struct PlayerStats {
    pub name: String,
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
    pub first_t: f64,
    pub last_t: f64,
    pub powers: HashMap<String, f64>,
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

#[derive(Debug, Clone)]
pub struct Encounter {
    pub start: f64,
    pub end: f64,
    pub damage: f64,
    pub top_target: String,
    pub class: EncounterClass,
}

impl Encounter {
    pub fn duration(&self) -> f64 {
        self.end - self.start
    }
}

#[derive(Debug, Default)]
pub struct Aggregator {
    pub parsed: u64,
    pub dropped: u64,
    pub players: HashMap<String, PlayerStats>,
    /// (t, damage, target, target_id) counted-damage events for encounters.
    damage_events: Vec<(f64, f64, String, String)>,
    pub encounter_gap_s: f64,
}

impl Aggregator {
    pub fn new() -> Self {
        Self { encounter_gap_s: 5.0, ..Default::default() }
    }

    fn player(&mut self, name: &str, t: f64) -> &mut PlayerStats {
        let p = self.players.entry(name.to_string()).or_insert_with(|| PlayerStats {
            name: name.to_string(),
            first_t: t,
            last_t: t,
            ..Default::default()
        });
        if t < p.first_t {
            p.first_t = t;
        }
        if t > p.last_t {
            p.last_t = t;
        }
        p
    }

    pub fn feed_line(&mut self, line: &str) {
        match parse_line(line) {
            Some(e) => {
                self.parsed += 1;
                self.feed(&e);
            }
            None => self.dropped += 1,
        }
    }

    pub fn feed(&mut self, e: &Event) {
        // Deaths: Kill flag on a player target (any record type).
        if e.has_flag("Kill") && e.target_is_player() && !e.target.is_empty() {
            self.player(&e.target.clone(), e.t).deaths += 1;
            if e.owner_is_player() && !e.owner.is_empty() {
                self.player(&e.owner.clone(), e.t).kills += 1;
            }
        }
        match e.kind.as_str() {
            "Shield" => {
                if e.target_is_player() && !e.target.is_empty() {
                    self.player(&e.target.clone(), e.t).shielded += e.applied.abs();
                }
            }
            "HitPoints" => {
                if e.applied < 0.0 && e.owner_is_player() && !e.owner.is_empty() {
                    self.player(&e.owner.clone(), e.t).healing += -e.applied;
                }
            }
            _ if is_counted_damage(e) => {
                self.damage_events
                    .push((e.t, e.applied, e.target.clone(), e.target_id.clone()));
                if e.owner_is_player() && !e.owner.is_empty() {
                    let p = self.player(&e.owner.clone(), e.t);
                    p.damage += e.applied;
                    p.hits += 1;
                    if e.has_flag("Critical") {
                        p.crits += 1;
                    }
                    if e.has_flag("Flank") {
                        p.flanks += 1;
                    }
                    if e.applied > p.max_hit {
                        p.max_hit = e.applied;
                    }
                    *p.powers.entry(e.power.clone()).or_default() += e.applied;
                }
                if e.target_is_player() && !e.target.is_empty() {
                    self.player(&e.target.clone(), e.t).incoming += e.applied;
                }
            }
            _ => {}
        }
    }

    /// Encounters: counted-damage activity split on idle gap (default 5s,
    /// NW Hub rule). Target-dummy-only segments excluded. Boss = any
    /// target ID containing "Boss"; else Medium >= 5M damage, else Trash.
    pub fn encounters(&self) -> Vec<Encounter> {
        let mut segs: Vec<(f64, f64, f64, HashMap<String, f64>, bool, bool)> = Vec::new();
        for (t, dmg, target, target_id) in &self.damage_events {
            let need_new = match segs.last() {
                None => true,
                Some(s) => t - s.1 > self.encounter_gap_s,
            };
            if need_new {
                segs.push((*t, *t, 0.0, HashMap::new(), false, true));
            }
            let s = segs.last_mut().unwrap();
            s.1 = *t;
            s.2 += dmg;
            if !target.is_empty() {
                *s.3.entry(target.clone()).or_default() += dmg;
            }
            if target_id.contains("Boss") {
                s.4 = true;
            }
            if !target_id.contains("Targetdummy") && target != "Target Dummy" {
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
                let class = if s.4 {
                    EncounterClass::Boss
                } else if s.2 >= 5_000_000.0 {
                    EncounterClass::Medium
                } else {
                    EncounterClass::Trash
                };
                Encounter { start: s.0, end: s.1, damage: s.2, top_target: top, class }
            })
            .collect()
    }

    pub fn sorted_players(&self) -> Vec<&PlayerStats> {
        let mut v: Vec<_> = self.players.values().filter(|p| p.damage > 0.0 || p.healing > 0.0).collect();
        v.sort_by(|a, b| b.damage.partial_cmp(&a.damage).unwrap());
        v
    }
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn owner_first_pet_second() {
        let e = parse_line("26:11:22:10:37:11.6::PlayerTen,P[1 PlayerTen@x],Flapjack,C[2 Pet_Flapjack],Herleifr,C[3 Boss],Lashing Blade,Pn.abc,Physical,Critical|Flank,1234.5,2000").unwrap();
        assert_eq!(e.owner, "PlayerTen");
        assert_eq!(e.source, "Flapjack");
        assert_eq!(e.target, "Herleifr");
        assert!(e.has_flag("Critical"));
    }

    #[test]
    fn commas_in_names_and_quoted_power() {
        let e = parse_line("26:11:22:10:37:11.6::PlayerOne,P[1 PlayerOne@x],,*,Valkariel, the Corrupted,C[3 Boss],\"Mark of the Giant Slayer, Rank 2\",Pn.abc,Physical,,1.33681e+06,2e6").unwrap();
        assert_eq!(e.target, "Valkariel, the Corrupted");
        assert_eq!(e.power, "Mark of the Giant Slayer, Rank 2");
        assert!((e.applied - 1_336_810.0).abs() < 1.0);
    }

    #[test]
    fn multiline_half_dropped() {
        assert!(parse_line("26:11:22:10:37:11.6::PlayerTen,P[1 PlayerTen@x],,*,PlayerTen,P[1 PlayerTen@x],\"Heartfelt Barrier").is_none());
        assert!(parse_line("\",Pn.abc,Shield,ShowPowerDisplayName,0,0").is_none());
    }

    #[test]
    fn falling_and_procs_excluded_paac_included() {
        let fall = parse_line("26:11:22:10:39:12.6::,,,,Etrien,C[1736 Pet_Etrien],falling,Autodesc.Combatevent.Falling,Physical,,83881.1,0").unwrap();
        assert!(!is_counted_damage(&fall));
        let inf = parse_line("26:11:22:10:37:42.9::PlayerTen,P[1 PlayerTen@x],,*,,*,Infection,Pn.E2zmhr,Physical,,2082.55,0").unwrap();
        assert!(!is_counted_damage(&inf));
        let paac = parse_line("26:11:22:10:37:42.9::PlayerFive,P[1 T@x],,*,,*,Power at Any Cost,Pn.xyz,Physical,,2082.55,0").unwrap();
        assert!(is_counted_damage(&paac));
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
/// `encounters` list for upload results. Combat DPS denominator: total
/// encounter time (sum of encounter durations), labelled in UI.
pub fn snapshot_json(agg: &Aggregator, seq: u64, lines_per_sec: f64) -> String {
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
            .map(|(n, d)| format!("{{\"name\":\"{}\",\"damage\":{:.0}}}", json_esc(n), d)).collect();
        players.push_str(&format!(
            "{{\"name\":\"{}\",\"damage\":{:.0},\"dps\":{:.0},\"combat_dps\":{:.0},\"healing\":{:.0},\"hps\":{:.0},\"incoming\":{:.0},\"shielded\":{:.0},\"hits\":{},\"crit_rate\":{:.4},\"ca_rate\":{:.4},\"deaths\":{},\"share\":{:.4},\"top_powers\":[{}]}}",
            json_esc(&p.name), p.damage, p.damage / span,
            if combat_time > 0.0 { p.damage / combat_time } else { 0.0 },
            p.healing, p.healing / span, p.incoming, p.shielded, p.hits,
            p.crit_rate(), p.ca_rate(), p.deaths,
            if total_dmg > 0.0 { p.damage / total_dmg } else { 0.0 }, top.join(",")));
    }
    let mut enc_list = String::new();
    for (i, e) in encs.iter().enumerate() {
        if i > 0 { enc_list.push(','); }
        let class = match e.class { EncounterClass::Boss => "Boss", EncounterClass::Medium => "Medium", EncounterClass::Trash => "Trash" };
        enc_list.push_str(&format!(
            "{{\"id\":{},\"name\":\"{}\",\"duration_s\":{:.1},\"damage\":{:.0},\"class\":\"{}\"}}",
            i + 1, json_esc(&e.top_target), e.duration(), e.damage, class));
    }
    format!("{{\"v\":1,\"seq\":{},\"type\":\"snapshot\",\"encounter\":{{\"id\":{},\"name\":\"{}\",\"elapsed_s\":{:.1},\"state\":\"{}\",\"count\":{}}},\"encounters\":[{}],\"combat_time_s\":{:.1},\"players\":[{}],\"parse_health\":{{\"lines_per_sec\":{:.1},\"parsed\":{},\"dropped\":{}}}}}",
        seq, eid, json_esc(&ename), elapsed, estate, encs.len(), enc_list, combat_time, players,
        lines_per_sec, agg.parsed, agg.dropped)
}

/// Raw C ABI for WASM (zero deps, no wasm-bindgen). JS: nw_alloc/write
/// bytes/nw_feed chunks (partial lines buffered)/nw_finish, then read
/// nw_snapshot_ptr/len as UTF-8 JSON. nw_reset clears state.
#[cfg(target_arch = "wasm32")]
mod wasm_abi {
    use super::{snapshot_json, Aggregator};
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
            s.snapshot = snapshot_json(&s.agg, seq, 0.0).into_bytes();
            s.snapshot.as_ptr()
        })
    }
    #[no_mangle]
    pub extern "C" fn nw_snapshot_len() -> usize {
        STATE.with(|s| s.borrow().snapshot.len())
    }
}
