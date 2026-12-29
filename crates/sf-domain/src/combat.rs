//! Deterministic battle simulation shared by all fight types.
//!
//! The class mechanics and damage formulas are ported from the
//! `sf-api` simulator by Marenga (originally based on Ernest Koguc's
//! sf-simulator). The engine is deliberately independent of transport and
//! storage types: callers build [`Fighter`] values from a player, monster,
//! companion or NPC and hand sides of fighters to [`simulate_battle`].

#![allow(
    clippy::cast_possible_wrap, clippy::cast_sign_loss,
    clippy::cast_precision_loss, clippy::cast_possible_truncation,
    clippy::too_many_arguments, clippy::indexing_slicing
)]

use crate::PollSnapshot;

const STRENGTH: usize = 0;
const DEXTERITY: usize = 1;
const INTELLIGENCE: usize = 2;
const CONSTITUTION: usize = 3;
const LUCK: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Class {
    #[default]
    Warrior,
    Mage,
    Scout,
    Assassin,
    BattleMage,
    Berserker,
    DemonHunter,
    Druid,
    Bard,
    Necromancer,
    Paladin,
    PlagueDoctor,
    BloodWeaver,
}

impl Class {
    pub fn from_db(raw: i64) -> Option<Self> {
        Some(match raw {
            1 => Self::Warrior,
            2 => Self::Mage,
            3 => Self::Scout,
            4 => Self::Assassin,
            5 => Self::BattleMage,
            6 => Self::Berserker,
            7 => Self::DemonHunter,
            8 => Self::Druid,
            9 => Self::Bard,
            10 => Self::Necromancer,
            11 => Self::Paladin,
            12 => Self::PlagueDoctor,
            13 => Self::BloodWeaver,
            _ => return None,
        })
    }

    pub fn to_db(self) -> i64 {
        match self {
            Self::Warrior => 1,
            Self::Mage => 2,
            Self::Scout => 3,
            Self::Assassin => 4,
            Self::BattleMage => 5,
            Self::Berserker => 6,
            Self::DemonHunter => 7,
            Self::Druid => 8,
            Self::Bard => 9,
            Self::Necromancer => 10,
            Self::Paladin => 11,
            Self::PlagueDoctor => 12,
            Self::BloodWeaver => 13,
        }
    }

    pub fn main_attribute(self) -> usize {
        use Class::*;
        match self {
            BloodWeaver | Paladin | BattleMage | Berserker | Warrior => {
                STRENGTH
            }
            Assassin | DemonHunter | Scout | PlagueDoctor => DEXTERITY,
            Druid | Bard | Necromancer | Mage => INTELLIGENCE,
        }
    }

    pub fn weapon_multiplier(self) -> f64 {
        use Class::*;
        match self {
            PlagueDoctor | Paladin | Warrior | Assassin | BattleMage
            | Berserker | BloodWeaver => 2.0,
            Scout | DemonHunter => 2.5,
            Mage | Druid | Bard | Necromancer => 4.5,
        }
    }

    pub fn health_multiplier(self, is_companion: bool) -> f64 {
        use Class::*;
        match self {
            Warrior if is_companion => 6.1,
            Warrior | BattleMage | Druid | BloodWeaver => 5.0,
            Paladin => 6.0,
            PlagueDoctor | Scout | Assassin | Berserker | DemonHunter
            | Necromancer => 4.0,
            Mage | Bard => 2.0,
        }
    }

    pub fn armor_multiplier(self) -> f64 {
        match self {
            Class::BattleMage => 5.0,
            Class::Bard | Class::Necromancer | Class::PlagueDoctor => 2.0,
            Class::Berserker => 0.5,
            _ => 1.0,
        }
    }

    pub fn max_armor_reduction(self) -> u32 {
        match self {
            Class::Mage => 10,
            Class::Warrior
            | Class::BattleMage
            | Class::DemonHunter
            | Class::Bard => 50,
            Class::Paladin => 45,
            Class::Scout
            | Class::Assassin
            | Class::Berserker
            | Class::BloodWeaver
            | Class::Druid => 25,
            Class::Necromancer | Class::PlagueDoctor => 20,
        }
    }

    pub fn damage_multiplier(self) -> f64 {
        match self {
            Class::Assassin => 0.625,
            Class::Berserker | Class::PlagueDoctor => 1.25,
            Class::Druid => 1.0 / 3.0,
            Class::Bard => 1.125,
            Class::Necromancer => 5.0 / 9.0,
            Class::Paladin => 0.833,
            _ => 1.0,
        }
    }

