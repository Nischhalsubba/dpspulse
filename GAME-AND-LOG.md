# Neverwinter — Game & Combat Log Research (2026-12-27)

## The game in one paragraph

Neverwinter is Cryptic's free-to-play D&D action MMORPG (Forgotten Realms).
Current module (Dec 2026): **Module 34 "Sleeping Gods Lie"** — Devourer's Pit
trial (Grathmok), Defense of the Mythallar skirmish, Ascendant difficulty
above Master. Endgame dungeon: Jotunskar (Module 33). Level cap 20; power
comes from Total Item Level (TIL), ratings, companions, mounts, artifacts.

## Group content (what the tracker must fit)

- **Dungeons / skirmishes: 5 players** — 1 Tank, 1 Healer, 3 DPS.
- **Trials: 10 players** — 2 Tanks, 2 Healers, 6 DPS (two 5-player teams).
- Overlay layout must handle 5 and 10 rows; web dashboard likewise.
- Solo / heroic encounters / PvP also produce logs — parser must not assume party.

## Classes & roles (9 classes × 2 paragons)

Fighter (Vanguard Tank / Dreadnought DPS), Barbarian (Sentinel Tank /
Blademaster DPS), Paladin (Justicar Tank / Oathkeeper Healer), Cleric
(Devout Healer / Arbiter DPS), Warlock (Soulweaver Healer / Hellbringer DPS),
Bard (Minstrel Healer / Songblade DPS), Wizard (Arcanist / Thaumaturge DPS),
Ranger (Hunter / Warden DPS), Rogue (Assassin / Whisperknife DPS).
**Class/role is NOT in the combat log** — infer from power names (dictionary)
or let the user tag players; never guess silently.

## Combat model (why the numbers behave as they do)

- Base Damage = TIL/10 × role multiplier (DPS +20%, Healer +10%);
  HP = TIL×10 × role multiplier (Tank +20%, Healer +10%).
- Every power has a **magnitude**; damage = magnitude/100 × base × multipliers:
  Power %, Combat Advantage % (positioning/flanking, blue arc at target feet),
  crit (Critical Strike chance × Critical Severity), buffs/debuffs
  (multiplicative), divided by enemy Defense, then Deflect check
  (Deflect chance × Deflect Severity vs Accuracy).
- Healing crits at half Critical Severity. Shields (overshield / tank shield)
  absorb before HP — Paladin Oathkeeper shields can double effective HP.
- **Artifact call**: ~10s burst window roughly every 60s where the party fires
  artifacts + mount combat powers + dailies together; damage runs ~3–4×
  normal and most boss damage lands there. → Live graph must make burst
  windows obvious; a per-call damage summary is a killer feature.
- Damage sources beyond class powers: summoned companion, class summons
  (e.g. Warlock Soul Puppet), mount combat power, artifact, belt item,
  weapon/armor procs, DoTs. Attribution to owner is essential.
- In-game floating text shows short numbers (7.85K, 1.34M) with state icons:
  shielding, critical, advantage, deflect. The file log is the raw truth.

## The combat log file

- Enable: `/combatlog 1` in chat (off: `/combatlog 0`).
- File: `Neverwinter/Live/logs/GameClient/combatlog_YYYY-MM-DD_HH-MM-SS.log`,
  appended live while playing. A few MB per battle is normal.
- Line format (one event per line):
  `YY:MM:DD:HH:MM:SS.t::Source,SourceID,Owner,OwnerID,Target,TargetID,Power,Pn.PowerID,Type,Flags,AppliedMagnitude,BaseMagnitude`
  - IDs: `P[<id>@<account> Name@handle]` players,
    `C[<id> Internal_Name]` creatures/companions, `*` = none/self.
  - Names may contain commas ("Valkariel, the Corrupted") and fields may be
    empty (no source/target) → anchor parsing on ID brackets + tail fields.
  - Numbers are floats, sometimes scientific notation (`1.33681e+06`).
  - Timestamp resolution: 0.1s.
- Types seen: damage types (Physical, Arcane, Cold, Radiant, Necrotic, …),
  `HitPoints` (healing, negative applied), `Shield` (absorbed, negative),
  `Power`/`Null`/`PowerMode`/`HitPointsMax` (display-only / state records),
  injuries (`ShowPowerDisplayName`, excluded from damage).
- Flags (pipe-separated): `Critical`, `Flank` (= Combat Advantage),
  `Dodge` (= **Deflected**, ~50% reduction — log name is misleading),
  `Immune`, `Kill`, `DoT`, `ShieldBreak`, `ShowPowerDisplayName`.

## Parser traps (from ACT plugin history + Strikeglass rules)

