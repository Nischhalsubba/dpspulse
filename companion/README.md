# nw-companion (M2)
Zero-dependency Rust: log tailer + localhost WebSocket snapshots + replay.
Hand-rolled RFC6455 WS server, SHA-1/base64 handshake, manual JSON. Binds 127.0.0.1 only.

## Run
- Live: `nw-companion --folder "Neverwinter/Live/logs/GameClient" [--port 17321] [--origin https://your-web-origin]`
- Replay: `nw-companion --replay combatlog_....log --speed 10` (1/10/100)
Prints pairing code; web connects `ws://127.0.0.1:<port>/?code=<code>`.
Wrong code or non-allowlisted Origin -> 403. Snapshot JSON v1 at 4x/sec
(seq, encounter, players damage/dps/combat_dps/healing/hps/incoming/shielded/
hits/crit_rate/ca_rate/deaths/share/top_powers, parse_health lines_per_sec/parsed/dropped).
Tail: newest combatlog_*.log, 100ms poll, byte offset, partial-line buffer,
auto-switch on rotation, truncation reset.

## Tests (3/3 pass, release)
RFC6455 accept vector; replay real 155,220-line log -> parsed 155,198 dropped 22,
PlayerOne 5.085B/13,548 hits via WS snapshot; pairing+origin rejection; tail partial-line.
Binary 498KB stripped. RSS ~29.7MB during 100x replay (replay holds log text; tail mode lower).
