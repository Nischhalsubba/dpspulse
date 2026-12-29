//! Golden tests vs real log + NW Hub numbers (2026-11-22 session).
use nw_core::{Aggregator, EncounterClass, ACTIVATION_CAP};
use std::io::{BufRead, BufReader};

fn load() -> Aggregator {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../user/files/combatlog_2026-11-22_00-00-00_0_bwh8.log"
    );
    let f = std::fs::File::open(path).expect("golden log present");
    let mut agg = Aggregator::new();
    for line in BufReader::new(f).lines() {
        agg.feed_line(&line.unwrap());
    }
    agg
}

#[test]
fn golden_parse_health() {
    let a = load();
    println!("parsed={} dropped={}", a.parsed, a.dropped);
    assert_eq!(a.parsed, 155_198);
    assert_eq!(a.dropped, 22);
}

#[test]
fn golden_players() {
    let a = load();
    for p in a.sorted_players() {
        println!(
            "{} dmg={:.3}B hits={} crit={:.1}% ca={:.1}% heal={:.1}M shielded={:.1}M deaths={}",
            p.name,
            p.damage / 1e9,
            p.hits,
            p.crit_rate() * 100.0,
            p.ca_rate() * 100.0,
            p.healing / 1e6,
            p.shielded / 1e6,
            p.deaths
        );
    }
    let ar = a.player_by_name("Ar-chew").unwrap();
    assert!((ar.damage - 5.09e9).abs() < 0.02e9, "Ar-chew {}", ar.damage);
    assert_eq!(ar.hits, 13_548);
    let korben = a.player_by_name("Korben Dallas").unwrap();
    assert!((korben.damage - 4.63e9).abs() < 0.02e9, "Korben {}", korben.damage);
    let reisen = a.player_by_name("Reisen").unwrap();
    assert!((reisen.damage - 2.68e9).abs() < 0.02e9, "Reisen {}", reisen.damage);
    let thib = a.player_by_name("Thibbledorf Pwent").unwrap();
    assert!((thib.damage - 157.7e6).abs() < 2e6, "Thibbledorf {}", thib.damage);
}

#[test]
fn golden_encounters() {
    let a = load();
    let enc = a.encounters();
    let boss = enc.iter().filter(|e| e.class == EncounterClass::Boss).count();
    let medium = enc.iter().filter(|e| e.class == EncounterClass::Medium).count();
    let trash = enc.iter().filter(|e| e.class == EncounterClass::Trash).count();
    for e in &enc {
        println!("{:?} {:.0}s {:.0}M {}", e.class, e.duration(), e.damage / 1e6, e.top_target);
    }
    println!("encounters={} boss={} medium={} trash={}", enc.len(), boss, medium, trash);
    assert_eq!(enc.len(), 37);
    assert_eq!(boss, 9);
    // NW Hub: medium 20 / trash 8. Our >=5M threshold: report, allow +-1.
    assert!((medium as i64 - 20).abs() <= 1, "medium {medium}");
    assert!((trash as i64 - 8).abs() <= 1, "trash {trash}");
}

/// Extract the numeric value after `"key":` at/after byte offset `from`.
fn num_after(json: &str, from: usize, key: &str) -> f64 {
    let pat = format!("\"{key}\":");
    let i = json[from..].find(&pat).unwrap() + from + pat.len();
    let rest = &json[i..];
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap();
    rest[..end].parse().unwrap()
}