1. **Shields**: up to two `Shield` lines pair with one damage line; blue
   overshield vs tank shield look identical but behave differently; fully
   absorbed hits may have no HP-damage line. Match within ~100ms.
2. **Effectiveness** = applied / base — useful quality metric per hit/player.
3. **Encounter boundaries**: start/stop on actual damage; healing must not
   keep an encounter alive; fall damage and traps must not start one.
4. **Pets/companions/summons**: merge to owner (toggleable); NPCs merged by
   name (unique IDs removed) for boss/add views.
5. **Deaths**: `Kill` flag on the killing hit; PvP downed-player is a
   special `Kill` power record. Ordering can put Kill before a proc.
6. **Display-only records** (`ShowPowerDisplayName`, injuries, buffs) are
   not damage — but may signal buff/debuff application for uptime estimates.
7. Float rounding: keep f64 aggregates; display rounded. ACT's int damage
   caused known rounding artifacts — we avoid that.
8. What the log does **not** contain: class/role, item level, current/max HP
   (no boss HP % without external data), positions, most buff durations,
   cooldowns. Don't promise what the log can't prove.

## Implications for our tracker

- Overlay: 5/10-row party meter, encounter timer, burst-window indicator,
  parse health. Role icons only when known/tagged.
- Web: per-player powers, crit/CA/deflect rates, effectiveness, incoming +
  shielded, deaths, artifact-call segments, encounter history.
- Accuracy cross-checks: Strikeglass (ours) + ACT plugin totals on same log.

## Real-log findings (2026-11-22 log, 155,220 lines, 24 MB, 68 min)

- Field order correction: **owner first, source-entity second**, target third.
  Companion/summon lines read `Player,P[...],Flapjack,C[Pet_...],Boss,...` —
  credit goes to the owner field; the entity field names the pet/summon.
  (Our synthetic log had this reversed; do not trust it for attribution.)
- Real damage type is almost entirely `Physical` (96,926 lines) regardless of
  power flavour; other types: `Shield` 31,762 (20% of all lines!),
  `Power` 14,102, `HitPoints` 6,971, `Null` 1,822, plus CC/state types
  (`SpeedRunning`, `Root`, `Hold`, `Disable`, `KnockBack`, stat records).
- Flags: Critical 36,931 · Flank 35,454 · Dodge(deflect) 26,748 ·
  ShieldBreak 21,725 · DoT 15,255 · ShowPowerDisplayName 4,375 ·
  Immune 3,197 · ReactiveDodge 912 · NoFloater 321 · Kill 318.
- Falling damage uses `Autodesc.Combatevent.Falling` instead of `Pn.` IDs
  (35 lines) — parser must accept non-Pn power IDs and exclude falling.
- Load: avg 38 lines/sec, **peak 341 lines/sec** — trivial for Rust,
  snapshot aggregation still required for UI sanity.
- Scale: party damage in billions per session; top player 5.09B applied
  damage incl. companion/summon attribution. Short-number formatting
  (5.09B / 632M) is mandatory in overlay.
- Content: repeated Jotunskar (M33) boss attempts — Herleifr the
  Everlasting (5.48B damage taken), Oddgeir (2.98B), Hunang (2.39B) —
  plus trash/open-world segments. Encounter segmentation must handle
  wipes/re-pulls of the same boss as separate encounters.
- Healing attribution also follows owner field (companion heals credit owner).

## NW Hub cross-check on same log (user screenshot, 2026-12-27)

- NW Hub: 155,198 lines parsed of 155,220. The 22 missing physical lines are
  11 records whose power name contains a literal newline
  (`"Heartfelt Barrier\n"`, Shield/ShowPowerDisplayName) — multiline quoted
  names are a real parser trap; both halves get dropped by NW Hub.
- Damage totals match our applied-damage + owner-attribution math to
  rounding (PlayerOne 5.1B, PlayerTwo 4.6B, PlayerThree 2.7B, PlayerFour 1.1B,
  PlayerTen 1.0B). Hit counts match exactly once no-target `Infection`/`Modifiers`
  proc lines are excluded (e.g. PlayerOne 13,548 = creature+player hits);
  no-target `Power at Any Cost` tank damage IS included
  (PlayerFive 157.7M reconciles exactly). So NW Hub keeps a
  power-level include/exclude list, not a pure type filter.
- Class is inferred from power dictionary (Ranger/Wizard/Warlock/Rogue/
  Bard/Fighter/Paladin/Barbarian all correct vs powers); unknown class
  shows `?` (Mithryas). 17 players, 37 encounters (more granular than our
  15s-gap/>1M segmentation = 16).
- Per-player Duration = first-to-last activity span; DPS = damage/span;
  Combat DPS = damage/active combat time (higher). Split Pets toggle +
  Compare Players on overview.
