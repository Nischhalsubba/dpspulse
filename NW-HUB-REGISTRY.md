# DPSPULSE vs NW Hub — element registry (native, recount 2026-12-28)

Basis: NW-HUB-CLONE-SPEC.md, expanded element-by-element (every tab /
button / column / tooltip / export). Status: **B** built native ·
**P** partial/approx (labelled in UI) · **M** missing ·
**X** impossible exact — not in the combat log; approximation shown and
labelled, never claimed exact. Counts at the end are computed from this
table. Web/OpenUI surface is not recounted here (native is the product).

## Global / shell
| Element | Status | Note |
|---|---|---|
| Dark default + light toggle | B | chip in tab bar |
| Left-nav accordion (Parse/Players/Player detail/Encounters/Log) | B | full tree, toggle chip; players name+handle, detail sections, boss filter toggles |
| Top pill tabs Players(n)/Compare/Rotation/Encounters(n)/Diagnostics/Dashboard | B | |
| Fewer-tabs toggle + "+4 more" top / "+7 more" detail | B | |
| Footer unofficial-fan credit | B | Diagnostics footer line |
| Empty state: choose file/folder bar only | B | native picker, live folder watch |
| Parsing % spinner + cancel | P | native live tail shows status/lines, no %/cancel (streaming, not batch upload) |
| Parsed filename + lines + Clear | P | status line + counts; Clear = stop/reset live, not NW Hub clear-parse |
| In-memory only, back loses parse | B | native session state; history kept in-app |
| Rotation settings persist | P | session-persisted in DashState, not across restarts |
| No pagination | B | full lists, scroll areas |
| No keyboard shortcuts | B | none bound |
| Encounter-filter banner + Clear filter | B | exact rescope label |
| Export JSON / Export CSV / Copy CSV (tab bar) | B | native save dialog + clipboard, honest status |
| Number formats 1-dec K/M/B, % 1-dec, Xm Ys, full axis numbers | B | fmt_short/fmt_full/fmt_dur |
| Zebra rows, hover, right-aligned numerics, total footer | B | |
| Semantics: blue CA, gold crit, pale deflected, purple debuff glow, green window, orange focus, red deaths, paw pet, flame boss | B | debuff colours are approx-model (X rows below) |

## Players (Party Overview)
| Element | Status | Note |
|---|---|---|
| Party Overview heading + count | B | |
| Split Pets toggle | B | owners reduced, pet rows interleaved |
| Split-pet row click → pet detail | B | powers/hits/crit/CA/max + Open owner |
| Compare Players button | B | |
| Column # rank | B | |
| Column Player (name + handle + class icon) | B | identity keyed name+handle in core |
| Column Class pill/label | B | inferred from powers (class not in log) |
| Column Damage | B | |
| Column DPS | B | wall-clock incl. idle |
| Column Combat DPS | B | one denominator: damage / player in-combat encounter time |
| Column Hits | B | |
| Column Duration | B | |
| Column chevron / row click → detail | B | whole row clickable |
| Sortable columns, default Damage desc, asc/desc toggle | B | sort chips incl. Crit/CA/Deaths |
| DPS tooltip (wall-clock incl. idle) | P | explained in caption, not per-cell hover |
| CombatDPS tooltip (encounter-active) | P | COMBAT_DPS_LABEL caption everywhere |
| Player identity name+handle (same name, two accounts distinct) | B | core composite key + rekey on handle discovery |
| Encounter-filter rescope of list | B | exact from timestamped events |

## Party Rotation
| Element | Status | Note |
|---|---|---|
| Legend CA blue / Crit yellow / Deflected pale | B | |
| Legend Debuff glow purple / Debuff window green | X | approx multiplier model, labelled |
| Bigger marker = more damage | B | |
| Zoom − / % / + / Fit | B | |
| Settings gear (debuff/display) | B | inline settings: SHOW chips, DoT, debuff engine (below), NW Hub defaults reset |
| SHOW chips At-Wills/Encounters/Dailies/Artifacts/Mount/Belt | B | |
| SHOW chips Procs/Pets/Unknown (extra) | B | |
| DoT ticks chip | B | |
| Lanes per character, activations | B | |
| Shared seconds axis | B | |
| Drag pan | B | |
| Wheel zoom / shift-wheel scroll | B | Ctrl-zoom + shift-pan variant |
| Cast tooltip: power/time | B | |
| Cast tooltip: This cast / Window here / Raw actual−base | P | multiplier vs approx window |
| Cast tooltip: Below-window warning | X | vs approx window only, labelled |
| All chips off → 0 activations, green columns remain | B | approx bands remain |
| Debuff glow exact | X | debuffs not in log |
| Debuff windows exact | X | multiplier approximation, labelled |