#[test]
fn golden_detailed_snapshot_v2() {
    use nw_core::{snapshot_detailed_json, snapshot_detailed_json_opts, snapshot_json};
    let a = load();
    let v1 = snapshot_json(&a, 1, 0.0);
    let v2 = snapshot_detailed_json(&a, 1, 0.0);
    println!("v1 bytes={} v2 bytes={} ({:.2} MB)", v1.len(), v2.len(), v2.len() as f64 / 1e6);
    if let Ok(path) = std::env::var("NW_DUMP_V2") {
        std::fs::write(path, &v2).unwrap();
    }
    assert!(v1.starts_with("{\"v\":1,"), "v1 head {}", &v1[..40]);
    assert!(!v1.contains("\"detail\""), "v1 stays compact");
    assert!(v2.starts_with("{\"v\":2,"), "v2 head {}", &v2[..40]);
    for key in [
        "\"detail\"", "\"span_s\"", "\"combat_time_s\"", "\"idle_s\"", "\"types\"",
        "\"flags\"", "\"dropped_samples\"", "\"unknown_powers\"", "\"pet_attribution\"",
        "\"pets\"", "\"bucket_s\":5", "\"handle\"", "\"class\"", "\"avg_mult\"",
        "\"max_hit_power\"", "\"in_combat_s\"", "\"healing_powers\"",
        "\"taken_by_source\"", "\"taken_by_type\"", "\"shielding_powers\"",
        "\"death_log\"", "\"timeline\"", "\"activations\"", "\"extra\"",
        "\"start_rel\"", "\"parse_health\"", "\"outcome\"",
        "\"player_deaths\"", "\"entities\"",
    ] {
        assert!(v2.contains(key), "v2 missing {key}");
    }
    assert_eq!(a.parsed, 155_198);
    assert_eq!(a.dropped, 22);
    // Perf: light snapshot (1Hz stream) must be far smaller, same totals.
    let light = snapshot_detailed_json_opts(&a, 1, 0.0, false);
    println!("light bytes={} full bytes={}", light.len(), v2.len());
    assert!(light.contains("\"events\":false"));
    assert!(v2.contains("\"events\":true"));
    assert!(light.len() * 10 < v2.len(), "light {} vs full {}", light.len(), v2.len());
    assert!(light.contains("\"parsed\":155198"));
    assert_eq!(a.dropped_samples.len(), 20);
    assert!(a.dropped_samples.iter().all(|s| s.chars().count() <= 160));
    let players: Vec<_> = a.sorted_players().into_iter().filter(|p| p.damage > 0.0).collect();
    assert_eq!(players.len(), 17, "detail players");
    assert_eq!(a.encounters().len(), 37);
    println!(
        "detail players={} pets={} (split total {}) types={} flags={} span={:.1}",
        players.len(), a.pets.len(), players.len() + a.pets.len(),
        a.types.len(), a.flags.len(), a.last_t - a.first_t
    );
    let ar = a.player_by_name("Ar-chew").unwrap();
    assert!(ar.handle.starts_with('@') && ar.handle.len() > 1, "handle parsed");
    assert_eq!(ar.key(), nw_core::player_key(&ar.name, &ar.handle));
    assert!(a.players.contains_key(&ar.key()));
    assert!(ar.rescope_exact(), "golden parse under raised caps: dropped raw={} act={} amt={}", ar.raw_hits_dropped, ar.activations_dropped, ar.amount_events_dropped);
    assert_eq!(ar.raw_hits.len() as u64, ar.hits, "all raw hits retained");
    let heal_sum: f64 = ar.heal_events.iter().map(|e| e.amount).sum();
    assert!((heal_sum - ar.healing).abs() < 1.0, "timestamped healing reconciles");
    let taken_sum: f64 = ar.taken_events.iter().map(|e| e.amount).sum();
    assert!((taken_sum - ar.incoming).abs() < 1.0, "timestamped taken reconciles");
    assert_eq!(ar.damage.round() as i64, 5_084_690_794);
    assert_eq!(ar.hits, 13_548);
    assert_eq!(ar.deaths, 16);
    assert_eq!(ar.death_log.len(), 16);
    assert_eq!(ar.power_stats.len(), 34, "Ar-chew Damage Out powers");
    assert!(!ar.max_hit_power.is_empty());
    let buckets = ((a.last_t - a.first_t) / 5.0).floor() as usize + 1;
    println!(
        "Ar-chew class-powers={} activations={} timeline_buckets={} avg_mult={:.4} max_hit={:.0} ({}) crit={:.4} ca={:.4}",
        ar.power_stats.len(), ar.activations.len(), buckets, ar.avg_mult(),
        ar.max_hit, ar.max_hit_power, ar.crit_rate(), ar.ca_rate()
    );
    assert!(ar.activations.len() <= ACTIVATION_CAP); // Proc/Unknown included
    // Detail-player Ar-chew numbers straight out of the JSON.
    let at = v2.find("\"name\":\"Ar-chew\",\"handle\"").unwrap();
    assert_eq!(num_after(&v2, at, "damage") as i64, 5_084_690_794);
    assert_eq!(num_after(&v2, at, "hits") as i64, 13_548);
    assert_eq!(num_after(&v2, at, "deaths") as i64, 16);
    assert!((num_after(&v2, at, "crit_rate") - 0.464).abs() < 0.001);
    assert!((num_after(&v2, at, "ca_rate") - 0.450).abs() < 0.001);
    let in_combat = num_after(&v2, at, "in_combat_s");
    let combat_dps = num_after(&v2, at, "combat_dps");
    println!("Ar-chew in_combat_s={in_combat} combat_dps={combat_dps} encounters={}",
        num_after(&v2, at, "encounters"));
    assert!(in_combat > 0.0 && (combat_dps - ar.damage / in_combat).abs() < 2.0);
    // Korben / Reisen anchors.
    assert_eq!(a.player_by_name("Korben Dallas").unwrap().hits, 17_423);
    assert_eq!(a.player_by_name("Reisen").unwrap().hits, 8_188);
}

#[test]
fn golden_cast_markers_and_verifier() {
    let a = load();
    let markers: u64 = a.sorted_players().iter().map(|p| p.cast_markers).sum();
    let cast_acts: usize = a.sorted_players().iter()
        .map(|p| p.activations.iter().filter(|x| x.cast).count()).sum();
    println!("cast_markers={markers} cast_activations={cast_acts}");
    assert!(markers > 5_000, "golden log is marker-rich: {markers}");
    assert!(cast_acts > 5_000);
    let v = a.verify();
    println!("verify ok={} checks={} mismatches={:?}", v.ok, v.checks, v.mismatches);
    assert!(v.ok, "dual verifier must agree on golden: {:?}", v.mismatches);
    // Totals unchanged by markers (golden exact).
    let ar = a.player_by_name("Ar-chew").unwrap();
    assert_eq!(ar.hits, 13_548);
}
