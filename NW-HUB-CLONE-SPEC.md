# NW Hub Exact Clone Spec (OpenUI design)
Sweep 2026-12-27, log uploaded, 155198 parsed 17 players 37 encounters.
Goal: exact functionality/layout clone, OpenUI design only, plus live/overlay differentiators.

## Global
Dark default/light toggle, left nav accordion, footer credit unofficial fan site.
Parser empty: Choose File bar only. Parsing % spinner + cancel. Parsed: filename+lines+Clear. In-memory only, back loses parse. Rotation settings persist. No pagination, no keyboard shortcuts.

## Top tabs
Players (17) | Encounters (37) | Diagnostics | Fewer tabs toggle -> +7 more (Diagnostics,Healing,Damage Taken,Shielding,Timing,Positioning,Other hidden). Core player tabs: Overview, Timeline & Powers, Damage Out, Deaths.

## Players
Party Overview, Split Pets (17->33, companion rows clickable), Compare Players.
Columns: # Player(name+handle+class icon) Class pill Damage DPS CombatDPS Hits Duration chevron. Sortable, default Damage desc. Formats 5.1B, 13,548, 67m41s.
Tooltips DPS wall-clock incl idle; CombatDPS sum encounter durations active.

## Party Rotation
Legend CA blue, Crit yellow, Deflected pale, Debuff glow purple, Debuff window green, bigger=more damage. Zoom - % + Fit, settings gear debuff/display. SHOW chips At-Wills Encounters Dailies Artifacts Mount Belt DoT ticks. Lanes per character activations, shared sec axis, drag pan wheel zoom shift-wheel scroll, cast tooltip power/time/This cast/Window here/Raw actual-base/Below window warning. All off: 0 activations, green columns remain.

## Compare
Selectable rows 2+, Export CSV, Pets Included, KPI cards DPS CombatDPS Total Duration Crit Flank AvgMult, Focus chips All+boss+Show non-boss. Subtabs DPS Timeline, Category Totals, Activations (category single-select, bar per cast, Per-Skill dropdowns), Powers, Per-Encounter.

## Player detail
Back, icon name class pill, Pets Included toggle, Open in Simulator. Focus orange chips All+boss+Show 19 non-boss, rescopes all.
Tabs Overview KPI grid + Top8 powers paw pet % bars; Timeline & Powers DPS/Buff toggle, 9586 events, chips All/Activated/Class/Procs/Pets, raw hits drilldown, usage frequency, heatmap 5s top15; Damage Out 34 powers copy+CSV, category bar click-filter, cols Power Hits Damage % Avg Max Crit CA, row tooltip CD/Mag/pet/sim-id, total footer; Healing table+chart copy CSV; Damage Taken By Source|By Type cols Source Power Hits Damage % Max; Shielding table; Timing ±15s, Include Encounter unchecked, KPI Efficiency Actual Potential Missed, cols Power Category Time Mult Best Offset Damage Potential Missed; Positioning CA stats; Other misc; Deaths red badge, incoming timeline + death log.

## Encounters
37 cards #N names +N duration damage/DPS checkbox, click filters whole parser banner Clear, multi-select checkboxes, boss flame.

## Diagnostics
Export JSON + improvement bundle, Parse Stats, Encounter Summary, 8 accordions dropped lines samples unknown powers/entities.

## Exports
CSV/copy tables, Compare CSV, Diagnostics JSON/bundle. No PNG/share. Simulator handoff Power Matching import steps.

## Semantics
Blue CA/active, gold Crit, pale Deflected, purple debuff glow, green debuff window, orange focus/boss, red deaths/clear, paw pet, flame boss. Numbers 1-dec K/M/B, % 1-dec, XmYs, chart axes full numbers, zebra hover, right numerics, sortable, total footer.