## Compare Players
| Element | Status | Note |
|---|---|---|
| Selectable rows, 2+ required state | B | checkbox rows keyed name+handle |
| Export Compare CSV | B | + category matrix |
| Clear selection | B | |
| Pets Included toggle | B | |
| KPI cards DPS / CombatDPS / Total / Duration / Crit / Flank / AvgMult | B | |
| Focus chips All + boss + Show non-boss | B | exact rescope incl. healing/taken/shielding |
| Subtab DPS Timeline | B | 5s buckets |
| Subtab Category Totals | B | |
| Subtab Activations (category single-select) | B | |
| Activations bar per cast | B | |
| Activations Per-Skill dropdowns | B | Per-Skill ComboBox filters bars for all chosen + grouped per-skill lists |
| Subtab Powers side-by-side | B | |
| Subtab Per-Encounter | B | |

## Player detail — header / focus
| Element | Status | Note |
|---|---|---|
| Back to Players | B | |
| Class icon + name + handle + class pill | B | handle shown once (no double @) |
| Deaths red badge | B | |
| Pets Included toggle | B | |
| Open in Simulator | B | handoff copy + file: Power Matching steps + JSON + powers CSV (no NW Hub deep link exists) |
| Export Powers CSV / Copy Powers CSV | B | |
| Focus chips All + boss + Show N non-boss, rescopes all | B | exact; archived exact via aggregates |
| Section filter (left-nav detail tree) | B | 10 sections + all |
| Focus exact/approx status line | B | approx only past caps, counters shown |

## Player detail — Overview
| Element | Status | Note |
|---|---|---|
| KPI Damage / Combat DPS / Hits+max / Crit-CA+avg mult / Deaths+kills | B | |
| Category share segmented bar | B | |
| Damage by category donut | B | |
| Top 8 powers with paw pet flag + % bars | B | |

## Player detail — Timeline & Powers
| Element | Status | Note |
|---|---|---|
| DPS / Buffs toggle | B | Buffs = approx windows, labelled |
| Activations list (full, counted) | B | cap 30k/player, overflow counted |
| Chips All/Activated/Class/Procs/Pets | B | |
| Raw-hits drilldown per power | B | cap 25k/player, overflow counted |
| Usage frequency | B | |
| Heatmap 5s buckets top 15 | B | |
| Incoming damage timeline | B | in Deaths section |

## Player detail — Damage Out
| Element | Status | Note |
|---|---|---|
| Powers table (all powers) | B | |
| Copy + CSV export | B | header buttons |
| Category bar click-filter + All categories chip | B | |
| Columns Power/Hits/Damage/%/Avg/Max/Crit/CA | B | + Category/Base/Mult extra |
| Row tooltip category | B | |
| Row tooltip cooldown | X | not in log; tooltip says unknown |
| Row tooltip magnitude | P | avg hit shown as magnitude proxy |
| Row tooltip pet flag | B | |
| Row tooltip sim-id | M | no simulator id mapping |
| Total footer | B | |

## Player detail — Healing / Damage Taken / Shielding
| Element | Status | Note |
|---|---|---|
| Healing table by power | B | exact focus rescope (timestamped) |
| Healing chart | B | amount section bar chart |
| Healing copy + CSV | B | |
| Damage Taken by Source (Source/Power/Hits/Damage/%/Max) | B | exact rescope |
| Damage Taken by Type | B | exact rescope |
| Shielding table + chart + copy/CSV | B | exact rescope |
| Healing/taken/shielding archived-encounter aggregates | B | folded at compaction |

## Player detail — Timing / Positioning / Other / Deaths
| Element | Status | Note |
|---|---|---|
| Timing ±15s window analysis | X | vs approx windows, labelled |
| Timing Include Encounter powers (unchecked default) | B | |
| Timing KPI Efficiency / Actual / Potential / Missed | X | potential repriced vs approx model |
| Timing columns Power/Category/Time/Mult/Best/Offset/Damage/Potential/Missed | P | casts + in-window extra; Time = avg interval |
| Positioning CA stats (CA%, share, crit in/out) | B | |
| Positioning CA% by category + donut | B | |
| Other misc (kills/healing/shielded/taken/mult/max/activations/raw/in-combat) | B | |
| Deaths incoming timeline | B | |
| Death log with killer + time | B | |

