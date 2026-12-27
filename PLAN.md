# Neverwinter Live Combat Tracker — v1 Plan (Local Only)

Decision (2026-12-27): **Local only first — Rust native overlay + web UI, no server.**
Priorities: live data, most accurate data, very low RAM, snappy app.
Cloud relay / shareable live link = phase 2, explicitly out of v1.

## Architecture

```
                        ┌─► Native overlay (egui, always-on-top, click-through toggle)
Combat log (tailed) ─► Rust companion ─► parse + aggregate ─┤
                                                            └─► ws://127.0.0.1:<port> ─► Web UI live dashboard

Uploaded .log ─► Web UI ─► same Rust parser core compiled to WASM ─► same dashboard
```

One Rust parser core crate, compiled native (companion) and to WASM (web upload).
Identical numbers on overlay, live web, and uploaded-log report — by construction.

## Components

1. **core/** — pure Rust, no OS calls (WASM-safe)
   - Line parser: timestamp, source/owner/target (+IDs `P[...]`/`C[...]`/`*`),
     power, power ID, damage type, flags, applied magnitude, base magnitude.
     Names may contain commas → anchor on ID brackets, never naive CSV split.
   - Rules: applied magnitude counts; `HitPoints` + negative = healing;
     `Power`/`Null` + `ShowPowerDisplayName` = display-only, excluded from damage;
     companion/summon damage attributed to owner; shields tracked separately.
   - Aggregator: incremental, O(new lines). Per-player damage/healing/incoming,
     hits, crit %, flank/CA %, per-power breakdown, 1s buckets (ring buffer),
     encounter segmentation (idle-gap timeout, configurable, default 10s).
   - No raw-event retention in RAM; aggregates + ring buffers only.
     The log file is the replayable source of truth.
2. **companion/** — native Rust binary (Windows first)
   - Auto-detect newest `combatlog_*.log` in `Neverwinter/Live/logs/GameClient/`
     (folder picker fallback), tail appended bytes only (offset + partial-line
     buffer), auto-switch on new log file, watcher + 100ms poll fallback.
   - egui overlay: party DPS ranking, encounter timer, own HPS/crit/CA,
     parse-health indicator. Repaint only on new data (4–10 Hz snapshots).
   - Local WebSocket server: bind `127.0.0.1` only, pairing code shown in
     overlay, Origin allowlist (our web origin), read-only stream.
3. **web/** — dashboard (upload + live modes, same screens)
   - Upload: parse locally in browser via WASM core. No server upload.
   - Live: connect to companion WS; user grants Chrome Local Network Access
     permission once; enter pairing code.
   - Screens: live meter, player drill-down (powers, crit/CA, incoming),
     rolling DPS graph, encounter history, parse health.

## Live protocol (companion → web, 4 snapshots/sec)

```json
{
  "v": 1, "seq": 1234, "type": "snapshot",
  "encounter": { "id": 7, "name": "Valkariel, the Corrupted",
                 "started_at": "...", "elapsed_s": 83.4, "state": "active" },
  "players": [
    { "id": "P[...]", "name": "...", "damage": 1234567, "dps": 14800,
      "active_dps": 16200, "healing": 0, "hps": 0, "incoming": 54321,
      "hits": 210, "crit_rate": 0.41, "ca_rate": 0.33, "share": 0.27,
      "top_powers": [ { "name": "...", "damage": 456789, "hits": 40 } ] }
  ],
  "buckets_1s": [ { "t": 82, "party_damage": 98765 } ],
  "parse_health": { "lines_per_sec": 64, "unknown_lines": 0, "errors": 0 }
}
```

Plus `encounter_end` full summary and `hello` (parser version, pairing state).
Aggregates only — raw hits stay local; drill-down served on request by companion.

## Accuracy strategy

- Golden tests: fixed logs → expected totals, in CI for core (native + WASM).
- Cross-check same log against Strikeglass and ACT; every disagreement
  explained or fixed before release.
- Both elapsed DPS and Active DPS shown, labelled.
- Parse-health (unknown lines %) visible live — a new game mod breaking the
  format is obvious immediately, never silent wrong numbers.

## Performance targets (acceptance criteria)

- Companion RAM < 60 MB, ~0 CPU between fights, installer < 10 MB.
- Log-line → overlay/web update < 250 ms after the game flushes to disk
  (game flush rate is the floor; we measure and display it honestly).
- 1M-line recorded log parses in web upload without freezing UI (worker).

## Milestones

- M1: Core parser + aggregator + golden tests (synthetic log first:
  1,520 lines, 7 sources, types Physical/Radiant/Cold/Necrotic/Arcane/
  HitPoints/Power/Null, flags Critical/Flank/DoT/ShowPowerDisplayName).
- M2: Companion tailer + local WS + snapshot protocol; replay mode
  (feed a recorded log at 1x/10x speed to simulate live).
- M3: egui overlay (meter, timer, parse health, pairing code, click-through).
- M4: Web dashboard — upload (WASM) + live (WS) modes.
- M5: Windows packaging, RAM/latency measurement on real PC, accuracy
  cross-check vs Strikeglass/ACT on real logs.

## Blockers / needed from Nischhal

1. **One real combat log** from your PC (5+ min fight, ideally a dungeon/trial
   with companions) — synthetic log proves format, real log proves accuracy.
2. Windows PC for overlay/live testing (borderless/windowed mode; exclusive
   fullscreen blocks any overlay).
3. Name/branding: extend Strikeglass, or new product name?
4. Encounter split timeout default (proposed 10s idle) and overlay metrics
   you personally glance at most.
