# DPSPULSE vs NW Hub — feature registry (double-checked 2026-12-28)

Basis: NW-HUB-CLONE-SPEC.md, 40 grouped entries. B=built, P=partial/approx, M=missing.
Audited native `gui/src/dashboard.rs`, web `openui/m4.jsx`, shared `core/`.

| Surface | Built | Partial | Missing | Total |
|---|---:|---:|---:|---:|
| Native exe (egui) | 8 | 27 | 5 | 40 |
| Web (OpenUI) | 19 | 20 | 1 | 40 |
| Integration/differentiators | 4 | 4 | 0 | 8 |

## Native missing (5)
Dark/light toggle (light-only OpenUI), left-nav accordion (top pill tabs),
fewer-tabs toggle, Compare focus-chip rescope, player focus-chip rescope.

## Native partial highlights (honest)
Split Pets separate list (owners not reduced, pet rows not clickable);
rotation no debuff glow/window (not in log), Proc/Unknown chips dead,
scroll-pan not drag; Compare only timeline+category subtabs (no
Activations/Powers/Per-Encounter); Timeline latest-60 activations (no
DPS/Buff toggle, heatmap, usage freq, raw-hits drilldown); Damage Out no
category click-filter/row tooltip; Healing/Shielding top-12 lists (no
chart/CSV); Timing best-observed-multiplier ceiling, not NW Hub ±15s
debuff-window model, no Include-Encounter toggle; Deaths log only (no
incoming timeline/red badge); Encounters segment rows not click-filter;
Diagnostics no 8 accordions/bundle; Combat DPS denominator = all
encounter time (web detail = player-active in-combat) — one labelled
denominator still to choose; player keyed by name only (handle stored);
activations capped 4,000/player, categorized only; power DB mined from
golden log, sparse Artifact/Mount/Belt; no wipe/kill labels.

## Built native (8)
Top tabs with counts; Compare KPI cards; Positioning CA stats; parser
counted-damage rules (shared core, golden-exact); Dashboard + segment
modes; Overview Top-8 powers; Damage Taken by source AND by type; Other.
Plus this pass: sortable Party columns + party total footer, Pets
Included toggle, Simulator handoff copy, unknown-powers diagnostics.

## Web missing (1)
Left-nav accordion. Web partials: dark default (defaults light),
rotation small-multiples approximation, Timing approximation, focus
rescope zeroes healing/taken/shield breakdowns, heatmap 12 windows.

## Integration verdict
Single exe: YES — native dashboard in-process, companion tailer + local
WS/dashboard server threads in-process, overlay = same-process viewport,
browser only on Open Web Sync / optional local dashboard click.
Web sync: pairing code + origin allowlist (localhost origins allowed),
1Hz detailed snapshots. WASM upload: same Rust core in browser worker.
Live-from-now default, folder auto-switch, encounter compaction >120k
events. Native and web are separate UI implementations over one parser
core — numbers match by construction except Combat DPS denominator
definition above.
