//! Parse benchmark: `cargo run --release --example bench -- <log>`
//! Prints lines, wall ms, lines/sec, encounters, peak RSS (Linux).
use std::io::{BufRead, BufReader};
fn main() {
    let path = std::env::args().nth(1).expect("usage: bench <combatlog>");
    let f = std::fs::File::open(&path).expect("open log");
    let mut agg = nw_core::Aggregator::new();
    let t0 = std::time::Instant::now();
    let mut lines = 0u64;
    for line in BufReader::with_capacity(256 * 1024, f).lines() {
        agg.feed_line(&line.expect("line"));
        lines += 1;
    }
    let encs = agg.encounters();
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    let rss_kb = std::fs::read_to_string("/proc/self/status").ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM"))
            .and_then(|l| l.split_whitespace().nth(1)).map(|v| v.to_string()))
        .unwrap_or_else(|| "n/a".into());
    let (b, m, t) = encs.iter().fold((0, 0, 0), |(b, m, t), e| match e.class {
        nw_core::EncounterClass::Boss => (b + 1, m, t),
        nw_core::EncounterClass::Medium => (b, m + 1, t),
        nw_core::EncounterClass::Trash => (b, m, t + 1),
    });
    println!("lines={lines} parsed={} dropped={} encounters={} (boss={b} medium={m} trash={t})",
        agg.parsed, agg.dropped, encs.len());
    println!("wall_ms={ms:.1} lines_per_sec={:.0} peak_rss_kb={rss_kb}",
        lines as f64 / (ms / 1000.0));
    for e in encs.iter().filter(|e| e.class == nw_core::EncounterClass::Boss).take(3) {
        println!("boss: {} +{} mob types, top mobs: {}", e.top_target, e.extra,
            e.targets.iter().take(3)
                .map(|t| format!("{} {:.0}", t.type_label(), t.damage))
                .collect::<Vec<_>>().join(", "));
    }
}
