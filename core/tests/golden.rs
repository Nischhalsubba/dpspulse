//! Golden tests vs real log + NW Hub numbers (2026-11-22 session).
use nw_core::{Aggregator, EncounterClass};
use std::io::{BufRead, BufReader};

fn load() -> Option<Aggregator> {
    let path = std::env::var("DPSPULSE_GOLDEN_LOG").ok()?;
    let f = std::fs::File::open(path).ok()?;
    let mut agg = Aggregator::new();
    for line in BufReader::new(f).lines() {
        agg.feed_line(&line.unwrap());
    }
    Some(agg)
}

#[test]
fn golden_parse_health() {
    let Some(a) = load() else { return };
    println!("parsed={} dropped={}", a.parsed, a.dropped);
    assert_eq!(a.parsed, 155_198);
    assert_eq!(a.dropped, 22);
}

#[test]
fn golden_players() {
    let Some(a) = load() else { return };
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
    let sorted = a.sorted_players();
    assert!((sorted[0].damage - 5.09e9).abs() < 0.02e9);
    assert_eq!(sorted[0].hits, 13_548);
    assert!((sorted[1].damage - 4.63e9).abs() < 0.02e9);
    assert!((sorted[2].damage - 2.68e9).abs() < 0.02e9);
}

#[test]
fn golden_encounters() {
    let Some(a) = load() else { return };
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
