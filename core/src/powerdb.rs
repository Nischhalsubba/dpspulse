//! Power database: power name -> category, and class inference from a
//! player's power list. Mined from the golden log
//! (155,198 parsed / 22 dropped; 142 distinct counted-damage player
//! powers, 141 categorized = 99.3%; see POWERDB.md for coverage and
//! per-player class evidence) plus Neverwinter power knowledge for the
//! names present in that log (at-will / encounter / daily / artifact /
//! mount / belt slots, Bard songs counted as Daily, feat / item /
//! mechanic tick damage counted as Proc).
//!
//! Pure, dependency-free, WASM-safe. The caller supplies `pet` (the log
//! line's source entity is a companion/summon, not the owner); a small
//! set of dual-use powers (companion-cast Fireball / Magic Missile /
//! Sacred Flame, generic pet attacks) resolves to "Pet" only when
//! `pet` is true, while placed class powers whose ticks carry a source
//! entity (Thorn Ward, Split the Sky, Hellfire Ring, Tyrannical Curse,
//! Knight's Valor, Furious Immolation) keep their class category.

const AT_WILL: &[&str] = &[
    "Rapid Strike", "Rapid Shot", "Electric Shot",
    "Clear the Ground", "Penetrating Arrows", "Storm Strike",
    "Split Shot", "Split Strike", "Aimed Shot",
    "Chilling Cloud", "Magic Missile", "Ray of Frost",
    "Scorching Burst", "Storm Pillar", "Dark Helix",
    "Hellish Rebuke", "Eldritch Blast", "Hand of Blight",
    "Cloud of Steel", "Disheartening Strike", "Duelist's Flurry",
    "Sly Flourish", "Reprise", "Phantasmal Concerto",
    "Fleche", "Staccato", "Con Elemento",
    "Brazen Slash", "Guarded Strike", "Threatening Rush",
    "Shielding Strike", "Oath Strike", "Valorous Strike",
    "Radiant Slam", "Divine Fulmination", "Cure Wounds",
    "Brash Strike", "Relentless Slash", "Sacred Flame",
    "Astral Seal", "Lance of Faith",
];

const ENCOUNTER: &[&str] = &[
    "Hindering Strike", "Hindering Shot", "Thorn Strike",
    "Thorn Ward", "Throw Caution", "Split the Sky",
    "Constricting Arrow", "Steel Breeze", "Cordon of Arrows",
    "Plant Growth", "Hawk Dive", "Hawk Shot",
    "Binding Arrow", "Oak Skin", "Marauder's Escape",
    "Marauder's Rush", "Rain of Arrows", "Rain of Swords",
    "Icy Rays", "Repel", "Fireball",
    "Chill Strike", "Entangling Force", "Icy Terrain",
    "Conduit of Ice", "Shatter Strike", "Disintegrate",
    "Sudden Storm", "Steal Time", "Killing Flames",
    "Soul Scorch", "Hadar's Grasp", "Vampiric Embrace",
    "Curse Bite", "Fiery Bolt", "Hellfire Ring",
    "Blades of Vanquished Armies", "Arms of Hadar", "Dreadtheft",
    "Pillar of Power", "Lashing Blade", "Shadow Strike",
    "Impact Shot", "Dancing Lights", "Flourish",
    "Delayed Play", "Bassline", "Lunge",
    "Contre", "Ad Libitum", "Duet",
    "Volti Subito", "Shield Throw", "Knight's Valor",
    "Enforced Threat", "Smite", "Burning Light",
    "Sacred Weapon", "Vow of Enmity", "Binding Oath",
    "Divine Shelter", "Divine Touch", "Circle of Divinity",
    "Bane", "Bloodletter", "Frenzy",
    "Punishing Charge", "Not so Fast", "Steel Blitz",
    "Divine Glow", "Healing Word", "Bastion of Health",
    "Searing Javelin", "Daunting Light", "Forgemaster's Flame",
    "Break the Spirit", "Prophecy of Doom", "Astral Shield",
];

