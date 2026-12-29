# Legacy audit: Strikeglass + Neverwinter Live Parser vs DPSPULSE

Audited 2026-12-29 against the private repos
`Nischhalsubba/Neverwinter-combatlog` (Strikeglass, live at
neverwinter-combatlog.hinischalsubba.workers.dev) and
`Nischhalsubba/neverwinter-live-parser` (Electron/React).

## Ported now (core, golden-exact preserved)

1. **Full-date monotonic timestamps** (Strikeglass parser-regression).
   DPSPULSE used seconds-since-midnight, which wraps at 00:00 — a 24h
   log crossing midnight produced negative spans/gaps. Now
   `YY:MM:DD:HH:MM:SS.t` parses to epoch seconds (days-from-civil),
   monotonic across midnight/month/year, with range validation.
2. **Indexed CSV row prefix** (`42,26:04:15:...`) accepted on
   re-import (Strikeglass parser-regression).
3. **Immune guard**: positive `Immune` rows never count as damage
   (Strikeglass accuracy contract; no-op on the golden log, where
   Immune rows carry 0 applied).
4. **Out-of-order rows** no longer shrink an encounter segment
   (Strikeglass messy real-corpus fixtures / Live Parser regression
   matrix).
5. **Independent recomputation test**: shadow totals recomputed from
   raw lines must match aggregator totals (test-side version of
   Strikeglass's dual-engine verifier).

Verified: core 21/21 unit + 4/4 golden, companion 18/18.

## Ported 2026-12-29 (merge-best, user-approved; then archive old repos)

1. **Cast markers**: negative `Power`-type resource-spend rows in
   cast-slot categories open cast-flagged rotation activations
   (hits fold in; marker-after-hit upgrades; Block/Proc drains
   excluded). Golden: 9,591 markers / 9,591 cast activations, totals
   unchanged. UI: indigo ring + hover + lane-summary recorded casts.
2. **Evidence states / "Why this number?"**: per-metric
   Exact/Derived/Inferred/Partial/Unknown computed from the parse
   (rotation state from marker coverage, category coverage %,
   cap-overflow Partial, boss HP Unknown), in Diagnostics +
   snapshot/diagnostics JSON.
3. **Dual-engine verifier in production**: shadow engine re-derives
   damage/hits/healing with independently written rules;
   `verify()` (52 checks on golden, ok) surfaces in Diagnostics,
   snapshot JSON, and the shareable diagnostics txt (counts only).
4. **Anonymized fixtures** (`core/tests/legacy_fixtures.rs`):
   companion-heavy, phased boss, long gap, messy comma/quoted,
   cast markers, chunked-vs-one-shot, midnight crossing.

Verified: core 21 unit + 5 golden + 6 fixtures, companion 18/18.

## Learned, not ported yet (ranked)

1. **Support-effect provenance catalog** (70+ effects with source +
   game-data snapshot date) and artifact-window / boss-effects
   engines — richer than DPSPULSE's debuff approximation.
2. **Privacy-egress + performance-budget regressions** in CI
   (Strikeglass scripts); Live Parser rotation/file-truncation matrix
   (chunked-vs-one-shot now ported as a fixture).

## Deliberately not ported

- **Physical-only damage** (Strikeglass canonical contract): would
  undercount vs NW Hub — e.g. Power at Any Cost rows are `Poison`
  type (207 rows on the golden log) and are included in NW Hub
  totals DPSPULSE matches exactly.
- **15s same-boss phase merge**: DPSPULSE's 5s gap matches NW Hub's
  37-encounter golden segmentation; merging would diverge.
- **NW Hub-extracted icon sets** in Live Parser (`app/public/nw-hub/`):
  no bulk-copying NW Hub assets without permission; DPSPULSE keeps
  wiki-art icons with credit.
- Electron shell / layered JS UI: superseded by Tauri + OpenUI.
