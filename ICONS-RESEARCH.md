# Neverwinter power/class icon sources — DPSPULSE NW Hub clone

Research date: 2026-12-28. Public web only; **no log was uploaded**.
Method: read local `core/src/powerdb.rs` + `real-log-analysis.json`, fetched
NW Hub's public SPA shell + the lazy JS chunks for `/logparser`, `/classes`,
`/mounts`, `/artifacts` (a handful of files, to read the asset-path code),
queried the Neverwinter Wiki MediaWiki API (`prop=images`/`imageinfo`/
`siteinfo`), and `curl -I` (HEAD) tested ~35 candidate icon URLs.
No icon set was bulk-downloaded — see Licensing: NW Hub's terms require
written permission for that, so this file reports patterns, counts and a
few examples, **not** a copied name→file dataset.

## TL;DR

- NW Hub power icons: `https://nw-hub.com/assets/powers/<icon-file>` where
  `<icon-file>` is stored per power in its data, usually kebab-case slug +
  `.webp` (e.g. `icy-rays.webp`, ~2 KB). Class icons:
  `assets/classes/icons/<class-lowercase>.webp` (all 9 verified);
  larger emblems `assets/classes/emblems/<class>.webp`; roles
  `assets/roles/{dps,healer,tank}-small.webp`; mount combat powers
  `assets/mount-powers/<slug>.webp`.
- **Exact-clone catch:** NW Hub's own logparser only maps class powers
  (+ Soul Scorch) to icons. Mount/artifact/belt/pet/proc powers and Ranger
  *melee-stance* names (Hindering Strike, Thorn Strike, Rapid Strike…)
  get **no icon** there — pet rows get a paw. Replicating NW Hub exactly
  means replicating those gaps; filling them is an improvement, not a clone.
- Wiki icons exist for exactly the Ranger melee names NW Hub misses, but
  wiki class pages are older/incomplete overall. Union of both sources
  covers 142/148 class-slot powers in `powerdb.rs` (95.9%).
- Licensing is the real blocker, not tech: NW Hub Terms (18 Oct 2026) —
  republishing icons needs visible credit + link, and copying a substantial
  part of the icon set / bulk downloading needs **written permission first**
  (feedback page or `janne0` on Discord). Game art itself is Cryptic/Gearbox
  property. Wiki text is CC BY-NC-SA; the icons are game assets, not CC.
  **Ask NW Hub before bundling or hotlinking the set in DPSPULSE.**

## Local inventory (what needs icons)

`core/src/powerdb.rs`: 244 entries, **241 unique** power names.

| Category | Count | NW Hub logparser icon | Wiki class-page icon |
|---|---:|---:|---:|
| At-Will | 41 | 36 | 28 |
| Encounter | 78 | 66 | 64 |
| Daily | 29 | 27 | 19 |
| Artifact | 2 | 0 | 0 |
| Mount | 4 | 0 (but see mount-powers below) | 0 |
| Belt | 1 | 0 | 0 |
| Proc | 57 | 1 | 10 |
| Pet | 32 | 3 (dual-use class powers) | 5 |
| **Unique total** | **241** | **130 (53.9%)** | **124 (51.5%)** |
| Class slots only (At-Will+Encounter+Daily) | 148 | 129 (87.2%) | 111 (75.0%) |

Classes (9, from SIGNATURES): Barbarian, Bard, Cleric, Fighter, Paladin,
Ranger, Rogue, Warlock, Wizard — plus `?`/Unknown.

Top powers aggregated from `real-log-analysis.json` `players.*.top_powers`
(note: that dict also contains bosses/NPCs, so boss powers appear):

