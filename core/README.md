# nw-core (M1)
Pure Rust, zero dependencies, no OS calls (WASM-safe).
- `parse_line`: owner-first, commas in names, quoted fields, scientific floats, multiline drop-count.
- `Aggregator`: applied damage, owner attribution (pets folded), Infection/Modifiers no-target excluded, Power at Any Cost included, Retaliate excluded (reconciles NW Hub), healing/shield/crit/CA/deaths, encounters 5s gap boss/medium/trash, parse health.
- Golden tests: `cargo test` (real 2026-11-22 log). 7/7 pass: parsed 155198 dropped 22, PlayerOne 5.085B/13548 hits, PlayerTwo 4.626B, PlayerThree 2.681B, encounters 37 (9/20/8).