const DAILY: &[&str] = &[
    "Forest Ghost", "Disruptive Shot", "Seismic Shot",
    "Snipe", "Cold Steel Hurricane", "Ice Knife",
    "Furious Immolation", "Arcane Singularity", "Oppressive Force",
    "Tyrannical Curse", "Soul Siphon", "Hateful Knives",
    "Blaze Flamenco", "Sheltering Etude", "Rejuvenating Carol",
    "Defender's Minuet", "Warding Carol", "Inspiration",
    "Curtain Call", "Lore", "Divine Judgement",
    "Divine Champion", "Radiant Charge", "Guardian of Life",
    "Hallowed Ground", "Flame Strike", "Hammer of Fate",
    "Anointed Army", "Rampage",
];

const ARTIFACT: &[&str] = &[
    "Annihilate", "Mythallar Burst",
];

const MOUNT: &[&str] = &[
    "Infernal Pounce", "Tunnel Vision", "Giant Toad Tongue Lash",
    "Perilous Polymorph Potion",
];

const BELT: &[&str] = &[
    "Owlbear Figurine",
];

const PROC: &[&str] = &[
    "Glowing Flames", "Rimefire Smolder", "Smolder",
    "Enchanter's Hex", "Shatter", "Mark of the Giant Slayer, Rank 2",
    "Mark of the Giant Slayer", "Radiant Weapon", "Life Lessons",
    "Blade Storm", "Grasping Roots", "Thorned Roots",
    "Creeping Death", "Hungry Hex", "Shadow of Demise",
    "Blood Lust", "Shattered Resolve", "Infection",
    "Modifiers", "Black Flames", "Spiteful Hex",
    "Beacon of Meteor Swarm", "Lightning Flash", "Lightning Enchanted Weapon",
    "Perilous Polymorph Transmutation", "Mutation", "Reprisal Reflex",
    "Explosive Force", "Power at Any Cost", "Retaliate",
    "Tentacle Swipe", "Vistani Curse", "Controlled Momentum",
    "Smoldering Recovery", "Chill", "Storm Conduit",
    "Master Trapper", "Executioner's Zeal", "Combustive Action",
    "Dark Reimbursement", "One with the Shadows", "Midnight's Malady",
    "Critical Touch", "Hand of Divinity", "Aspect of Ice",
    "Blessed Advantage", "Providence", "Enhanced Application",
    "Regeneration", "Health Regen", "Self Revive",
    "Resurrection", "Heal", "Block",
    "Dig In", "Paralyze", "Vamp",
];

/// Powers that are companion/summon attacks when `pet` is true. Includes
/// dual-use names a companion can cast (Fireball, Magic Missile,
/// Sacred Flame); with `pet == false` those fall through to their class
/// category below.
const PET_POWERS: &[&str] = &[
    "Tail Sting", "Savage Pincers", "Loose the Ballista!",
    "Suppressing Fire!", "Slash", "Thrust",
    "Instructional Aid", "Wraith Claw", "Tempest Slash",
    "Quick Strike", "Tentacle Slam", "Chilling Vortex",
    "Breath of Frost", "Claws", "Impaling Fork",
    "Spine Fling", "Fork Throw", "Thrown Fork",
    "Poison", "Burn", "Soul Rupture",
    "Temptation Nova", "Phantasmic Wake", "Psionic Blast",
    "Mind Shock", "Mind Blast", "Static Discharge",
    "Headbutt", "Bash", "Fireball",
    "Magic Missile", "Sacred Flame",
];

