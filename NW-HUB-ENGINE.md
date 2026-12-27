# NW Hub Log Parser — Engine Reverse-Engineering

Method: uploaded the user's real 2026-11-22 log (155,220 lines, 24 MB) to
nw-hub.com/logparser on 2026-12-27 with his permission; behavioral
observation of every view + reconciliation against our independent
applied-damage analysis. No source copied.

## Processing model

- Parse progress % with cancel, results in seconds, URL never changes, no
  share link / result ID, instant tab/filter responses → consistent with
  in-browser worker parsing (site never states local vs server).
- Diagnostics tab exposes internals: raw 155,221 lines, parsed 155,198,
  dropped 22 (the 11 multiline `"Heartfelt Barrier\n"` records), log span
  68m09s, combat time 43m27s, idle 24m41s, encounters 37
  (boss 9 / medium 20 / trash 8). Expandable: Dropped Lines, Unmapped
  Powers, Pet Attribution, Damage Types, Flags, Class Detection evidence.
  → They keep a power-name mapping database and track unmapped powers.

## Aggregation rules (verified against our numbers)

- Players keyed by character+handle (17 across multiple parties/runs;
  same handle on two characters = two rows).
- Pet/companion/summon damage folded into owner by default; Split Pets
  toggle inserts 16 pet rows (33 total) and reduces owners accordingly.
- Damage = applied magnitude; no-target `Infection`/`Modifiers` procs
  excluded, no-target `Power at Any Cost` included → power-level
  include/exclude list. Hit counts reconcile exactly under this rule.
- Class inferred from power dictionary; unknown = `?`.
- Power categories: Encounter / At-Will / Daily / Artifact / Mount / Belt /
  Pet / Proc — requires a maintained power DB (name → category, class).
- Duration = first-to-last hit (wall clock, idle included).
  DPS = damage / wall-clock. Combat DPS = damage / sum of encounter
  durations the player was active in. In-Combat Time shown separately.
- Crit Rate / Flank Rate from flags over counted hits
  (PlayerOne 46.4% / 45.0%; ours 46.2/44.8 before proc exclusion).

## Encounters

- Split on 5-second inactivity gap in combat activity.
- Classified Boss (9) / Medium (20) / Trash (8) by enemy type/damage/
  duration thresholds; medium/trash hidden until toggled.
- Named by top enemies by damage taken, `+N` for extra types.
- No wipe/kill distinction — repeated Herleifr cards (3m11, 1m0, 6m48,
  6m6) look identical whether wipe or kill.
- Opening an encounter re-scopes Players + Party Rotation to it
  (filter banner, clear to restore). Focus chips do the same inside
  player detail and Compare.

## Player detail

Tabs: Overview, Damage Out, Healing, Damage Taken (default);
Timeline & Powers, Shielding, Timing, Positioning, Other, Deaths (niche).
- Overview cards: total damage, DPS, Combat DPS, duration, in-combat
  time, hits, crit/flank rate, max hit + power, encounters, healing,
  damage taken, shielded. Top powers with % share; pet powers paw-flagged.
- Damage Out: 34-power table (category, damage, %, hits, crit%, CA%,
  avg, max), category share chart, CSV export. Healing / Damage Taken /
  Shielding similar tables + CSV.
- Timeline & Powers: DPS-over-time chart (peak ~25M), buff/debuff overlay
  toggle, 9,586 power activations with category filters, rotation heatmap.
  No buff/debuff uptime % table exists in current UI.
- Timing (debuff effectiveness): damage inside ±15s debuff windows vs
  potential — PlayerOne 66.9%, 864.3M actual vs 1.3B potential, 428.5M
  missed; per-cast table (Daily/Mount default, 237 rows).
- Positioning (CA effectiveness): CA-eligible damage only (~3.2B of 5.1B,
  pet damage largely excluded); non-flankable procs still scored at 0%.
- Deaths: explicit table (PlayerOne 16) with time, encounter, killer.
- "Open in Simulator" hands the player to their Rotation Simulator.

## Party Rotation / Compare

- Rotation: one lane per character, power-activation markers sized by
  damage, colored for Combat Advantage / Crit / Deflected, debuff-window
  green columns + per-cast debuff glow; category show/hide toggles
  (at-wills off by default), DoT tick spreading, zoom/pan.
  Activations (PlayerOne 499) count categorized casts only, vs 9,586 raw
  power events in Timeline.
- Compare: select 2+ rows → summary cards, Focus chips, pets toggle,
  CSV, sub-tabs DPS Timeline / Category Totals / Activations / Powers /
  Per-Encounter. Whole-log totals unless a Focus encounter is chosen.

## Anomalies / weaknesses we can beat

1. Combat DPS inconsistent between views: PlayerOne 2.0M (Party) vs 2.2M
   (Overview) — different encounter-duration denominators.
2. Short appearances: Bert DPS 1.2M > Combat DPS 1.0M (full encounter
   duration credited vs 17s first-to-last span).
3. Parsed-line count off by one vs its own Diagnostics arithmetic.
4. Timing/Positioning headline %s depressed by scoring procs that cannot
   flank / excluding pet damage without saying so up front.
5. No wipe/kill labels, no share link, no live mode, no overlay,
   no stated local-vs-server privacy, how-to page doesn't say where the
   log file lives.
6. Damage Taken (215.3M for PlayerOne) exceeds HP damage + shielded
   (73M + 67M) — definition unstated, likely includes pet/overkill/base.

## What to adopt for our engine

- 5s encounter gap (configurable), boss/medium/trash classification,
  encounter naming by top enemies, Focus-style re-scoping.
- Power DB: name → category/class/include-exclude; unmapped-power
  diagnostics + parse-health visibility (matches our accuracy plan).
- DPS + Combat DPS both shown, but with ONE consistent denominator
  definition everywhere, labelled.
- Split-pets toggle, paw-flag pet powers, deaths table, debuff-window
  timing and CA positioning as post-fight web features (not overlay).
- Diagnostics transparency as a feature: dropped lines, unmapped powers,
  pet attribution, class-detection evidence.

## Update 2026-12-27 M1
Retaliate reflected damage excluded from damage totals (PlayerFive 174.9M→157.7M exact). M1 core 7/7 tests pass, golden exact.