| Power | ~Damage in top-6 lists | Icon source found |
|---|---:|---|
| Infernal Pounce (Mount) | 1,534M | NW `assets/mount-powers/infernal-pounce.webp` ✓ (not used by logparser) |
| Hindering Strike | 912M | Wiki `Archer Encounter Hinderingstrike.png` ✓ |
| Thorn Strike | 848M | Wiki ✓ |
| Throw Caution | 696M | Wiki ✓ |
| Glowing Flames (Proc/feat) | 682M | NW `assets/powers/glowing-flames.webp` ✓ (feat data, not in logparser map) |
| Thorn Ward | 646M | NW logparser ✓ |
| Rimefire Smolder (Proc) | 603M | none found |
| Rapid Strike | 402M | Wiki `Archer Atwill Rapidstrike.png` ✓ |
| Icy Rays | 303M | NW ✓ |
| Shatter Strike | 303M | Wiki ✓ (NW map misses it) |
| Ice Knife | 254M | NW ✓ |
| Shadow of Demise (Proc/feat) | 220M | NW feat file `shadow-of-demise.webp` ✓ |
| Tunnel Vision (Mount) | 171M | slug guess in mount-powers ✗ (file name unknown) |
| Split the Sky | 163M | NW ✓ |
| Immolating Carapace (boss) | 159M | none (expected) |
| Dark Helix / Killing Flames / Lashing Blade / Shadow Strike | 132M/126M/122M/101M | NW ✓ |

Damage-weighted, NW logparser icons cover only ~24% of top-30 damage
(mount + Ranger melee + procs dominate); wiki ~56%; extended NW files
(feats + mount-powers) + wiki aliases would cover most player damage.

## NW Hub (nw-hub.com) patterns

Angular SPA: every route serves the same 54,131-byte `index.html`;
asset paths are built in JS. Verified patterns:

```
https://nw-hub.com/assets/powers/<icon-file>            power/feat/feature icons
https://nw-hub.com/assets/classes/icons/<class>.webp    class icon (logparser, party rotation)
https://nw-hub.com/assets/classes/emblems/<class>.webp  large class emblem (classes pages)
https://nw-hub.com/assets/roles/<role>-small.webp       dps / healer / tank
https://nw-hub.com/assets/mount-powers/<slug>.webp      mount equip/combat power icons
https://nw-hub.com/assets/mounts/<icon-file>            mount portraits (also insignias/, mount_collars/)
```

- `<class>` is simply lowercased: `barbarian bard cleric fighter paladin
  ranger rogue warlock wizard`. HEAD-verified 9/9 icons (4.2–7.8 KB) and
  9/9 emblems (20.7–43.8 KB). Unknown class → NW Hub shows no icon / `?`.
- Power `<icon-file>` is **data, not pure slugify**: mostly
  `kebab-case(name) + ".webp"` (`hindering-shot.webp`, `duelists-flurry.webp`
  — apostrophe dropped), with exceptions, e.g. Sly Flourish →
  `sly-flourish-power.webp`, and 6 Bard songs → `bard_<name>.png`
  (`bard_curtaincall.png` — which currently returns the SPA fallback, i.e.
  Curtain Call's icon is broken on NW Hub itself; `curtain-call.webp` also
  missing). So a manifest (name→file) is required; slugify alone is ~most.
- How the logparser builds its map (from its public chunk): icon map =
  all 9 classes' power lists (266 name→icon entries) + activated
  mechanics (in practice Soul Scorch → `soul-scorch.webp`). It does **not**
  import the feats list, mount powers, artifacts or companions, even though
  those icon files exist on the same host (`glowing-flames.webp`,
  `shadow-of-demise.webp`, `mount-powers/infernal-pounce.webp` all HEAD 200).
  `powerIcon(name)` returns `assets/powers/<file>` or `null`; templates
  render `<img>` only if non-null, paw emoji for pets.
- Ranger stance gap: NW Hub data lists ranged names (Hindering Shot,
  Rapid Shot, Thorn Ward…); combat logs emit melee names (Hindering Strike,
  Rapid Strike, Thorn Strike, Throw Caution, Steel Breeze, Plant Growth,
  Hawk Dive, Oak Skin, Marauder's Rush, Rain of Swords, Clear the Ground,
  Storm Strike, Split Strike) which are absent from the map → no icon.
  Other class-slot misses: Astral Seal, Shatter Strike, Sudden Storm,
  Steel Blitz, Divine Champion, Rampage.
- Mount-powers slug HEAD results: `infernal-pounce.webp` ✓ 2,702 B,
  `giant-toad-tongue-lash.webp` ✓ 2,392 B,
  `perilous-polymorph-potion.webp` ✓ 2,544 B, `tunnel-vision.webp` ✗.
  Artifact guesses `assets/powers/annihilate.webp` and
  `assets/artifacts/annihilate.webp` ✗ — artifact icon folder/filenames
  not identified (artifacts data loads from a shared chunk/API not traced).
