//! M3 overlay logic: formatting, state machine, row model.
//! Pure + testable; rendering lives in main.rs (eframe/egui).
use nw_companion::Shared;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayState { Waiting, Idle, Live, Ended }

#[derive(Debug, Clone)]
pub struct Row {
    pub rank: usize,
    pub name: String,
    pub damage: f64,
    pub combat_dps: f64,
    pub share_of_top: f64,
    pub crit_rate: f64,
    pub ca_rate: f64,
    pub deaths: u64,
    pub is_self: bool,
    pub dead: bool,
}

#[derive(Debug, Clone)]
pub struct Model {
    pub state: OverlayState,
    pub encounter_name: String,
    pub elapsed_s: f64,
    pub rows: Vec<Row>,
    pub party_dps: f64,
    pub self_crit: f64,
    pub self_ca: f64,
    pub lines_per_sec: f64,
    pub parsed: u64,
    pub dropped: u64,
    pub artifact_call: bool,
}

pub fn fmt_short(v: f64) -> String {
    let a = v.abs();
    if a >= 1e9 { format!("{:.2}B", v / 1e9) }
    else if a >= 1e6 { format!("{:.1}M", v / 1e6) }
    else if a >= 1e3 { format!("{:.1}K", v / 1e3) }
    else { format!("{:.0}", v) }
}

pub fn fmt_timer(s: f64) -> String {
    let s = s.max(0.0) as u64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

/// Artifact-call placeholder trigger: burst heuristic — party DPS in the
/// current encounter is >= 2.5x session combat DPS baseline. Labelled
/// "detected" in UI; real trigger tuning is post-M3.
pub fn artifact_call_detected(enc_party_dps: f64, baseline_party_dps: f64) -> bool {
    baseline_party_dps > 0.0 && enc_party_dps >= 2.5 * baseline_party_dps
}

pub fn state_for(has_log: bool, has_encounter: bool, secs_since_damage: f64) -> OverlayState {
    if !has_log { OverlayState::Waiting }
    else if !has_encounter { OverlayState::Idle }
    else if secs_since_damage > 10.0 { OverlayState::Ended }
    else { OverlayState::Live }
}

pub fn model_from_shared(sh: &Arc<Shared>, self_name: &str, dead: &[String]) -> Model {
    let agg = sh.agg.lock().unwrap();
    let encs = agg.encounters();
    let combat_time: f64 = encs.iter().map(|e| e.duration()).sum();
    let players = agg.sorted_players();
    let top = players.first().map(|p| p.damage).unwrap_or(0.0);
    let rows: Vec<Row> = players.iter().take(10).enumerate().map(|(i, p)| Row {
        rank: i + 1,
        name: p.name.clone(),
        damage: p.damage,
        combat_dps: if combat_time > 0.0 { p.damage / combat_time } else { 0.0 },
        share_of_top: if top > 0.0 { p.damage / top } else { 0.0 },
        crit_rate: p.crit_rate(),
        ca_rate: p.ca_rate(),
        deaths: p.deaths,
        is_self: p.name == self_name,
        dead: dead.iter().any(|d| d == &p.name),
    }).collect();
    let party_dps: f64 = rows.iter().map(|r| r.combat_dps).sum();
    let me = rows.iter().find(|r| r.is_self);
    let (ename, elapsed) = match encs.last() {
        Some(e) => (e.top_target.clone(), e.duration()),
        None => (String::new(), 0.0),
    };
    let has_log = !sh.log_file.lock().unwrap().is_empty();
    Model {
        state: state_for(has_log, !encs.is_empty(), 0.0),
        encounter_name: ename,
        elapsed_s: elapsed,
        self_crit: me.map(|r| r.crit_rate).unwrap_or(0.0),
        self_ca: me.map(|r| r.ca_rate).unwrap_or(0.0),
        rows,
        party_dps,
        lines_per_sec: 0.0,
        parsed: agg.parsed,
        dropped: agg.dropped,
        artifact_call: false,
    }
}

pub fn demo_model() -> Model {
    // Real-log final totals (golden) for screenshot/demo without a log.
    let data = [
        ("PlayerOne", 5.085e9, 0.464, 0.450, 16u64),
        ("PlayerTwo", 4.626e9, 0.696, 0.629, 0),
        ("PlayerThree", 2.681e9, 0.0, 0.0, 0),
        ("PlayerFour", 1.133e9, 0.0, 0.0, 0),
        ("PlayerTen", 1.037e9, 0.0, 0.0, 0),
    ];
    let combat = 43.45 * 60.0;
    let top = data[0].1;
    let rows: Vec<Row> = data.iter().enumerate().map(|(i, d)| Row {
        rank: i + 1, name: d.0.into(), damage: d.1,
        combat_dps: d.1 / combat, share_of_top: d.1 / top,
        crit_rate: d.2, ca_rate: d.3, deaths: d.4,
        is_self: d.0 == "PlayerOne", dead: d.0 == "PlayerFour",
    }).collect();
    Model {
        state: OverlayState::Live,
        encounter_name: "Herleifr the Everlasting".into(),
        elapsed_s: 252.0,
        party_dps: rows.iter().map(|r| r.combat_dps).sum(),
        self_crit: 0.464, self_ca: 0.450,
        rows, lines_per_sec: 341.0, parsed: 155_198, dropped: 22,
        artifact_call: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn short_numbers() {
        assert_eq!(fmt_short(5.0854e9), "5.09B");
        assert_eq!(fmt_short(632.8e6), "632.8M");
        assert_eq!(fmt_short(7860.0), "7.9K");
        assert_eq!(fmt_short(42.0), "42");
    }
    #[test] fn timer() {
        assert_eq!(fmt_timer(252.0), "04:12");
        assert_eq!(fmt_timer(0.0), "00:00");
        assert_eq!(fmt_timer(-5.0), "00:00");
    }
    #[test] fn states() {
        assert_eq!(state_for(false, false, 0.0), OverlayState::Waiting);
        assert_eq!(state_for(true, false, 0.0), OverlayState::Idle);
        assert_eq!(state_for(true, true, 1.0), OverlayState::Live);
        assert_eq!(state_for(true, true, 30.0), OverlayState::Ended);
    }
    #[test] fn artifact_trigger() {
        assert!(artifact_call_detected(25e6, 8e6));
        assert!(!artifact_call_detected(10e6, 8e6));
        assert!(!artifact_call_detected(25e6, 0.0));
    }
    #[test] fn demo_rows() {
        let m = demo_model();
        assert_eq!(m.rows.len(), 5);
        assert_eq!(m.rows[0].name, "PlayerOne");
        assert!(m.rows[0].is_self);
        assert!((m.rows[0].share_of_top - 1.0).abs() < 1e-9);
        assert!(m.rows[3].dead);
    }
}