/// Category of a power: one of "Encounter", "At-Will", "Daily",
/// "Artifact", "Mount", "Belt", "Pet", "Proc", "Unknown".
///
/// Unknown pet powers still return "Pet" (the source entity proves a
/// companion/summon dealt it); names containing a raw entity id
/// (parser artifacts such as `C[367418 Entity_Targetdummy],Bash`, the
/// single unknown in the golden log) return "Unknown" so diagnostics
/// surfaces them instead of silently bucketing them.
pub fn category(power: &str, pet: bool) -> &'static str {
    let p = power.trim();
    if p.contains("C[") || p.contains("P[") {
        return "Unknown";
    }
    if pet && PET_POWERS.contains(&p) {
        return "Pet";
    }
    if let Some(c) = lookup(p) {
        return c;
    }
    // Ranked variants ("Mark of the Giant Slayer, Rank 2") and Bard
    // Performer-feat improvisations share the base power's category.
    if let Some((base, _)) = p.split_once(", Rank") {
        if let Some(c) = lookup(base) {
            return c;
        }
    }
    if let Some(base) = p.strip_prefix("Improvised ") {
        if let Some(c) = lookup(base) {
            return c;
        }
    }
    if pet {
        return "Pet";
    }
    "Unknown"
}

fn lookup(p: &str) -> Option<&'static str> {
    if ENCOUNTER.contains(&p) {
        Some("Encounter")
    } else if AT_WILL.contains(&p) {
        Some("At-Will")
    } else if DAILY.contains(&p) {
        Some("Daily")
    } else if ARTIFACT.contains(&p) {
        Some("Artifact")
    } else if MOUNT.contains(&p) {
        Some("Mount")
    } else if BELT.contains(&p) {
        Some("Belt")
    } else if PROC.contains(&p) {
        Some("Proc")
    } else {
        None
    }
}