- **SPA fallback trap:** a missing asset returns **HTTP 200,
  `Content-Type: text/html`, 54,131 B** (index.html), not 404. Any
  existence check or `<img onerror>` strategy must validate content-type /
  byte size, never status alone. Conversely real `.webp` files are served
  with **no Content-Type header at all** (Apache mime gap) — browsers sniff
  and render fine, but strict validators/proxies may not.
- Icon sizes: powers ~1.6–2.7 KB webp (presumably 64×64-class art);
  whole 241-power set would be well under 1 MB if bundled.

## Neverwinter Wiki (neverwinter.fandom.com) patterns

Official wiki on Fandom (ex-Gamepedia). Power icons are 64×64 PNGs
(~12 KB) named with **internal/legacy class names**:

```
File:<InternalClass> <Atwill|Encounter|Daily|Classfeature> <ConcatenatedName>.png
e.g. File:Archer Encounter Hinderingstrike.png
     File:Archer Atwill Rapidstrike.png
     File:Class Icon Player Archer Selected.png   (300×300 class icon)
```

Internal class names seen on class pages: Ranger=Archer, Wizard=Controller,
Cleric=Devoted, Barbarian=Greatweapon, Fighter=Guardian, Paladin=Paladin,
Rogue=Rogue Trickster, Warlock=Scourge, Bard=Bard. Paragon icons:
`Class Icon Player Secondary <Paragon> Selected.png`.

Direct file URL (MediaWiki MD5 sharding, verified against API):

```
https://static.wikia.nocookie.net/neverwinter_gamepedia/images/<md5[0]>/<md5[0:2]>/<File_Name_With_Underscores>/revision/latest
https://static.wikia.nocookie.net/neverwinter_gamepedia/images/e/eb/Class_Icon_Player_Archer_Selected.png/revision/latest/scale-to-width-down/64
```

- `md5` is of the underscored filename — computable offline once the
  filename is known. The CDN transcodes to webp on the fly (Hindering
  Strike PNG served as 2,626 B `image/webp`).
- `Special:FilePath/<file>` 302-redirects then **403**s for non-browser
  clients — do not hotlink that form; use the static URL.
- Discovery API (public, no key):
  `https://neverwinter.fandom.com/api.php?action=query&prop=images&titles=Ranger|Wizard|…&imlimit=500&format=json`
  (567 images across the 9 class pages) and `prop=imageinfo&iiprop=url|size|mime`.
  Individual power pages may have **no** images (Hindering Strike page: 0);
  class pages are the index.
- Coverage is dated: Bard/Warlock/newer powers and many dailies missing
  (Daily 19/29), but Ranger melee-stance icons are present — the exact
  complement of NW Hub. Wiki filenames also need a manifest (internal
  class + type + concatenated name is not derivable from log name alone
  for every power).

## Coverage estimate (241 unique powerdb powers)

| Source | All 241 | Class slots /148 | Notes |
|---|---:|---:|---|
| NW Hub logparser map (exact clone behaviour) | 130 (53.9%) | 129 (87.2%) | + paw for pets, nothing else |
| NW Hub files incl. feats/features data | 143 (59.3%) | 131 (88.5%) | adds Glowing Flames, Shadow of Demise + 11 procs |
| + NW mount-powers slug (3/4 mounts) | ~146 | — | Tunnel Vision file unknown |
| Wiki class pages | 124 (51.5%) | 111 (75.0%) | strong Ranger melee, weak Bard/dailies |
| Union NW logparser + wiki | 156 (64.7%) | 142 (95.9%) | 6 class slots still missing |
| Union NW extended + wiki | 165 (68.5%) | 142 (95.9%) | remainder = procs/pets/items/boss powers |

Remaining uncovered are mostly things NW Hub also shows icon-less:
generic pet attacks (Slash, Bash, Claws…), item/feat procs
(Mark of the Giant Slayer, Radiant Weapon…), artifact/belt powers
(Annihilate, Mythallar Burst, Owlbear Figurine), and boss powers.

## Licensing / fan-use

**NW Hub Terms of Use** (nw-hub.com/terms, last updated 18 October 2026,
read from the public bundle):

- Unofficial free fan site; Neverwinter names/text/artwork/icons are
  property of Cryptic Studios and its publishers; not affiliated/endorsed.
- Their compiled data, icon matching, prepared icon files, code/design
  are © Neverwinter Hub.