    pub fn can_wear_shield(self) -> bool {
        matches!(self, Self::Paladin | Self::Warrior)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Element {
    Fire,
    Cold,
    Lightning,
}

impl Element {
    fn index(self) -> usize {
        match self {
            Self::Fire => 0,
            Self::Cold => 1,
            Self::Lightning => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DamageRange {
    pub min: f64,
    pub max: f64,
}

impl std::ops::Mul<f64> for DamageRange {
    type Output = DamageRange;
    fn mul(self, rhs: f64) -> DamageRange {
        DamageRange {
            min: self.min * rhs,
            max: self.max * rhs,
        }
    }
}

impl std::ops::MulAssign<f64> for DamageRange {
    fn mul_assign(&mut self, rhs: f64) {
        self.min *= rhs;
        self.max *= rhs;
    }
}

#[derive(Debug, Clone)]
pub struct Weapon {
    pub rune_value: i32,
    pub rune_type: Option<Element>,
    pub damage: DamageRange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Minion {
    #[default]
    Skeleton,
    Hound,
    Golem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FighterState {
    #[default]
    Normal,
    EagleForm,
    BearForm,
    DefensiveStance,
    OffensiveStance,
    Frenzy,
}

impl FighterState {
    pub fn to_wire(self) -> i64 {
        match self {
            Self::Normal => 0,
            Self::EagleForm => 10,
            Self::BearForm => 11,
            Self::DefensiveStance => 20,
            Self::OffensiveStance => 21,
            Self::Frenzy => 30,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BattleOutcome {
    #[default]
    Normal,
    Blocked,
    Evaded,
}

impl BattleOutcome {
    pub fn to_wire(self) -> i64 {
        match self {
            Self::Normal => 0,
            Self::Blocked => 3,
            Self::Evaded => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleActionType {
    Attack,
    Crit,
    MushroomCatapult,
    Summon,
    MinionAttack,
    MinionAttackCrit,
    Swoop,
    SwoopCrit,
    BattleMageFireball,
    AssassinMainHand,
    AssassinOffHand,
    Revive,
    ThrowPoison,
    PoisonTick,
}

impl BattleActionType {
    pub fn to_wire(self) -> i64 {
        match self {
            Self::Attack => 0,
            Self::Crit => 1,
            Self::MushroomCatapult => 2,
            Self::BattleMageFireball => 10,
            Self::Summon => 11,
            Self::MinionAttack => 12,
            Self::Swoop => 13,
            Self::Revive => 14,
            Self::MinionAttackCrit => 15,
            Self::SwoopCrit => 16,
            Self::ThrowPoison => 17,
            Self::PoisonTick => 19,
            Self::AssassinMainHand => 100,
            Self::AssassinOffHand => 101,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveEffect {
    Ability {
        id: u32,
        remaining_rounds: u32,
    },
    Minion {
        minion_type: Minion,
        remaining_actions: u32,
    },
    Poison {
        id: u32,
        remaining_rounds: u32,
    },
}

#[derive(Debug, Clone)]
pub struct BattleAction {
    pub acting_id: i64,
    pub target_life: i64,
    pub actor_life: i64,
    pub action: BattleActionType,
    pub outcome: BattleOutcome,
    pub actor_effect: Option<ActiveEffect>,
    pub opponent_effect: Option<ActiveEffect>,
    pub actor_state: FighterState,
    pub defender_state: FighterState,
}

#[derive(Debug, Clone)]
pub struct Fighter {
    pub id: i64,
    pub name: String,
    pub class: Class,
    pub level: u16,
    pub attributes: [u32; 5],
    pub max_health: f64,
    pub armor: u32,
    pub first_weapon: Option<Weapon>,
    pub second_weapon: Option<Weapon>,
    pub has_reaction_enchant: bool,
    pub crit_dmg_multi: f64,
    pub resistances: [i32; 3],
    pub portal_dmg_bonus: f64,
    pub is_companion: bool,
    pub gladiator_lvl: u32,
}

#[derive(Debug, Clone)]
pub struct Monster {
    pub name: String,
    pub level: u16,
    pub class: Class,
    pub attributes: [u32; 5],
    pub hp: u64,
    pub min_dmg: u32,
    pub max_dmg: u32,
    pub armor: u32,
    pub runes: Option<MonsterRunes>,
}

#[derive(Debug, Clone)]
pub struct MonsterRunes {
    pub damage_type: Element,
    pub damage: i32,
    pub resistances: [i32; 3],
}

impl Monster {
    pub fn to_fighter(&self, id: i64) -> Fighter {
        let weapon = Weapon {
            rune_value: self.runes.as_ref().map_or(0, |runes| runes.damage),
            rune_type: self.runes.as_ref().map(|runes| runes.damage_type),
            damage: DamageRange {
                min: f64::from(self.min_dmg),
                max: f64::from(self.max_dmg),
            },
        };
        let second_weapon =
            (self.class == Class::Assassin).then(|| weapon.clone());
        let resistances = self
            .runes
            .as_ref()
            .map_or([0; 3], |runes| runes.resistances);
        Fighter {
            id,
            name: self.name.clone(),
            class: self.class,
            level: self.level,
            attributes: self.attributes,
            max_health: self.hp as f64,
            armor: self.armor,
            first_weapon: Some(weapon),
            second_weapon,
            has_reaction_enchant: false,
            crit_dmg_multi: 2.0,
            resistances,
            portal_dmg_bonus: 0.0,
            is_companion: false,
            gladiator_lvl: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BattleReport {
    pub left_won: bool,
    pub duels: Vec<DuelLog>,
    pub broken: bool,
}

#[derive(Debug, Clone)]
pub struct DuelLog {
    pub left_index: usize,
    pub right_index: usize,
    pub left_won: bool,
    pub actions: Vec<BattleAction>,
}

#[derive(Debug, Clone, Copy)]
struct Rng {
    state: u64,
}

impl Rng {
    fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_add(0x9E37_79B9_7F4A_7C15),
        }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64)
    }

    fn bool(&mut self) -> bool {
        self.next_u64() & (1 << 63) != 0
    }

    fn range(&mut self, low: u32, high: u32) -> u32 {
        if high <= low {
            return low;
        }
        low + (self.next_u64() % u64::from(high - low + 1)) as u32
    }
}

#[derive(Debug, Clone)]
struct InBattleFighter {
    id: i64,
    class: Class,
    max_health: f64,
    health: f64,
    damage: DamageRange,
    reaction: u8,
    crit_chance: f64,
    crit_dmg_multi: f64,
    opponent_is_mage: bool,
    class_data: ClassData,
    last_revived: bool,
}

#[derive(Debug, Clone)]
enum ClassData {
    Warrior {
        block_chance: i32,
    },
    Mage,
    Scout,
    Assassin {
        secondary_damage: DamageRange,
    },
    BattleMage {
        fireball_dmg: f64,
    },
    Berserker {
        frenzy_attacks: u32,
    },
    DemonHunter {
        revive_count: u32,
    },
    Druid {
        is_in_bear_form: bool,
        rage_crit_chance: f64,
        has_just_dodged: bool,
        swoop_chance: f64,
        swoop_dmg_multi: f64,
    },
    Bard {
        melody_remaining_rounds: i32,
        melody_cooldown_rounds: i32,
        melody_dmg_multi: f64,
    },
    Necromancer {
        damage_multi: f64,
        minion: Option<Minion>,
        minion_remaining_rounds: i32,
        skeleton_revived: i32,
    },
    Paladin {
        initial_armor_reduction: f64,
        stance: Stance,
    },
    PlagueDoctor {
        poison_remaining_round: usize,
        poison_dmg_multis: [f64; 3],
    },
    BloodWeaver {
        death_seal_active: bool,
        dot_remaining_rounds: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stance {
    Regular,
    Defensive,
    Offensive,
}

impl Stance {
    fn damage_multiplier(self) -> f64 {
        match self {
            Stance::Regular => 1.0,
            Stance::Defensive => 1.0 / 0.833 * 0.568,
            Stance::Offensive => 1.0 / 0.833 * 1.253,
        }
    }

    fn block_chance(self) -> u8 {
        match self {
            Stance::Regular => 30,
            Stance::Defensive => 50,
            Stance::Offensive => 25,
        }
    }

    fn state(self) -> FighterState {
        match self {
            Stance::Regular => FighterState::Normal,
            Stance::Defensive => FighterState::DefensiveStance,
            Stance::Offensive => FighterState::OffensiveStance,
        }
    }
}

fn calculate_crit_chance(
    main: &Fighter,
    opponent: &Fighter,
    cap: f64,
    crit_bonus: f64,
) -> f64 {
    let luck_factor = f64::from(main.attributes[LUCK]) * 5.0;
    let opponent_level_factor = f64::from(opponent.level.max(1)) * 2.0;
    let crit_chance = luck_factor / opponent_level_factor / 100.0 + crit_bonus;
    crit_chance.min(cap)
}

fn calculate_damage(
    attacker: &Fighter,
    target: &Fighter,
    is_secondary: bool,
) -> DamageRange {
    let weapon = if is_secondary {
        &attacker.second_weapon
    } else {
        &attacker.first_weapon
    };
    let mut damage = get_base_damage(weapon.as_ref(), attacker, is_secondary);

    damage *= 1.0 + attacker.portal_dmg_bonus / 100.0;
    apply_attributes_bonus(attacker, target, &mut damage);
    apply_rune_bonus(weapon.as_ref(), target, &mut damage);
    damage *= 1.0 - calculate_damage_reduction(attacker, target);
    damage *= calculate_damage_multiplier(attacker, target);
    damage
}

fn apply_rune_bonus(
    weapon: Option<&Weapon>,
    target: &Fighter,
    damage: &mut DamageRange,
) {
    let Some(weapon) = weapon else { return };
    let Some(element) = weapon.rune_type else {
        return;
    };

    let enemy_rune_resistence = 75.min(target.resistances[element.index()]);
    let mut rune_bonus = f64::from(weapon.rune_value) / 100.0;
    rune_bonus *= (100.0 - f64::from(enemy_rune_resistence)) / 100.0;
    rune_bonus += 1.0;
    *damage *= rune_bonus;
}

fn apply_attributes_bonus(
    attacker: &Fighter,
    target: &Fighter,
    damage: &mut DamageRange,
) {
    let main_attribute = attacker.class.main_attribute();
    let mut attribute = attacker.attributes[main_attribute] / 2;
    attribute = attribute.max(
        attacker.attributes[main_attribute]
            .saturating_sub(target.attributes[main_attribute] / 2),
    );
    let attribute_bonus = 1.0 + f64::from(attribute) / 10.0;
    *damage *= attribute_bonus;
}

fn calculate_hit_damage(
    damage: &DamageRange,
    round: u32,
    crit_chance: f64,
    crit_multiplier: f64,
    rng: &mut Rng,
) -> (f64, bool) {
    let base_damage = rng.f64() * (1.0 + damage.max - damage.min) + damage.min;
    let mut dmg = base_damage * (1.0 + (f64::from(round) - 1.0) * (1.0 / 6.0));
    let is_crit = rng.f64() < crit_chance;
    if is_crit {
        dmg *= crit_multiplier;
    }
    (dmg, is_crit)
}

fn calculate_swoop_damage(attacker: &Fighter, target: &Fighter) -> f64 {
    let dmg_multiplier = calculate_damage_multiplier(attacker, target);
    let base_dmg_multiplier = Class::Druid.damage_multiplier();
    let class_specific_dmg_multiplier = dmg_multiplier / base_dmg_multiplier;
    (dmg_multiplier / class_specific_dmg_multiplier + 0.8)
        * class_specific_dmg_multiplier
        / dmg_multiplier
}

fn get_base_damage(
    weapon: Option<&Weapon>,
    attacker: &Fighter,
    is_secondary: bool,
) -> DamageRange {
    let hand_damage = get_hand_damage(attacker, is_secondary);
    let Some(weapon) = weapon else {
        return hand_damage;
    };
    if weapon.damage.min < hand_damage.min
        && weapon.damage.max < hand_damage.max
    {
        return hand_damage;
    }
    weapon.damage
}

fn get_hand_damage(attacker: &Fighter, is_secondary: bool) -> DamageRange {
    if attacker.level <= 10 {
        return DamageRange { min: 1.0, max: 2.0 };
    }

    let mut multiplier = 0.7;
    if attacker.class == Class::Assassin {
        multiplier = if is_secondary { 1.25 } else { 0.875 };
    }

    let weapon_multi = attacker.class.weapon_multiplier();
    let damage: f64 =
        multiplier * (f64::from(attacker.level) - 9.0) * weapon_multi;
    let min = 1.0f64.max((damage * 2.0 / 3.0).ceil());
    let max = 2.0f64.max((damage * 4.0 / 3.0).round());
    DamageRange { min, max }
}

fn calculate_fire_ball_damage(attacker: &Fighter, target: &Fighter) -> f64 {
    if target.class == Class::Mage {
        return 0.0;
    }
    let multiplier = target.class.health_multiplier(target.is_companion);
    let dmg = (multiplier * 0.05 * attacker.max_health).ceil();
    (target.max_health / 3.0).ceil().min(dmg)
}

fn calculate_damage_reduction(attacker: &Fighter, target: &Fighter) -> f64 {
    if attacker.class == Class::Mage {
        return 0.0;
    }
    if target.armor == 0 {
        return 0.0;
    }
    let max_dmg_reduction = target.class.max_armor_reduction();
    let damage_reduction = target.class.armor_multiplier()
        * f64::from(target.armor)
        / f64::from(attacker.level.max(1))
        / 100.0;
    damage_reduction.min(f64::from(max_dmg_reduction) / 100.0)
}

fn calculate_damage_multiplier(attacker: &Fighter, target: &Fighter) -> f64 {
    let base_multi = attacker.class.damage_multiplier();
    match (attacker.class, target.class) {
        (Class::Mage, Class::Paladin) | (Class::Paladin, Class::Mage) => {
            base_multi * 1.5
        }
        (Class::Druid, Class::Mage) => base_multi * 4.0 / 3.0,
        (Class::Druid, Class::DemonHunter) => base_multi * 1.15,
        (Class::Bard, Class::PlagueDoctor) => base_multi * 1.05,
        (Class::Necromancer, Class::DemonHunter) => base_multi + 0.1,
        (Class::PlagueDoctor, Class::DemonHunter) => base_multi * 1.06,
        _ => base_multi,
    }
}

fn class_state(data: &ClassData) -> FighterState {
    match data {
        ClassData::Druid {
            is_in_bear_form: true,
            ..
        } => FighterState::BearForm,
        ClassData::Druid { .. } => FighterState::EagleForm,
        ClassData::Paladin { stance, .. } => stance.state(),
        ClassData::Berserker { frenzy_attacks } if *frenzy_attacks > 0 => {
            FighterState::Frenzy
        }
        _ => FighterState::Normal,
    }
}

/// Convert floating combat health to the integer values shown in the
/// fight log. A living fighter must never be displayed at 0 HP just because
/// the remaining health is a fraction below 0.5.
fn display_life(health: f64) -> i64 {
    if health > 0.0 {
        health.ceil() as i64
    } else {
        health.floor() as i64
    }
}

fn push_action(
    log: &mut Vec<BattleAction>,
    actor_id: i64,
    actor_life: f64,
    target: &mut InBattleFighter,
    action: BattleActionType,
    outcome: BattleOutcome,
    actor_state: FighterState,
    actor_effect: Option<ActiveEffect>,
    opponent_effect: Option<ActiveEffect>,
) {
    let revived = std::mem::take(&mut target.last_revived);
    let target_state = class_state(&target.class_data);
    let target_display = display_life(target.health);
    log.push(BattleAction {
        acting_id: actor_id,
        actor_life: display_life(actor_life),
        target_life: if revived { 0 } else { target_display },
        action,
        outcome,
        actor_state,
        defender_state: target_state,
        actor_effect,
        opponent_effect,
    });
    if revived {
        log.push(BattleAction {
            acting_id: target.id,
            actor_life: target_display,
            target_life: display_life(actor_life),
            action: BattleActionType::Revive,
            outcome: BattleOutcome::Normal,
            actor_state: target_state,
            defender_state: actor_state,
            actor_effect: None,
            opponent_effect: None,
        });
    }
}

impl InBattleFighter {
    fn update_opponent(
        &mut self,
        main: &Fighter,
        opponent: &Fighter,
        reduce_gladiator: bool,
    ) {
        self.damage = calculate_damage(main, opponent, false);

        let mut crit_dmg_multi = main.crit_dmg_multi;
        if reduce_gladiator {
            let glad_lvl = main.gladiator_lvl.min(opponent.gladiator_lvl);
            crit_dmg_multi -= f64::from(glad_lvl) * 0.11;
        }
        self.crit_dmg_multi = crit_dmg_multi;
        self.crit_chance = calculate_crit_chance(main, opponent, 0.5, 0.0);
        self.class_data.update_opponent(main, opponent);
        self.opponent_is_mage = opponent.class == Class::Mage;
    }

    fn attack(
        &mut self,
        target: &mut InBattleFighter,
        round: &mut u32,
        rng: &mut Rng,
        log: &mut Vec<BattleAction>,
    ) -> bool {
        if target.class == Class::Mage
            && matches!(
                self.class,
                Class::Druid
                    | Class::Bard
                    | Class::Necromancer
                    | Class::Paladin
                    | Class::PlagueDoctor
                    | Class::BloodWeaver
            )
        {
            return self.attack_generic(target, round, rng, log);
        }

        match &mut self.class_data {
            ClassData::Assassin { secondary_damage } => {
                let secondary_damage = *secondary_damage;
                *round += 1;
                match target.will_take_attack(rng) {
                    None => {
                        let (dmg, _) = calculate_hit_damage(
                            &self.damage, *round, self.crit_chance,
                            self.crit_dmg_multi, rng,
                        );
                        let (dead, blocked) =
                            target.take_attack_dmg(dmg, round, rng);
                        push_action(
                            log,
                            self.id,
                            self.health,
                            target,
                            BattleActionType::AssassinMainHand,
                            if blocked {
                                BattleOutcome::Blocked
                            } else {
                                BattleOutcome::Normal
                            },
                            FighterState::Normal,
                            None,
                            None,
                        );
                        if dead {
                            return true;
                        }
                    }
                    Some(outcome) => {
                        push_action(
                            log,
                            self.id,
                            self.health,
                            target,
                            BattleActionType::AssassinMainHand,
                            outcome,
                            FighterState::Normal,
                            None,
                            None,
                        );
                    }
                }

                *round += 1;
                match target.will_take_attack(rng) {
                    None => {
                        let (dmg, _) = calculate_hit_damage(
                            &secondary_damage, *round, self.crit_chance,
                            self.crit_dmg_multi, rng,
                        );
                        let (dead, blocked) =
                            target.take_attack_dmg(dmg, round, rng);
                        push_action(
                            log,
                            self.id,
                            self.health,
                            target,
                            BattleActionType::AssassinOffHand,
                            if blocked {
                                BattleOutcome::Blocked
                            } else {
                                BattleOutcome::Normal
                            },
                            FighterState::Normal,
                            None,
                            None,
                        );
                        dead
                    }
                    Some(outcome) => {
                        push_action(
                            log,
                            self.id,
                            self.health,
                            target,
                            BattleActionType::AssassinOffHand,
                            outcome,
                            FighterState::Normal,
                            None,
                            None,
                        );
                        false
                    }
                }
            }
            ClassData::Druid {
                has_just_dodged,
                rage_crit_chance,
                is_in_bear_form,
                swoop_chance,
                swoop_dmg_multi,
            } => {
                if *has_just_dodged {
                    *is_in_bear_form = true;
                    *has_just_dodged = false;
                    *round += 1;
                    if let Some(outcome) = target.will_take_attack(rng) {
                        push_action(
                            log,
                            self.id,
                            self.health,
                            target,
                            BattleActionType::Attack,
                            outcome,
                            FighterState::BearForm,
                            None,
                            None,
                        );
                        return false;
                    }
                    let rage_crit_multi = 6.0 * self.crit_dmg_multi / 2.0;
                    let (dmg, is_crit) = calculate_hit_damage(
                        &self.damage, *round, *rage_crit_chance,
                        rage_crit_multi, rng,
                    );
                    let (dead, blocked) =
                        target.take_attack_dmg(dmg, round, rng);
                    push_action(
                        log,
                        self.id,
                        self.health,
                        target,
                        if is_crit {
                            BattleActionType::Crit
                        } else {
                            BattleActionType::Attack
                        },
                        if blocked {
                            BattleOutcome::Blocked
                        } else {
                            BattleOutcome::Normal
                        },
                        FighterState::BearForm,
                        None,
                        None,
                    );
                    return dead;
                }

                *is_in_bear_form = false;
                let do_swoop_attack = rng.f64() < *swoop_chance;
                if do_swoop_attack {
                    *round += 1;
                    *swoop_chance = (*swoop_chance + 0.05).min(0.5);
                    match target.will_take_attack(rng) {
                        Some(outcome) => {
                            push_action(
                                log,
                                self.id,
                                self.health,
                                target,
                                BattleActionType::Swoop,
                                outcome,
                                FighterState::EagleForm,
                                None,
                                None,
                            );
                        }
                        None => {
                            let swoop_dmg_multi = *swoop_dmg_multi;
                            let (base, is_crit) = calculate_hit_damage(
                                &self.damage, *round, self.crit_chance,
                                self.crit_dmg_multi, rng,
                            );
                            let swoop_dmg = base * swoop_dmg_multi;
                            let (dead, blocked) =
                                target.take_attack_dmg(swoop_dmg, round, rng);
                            push_action(
                                log,
                                self.id,
                                self.health,
                                target,
                                if is_crit {
                                    BattleActionType::SwoopCrit
                                } else {
                                    BattleActionType::Swoop
                                },
                                if blocked {
                                    BattleOutcome::Blocked
                                } else {
                                    BattleOutcome::Normal
                                },
                                FighterState::EagleForm,
                                None,
                                None,
                            );
                            if dead {
                                return true;
                            }
                        }
                    }
                }

                self.attack_generic(target, round, rng, log)
            }
            ClassData::Bard {
                melody_remaining_rounds,
                melody_cooldown_rounds,
                melody_dmg_multi,
            } => {
                if *melody_remaining_rounds <= 0 && *melody_cooldown_rounds <= 0
                {
                    let (length, multi) = match rng.range(0, 3) {
                        0 | 1 => (3, 1.4),
                        2 => (3, 1.2),
                        _ => (4, 1.6),
                    };
                    *melody_remaining_rounds = length;
                    *melody_dmg_multi = multi;
                    *melody_cooldown_rounds = 4;
                } else if *melody_remaining_rounds == 0 {
                    *melody_dmg_multi = 1.0;
                }
                *melody_remaining_rounds -= 1;
                *melody_cooldown_rounds -= 1;
                let dmg_multi = *melody_dmg_multi;

                *round += 1;
                match target.will_take_attack(rng) {
                    Some(outcome) => {
                        push_action(
                            log,
                            self.id,
                            self.health,
                            target,
                            BattleActionType::Attack,
                            outcome,
                            FighterState::Normal,
                            None,
                            None,
                        );
                        false
                    }
                    None => {
                        let (base, is_crit) = calculate_hit_damage(
                            &self.damage, *round, self.crit_chance,
                            self.crit_dmg_multi, rng,
                        );
                        let dmg = base * dmg_multi;
                        let (dead, blocked) =
                            target.take_attack_dmg(dmg, round, rng);
                        push_action(
                            log,
                            self.id,
                            self.health,
                            target,
                            if is_crit {
                                BattleActionType::Crit
                            } else {
                                BattleActionType::Attack
                            },
                            if blocked {
                                BattleOutcome::Blocked
                            } else {
                                BattleOutcome::Normal
                            },
                            FighterState::Normal,
                            None,
                            None,
                        );
                        dead
                    }
                }
            }
            ClassData::Necromancer {
                minion,
                minion_remaining_rounds,
                ..
            } => {
                *round += 1;
                if minion.is_none() && rng.bool() {
                    let (new_type, new_rounds) = match rng.range(0, 2) {
                        0 => (Minion::Skeleton, 3),
                        1 => (Minion::Hound, 2),
                        _ => (Minion::Golem, 4),
                    };
                    *minion = Some(new_type);
                    *minion_remaining_rounds = new_rounds;
                    push_action(
                        log,
                        self.id,
                        self.health,
                        target,
                        BattleActionType::Summon,
                        BattleOutcome::Normal,
                        FighterState::Normal,
                        Some(ActiveEffect::Minion {
                            minion_type: new_type,
                            remaining_actions: new_rounds as u32,
                        }),
                        None,
                    );
                    return self.attack_with_minion(target, round, rng, log);
                }

                if target.will_take_attack(rng).is_none() {
                    let (dmg, is_crit) = calculate_hit_damage(
                        &self.damage, *round, self.crit_chance,
                        self.crit_dmg_multi, rng,
                    );
                    let (dead, blocked) =
                        target.take_attack_dmg(dmg, round, rng);
                    push_action(
                        log,
                        self.id,
                        self.health,
                        target,
                        if is_crit {
                            BattleActionType::Crit
                        } else {
                            BattleActionType::Attack
                        },
                        if blocked {
                            BattleOutcome::Blocked
                        } else {
                            BattleOutcome::Normal
                        },
                        FighterState::Normal,
                        None,
                        None,
                    );
                    if dead {
                        return true;
                    }
                } else {
                    push_action(
                        log,
                        self.id,
                        self.health,
                        target,
                        BattleActionType::Attack,
                        BattleOutcome::Evaded,
                        FighterState::Normal,
                        None,
                        None,
                    );
                }

                self.attack_with_minion(target, round, rng, log)
            }
            ClassData::Paladin { stance, .. } => {
                *round += 1;
                if rng.bool() {
                    *stance = match stance {
                        Stance::Regular => Stance::Defensive,
                        Stance::Defensive => Stance::Offensive,
                        Stance::Offensive => Stance::Regular,
                    };
                }
                let state = stance.state();
                let dmg_multi = stance.damage_multiplier();
                match target.will_take_attack(rng) {
                    Some(outcome) => {
                        push_action(
                            log,
                            self.id,
                            self.health,
                            target,
                            BattleActionType::Attack,
                            outcome,
                            state,
                            None,
                            None,
                        );
                        false
                    }
                    None => {
                        let (base, is_crit) = calculate_hit_damage(
                            &self.damage, *round, self.crit_chance,
                            self.crit_dmg_multi, rng,
                        );
                        let dmg = base * dmg_multi;
                        let (dead, blocked) =
                            target.take_attack_dmg(dmg, round, rng);
                        push_action(
                            log,
                            self.id,
                            self.health,
                            target,
                            if is_crit {
                                BattleActionType::Crit
                            } else {
                                BattleActionType::Attack
                            },
                            if blocked {
                                BattleOutcome::Blocked
                            } else {
                                BattleOutcome::Normal
                            },
                            state,
                            None,
                            None,
                        );
                        dead
                    }
                }
            }
            ClassData::PlagueDoctor {
                poison_remaining_round,
                poison_dmg_multis,
            } => {
                if *poison_remaining_round == 0 && rng.bool() {
                    *round += 1;
                    if let Some(outcome) = target.will_take_attack(rng) {
                        push_action(
                            log,
                            self.id,
                            self.health,
                            target,
                            BattleActionType::ThrowPoison,
                            outcome,
                            FighterState::Normal,
                            None,
                            None,
                        );
                        return false;
                    }
                    *poison_remaining_round = 3;
                    let dmg_multi = poison_dmg_multis[2];
                    let (base, _) = calculate_hit_damage(
                        &self.damage, *round, self.crit_chance,
                        self.crit_dmg_multi, rng,
                    );
                    let dmg = base * dmg_multi;
                    let (dead, blocked) =
                        target.take_attack_dmg(dmg, round, rng);
                    push_action(
                        log,
                        self.id,
                        self.health,
                        target,
                        BattleActionType::ThrowPoison,
                        if blocked {
                            BattleOutcome::Blocked
                        } else {
                            BattleOutcome::Normal
                        },
                        FighterState::Normal,
                        None,
                        Some(ActiveEffect::Poison {
                            id: 0,
                            remaining_rounds: 3,
                        }),
                    );
                    return dead;
                }

                if *poison_remaining_round > 0 {
                    *round += 1;
                    *poison_remaining_round -= 1;
                    let dmg_multi = poison_dmg_multis[*poison_remaining_round];
                    let (base, _) = calculate_hit_damage(
                        &self.damage, *round, self.crit_chance,
                        self.crit_dmg_multi, rng,
                    );
                    let dmg = base * dmg_multi;
                    let (dead, blocked) = if target.class == Class::Paladin {
                        target.health -= dmg;
                        (target.health <= 0.0, false)
                    } else {
                        target.take_attack_dmg(dmg, round, rng)
                    };
                    push_action(
                        log,
                        self.id,
                        self.health,
                        target,
                        BattleActionType::PoisonTick,
                        if blocked {
                            BattleOutcome::Blocked
                        } else {
                            BattleOutcome::Normal
                        },
                        FighterState::Normal,
                        None,
                        Some(ActiveEffect::Poison {
                            id: 0,
                            remaining_rounds: (*poison_remaining_round) as u32,
                        }),
                    );
                    if dead {
                        return true;
                    }
                }

                self.attack_generic(target, round, rng, log)
            }
            ClassData::BloodWeaver {
                death_seal_active,
                dot_remaining_rounds,
            } => {
                if *dot_remaining_rounds > 0 {
                    *round += 1;
                    *dot_remaining_rounds -= 1;
                    let (base, _) = calculate_hit_damage(
                        &self.damage, *round, self.crit_chance,
                        self.crit_dmg_multi, rng,
                    );
                    let dot_dmg = base * 0.15;
                    let (dead, blocked) =
                        target.take_attack_dmg(dot_dmg, round, rng);
                    push_action(
                        log,
                        self.id,
                        self.health,
                        target,
                        BattleActionType::PoisonTick,
                        if blocked {
                            BattleOutcome::Blocked
                        } else {
                            BattleOutcome::Normal
                        },
                        FighterState::Normal,
                        None,
                        None,
                    );
                    if dead {
                        return true;
                    }
                }

                *round += 1;
                let opponent_was_defeated =
                    if target.will_take_attack(rng).is_none() {
                        let (dmg, is_crit) = calculate_hit_damage(
                            &self.damage, *round, self.crit_chance,
                            self.crit_dmg_multi, rng,
                        );
                        let (dead, blocked) =
                            target.take_attack_dmg(dmg, round, rng);
                        if *death_seal_active
                            && *dot_remaining_rounds == 0
                            && rng.f64() < 0.20
                        {
                            *dot_remaining_rounds = 2;
                        }
                        push_action(
                            log,
                            self.id,
                            self.health,
                            target,
                            if is_crit {
                                BattleActionType::Crit
                            } else {
                                BattleActionType::Attack
                            },
                            if blocked {
                                BattleOutcome::Blocked
                            } else {
                                BattleOutcome::Normal
                            },
                            FighterState::Normal,
                            None,
                            None,
                        );
                        dead
                    } else {
                        push_action(
                            log,
                            self.id,
                            self.health,
                            target,
                            BattleActionType::Attack,
                            BattleOutcome::Evaded,
                            FighterState::Normal,
                            None,
                            None,
                        );
                        false
                    };

                if opponent_was_defeated {
                    return true;
                }

                let hp_sacrifice = self.health * 0.10;
                if !*death_seal_active
                    && self.health > hp_sacrifice
                    && rng.f64() < 0.30
                {
                    self.health -= hp_sacrifice;
                    *round += 1;
                    if target.will_take_attack(rng).is_none() {
                        let (dmg, is_crit) = calculate_hit_damage(
                            &self.damage, *round, self.crit_chance,
                            self.crit_dmg_multi, rng,
                        );
                        let (dead, blocked) =
                            target.take_attack_dmg(dmg, round, rng);
                        push_action(
                            log,
                            self.id,
                            self.health,
                            target,
                            if is_crit {
                                BattleActionType::Crit
                            } else {
                                BattleActionType::Attack
                            },
                            if blocked {
                                BattleOutcome::Blocked
                            } else {
                                BattleOutcome::Normal
                            },
                            FighterState::Normal,
                            None,
                            None,
                        );
                        if dead {
                            return true;
                        }
                    } else {
                        push_action(
                            log,
                            self.id,
                            self.health,
                            target,
                            BattleActionType::Attack,
                            BattleOutcome::Evaded,
                            FighterState::Normal,
                            None,
                            None,
                        );
                    }
                }
                false
            }
            ClassData::Mage => {
                let (dmg, is_crit) = calculate_hit_damage(
                    &self.damage, *round, self.crit_chance,
                    self.crit_dmg_multi, rng,
                );
                let (dead, blocked) = target.take_attack_dmg(dmg, round, rng);
                push_action(
                    log,
                    self.id,
                    self.health,
                    target,
                    if is_crit {
                        BattleActionType::Crit
                    } else {
                        BattleActionType::Attack
                    },
                    if blocked {
                        BattleOutcome::Blocked
                    } else {
                        BattleOutcome::Normal
                    },
                    FighterState::Normal,
                    None,
                    None,
                );
                dead
            }
            _ => self.attack_generic(target, round, rng, log),
        }
    }

    fn attack_generic(
        &mut self,
        target: &mut InBattleFighter,
        round: &mut u32,
        rng: &mut Rng,
        log: &mut Vec<BattleAction>,
    ) -> bool {
        *round += 1;
        if let Some(outcome) = target.will_take_attack(rng) {
            push_action(
                log,
                self.id,
                self.health,
                target,
                BattleActionType::Attack,
                outcome,
                class_state(&self.class_data),
                None,
                None,
            );
            return false;
        }

        let (dmg, is_crit) = calculate_hit_damage(
            &self.damage, *round, self.crit_chance, self.crit_dmg_multi, rng,
        );
        let (dead, blocked) = target.take_attack_dmg(dmg, round, rng);
        push_action(
            log,
            self.id,
            self.health,
            target,
            if is_crit {
                BattleActionType::Crit
            } else {
                BattleActionType::Attack
            },
            if blocked {
                BattleOutcome::Blocked
            } else {
                BattleOutcome::Normal
            },
            class_state(&self.class_data),
            None,
            None,
        );
        dead
    }

    fn attack_before_fight(
        &mut self,
        target: &mut InBattleFighter,
        round: &mut u32,
        rng: &mut Rng,
        log: &mut Vec<BattleAction>,
    ) -> bool {
        match &self.class_data {
            ClassData::BattleMage { fireball_dmg } => {
                let fireball_dmg = *fireball_dmg;
                *round += 1;
                let (dead, blocked) =
                    target.take_attack_dmg(fireball_dmg, round, rng);
                push_action(
                    log,
                    self.id,
                    self.health,
                    target,
                    BattleActionType::BattleMageFireball,
                    if blocked {
                        BattleOutcome::Blocked
                    } else {
                        BattleOutcome::Normal
                    },
                    FighterState::Normal,
                    None,
                    None,
                );
                dead
            }
            _ => false,
        }
    }

    fn will_skips_opponent_round(
        &mut self,
        target: &InBattleFighter,
        rng: &mut Rng,
    ) -> bool {
        match &mut self.class_data {
            ClassData::Berserker { frenzy_attacks } => {
                if target.class == Class::Mage {
                    return false;
                }
                if *frenzy_attacks < 14 && rng.bool() {
                    *frenzy_attacks += 1;
                    return true;
                }
                *frenzy_attacks = 0;
                false
            }
            _ => false,
        }
    }

    fn take_attack_dmg(
        &mut self,
        damage: f64,
        round: &mut u32,
        rng: &mut Rng,
    ) -> (bool, bool) {
        self.last_revived = false;
        match &mut self.class_data {
            ClassData::DemonHunter { revive_count } => {
                self.health -= damage;
                if self.health > 0.0 {
                    return (false, false);
                }
                if self.opponent_is_mage {
                    return (true, false);
                }
                let revive_chance = 0.44 - (f64::from(*revive_count) * 0.11);
                if revive_chance <= 0.0 || rng.f64() >= revive_chance {
                    return (true, false);
                }
                *round += 1;
                *revive_count += 1;
                self.health = self.max_health * 0.25;
                self.last_revived = true;
                (false, false)
            }
            ClassData::Paladin {
                stance,
                initial_armor_reduction,
            } => {
                let current_armor_reduction = match stance {
                    Stance::Regular | Stance::Defensive => 1.0,
                    Stance::Offensive => {
                        1.0 / (1.0 - *initial_armor_reduction)
                            * (1.0 - initial_armor_reduction.min(0.20))
                    }
                };
                let actual_damage = damage * current_armor_reduction;
                if self.opponent_is_mage {
                    self.health -= actual_damage;
                    return (self.health <= 0.0, false);
                }
                if *stance == Stance::Defensive
                    && rng.range(1, 100) <= u32::from(stance.block_chance())
                {
                    let heal_cap = actual_damage * 0.3;
                    self.health +=
                        (self.max_health - self.health).clamp(0.0, heal_cap);
                    return (false, true);
                }
                self.health -= actual_damage;
                (self.health <= 0.0, false)
            }
            ClassData::BloodWeaver {
                death_seal_active, ..
            } => {
                self.health -= damage;
                if self.health > 0.0 {
                    return (false, false);
                }
                if self.opponent_is_mage || *death_seal_active {
                    return (true, false);
                }
                *death_seal_active = true;
                self.health = self.max_health * 0.50;
                self.last_revived = true;
                *round += 1;
                (false, false)
            }
            _ => {
                self.health -= damage;
                (self.health <= 0.0, false)
            }
        }
    }

    fn will_take_attack(&mut self, rng: &mut Rng) -> Option<BattleOutcome> {
        match &mut self.class_data {
            ClassData::Warrior { block_chance } => {
                if rng.range(1, 100) > *block_chance as u32 {
                    None
                } else {
                    Some(BattleOutcome::Blocked)
                }
            }
            ClassData::Assassin { .. } | ClassData::Scout => {
                if rng.bool() {
                    None
                } else {
                    Some(BattleOutcome::Evaded)
                }
            }
            ClassData::Druid {
                is_in_bear_form,
                has_just_dodged,
                ..
            } => {
                if !*is_in_bear_form && rng.range(1, 100) <= 35 {
                    *has_just_dodged = true;
                    Some(BattleOutcome::Evaded)
                } else {
                    None
                }
            }
            ClassData::Necromancer { minion, .. } => {
                if self.opponent_is_mage {
                    return None;
                }
                if *minion != Some(Minion::Golem) {
                    return None;
                }
                if rng.range(1, 100) > 25 {
                    None
                } else {
                    Some(BattleOutcome::Evaded)
                }
            }
            ClassData::Paladin { stance, .. } => {
                if *stance == Stance::Defensive
                    || rng.range(1, 100) > u32::from(stance.block_chance())
                {
                    None
                } else {
                    Some(BattleOutcome::Blocked)
                }
            }
            ClassData::PlagueDoctor {
                poison_remaining_round,
                ..
            } => {
                let chance = match poison_remaining_round {
                    3 => 65,
                    2 => 50,
                    1 => 35,
                    _ => 20,
                };
                if rng.range(1, 100) > chance {
                    None
                } else {
                    Some(BattleOutcome::Evaded)
                }
            }
            ClassData::BloodWeaver {
                death_seal_active, ..
            } => {
                if self.opponent_is_mage {
                    return None;
                }
                if *death_seal_active && rng.range(1, 100) <= 25 {
                    Some(BattleOutcome::Evaded)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn attack_with_minion(
        &mut self,
        target: &mut InBattleFighter,
        round: &mut u32,
        rng: &mut Rng,
        log: &mut Vec<BattleAction>,
    ) -> bool {
        let ClassData::Necromancer {
            minion,
            minion_remaining_rounds,
            skeleton_revived,
            damage_multi,
        } = &mut self.class_data
        else {
            return false;
        };

        if minion.is_none() {
            return false;
        }

        *round += 1;
        *minion_remaining_rounds -= 1;

        if *minion_remaining_rounds == 0
            && *minion == Some(Minion::Skeleton)
            && *skeleton_revived < 1
            && rng.bool()
        {
            *minion_remaining_rounds = 1;
            *skeleton_revived += 1;
        } else if *minion_remaining_rounds == 0 {
            *minion = None;
            *skeleton_revived = 0;
        }

        let current_minion = *minion;
        let remaining = (*minion_remaining_rounds).max(0) as u32;
        let effect = current_minion.map(|minion_type| ActiveEffect::Minion {
            minion_type,
            remaining_actions: remaining,
        });

        if let Some(outcome) = target.will_take_attack(rng) {
            push_action(
                log,
                self.id,
                self.health,
                target,
                BattleActionType::MinionAttack,
                outcome,
                FighterState::Normal,
                effect,
                None,
            );
            return false;
        }

        let mut crit_chance = self.crit_chance;
        let mut crit_multi = self.crit_dmg_multi;
        if current_minion == Some(Minion::Hound) {
            crit_chance = (crit_chance + 0.1).min(0.6);
            crit_multi = 2.5 * (crit_multi / 2.0);
        }

        let (mut dmg, is_crit) = calculate_hit_damage(
            &self.damage, *round, crit_chance, crit_multi, rng,
        );

        let base_multi = *damage_multi;
        let minion_dmg_multiplier = match current_minion {
            Some(Minion::Skeleton) => (base_multi + 0.25) / base_multi,
            Some(Minion::Hound) => (base_multi + 1.0) / base_multi,
            Some(Minion::Golem) => 1.0,
            None => 0.0,
        };
        dmg *= minion_dmg_multiplier;

        let (dead, blocked) = target.take_attack_dmg(dmg, round, rng);
        push_action(
            log,
            self.id,
            self.health,
            target,
            if is_crit {
                BattleActionType::MinionAttackCrit
            } else {
                BattleActionType::MinionAttack
            },
            if blocked {
                BattleOutcome::Blocked
            } else {
                BattleOutcome::Normal
            },
            FighterState::Normal,
            effect,
            None,
        );
        dead
    }
}

impl InBattleFighter {
    fn new(
        main: &Fighter,
        opponent: &Fighter,
        reduce_gladiator: bool,
    ) -> InBattleFighter {
        let class_data = ClassData::new(main, opponent);
        let mut res = InBattleFighter {
            id: main.id,
            class: main.class,
            health: main.max_health,
            max_health: main.max_health,
            reaction: u8::from(main.has_reaction_enchant),
            damage: DamageRange::default(),
            crit_chance: 0.0,
            crit_dmg_multi: 0.0,
            opponent_is_mage: false,
            class_data,
            last_revived: false,
        };
        res.update_opponent(main, opponent, reduce_gladiator);
        res
    }
}

impl ClassData {
    fn update_opponent(&mut self, main: &Fighter, opponent: &Fighter) {
        match self {
            ClassData::Bard { .. }
            | ClassData::DemonHunter { .. }
            | ClassData::Mage
            | ClassData::Scout
            | ClassData::Warrior { .. }
            | ClassData::Paladin { .. }
            | ClassData::BloodWeaver { .. } => {}
            ClassData::Assassin { secondary_damage } => {
                *secondary_damage = calculate_damage(main, opponent, true);
            }
            ClassData::BattleMage { fireball_dmg, .. } => {
                *fireball_dmg = calculate_fire_ball_damage(main, opponent);
            }
            ClassData::Berserker {
                frenzy_attacks: chain_attack_counter,
            } => *chain_attack_counter = 0,
            ClassData::Druid {
                rage_crit_chance,
                swoop_dmg_multi,
                ..
            } => {
                *rage_crit_chance =
                    calculate_crit_chance(main, opponent, 0.75, 0.1);
                *swoop_dmg_multi = calculate_swoop_damage(main, opponent);
            }
            ClassData::Necromancer { damage_multi, .. } => {
                *damage_multi = calculate_damage_multiplier(main, opponent);
            }
            ClassData::PlagueDoctor {
                poison_dmg_multis, ..
            } => {
                let base_dmg_multi =
                    calculate_damage_multiplier(main, opponent);
                let dmg_multiplier = Class::PlagueDoctor.damage_multiplier();
                let class_dmg_multi = base_dmg_multi / dmg_multiplier;
                *poison_dmg_multis = [
                    (base_dmg_multi - 0.9 * class_dmg_multi) / base_dmg_multi,
                    (base_dmg_multi - 0.55 * class_dmg_multi) / base_dmg_multi,
                    (base_dmg_multi - 0.2 * class_dmg_multi) / base_dmg_multi,
                ];
            }
        }
        // Paladin's initial armor reduction depends on the opponent and is
        // updated separately; match guard above skips it only for variants
        // that hold no opponent-dependent reduction.
        if let ClassData::Paladin {
            initial_armor_reduction,
            stance,
        } = self
        {
            *initial_armor_reduction =
                calculate_damage_reduction(opponent, main);
            let _ = stance;
        }
    }

    fn new(main: &Fighter, opponent: &Fighter) -> ClassData {
        let mut res = match main.class {
            Class::Warrior if main.is_companion => {
                ClassData::Warrior { block_chance: 0 }
            }
            Class::Warrior => ClassData::Warrior { block_chance: 25 },
            Class::Mage => ClassData::Mage,
            Class::Scout => ClassData::Scout,
            Class::Assassin => ClassData::Assassin {
                secondary_damage: DamageRange::default(),
            },
            Class::BattleMage => ClassData::BattleMage { fireball_dmg: 0.0 },
            Class::Berserker => ClassData::Berserker { frenzy_attacks: 0 },
            Class::DemonHunter => ClassData::DemonHunter { revive_count: 0 },
            Class::Druid => ClassData::Druid {
                rage_crit_chance: 0.0,
                is_in_bear_form: false,
                has_just_dodged: false,
                swoop_chance: 0.15,
                swoop_dmg_multi: 0.0,
            },
            Class::Bard => ClassData::Bard {
                melody_remaining_rounds: -1,
                melody_cooldown_rounds: 0,
                melody_dmg_multi: 1.0,
            },
            Class::Necromancer => ClassData::Necromancer {
                damage_multi: 0.0,
                minion: None,
                minion_remaining_rounds: 0,
                skeleton_revived: 0,
            },
            Class::Paladin => ClassData::Paladin {
                initial_armor_reduction: 0.0,
                stance: Stance::Regular,
            },
            Class::PlagueDoctor => ClassData::PlagueDoctor {
                poison_remaining_round: 0,
                poison_dmg_multis: [0.0; 3],
            },
            Class::BloodWeaver => ClassData::BloodWeaver {
                death_seal_active: false,
                dot_remaining_rounds: 0,
            },
        };
        res.update_opponent(main, opponent);
        res
    }
}

fn perform_single_fight(
    left: &[Fighter],
    right: &[Fighter],
    is_arena_battle: bool,
    rng: &mut Rng,
) -> (bool, bool, Vec<DuelLog>) {
    let mut left_idx = 0usize;
    let mut right_idx = 0usize;
    let mut left_in_battle: Option<InBattleFighter> = None;
    let mut right_in_battle: Option<InBattleFighter> = None;
    let mut duels = Vec::new();

    for _ in 0..500 {
        let Some(left_fighter) = left.get(left_idx) else {
            return (false, false, duels);
        };
        let Some(right_fighter) = right.get(right_idx) else {
            return (true, false, duels);
        };

        let left_b = left_in_battle.get_or_insert_with(|| {
            InBattleFighter::new(left_fighter, right_fighter, is_arena_battle)
        });
        let right_b = right_in_battle.get_or_insert_with(|| {
            InBattleFighter::new(right_fighter, left_fighter, is_arena_battle)
        });

        let mut actions = Vec::new();
        let outcome = perform_fight(left_b, right_b, rng, &mut actions);

        match outcome {
            DuelOutcome::LeftWon => {
                duels.push(DuelLog {
                    left_index: left_idx,
                    right_index: right_idx,
                    left_won: true,
                    actions,
                });
                right_idx += 1;
                right_in_battle = None;
                if right_idx >= right.len() {
                    return (true, false, duels);
                }
                if let (Some(l), Some(next_right)) =
                    (left_in_battle.as_mut(), right.get(right_idx))
                {
                    l.update_opponent(
                        left_fighter, next_right, is_arena_battle,
                    );
                }
            }
            DuelOutcome::RightWon => {
                duels.push(DuelLog {
                    left_index: left_idx,
                    right_index: right_idx,
                    left_won: false,
                    actions,
                });
                left_idx += 1;
                left_in_battle = None;
                if left_idx >= left.len() {
                    return (false, false, duels);
                }
                if let (Some(r), Some(next_left)) =
                    (right_in_battle.as_mut(), left.get(left_idx))
                {
                    r.update_opponent(
                        next_left, right_fighter, is_arena_battle,
                    );
                }
            }
            DuelOutcome::Broken => {
                duels.push(DuelLog {
                    left_index: left_idx,
                    right_index: right_idx,
                    left_won: false,
                    actions,
                });
                return (false, true, duels);
            }
        }
    }

    (left_idx >= left.len(), true, duels)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DuelOutcome {
    LeftWon,
    RightWon,
    Broken,
}

fn perform_fight(
    char_side: &mut InBattleFighter,
    dungeon_side: &mut InBattleFighter,
    rng: &mut Rng,
    log: &mut Vec<BattleAction>,
) -> DuelOutcome {
    let char_side_starts =
        char_side.reaction > dungeon_side.reaction || rng.bool();
    let (attacker, defender) = if char_side_starts {
        (char_side, dungeon_side)
    } else {
        (dungeon_side, char_side)
    };
    let mut round = 0u32;

    if attacker.attack_before_fight(defender, &mut round, rng, log) {
        return outcome_from_bool(char_side_starts);
    }
    if defender.attack_before_fight(attacker, &mut round, rng, log) {
        return outcome_from_bool(!char_side_starts);
    }

    for _ in 0..1_000_000 {
        let skip_round = defender.will_skips_opponent_round(attacker, rng);
        if !skip_round && attacker.attack(defender, &mut round, rng, log) {
            return outcome_from_bool(char_side_starts);
        }

        let skip_round = attacker.will_skips_opponent_round(defender, rng);
        if !skip_round && defender.attack(attacker, &mut round, rng, log) {
            return outcome_from_bool(!char_side_starts);
        }
    }
    DuelOutcome::Broken
}

fn outcome_from_bool(result: bool) -> DuelOutcome {
    if result {
        DuelOutcome::LeftWon
    } else {
        DuelOutcome::RightWon
    }
}

/// Run one complete battle between two ordered sides of fighters.
///
/// The report contains the winner and one [`DuelLog`] per 1v1 match-up.
/// `is_arena_battle` controls the gladiator reduction rule.
pub fn simulate_battle(
    left: &[Fighter],
    right: &[Fighter],
    seed: u64,
    is_arena_battle: bool,
) -> BattleReport {
    if left.is_empty() {
        return BattleReport {
            left_won: false,
            duels: Vec::new(),
            broken: false,
        };
    }
    if right.is_empty() {
        return BattleReport {
            left_won: true,
            duels: Vec::new(),
            broken: false,
        };
    }

    let mut rng = Rng::new(seed);
    let (left_won, broken, duels) =
        perform_single_fight(left, right, is_arena_battle, &mut rng);
    BattleReport {
        left_won,
        duels,
        broken,
    }
}

/// Build a combat [`Fighter`] from a loaded player poll snapshot.
pub fn fighter_from_snapshot(snap: &PollSnapshot) -> Fighter {
    let c = &snap.character;
    let class = Class::from_db(c.class).unwrap_or_default();
    let is_companion = false;

    let mut base_attrs = [0u32; 5];
    for (idx, value) in c.attributes.iter().enumerate() {
        if idx < base_attrs.len() {
            base_attrs[idx] = (*value).max(0) as u32;
        }
    }

    let mut add_attrs = [0u32; 5];
    let mut extra_crit_dmg = 0.0f64;
    let mut has_reaction = false;
    let mut armor = 0u32;
    let mut weapon: Option<Weapon> = None;
    let mut offhand: Option<Weapon> = None;
    let mut resistances = [0i32; 3];
    let mut extra_hp_percent = 0u32;

    for item in snap.items.iter().filter(|item| {
        item.container == "equipment" && (0..10).contains(&item.slot)
    }) {
        let item_type = item.item_type;
        if matches!(item_type, 3..=10) {
            armor = armor.saturating_add(item.value1.max(0) as u32);
        }

        let mut rune: Option<(i64, i64)> = None;
        for (typ, val) in [
            (item.atr_typ1, item.atr_val1),
            (item.atr_typ2, item.atr_val2),
            (item.atr_typ3, item.atr_val3),
        ] {
            if typ == 0 || val == 0 {
                continue;
            }
            match typ {
                1..=5 => {
                    let idx = (typ - 1) as usize;
                    if idx < add_attrs.len() {
                        add_attrs[idx] =
                            add_attrs[idx].saturating_add(val.max(0) as u32);
                    }
                }
                6 => {
                    let val = val.max(0) as u32;
                    for attr in &mut add_attrs {
                        *attr = attr.saturating_add(val);
                    }
                }
                21 => {
                    let val = val.max(0) as u32;
                    for idx in [STRENGTH, CONSTITUTION, LUCK] {
                        add_attrs[idx] = add_attrs[idx].saturating_add(val);
                    }
                }
                22 => {
                    let val = val.max(0) as u32;
                    for idx in [DEXTERITY, CONSTITUTION, LUCK] {
                        add_attrs[idx] = add_attrs[idx].saturating_add(val);
                    }
                }
                23 => {
                    let val = val.max(0) as u32;
                    for idx in [INTELLIGENCE, CONSTITUTION, LUCK] {
                        add_attrs[idx] = add_attrs[idx].saturating_add(val);
                    }
                }
                31..=42 => rune = Some((typ, val)),
                _ => {}
            }
        }

        if item.gem_type >= 10 && item.gem_power > 0 {
            let mut value = item.gem_power.max(0) as u32;
            if item_type == 1 && !is_companion {
                value = value.saturating_mul(2);
            }
            match item.gem_type % 10 {
                0 => {
                    add_attrs[STRENGTH] =
                        add_attrs[STRENGTH].saturating_add(value)
                }
                1 => {
                    add_attrs[DEXTERITY] =
                        add_attrs[DEXTERITY].saturating_add(value)
                }
                2 => {
                    add_attrs[INTELLIGENCE] =
                        add_attrs[INTELLIGENCE].saturating_add(value)
                }
                3 => {
                    add_attrs[CONSTITUTION] =
                        add_attrs[CONSTITUTION].saturating_add(value)
                }
                4 => add_attrs[LUCK] = add_attrs[LUCK].saturating_add(value),
                5 => {
                    for attr in &mut add_attrs {
                        *attr = attr.saturating_add(value);
                    }
                }
                6 => {
                    add_attrs[CONSTITUTION] =
                        add_attrs[CONSTITUTION].saturating_add(value);
                    let main = class.main_attribute();
                    add_attrs[main] = add_attrs[main].saturating_add(value);
                }
                _ => {}
            }
        }

        match item.enchantment {
            11 => extra_crit_dmg += 0.05,
            51 => has_reaction = true,
            _ => {}
        }

        if let Some((rune_type, rune_value)) = rune {
            let value = rune_value
                .clamp(i64::from(i32::MIN), i64::from(i32::MAX))
                as i32;
            match rune_type {
                35 => {
                    extra_hp_percent =
                        extra_hp_percent.saturating_add(value.max(0) as u32);
                }
                36 => resistances[Element::Fire.index()] += value,
                37 => resistances[Element::Cold.index()] += value,
                38 => resistances[Element::Lightning.index()] += value,
                39 => {
                    for res in &mut resistances {
                        *res += value;
                    }
                }
                _ => {}
            }
        }

        if item_type == 1 {
            let mut weapon_rune_value = 0;
            let mut weapon_rune_type = None;
            if let Some((rune_type, rune_value)) = rune {
                let element = match rune_type {
                    40 => Some(Element::Fire),
                    41 => Some(Element::Cold),
                    42 => Some(Element::Lightning),
                    _ => None,
                };
                if let Some(element) = element {
                    weapon_rune_type = Some(element);
                    weapon_rune_value = rune_value
                        .clamp(i64::from(i32::MIN), i64::from(i32::MAX))
                        as i32;
                }
            }
            let res = Weapon {
                rune_value: weapon_rune_value,
                rune_type: weapon_rune_type,
                damage: DamageRange {
                    min: item.value1.max(0) as f64,
                    max: item.value2.max(0) as f64,
                },
            };
            match item.slot {
                8 => weapon = Some(res),
                9 => offhand = Some(res),
                _ => {}
            }
        }
    }

    let mut attributes = add_attrs;
    let class_bonus = if class == Class::BattleMage {
        0.1111
    } else {
        0.0
    };
    for idx in 0..attributes.len() {
        let bonus = (f64::from(attributes[idx]) * class_bonus).trunc() as u32;
        attributes[idx] = attributes[idx]
            .saturating_add(bonus)
            .saturating_add(base_attrs[idx]);
    }

    let mut total = (f64::from(attributes[CONSTITUTION])
        * class.health_multiplier(is_companion))
    .trunc() as i64;
    total *= c.level.max(1) + 1;
    total +=
        (total as f64 * (f64::from(extra_hp_percent) / 100.0)).trunc() as i64;
    let max_health = total.max(1) as f64;

    let crit_dmg_multi = 2.0 + extra_crit_dmg;

    Fighter {
        id: c.id,
        name: c.name.clone(),
        class,
        level: c.level.clamp(1, i64::from(u16::MAX)) as u16,
        attributes,
        max_health,
        armor,
        first_weapon: weapon,
        second_weapon: offhand,
        has_reaction_enchant: has_reaction,
        crit_dmg_multi,
        resistances,
        portal_dmg_bonus: 0.0,
        is_companion,
        gladiator_lvl: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CharacterData;

    fn fighter(class: Class, level: u16, health: f64) -> Fighter {
        Fighter {
            id: 1,
            name: "Test".to_string(),
            class,
            level,
            attributes: [20, 20, 20, 20, 20],
            max_health: health,
            armor: 0,
            first_weapon: Some(Weapon {
                rune_value: 0,
                rune_type: None,
                damage: DamageRange { min: 5.0, max: 9.0 },
            }),
            second_weapon: (class == Class::Assassin).then_some(Weapon {
                rune_value: 0,
                rune_type: None,
                damage: DamageRange { min: 5.0, max: 9.0 },
            }),
            has_reaction_enchant: false,
            crit_dmg_multi: 2.0,
            resistances: [0; 3],
            portal_dmg_bonus: 0.0,
            is_companion: false,
            gladiator_lvl: 0,
        }
    }

    #[test]
    fn battle_terminates_and_logs_actions() {
        for class in [
            Class::Warrior,
            Class::Mage,
            Class::Scout,
            Class::Assassin,
            Class::BattleMage,
            Class::Berserker,
            Class::DemonHunter,
            Class::Druid,
            Class::Bard,
            Class::Necromancer,
            Class::Paladin,
            Class::PlagueDoctor,
            Class::BloodWeaver,
        ] {
            let left = fighter(class, 20, 500.0);
            let right = fighter(Class::Warrior, 20, 500.0);
            let report = simulate_battle(&[left], &[right], 42, true);
            assert!(!report.broken, "{class:?}");
            assert_eq!(report.duels.len(), 1, "{class:?}");
            assert!(!report.duels[0].actions.is_empty(), "{class:?}");
        }
    }

    #[test]
    fn winner_is_deterministic_for_same_seed() {
        let left = fighter(Class::Warrior, 30, 1000.0);
        let right = fighter(Class::Mage, 30, 1000.0);
        let a = simulate_battle(
            std::slice::from_ref(&left),
            std::slice::from_ref(&right),
            7,
            true,
        );
        let b = simulate_battle(&[left], &[right], 7, true);
        assert_eq!(a.left_won, b.left_won);
        assert_eq!(a.duels[0].actions.len(), b.duels[0].actions.len());
    }

    #[test]
    fn living_fighters_never_show_zero_health_and_revives_are_explicit() {
        let mut saw_revive = false;
        for seed in 0..200u64 {
            let left = fighter(Class::BloodWeaver, 1, 20.0);
            let mut right = fighter(Class::Warrior, 1, 20.0);
            right.id = 2;
            let report = simulate_battle(&[left], &[right], seed, true);
            let actions = &report.duels[0].actions;
            for (idx, action) in actions.iter().enumerate() {
                assert_ne!(
                    action.actor_life, 0,
                    "dead actor should not act: seed {seed} action {idx}"
                );
                if action.action == BattleActionType::Revive {
                    saw_revive = true;
                    assert!(action.actor_life > 0);
                }
                if action.target_life == 0
                    && let Some(next) = actions.get(idx + 1)
                {
                    assert_eq!(
                        next.action,
                        BattleActionType::Revive,
                        "target stayed alive at 0: seed {seed} action {idx}"
                    );
                    assert!(next.acting_id != action.acting_id);
                }
            }
        }
        assert!(saw_revive);
    }

    #[test]
    fn snapshot_stats_include_attributes_and_health() {
        let snap = PollSnapshot {
            character: CharacterData {
                id: 5,
                name: "Hero".to_string(),
                class: 8,
                level: 10,
                attributes: [10, 10, 50, 20, 5],
                ..Default::default()
            },
            ..Default::default()
        };
        let f = fighter_from_snapshot(&snap);
        assert_eq!(f.class, Class::Druid);
        assert_eq!(f.attributes, [10, 10, 50, 20, 5]);
        let expected = (20.0f64 * 5.0).trunc() as i64 * (10 + 1);
        assert_eq!(f.max_health, expected as f64);
    }
}