/// Class signature powers: (power, class, presence weight). Weight 2.0
/// for class-unique powers; 0.5 for companion-castable names
/// (Fireball / Magic Missile / Sacred Flame — a Portobello DaVinci
/// companion must not flip a Paladin healer to Wizard, as it nearly
/// does for Player 8 / Player 14 in the golden log) and
/// 1.0 for Healing Word. No Cleric appears in the golden log; the
/// Cleric rows are standard Devout/Arbiter powers so the class is
/// still detectable in other logs.
const SIGNATURES: &[(&str, &str, f64)] = &[
    ("Hindering Strike", "Ranger", 2.0),
    ("Hindering Shot", "Ranger", 2.0),
    ("Thorn Strike", "Ranger", 2.0),
    ("Thorn Ward", "Ranger", 2.0),
    ("Throw Caution", "Ranger", 2.0),
    ("Split the Sky", "Ranger", 2.0),
    ("Constricting Arrow", "Ranger", 2.0),
    ("Steel Breeze", "Ranger", 2.0),
    ("Cordon of Arrows", "Ranger", 2.0),
    ("Plant Growth", "Ranger", 2.0),
    ("Hawk Dive", "Ranger", 2.0),
    ("Rapid Strike", "Ranger", 2.0),
    ("Rapid Shot", "Ranger", 2.0),
    ("Electric Shot", "Ranger", 2.0),
    ("Clear the Ground", "Ranger", 2.0),
    ("Penetrating Arrows", "Ranger", 2.0),
    ("Storm Strike", "Ranger", 2.0),
    ("Forest Ghost", "Ranger", 2.0),
    ("Disruptive Shot", "Ranger", 2.0),
    ("Blade Storm", "Ranger", 2.0),
    ("Grasping Roots", "Ranger", 2.0),
    ("Thorned Roots", "Ranger", 2.0),
    ("Icy Rays", "Wizard", 2.0),
    ("Repel", "Wizard", 2.0),
    ("Chill Strike", "Wizard", 2.0),
    ("Entangling Force", "Wizard", 2.0),
    ("Icy Terrain", "Wizard", 2.0),
    ("Conduit of Ice", "Wizard", 2.0),
    ("Shatter Strike", "Wizard", 2.0),
    ("Chilling Cloud", "Wizard", 2.0),
    ("Ray of Frost", "Wizard", 2.0),
    ("Ice Knife", "Wizard", 2.0),
    ("Furious Immolation", "Wizard", 2.0),
    ("Glowing Flames", "Wizard", 2.0),
    ("Rimefire Smolder", "Wizard", 2.0),
    ("Smolder", "Wizard", 2.0),
    ("Enchanter's Hex", "Wizard", 2.0),
    ("Shatter", "Wizard", 2.0),
    ("Fireball", "Wizard", 0.5),
    ("Magic Missile", "Wizard", 0.5),
    ("Dark Helix", "Warlock", 2.0),
    ("Hellish Rebuke", "Warlock", 2.0),
    ("Killing Flames", "Warlock", 2.0),
    ("Soul Scorch", "Warlock", 2.0),
    ("Hadar's Grasp", "Warlock", 2.0),
    ("Vampiric Embrace", "Warlock", 2.0),
    ("Curse Bite", "Warlock", 2.0),
    ("Fiery Bolt", "Warlock", 2.0),
    ("Hellfire Ring", "Warlock", 2.0),
    ("Tyrannical Curse", "Warlock", 2.0),
    ("Creeping Death", "Warlock", 2.0),
    ("Hungry Hex", "Warlock", 2.0),
    ("Wraith Claw", "Warlock", 2.0),
    ("Lashing Blade", "Rogue", 2.0),
    ("Shadow Strike", "Rogue", 2.0),
    ("Impact Shot", "Rogue", 2.0),
    ("Cloud of Steel", "Rogue", 2.0),
    ("Disheartening Strike", "Rogue", 2.0),
    ("Hateful Knives", "Rogue", 2.0),
    ("Shadow of Demise", "Rogue", 2.0),
    ("Dancing Lights", "Bard", 2.0),
    ("Blaze Flamenco", "Bard", 2.0),
    ("Reprise", "Bard", 2.0),
    ("Phantasmal Concerto", "Bard", 2.0),
    ("Sheltering Etude", "Bard", 2.0),
    ("Rejuvenating Carol", "Bard", 2.0),
    ("Defender's Minuet", "Bard", 2.0),
    ("Inspiration", "Bard", 2.0),
    ("Curtain Call", "Bard", 2.0),
    ("Flourish", "Bard", 2.0),
    ("Shield Throw", "Fighter", 2.0),
    ("Brazen Slash", "Fighter", 2.0),
    ("Guarded Strike", "Fighter", 2.0),
    ("Threatening Rush", "Fighter", 2.0),
    ("Knight's Valor", "Fighter", 2.0),
    ("Enforced Threat", "Fighter", 2.0),
    ("Power at Any Cost", "Fighter", 2.0),
    ("Retaliate", "Fighter", 2.0),
    ("Shielding Strike", "Paladin", 2.0),
    ("Oath Strike", "Paladin", 2.0),
    ("Valorous Strike", "Paladin", 2.0),
    ("Radiant Slam", "Paladin", 2.0),
    ("Divine Fulmination", "Paladin", 2.0),
    ("Smite", "Paladin", 2.0),
    ("Burning Light", "Paladin", 2.0),
    ("Sacred Weapon", "Paladin", 2.0),
    ("Vow of Enmity", "Paladin", 2.0),
    ("Binding Oath", "Paladin", 2.0),
    ("Divine Judgement", "Paladin", 2.0),
    ("Divine Champion", "Paladin", 2.0),
    ("Divine Shelter", "Paladin", 2.0),
    ("Circle of Divinity", "Paladin", 2.0),
    ("Reprisal Reflex", "Paladin", 2.0),
    ("Brash Strike", "Barbarian", 2.0),
    ("Relentless Slash", "Barbarian", 2.0),
    ("Bloodletter", "Barbarian", 2.0),
    ("Frenzy", "Barbarian", 2.0),
    ("Punishing Charge", "Barbarian", 2.0),
    ("Not so Fast", "Barbarian", 2.0),
    ("Steel Blitz", "Barbarian", 2.0),
    ("Astral Seal", "Cleric", 2.0),
    ("Lance of Faith", "Cleric", 2.0),
    ("Divine Glow", "Cleric", 2.0),
    ("Bastion of Health", "Cleric", 2.0),
    ("Searing Javelin", "Cleric", 2.0),
    ("Daunting Light", "Cleric", 2.0),
    ("Forgemaster's Flame", "Cleric", 2.0),
    ("Break the Spirit", "Cleric", 2.0),
    ("Prophecy of Doom", "Cleric", 2.0),
    ("Guardian of Life", "Cleric", 2.0),
    ("Hallowed Ground", "Cleric", 2.0),
    ("Flame Strike", "Cleric", 2.0),
    ("Hammer of Fate", "Cleric", 2.0),
    ("Anointed Army", "Cleric", 2.0),
    ("Astral Shield", "Cleric", 2.0),
    ("Sacred Flame", "Cleric", 0.5),
    ("Healing Word", "Cleric", 1.0),
];

