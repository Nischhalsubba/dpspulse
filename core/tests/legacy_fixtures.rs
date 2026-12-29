//! Anonymized legacy fixtures (Strikeglass real-corpus + Live Parser
//! regression matrix lessons): companion-heavy, phased boss, long gap,
//! messy comma names, cast markers, chunked-vs-one-shot equivalence.
//! Synthetic only — no real player names/handles.
use nw_core::{snapshot_detailed_json, Aggregator, EncounterClass};

fn line(t: &str, owner: &str, source: &str, target: &str, power: &str,
        kind: &str, flags: &str, applied: f64, base: f64) -> String {
    let oid = if owner.is_empty() { String::new() }
        else { format!("P[1 {owner}@hero#1]") };
    let sid: String = if source.is_empty() { "*".into() }
        else if source.starts_with("Pet") { "C[9 Pet_Wolf]".into() }
        else { "*".into() };
    let tid: String = if target.starts_with("Boss") { "C[7 Boss_Dragon]".into() }
        else if target.is_empty() { "*".into() }
        else { "C[8 Mob]".into() };
    format!("{t}::{owner},{oid},{source},{sid},{target},{tid},{power},Pn.x,{kind},{flags},{applied},{base}")
}
fn dmg(t: &str, owner: &str, target: &str, power: &str, applied: f64) -> String {
    line(t, owner, "", target, power, "Physical", "", applied, applied)
}
fn feed(lines: &[String]) -> Aggregator {
    let mut a = Aggregator::new();
    for l in lines { a.feed_line(l); }
    a
}

#[test]
fn companion_heavy_folds_to_owner() {
    let lines = vec![
        dmg("26:01:01:10:00:00.0", "Hero", "Mob", "Rapid Strike", 100.0),
        line("26:01:01:10:00:00.5", "Hero", "Pet Wolf", "Mob", "Bash",
             "Physical", "", 300.0, 300.0),
        line("26:01:01:10:00:01.0", "Hero", "Pet Wolf", "Mob", "Bash",
             "Physical", "Critical", 500.0, 250.0),
    ];
    let a = feed(&lines);
    let hero = a.player_by_name("Hero").unwrap();
    assert_eq!(hero.damage, 900.0);
    assert_eq!(hero.hits, 3);
    assert_eq!(a.pets.len(), 1);
    assert!(a.verify().ok, "{:?}", a.verify().mismatches);
}

#[test]
fn phased_boss_and_long_gap_segment() {
    // Boss phase, 30s gap (phase transition), boss again, then trash
    // after a 10-minute idle: 3 encounters, 2 boss (5s gap rule kept;
    // the legacy 15s phase-merge is deliberately NOT ported).
    let mut lines = Vec::new();
    for i in 0..5 {
        lines.push(dmg(&format!("26:01:01:10:00:0{i}.0"), "Hero", "Boss Dragon",
                       "Hindering Strike", 2_000_000.0));
    }
    for i in 0..5 {
        lines.push(dmg(&format!("26:01:01:10:00:3{i}.0"), "Hero", "Boss Dragon",
                       "Hindering Strike", 2_000_000.0));
    }
    lines.push(dmg("26:01:01:10:10:00.0", "Hero", "Mob", "Rapid Strike", 100.0));
    let a = feed(&lines);
    let enc = a.encounters();
    assert_eq!(enc.len(), 3);
    assert_eq!(enc.iter().filter(|e| e.class == EncounterClass::Boss).count(), 2);
    assert!(a.verify().ok);
}

#[test]
fn messy_comma_and_quoted_names() {
    let lines = vec![
        // Comma in owner name, quoted power with comma.
        "26:01:01:10:00:00.0::Hero, The Bold,P[1 Hero@hero#1],,*,Mob,C[8 Mob],\"Mark of the Giant Slayer, Rank 2\",Pn.x,Physical,,1000,500".into(),
        // Indexed CSV re-import prefix.
        format!("42,{}", dmg("26:01:01:10:00:01.0", "Hero", "Mob", "Rapid Strike", 200.0)),
        // Garbage + multiline fragment dropped, never counted.
        "not a log line".into(),
        "\"Heartfelt Barrier".into(),
    ];
    let a = feed(&lines);
    assert_eq!(a.parsed, 2);
    assert_eq!(a.dropped, 2);
    assert_eq!(a.player_by_name("Hero, The Bold").unwrap().damage, 1000.0);
    assert!(a.verify().ok, "{:?}", a.verify().mismatches);
}

