# Neverwinter Live Tracker — Overlay + Web UI Design v1

Design-first pass, 2026-12-27. Prototype: `prototype.html` (interactive,
real data from the 2026-11-22 log). Benchmark: NW Hub parser engine rules
(see NW-HUB-ENGINE.md) + live overlay they don't have.

## Design principles

1. **Glanceable in 0.5s mid-fight.** Overlay answers: am I top? how far
   behind/ahead? is artifact call up? Nothing else earns pixels live.
2. **Numbers never lie.** DPS and Combat DPS always labelled with their
   denominator; one consistent definition everywhere (fixing NW Hub's
   2.0M vs 2.2M inconsistency). Parse-health dot shows dropped/unmapped
   counts so wrong numbers are visible, never silent.
3. **Real data only.** Every number in the prototype is from the user's
   actual log. No lorem, no invented players.
4. **Low RAM is a design constraint.** Overlay repaints on snapshot
   (4 Hz), bars animate via width only, no blur/shadows in egui build,
   system font stack, <60 MB companion target.
5. **Identity:** frost + ember — Jotunskar ice blue `#7dd3fc` / deep navy
   surfaces, ember orange `#ff6e28` for artifact call + self highlight.
   Matches user's dark canvas + blue/orange identity without copying
   NW Hub's generic dark theme.

## Overlay (Rust egui, always-on-top, borderless/windowed)

Sizes: Compact 300×~190 (5p) · Trial 300×~330 (10p) · Expanded 380 wide
with crit/CA/deaths columns. Opacity slider 40–100%, click-through toggle,
lock position, hotkey show/hide.

Anatomy (top→bottom):
- Header: encounter name + timer + state pill (LIVE / ENDED / WIPE?) +
  parse-health dot (green/amber/red) + pairing code when web not linked.
- Artifact-call banner (appears on party artifact/mount burst detection):
  ember strip "ARTIFACT CALL · 8.2s" with countdown bar. This is the
  killer live feature NW Hub can't do.
- Rows: rank, class icon, name (self row ember-tinted + "YOU" tag),
  damage bar (share of top), Combat DPS primary, total damage secondary.
  Dead player row dims + skull + death timer.
- Footer: party DPS, your crit%/CA% micro-stats, lines/sec, RAM.

Interactions: drag header to move; right-click menu (metrics toggle
DPS/Combat DPS/Healing/Incoming, split pets, opacity, click-through,
reset encounter); scroll = encounter history (last 5, read-only);
double-click row = pin player detail mini-card.

States: waiting-for-log (folder picker + /combatlog 1 hint), idle
between fights (last encounter summary, dimmed), live, encounter ended
(summary flash 5s), parse warning (amber dot + dropped count).

## Web UI (upload WASM + live WebSocket, same dashboard)

Layout: left rail (Live, Upload, Encounters, Players, Compare,
Diagnostics, Settings) · top bar (log/session name, lines parsed,
parse-health, pairing status) · main canvas.

Views:
- **Live:** encounter header + timer, party table (sortable, Split Pets),
  DPS-over-time chart with artifact-call shading, rotation lanes
  (simplified NW Hub style), deaths feed.
- **Upload:** drop zone, progress bar with cancel, privacy line
  ("parsed in your browser — file never leaves this device"), how-to
  with actual log folder path (NW Hub omits this).
- **Encounters:** Boss/Medium/Trash filter chips, cards with duration,
  party damage, player count, wipe/kill badge (our addition — Kill flag
  on boss + party deaths heuristic, labelled as detected).
- **Player detail:** Overview cards, Damage Out table with category
  shares + paw-flag pet powers, Healing, Damage Taken, Shielding,
  Timing (debuff-window effectiveness, with proc-scoring caveat shown),
  Positioning (CA effectiveness), Deaths. CSV export per table.
- **Compare:** 2+ players, DPS timeline overlay, category totals,
  per-encounter table. Focus-encounter chips re-scope everything.
- **Diagnostics:** dropped lines, unmapped powers, pet attribution,
  class-detection evidence, flag counts — transparency as a feature.

## Tokens

- Surface `#0b1220`, panel `#111a2e`, border `#1e2a44`, text `#e6edf7`,
  muted `#8fa3bf`, frost `#7dd3fc`, ember `#ff6e28`, heal `#34d399`,
  danger `#f87171`, warn `#fbbf24`.
- Type: system sans for UI, tabular-nums for all metrics; overlay 12px
  rows / 11px footer; web 13px table / 28px stat numbers.
- Radius 10px panels, 6px rows; bars 4px height, frost gradient,
  self bar ember.
- Motion: 120ms bar width transitions, banner slide-in 160ms,
  respects reduced-motion; overlay egui build: no animation except
  banner countdown (RAM/CPU discipline).

## Open design decisions for user

1. Overlay default metric: Combat DPS (recommended) vs total damage.
2. Artifact-call banner: always vs only when your artifact is ready
   (readiness not in log — would be timer-based estimate, labelled).
3. Name/branding: extend Strikeglass vs new name (affects logo/header).
4. Web UI density: NW Hub-like dense tables vs roomier cards.

## OpenUI Dashboards evaluation (2026-12-27, user request)

OpenUI (thesysdev/openui, MIT core) is generative UI: an LLM streams
OpenUI Lang, renderer draws only registered components. Dashboard library
(@openuidev/dashboard-library) has 46 components: Dashboard/Section/Row/
Card, FilterBar + chip/select/date filters, Kpis/Kpi/Trend/Progress,
Table, TimeSeries, Bars/Leaderboard/Dumbbell, Donut/SegmentedBar,
StatusTimeline, etc. Visual style: light warm off-white, white cards,
hairline borders, 16-24px radius, KPI row with deltas, filter pills,
dense 10-12px labels, one accent color per dashboard.

Decision: adopt OpenUI design language + component taxonomy for the WEB
UI (prototype v2), keep overlay dark/glanceable for in-game use.
Do NOT adopt LLM-generated layout at runtime in v1: it needs an API key,
model calls, and a server — conflicts with local-only, low-RAM, exact-
numbers goals. Phase-2 option: "Ask" mode where a model composes custom
views from our registered components over the same local data tools,
with sources shown (OpenUI's share/inspect pattern).