/// Infer a player's class from their (power name, damage) list — the
/// `powers` array of CLONE-SCHEMA.md. Returns one of "Ranger",
/// "Wizard", "Warlock", "Rogue", "Bard", "Fighter", "Cleric",
/// "Paladin", "Barbarian", or "?" when there is no signature evidence
/// (golden log: 16/17 classified, Player 17 — pet Bash only — is "?").
///
/// Scoring: each distinct signature power adds its presence weight
/// plus its share of the player's total damage, so breadth of class
/// kit beats one stray power (Player 12's single Hawk Dive does
/// not outweigh seven Warlock powers) while a lone signature still
/// classifies (Player 16: Relentless Slash only -> Barbarian).
/// A tie for first place, or a best score under one full signature
/// (2.0), returns "?".
/// Class-detection evidence: (class, score, signature powers seen),
/// score-desc. Same scoring as `class_for_powers`; Diagnostics shows
/// this so a "?" or a flip is explainable, not magic.
pub fn class_evidence(powers: &[(String, f64)])
    -> Vec<(&'static str, f64, Vec<&'static str>)> {
    let total: f64 = powers.iter().map(|(_, d)| d.max(0.0)).sum();
    let mut scores: Vec<(&'static str, f64, Vec<&'static str>)> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for (name, dmg) in powers {
        if seen.contains(&name.as_str()) { continue; }
        seen.push(name.as_str());
        if let Some(&(sig, class, weight)) =
            SIGNATURES.iter().find(|(p, _, _)| *p == name.as_str())
        {
            let share = if total > 0.0 { dmg.max(0.0) / total } else { 0.0 };
            match scores.iter_mut().find(|(c, _, _)| *c == class) {
                Some((_, s, sigs)) => { *s += weight + share; sigs.push(sig); }
                None => scores.push((class, weight + share, vec![sig])),
            }
        }
    }
    scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    scores
}
pub fn class_for_powers(powers: &[(String, f64)]) -> &'static str {
    let scores = class_evidence(powers);
    match scores.first() {
        Some(&(_, best, _)) if best >= 2.0 => {
            if scores.get(1).map(|(_, s, _)| (best - s).abs() < 1e-9).unwrap_or(false) {
                "?"
            } else {
                scores[0].0
            }
        }
        _ => "?",
    }
}

#[cfg(test)]
mod tests {
    use super::{category, class_for_powers};

    fn pw(list: &[(&str, f64)]) -> Vec<(String, f64)> {
        list.iter().map(|(n, d)| (n.to_string(), *d)).collect()
    }