#[test]
fn cast_markers_open_rotation_groups() {
    let lines = vec![
        // Resource-spend marker, then its hits fold into the cast group.
        line("26:01:01:10:00:00.0", "Hero", "", "", "Hindering Strike",
             "Power", "", -13.1, 0.0),
        dmg("26:01:01:10:00:00.2", "Hero", "Mob", "Hindering Strike", 1000.0),
        dmg("26:01:01:10:00:00.4", "Hero", "Mob", "Hindering Strike", 500.0),
        // Block drain is a Proc tick, NOT a cast marker.
        line("26:01:01:10:00:01.0", "Hero", "", "", "Block", "Power", "", -6.0, 0.0),
        // Cast with no damage (buff) still records a rotation cast.
        line("26:01:01:10:00:02.0", "Hero", "", "", "Throw Caution",
             "Power", "", -13.1, 0.0),
        // Marker just after first hit upgrades the inferred group.
        dmg("26:01:01:10:00:03.0", "Hero", "Mob", "Thorn Strike", 700.0),
        line("26:01:01:10:00:03.1", "Hero", "", "", "Thorn Strike",
             "Power", "", -18.4, 0.0),
    ];
    let a = feed(&lines);
    let hero = a.player_by_name("Hero").unwrap();
    assert_eq!(hero.cast_markers, 3);
    assert_eq!(hero.damage, 2200.0, "markers never count as damage");
    let casts: Vec<_> = hero.activations.iter().filter(|x| x.cast).collect();
    assert_eq!(casts.len(), 3);
    let hind = casts.iter().find(|x| x.power == "Hindering Strike").unwrap();
    assert_eq!(hind.damage, 1500.0);
    assert_eq!(hind.hits, 2);
    assert!((hind.resource - 13.1).abs() < 1e-9);
    let thorn = casts.iter().find(|x| x.power == "Thorn Strike").unwrap();
    assert_eq!(thorn.damage, 700.0, "upgraded, not duplicated");
    assert!(a.verify().ok);
    let j = snapshot_detailed_json(&a, 1, 0.0);
    assert!(j.contains("\"cast\":true"));
    assert!(j.contains("\"cast_markers\":3"));
    assert!(j.contains("\"state\":\"Derived\""), "rotation evidence");
    assert!(j.contains("\"verification\":{\"ok\":true"));
}

#[test]
fn chunked_vs_one_shot_equivalence() {
    // Live Parser matrix: feeding in arbitrary chunks (line-buffered,
    // as the tailer/WASM paths do) must equal one-shot feeding.
    let mut lines = Vec::new();
    for i in 0..200 {
        let t = format!("26:01:01:10:{:02}:{:02}.0", i / 60, i % 60);
        lines.push(dmg(&t, "Hero", "Mob", "Rapid Strike", 100.0 + i as f64));
        if i % 10 == 0 {
            lines.push(line(&t, "Hero", "", "", "Hindering Strike",
                            "Power", "", -13.1, 0.0));
        }
    }
    let one = feed(&lines);
    let mut chunked = Aggregator::new();
    for chunk in lines.chunks(7) {
        for l in chunk { chunked.feed_line(l); }
    }
    let (a, b) = (one.player_by_name("Hero").unwrap(),
                  chunked.player_by_name("Hero").unwrap());
    assert_eq!(a.damage, b.damage);
    assert_eq!(a.hits, b.hits);
    assert_eq!(a.cast_markers, b.cast_markers);
    assert_eq!(a.activations.len(), b.activations.len());
    assert_eq!(one.encounters().len(), chunked.encounters().len());
    assert!(chunked.verify().ok);
}

#[test]
fn midnight_crossing_stays_monotonic() {
    let lines = vec![
        dmg("26:01:01:23:59:59.0", "Hero", "Mob", "Rapid Strike", 100.0),
        dmg("26:01:02:00:00:01.0", "Hero", "Mob", "Rapid Strike", 100.0),
    ];
    let a = feed(&lines);
    assert_eq!(a.encounters().len(), 1, "2s apart across midnight");
    assert!(a.last_t > a.first_t);
}