## Encounters
| Element | Status | Note |
|---|---|---|
| Encounter cards #N name +N duration damage/DPS | B | |
| Boss flame | B | |
| Checkbox multi-select → filter whole parser + banner/Clear | B | exact rescope |
| Click card expands mob breakdown | B | boss types first, internal type names |
| Class filter All/Boss/Medium/Trash + counts | B | |
| Mob-type search + Clear | B | display + internal names |
| Kill/Wipe outcome label | P | detected inference from Kill flags, labelled |
| Segment modes Encounter/Boss/1m/5m/15m/Session | B | differentiator |
| Encounter class Boss/Medium/Trash | P | Medium ≥5M threshold (±1 vs NW Hub on golden) |

## Diagnostics
| Element | Status | Note |
|---|---|---|
| Export JSON | B | |
| Export improvement bundle | B | detailed snapshot + registry note |
| Copy JSON / Export CSV | B | |
| Parse Stats accordion | B | |
| Encounter Summary accordion | B | outcome/deaths/DPS |
| Record Types accordion | B | chart + counts |
| Flags accordion | B | |
| Dropped Lines samples accordion | B | first 20, truncated |
| Unknown Powers accordion | B | |
| Entities accordion | B | capped distinct names |
| Pet Attribution accordion | B | owner name+handle |
| Icon / Power-DB Fallbacks accordion + cap-overflow counters | B | explicit fallback list |
| Unknown entities detail beyond counts | B | unmapped targets listed with hits, mapped/unmapped split |

## Exports / handoff
| Element | Status | Note |
|---|---|---|
| CSV/copy tables (players, powers, healing, shielding, compare) | B | |
| Diagnostics JSON + bundle | B | |
| PNG/share export | M | NW Hub has none either; not built |
| Simulator Power Matching import steps | B | steps + JSON + CSV, copy or file |
| Detailed snapshot JSON v2 (web/WASM) incl. timestamped events | B | heal/shield/taken events + dropped counters |

## Core / data
| Element | Status | Note |
|---|---|---|
| Parser golden-exact 155,198 parsed / 22 dropped / 37 encounters | B | verified by golden tests |
| Player key name+handle everywhere (pets/encounters/compare/nav) | B | |
| Healing/taken/shielding timestamps in core | B | exact focus rescope |
| Raw-hit cap | P | raised 3,000 → 25,000/player, batch-drain + counter, bounded RAM |
| Activation cap | P | raised 20,000 → 30,000/player, drain-oldest + counter |
| Amount-event caps | P | 25,000 each heal/shield/taken per player + counter |
| 24h bounded RAM (compaction to archived aggregates) | B | raw damage/heal events folded; caps bound the rest |
| Power DB categories (141/142 golden powers) | P | sparse Artifact/Mount/Belt; unknown listed |
| Power/class icons | P | wiki pack; initials fallback tile + fallback list |
| Class inference from powers | P | class not in log |
| Cooldowns / role / item level / boss HP% | X | not in log |
| True debuff windows/glow | X | not in log; approx labelled |
| Kill/Wipe as log field | X | inferred, labelled detected |

## NW Hub sweep 2026-12-28 (native+core) + startup/accessibility
| Element | Status | Note |
|---|---|---|
| Debuff engine settings: p10 baseline, scope player/party/target/power, glow threshold, window bucket, timing reach | B | core DebuffSettings/DebuffScope; p10 floor not mean; approx labelled |
| Rotation SHOW defaults = NW Hub (Enc/Daily/Artifact/Mount/Belt on, At-Will/Proc/Pet/Unknown/DoT off) | B | + NW Hub defaults reset button |
| Cooldown efficiency (est. cooldown p10 interval, efficiency/idle/missed casts) | B | core cooldown_rows; estimated labelled, cooldown not in log |
| Positioning editable CA multiplier (default 1.15) + potential/missed/attributable | B | DragValue 1.0-2.0 + reset |
| Encounters Ctrl+click combine (merged card, mob merge, filter) | B | core combine_encounters |
| Encounters Shift+click split at largest quiet gap, Filter A/B, un-split/un-combine | B | core split_encounter; exact damage-before, mob split approx labelled |
| Diagnostics unmapped powers aggregated (hits+damage) | B | core diagnostics_detail_json + native |
| Diagnostics unmapped targets | B | listed, never silently dropped |
| Diagnostics pet attribution with owner handle | B | |
| Diagnostics class-detection evidence (score + signature powers) | B | powerdb::class_evidence |
| Exports: encounters CSV/copy, timing+cooldown CSV, compare powers/per-encounter sections, bundle copy | B | bundle always valid JSON (core or snapshot-built), never mislabelled |
| Consistent Combat DPS denominator (focused = window sum everywhere) | B | scoped_combat_time; NW Hub inconsistency avoided |
| No startup popups: click runs, single-instance silent focus, watchdog log-only, silent no-frame retry, fatal-only dialog | B | parallel instance probe ~350ms max (was up to ~3s sequential) |
| Accessibility: large text (Body 15/Small 13, min 12), A/A+/A++ scale, contrast muted, tooltips, Ctrl+1..6 + Tab focus ring | B | zoom_factor scale setting |

