# Power DB — coverage & class evidence

`core/src/powerdb.rs` — `category(power, pet)` and
`class_for_powers(powers)`. Mined 2026-12-27 from the golden log
the golden log (kept out of the repo) (155,198 parsed / 22 dropped,
matching NW Hub) using the core parser's counted-damage rules
(applied damage, damage types only, no display records, no-target
Infection/Modifiers and Retaliate excluded), plus Neverwinter power
knowledge for the slots of names present in the log. `lib.rs` / web
untouched; parent wires `mod powerdb;` when ready.

## Coverage

- Distinct powers in the whole parsed log: **305** (includes enemy,
  buff, heal and display-only names). `category()` resolves
  **185/305 (60.7%)** of those; the rest are mostly enemy powers
  (Frostbite alone is 61,280 lines) that correctly stay `Unknown`.
- Distinct **counted-damage player powers** (what `powers[]` in
  CLONE-SCHEMA.md actually carries): **142**, of which **141
  categorized (99.3%)**, covering **99.9998%** of the
  15.08B counted player damage /
  52,366 hits.
- Unknown list (1): `C[367418 Entity_Targetdummy],Bash` — 2 hits,
  33,050 damage, Player 17. A parser artifact name (raw entity id
  leaked into the power field); `category()` deliberately returns
  `Unknown` for names containing `C[`/`P[` so diagnostics surfaces
  it rather than bucketing it as Pet.

| Category | Distinct powers | Hits | Damage share |
|---|---:|---:|---:|
| Encounter | 42 | 7,358 | 39.41% |
| At-Will | 25 | 7,033 | 10.38% |
| Daily | 9 | 969 | 5.33% |
| Artifact | 2 | 77 | 0.12% |
| Mount | 4 | 274 | 11.75% |
| Belt | 1 | 56 | 1.25% |
| Pet | 30 | 8,713 | 8.72% |
| Proc | 28 | 27,884 | 23.04% |
| Unknown | 1 | 2 | 0.0% |

Category notes / judgments:

- **Mount**: Infernal Pounce (1,534M, 5 owners, ~87s median gap),
  Tunnel Vision, Giant Toad Tongue Lash, Perilous Polymorph Potion
  (Hag's Enchanted Cauldron combat power). Its tick effect
  Perilous Polymorph Transmutation is `Proc`, not Mount, so
  activations don't fill with ticks.
- **Artifact**: Annihilate (Xeleth's Blast Scepter), Mythallar Burst
  (Mythallar Fragment). **Belt**: Owlbear Figurine (belt item, not
  artifact — verified against a Hellbringer rotation guide).
- **Daily** includes Bard songs (Blaze Flamenco in-log; Sheltering
  Etude / Rejuvenating Carol / Defender's Minuet / Warding Carol for
  healing lists) — songs are the Bard's daily-equivalent slot.
  Forest Ghost and Shadow of Demise look frequent in-log (388 / 32
  hits); Forest Ghost is a true Daily (250x4 magnitude, recast via
  AP gain), Shadow of Demise is an Assassin feat -> `Proc`.
- **Proc** = feat / item / mechanic tick damage with no button press:
  Glowing Flames, Rimefire Smolder, Smolder, Enchanter's Hex,
  Grasping/Thorned Roots, Blade Storm, Creeping Death, Hungry Hex,
  Mark of the Giant Slayer, Radiant Weapon, Life Lessons, Blood
  Lust, Shattered Resolve, Infection, Black Flames, Mutation (boss
  Sphere-of-Mutation mechanic credited to Player 5), Reprisal Reflex,
  Power at Any Cost, Retaliate, etc.
- **Pet flag**: dual-use names resolve by the flag — Fireball /
  Magic Missile / Sacred Flame are Encounter / At-Will when
  `pet == false`, `Pet` when a companion cast them (Portobello
  DaVinci, Lizzy). Placed class powers whose ticks carry a source
  entity (Thorn Ward 99% source-flagged, Split the Sky 100%,
  Hellfire Ring, Tyrannical Curse, Knight's Valor, Furious
  Immolation) keep their class category regardless of the flag.
  Any other unknown power with `pet == true` returns `Pet`.
- Soul Scorch (Warlock tab mechanic, "fixed fourth encounter") is
  `Encounter`. Ranked variants (`, Rank N`) and Bard `Improvised …`
  powers inherit the base category.

## Class detection — 16/17 (Player 17 `?`, matching NW Hub)

Scoring: each distinct signature power adds presence weight (2.0;
0.5 for companion-castable Fireball / Magic Missile / Sacred Flame;
1.0 Healing Word) + its share of the player's damage. Best score
must reach 2.0 and not tie, else `?`. This keeps a lone signature
classifying (Player 16) while breadth beats one stray power
(Player 12's Hawk Dive) and companion casts don't flip
Paladin healers to Wizard (Player 8, Player 14).
No Cleric appears in this log (NW Hub's class list for it is
Ranger/Wizard/Warlock/Rogue/Bard/Fighter/Paladin/Barbarian);
standard Cleric signatures are included for other logs.

| Player | Class | Damage / hits / powers | Scores | Top signature evidence |
|---|---|---|---|---|
| Player 1 | Ranger | 5084.7M / 13548 hits / 34 powers | Ranger 38.69 | Hindering Strike 516.49M, Thorn Strike 469.36M, Throw Caution 436.56M, Thorn Ward 408.31M |
| Player 2 | Wizard | 4626.2M / 17423 hits / 30 powers | Wizard 33.75 | Glowing Flames 682.1M, Rimefire Smolder 602.81M, Icy Rays 303.43M, Shatter Strike 303.31M |
| Player 3 | Ranger | 2680.9M / 8188 hits / 22 powers | Ranger 24.73 | Hindering Strike 395.49M, Thorn Strike 378.61M, Throw Caution 259.54M, Thorn Ward 238.05M |
| Player 4 | Warlock | 1133.4M / 2578 hits / 16 powers | Warlock 18.7 | Dark Helix 132.15M, Killing Flames 125.57M, Soul Scorch 93.37M, Hadar's Grasp 89.36M |
| Player 5 | Rogue | 1037.1M / 3002 hits / 18 powers | Rogue 14.64 | Shadow of Demise 220.33M, Lashing Blade 121.59M, Shadow Strike 99.77M, Hateful Knives 63.56M |
| Player 6 | Bard | 179.9M / 2934 hits / 12 powers | Bard 8.43 | Dancing Lights 29.86M, Blaze Flamenco 22.21M, Phantasmal Concerto 13.11M, Reprise 11.64M |
| Player 7 | Fighter | 157.6M / 2411 hits / 22 powers | Fighter 12.49 | Power at Any Cost 44.99M, Shield Throw 18.0M, Brazen Slash 6.98M, Knight's Valor 4.51M |
| Player 8 | Paladin | 64.3M / 941 hits / 14 powers | Paladin 16.59, Wizard 1.21 | Reprisal Reflex 15.22M, Smite 7.88M, Fireball 7.08M, Magic Missile 6.43M |
| Player 9 | Barbarian | 34.6M / 116 hits / 8 powers | Barbarian 10.8 | Bloodletter 8.18M, Frenzy 7.57M, Brash Strike 6.85M, Punishing Charge 4.73M |
| Player 10 | Paladin | 33.3M / 958 hits / 9 powers | Paladin 4.21 | Divine Fulmination 6.03M, Sacred Weapon 0.85M |
| Player 11 | Barbarian | 20.1M / 69 hits / 14 powers | Barbarian 12.6 | Brash Strike 4.07M, Bloodletter 3.71M, Relentless Slash 1.76M, Frenzy 0.9M |
| Player 12 | Warlock | 17.6M / 110 hits / 14 powers | Warlock 14.48, Ranger 2.07 | Tyrannical Curse 2.07M, Curse Bite 2.03M, Hellfire Ring 1.72M, Hawk Dive 1.23M |
| Player 13 | Rogue | 10.0M / 30 hits / 8 powers | Rogue 8.47 | Cloud of Steel 1.86M, Shadow Strike 1.37M, Impact Shot 0.89M, Disheartening Strike 0.63M |
| Player 14 | Paladin | 3.7M / 13 hits / 7 powers | Paladin 4.31, Wizard 1.14 | Divine Judgement 0.9M, Fireball 0.3M, Divine Fulmination 0.24M, Magic Missile 0.22M |
| Player 15 | Paladin | 0.7M / 34 hits / 6 powers | Paladin 6.51, Cleric 0.92 | Sacred Flame 0.29M, Valorous Strike 0.22M, Burning Light 0.12M, Radiant Slam 0.02M |
| Player 16 | Barbarian | 0.4M / 8 hits / 3 powers | Barbarian 2.29 | Relentless Slash 0.12M |
| Player 17 | ? | 0.0M / 3 hits / 2 powers | — | — (pet Bash only) |

Known-class check from the brief: Player 1/Player 3 Ranger, Player 2
Dallas Wizard, Player 4 Warlock, Player 5 Rogue, Player 6 Bard,
Player 7 Fighter — all match. Inferred rest: Player 8 Tank
Ömer / Player 10 / Player 14 / Player 15
Paladin (Divine Fulmination + Divine Shelter/Sacred Weapon kit is
Paladin Oathkeeper, not Cleric), Player 9 / Player 11 /
Player 16 Barbarian, Player 12 Warlock, Player 13
Hashphronyx Rogue, Player 17 `?`.

## Verification

Standalone `rustc --edition 2021 --test core/src/powerdb.rs`:
2 tests pass (category slots incl. pet-flag dual-use and the single
unknown; class inference for all named cases above). The Python
miner that produced the tables re-derived the golden totals
(Player 1 5,084.7M/13,548, Player 2 4,626.2M/17,423, Player 3
2,680.9M/8,188) before classifying, so the evidence table is on the
same counted-damage basis as the core aggregator.
