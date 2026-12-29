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

## Learned, not ported yet (ranked)

1. **Cast markers**: negative `Power`-type rows are resource-spend
   cast markers (e.g. Penetrating Arrows −18.36). Strikeglass treats
   explicit Encounter markers as direct rotation evidence vs inferred
   1s grouping. DPSPULSE activations are still inferred from damage
   hits; using markers would make rotation/cooldown timing exact
   where markers exist. Biggest accuracy win available.
2. **Evidence states** (Strikeglass accuracy contract):
   Exact / Derived / Inferred / Partial / Unknown labels per metric,
   "Why this number?", taxonomy coverage %, silent caps forbidden.
   DPSPULSE already labels approx/detected and cap overflow; a
   per-metric evidence label in Diagnostics is the next step.
3. **Dual-engine verifier in production**: Strikeglass blocks
   publication when its shadow engine disagrees. DPSPULSE could run
   a cheap shadow check on parse completion and surface mismatch in
   Diagnostics instead of silently trusting aggregates.
4. **Support-effect provenance catalog** (70+ effects with source +
   game-data snapshot date) and artifact-window / boss-effects
   engines — richer than DPSPULSE's debuff approximation.
5. **Real-corpus anonymized fixtures** (companion-heavy, phased boss,
   long-gap, messy comma) as a release gate beside the golden log.
6. **Privacy-egress + performance-budget regressions** in CI
   (Strikeglass scripts); Live Parser's chunked-vs-one-shot
   equivalence and rotation/file-truncation matrix.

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