## Counts (computed from table above, 2026-12-28)
| Built | Partial | Missing | Impossible-exact (X) | Total elements |
|---:|---:|---:|---:|---:|
| 138 | 16 | 2 | 10 | 166 |

Previous grouped registry: native 32 built / 8 partial / 0 missing of 40.
Partial rows are labelled in the UI wherever the approximation is shown.
X rows can never become B from log data alone (debuffs, cooldowns, role,
item level, boss HP% are not recorded); approximations are labelled.

## Web/OpenUI recount (2026-12-28, 152-element basis (web not recounted this sweep))

Web caught up to native/spec in openui/m4.jsx: left-nav accordion
(toggle, persisted), fewer-tabs (+4 more top / +6 more detail),
Compare/Rotation top tabs, Live/History session modes (separate
snapshots preserved), exact focus rescope incl. healing/taken/shielding
from timestamped events (whole-parse fallback only on older snapshots),
Compare Activations bar-per-cast + Per-Skill dropdown, rotation icon
lanes (drag-pan, wheel/Ctrl-zoom, Shift-pan, cast tooltip with
This cast/Window/Raw/Below-window, settings gear, Proc/Pet/Unknown/DoT
chips, approx debuff bands/glow labelled, 350-icon/lane cap labelled),
Timeline chips All/Activated/Class/Procs/Pets, heatmap top-15 x 5s
(widened+labelled on whole-log), usage click -> raw-hits drilldown,
Timing ported windowed model (offset/in-window), Deaths incoming
timeline + incoming-30s-before, Encounters grouped by fight type or
mob name + mob search + expandable mob breakdown + Kill/Wipe detected,
Diagnostics 9 accordions (incl. Entities) + enriched bundle, split-pet
rows -> pet detail, dark/light + settings persisted (light default,
native parity; NW Hub dark-default is the deviation).

| Surface | Built | Partial | Missing | Impossible-exact (X) | Total |
|---|---:|---:|---:|---:|---:|
| Native exe (egui) | 138 | 16 | 2 | 10 | 166 |
| Web (OpenUI) | 118 | 21 | 3 | 10 | 152 |

Web missing (3): left-nav player-detail section tree, Damage Out
sim-id tooltip, PNG/share
(NW Hub has none either). Web partials mirror native partials plus:
dark-default deviation, detail "+6 more" (7th hidden tab is top-level
Diagnostics), category click-filter via chips not bar segments,
activations full scroll list via usage/drilldown, Positioning CA by
category, Compare clear-selection via unticking. X rows identical to
native (debuffs/cooldowns/role/item level/boss HP/Kill-Wipe field not
in log; approximations labelled).
Verified web: golden log upload-parse in browser 155,198/22, 17
players, 37 encounters; screenshots design-web-{dashboard,players,
detail,rotation,timeline,encounters,diagnostics,compare,dark}.png.
Bundle identical web/companion (build-web.sh).
Sweep 2 (same day): debuff settings p10/mean baseline, party/player/
power/target scope, glow-threshold slider; Timing CD efficiency with
editable assumed cooldown; Positioning editable CA multiplier;
Encounters Ctrl/Cmd toggle + Shift range + Combine/Split segment;
Diagnostics class-evidence + icon-fallback accordions, Copy JSON,
Players CSV; Simulator powers CSV + handoff steps; rotation SHOW
defaults Encounters/Dailies/Artifacts/Mount/Belt.