- Sharing links/screenshots/quoting numbers: welcome.
- Republishing their data/icons/text/tool output in another site/app/tool:
  **credit "Neverwinter Hub (nw-hub.com)" with a link, visible to users,
  next to the content** (source-code/commit/hidden-field credit not enough);
  do not remove embedded source info (e.g. source tag in icons).
- **Copying a substantial part of a dataset or the icon set, mirroring
  pages, or building a database from theirs needs written permission
  first.** Bulk scraping/downloading (datasets, icon folders, whole
  sections) likewise needs permission. Contact: feedback page or
  `janne0` on Discord. Their About credits icons/textures to the official
  Neverwinter Wiki, official asset shares and community resources;
  game assets remain Cryptic Studios / Gearbox property.

**Wiki:** `siteinfo/rightsinfo` = **CC BY-NC-SA** for community content
("unless otherwise noted"); sampled icon files carry no license metadata
(`extmetadata` empty) because they are Cryptic game art, not wiki-authored
work. NC = non-commercial condition is a risk if DPSPULSE is ever
monetised; attribution + share-alike would also attach to CC material.

**Practical read:** DPSPULSE is an unofficial fan tool like NW Hub.
Using ~130–240 of their prepared icons (bundled or hotlinked) is exactly
the "substantial part of the icon set" case → **ask first, credit visibly**
(footer credit already in clone spec; add icon credit line + link).
Hotlinking additionally spends their bandwidth and inherits the
200-HTML fallback + missing content-type quirks; bundling needs the same
permission but works offline in the overlay. Neither route changes that
the underlying art is Cryptic/Gearbox IP — keep the unofficial-fan-site
disclaimer, no endorsement implication, be ready to remove on request.
This is a research summary, not legal advice.

## Fallback plan (recommended implementation shape, no UI code touched)

1. **Permission first:** message NW Hub (feedback/`janne0`) describing
   DPSPULSE, exact-clone intent, visible credit; ask bundling vs hotlink.
   Until granted, ship category glyphs only (below) or wiki-sourced icons
   with attribution — do not bulk-copy their folder.
2. **Manifest, not slugify-at-runtime:** `name → {file, source}` JSON/Rust
   table built once (NW class powers + Soul Scorch for exact clone;
   optionally feat/mount/wiki aliases as a clearly-marked extension).
   Slugify (`lowercase, drop apostrophes, non-alnum→-`) only as a
   candidate generator when extending the manifest, verified by HEAD
   content-type/size — never status alone (SPA fallback).
3. **Alias layer for stance pairs** (extension beyond NW Hub): map Ranger
   melee log names to ranged icon files (Hindering Strike→hindering-shot,
   Rapid Strike→rapid-shot, Split Strike→split-shot, Thorn Strike→thorn-ward,
   Rain of Swords→rain-of-arrows, Marauder's Rush→marauders-escape, …) or
   to the wiki melee files; verify each pair in-game/wiki before shipping —
   pairs above are pattern-inferred, not all confirmed.
4. **Category glyph fallback** for everything unmapped, matching NW Hub
   semantics: pet = paw, unknown class = `?`, plus DPSPULSE glyphs for
   Artifact/Mount/Belt/Proc (e.g. OpenUI/icon-font shapes, no game art).
   Never show a broken-image box: `onerror` hide + glyph behind, as NW
   Hub's classes page does (`onerror="this.style.display='none'"`).
5. **Class icons:** 9 lowercase webp files (or wiki
   `Class Icon Player <Internal> Selected.png` scaled to 64) + `?` tile.
   Emblems only where NW Hub uses them (classes pages, not logparser rows).
6. **Credit block:** footer "Icons/data credit: Neverwinter Hub
   (nw-hub.com)" + wiki attribution if wiki files used + unofficial fan
   disclaimer (Cryptic/Gearbox/WotC). Keep any embedded source tags intact.

## Open items

- NW Hub permission reply (bundling vs hotlink, credit wording).
- Tunnel Vision mount-power filename; artifact/belt icon folder
  (Annihilate, Mythallar Burst, Owlbear Figurine).
- Curtain Call / Bard `bard_*.png` icons broken on NW Hub — wiki or glyph.
- Confirm Ranger melee↔ranged alias pairs and the 6 class slots missing
  from both sources before extending beyond exact-clone behaviour.
