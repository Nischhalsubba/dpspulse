# DPSPULSE vs NW Hub — feature registry (recount 2026-12-28, native completion pass)

Basis: NW-HUB-CLONE-SPEC.md, 40 grouped entries. B=built, P=partial/approx, M=missing.

| Surface | Built | Partial | Missing | Total |
|---|---:|---:|---:|---:|
| Native exe (egui) | 32 | 8 | 0 | 40 |
| Web (OpenUI) | 19 | 20 | 1 | 40 |
| Integration/differentiators | 4 | 4 | 0 | 8 |

## Native built this pass
Dark/light toggle; fewer-tabs (+4 top / +7 detail); Compare + player focus-chip
rescope; Split Pets owners reduced + pet rows clickable to pet detail;
rotation drag-pan/Ctrl-zoom/Shift-pan, Proc/Unknown/DoT chips, debuff
approx bands+glow labelled; Compare Activations/Powers/Per-Encounter
subtabs; Timeline DPS|Buffs(approx), full activations, heatmap top-15,
usage frequency, raw-hits drilldown; Damage Out category filter + row
tooltip; Healing/Shielding full tables+chart+CSV; Timing Include-Encounter
toggle + ±15s to approx windows; Deaths red badge + incoming timeline;
Encounters checkbox multi click-filter + banner/Clear; Diagnostics 8
accordions + JSON + improvement bundle; Kill/Wipe detected labels;
Combat DPS one denominator everywhere (damage / player in-combat
encounter time, span fallback dummy) in native, web v1 and v2.

## Native partial (8, honest)
1. Left-nav is compact rail alternative, not NW Hub full accordion tree.
2. Focus/encounter-filter rescope of healing/taken/shielding breakdowns
   whole-parse (no timestamps in core), labelled; exact only archived.
3. Rotation debuff glow/window = multiplier approximation — debuffs are
   NOT in the log, NW Hub model cannot be reproduced exactly.
4. Timing potential/missed vs approx windows, not NW Hub debuff model.
5. Raw hits capped last 3,000/player; activations cap 20,000/player —
   very long logs window rescope/heatmap approx, labelled.
6. Power DB mined from golden log; sparse Artifact/Mount/Belt, some
   icons initials-fallback.
7. Player keyed by name only (handle stored/displayed).
8. Kill/Wipe is detected inference from Kill flags/deaths, not a log field.

## Impossible / not in log
True debuff windows/glow, cooldowns, class/role, item level, boss HP% —
not present in combat log; approximations labelled, never claimed exact.

## Verified
Core 13 unit + 4 golden pass (155,198 parsed / 22 dropped, 37 encounters
exact). GUI 25 tests pass. Native window not visually QA'd in this
environment — screenshots are labelled mock renders; user exe test decides.