    #[test]
    fn categories_from_golden_log() {
        // Class slots, incl. source-entity ticks keeping class category.
        assert_eq!(category("Hindering Strike", false), "Encounter");
        assert_eq!(category("Thorn Ward", true), "Encounter");
        assert_eq!(category("Split the Sky", true), "Encounter");
        assert_eq!(category("Rapid Strike", false), "At-Will");
        assert_eq!(category("Penetrating Arrows", false), "At-Will");
        assert_eq!(category("Forest Ghost", false), "Daily");
        assert_eq!(category("Blaze Flamenco", false), "Daily"); // Bard song
        assert_eq!(category("Soul Scorch", false), "Encounter"); // Warlock mechanic
        // Item slots.
        assert_eq!(category("Infernal Pounce", false), "Mount");
        assert_eq!(category("Tunnel Vision", false), "Mount");
        assert_eq!(category("Perilous Polymorph Potion", false), "Mount");
        assert_eq!(category("Annihilate", false), "Artifact");
        assert_eq!(category("Mythallar Burst", false), "Artifact");
        assert_eq!(category("Owlbear Figurine", false), "Belt");
        // Procs: feat/item/mechanic tick damage.
        assert_eq!(category("Glowing Flames", false), "Proc");
        assert_eq!(category("Shadow of Demise", false), "Proc");
        assert_eq!(category("Mark of the Giant Slayer, Rank 2", false), "Proc");
        assert_eq!(category("Radiant Weapon", false), "Proc");
        // Pet flag: dual-use and generic pet attacks.
        assert_eq!(category("Fireball", false), "Encounter");
        assert_eq!(category("Fireball", true), "Pet");
        assert_eq!(category("Magic Missile", true), "Pet");
        assert_eq!(category("Tail Sting", true), "Pet");
        assert_eq!(category("Some Unmapped Pet Attack", true), "Pet");
        // The golden log's single unknown: a parser artifact name.
        assert_eq!(category("C[367418 Entity_Targetdummy],Bash", true), "Unknown");
        assert_eq!(category("Frostbite", false), "Unknown"); // enemy power
    }

    #[test]
    fn classes_from_golden_log() {
        // Known classes (task brief) from top powers.
        assert_eq!(class_for_powers(&pw(&[("Hindering Strike", 516.0), ("Thorn Strike", 469.0), ("Infernal Pounce", 633.0)])), "Ranger");
        assert_eq!(class_for_powers(&pw(&[("Glowing Flames", 682.0), ("Icy Rays", 303.0), ("Ice Knife", 254.0)])), "Wizard");
        assert_eq!(class_for_powers(&pw(&[("Dark Helix", 132.0), ("Killing Flames", 126.0), ("Tunnel Vision", 171.0)])), "Warlock");
        assert_eq!(class_for_powers(&pw(&[("Shadow of Demise", 220.0), ("Lashing Blade", 122.0)])), "Rogue");
        assert_eq!(class_for_powers(&pw(&[("Dancing Lights", 30.0), ("Blaze Flamenco", 22.0), ("Tempest Slash", 33.0)])), "Bard");
        assert_eq!(class_for_powers(&pw(&[("Power at Any Cost", 45.0), ("Shield Throw", 18.0)])), "Fighter");
        // Remaining golden players.
        assert_eq!(class_for_powers(&pw(&[("Smite", 7.9), ("Fireball", 7.1), ("Magic Missile", 6.4), ("Shielding Strike", 5.0)])), "Paladin");
        assert_eq!(class_for_powers(&pw(&[("Divine Judgement", 0.9), ("Fireball", 0.3), ("Divine Fulmination", 0.24)])), "Paladin");
        assert_eq!(class_for_powers(&pw(&[("Bloodletter", 8.2), ("Frenzy", 7.6), ("Brash Strike", 6.9)])), "Barbarian");
        assert_eq!(class_for_powers(&pw(&[("Relentless Slash", 0.12), ("Static Discharge", 0.20)])), "Barbarian");
        assert_eq!(class_for_powers(&pw(&[("Tyrannical Curse", 2.1), ("Hawk Dive", 1.2), ("Curse Bite", 2.0)])), "Warlock");
        assert_eq!(class_for_powers(&pw(&[("Sacred Flame", 0.29), ("Valorous Strike", 0.22), ("Burning Light", 0.12)])), "Paladin");
        // Player 17: pet Bash only -> unknown, matching NW Hub.
        assert_eq!(class_for_powers(&pw(&[("Bash", 0.01)])), "?");
        assert_eq!(class_for_powers(&[]), "?");
    }
}
