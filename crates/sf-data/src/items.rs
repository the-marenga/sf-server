use std::sync::OnceLock;

pub const ITEM_TYPE_WEAPON: i64 = 1;
pub const ITEM_TYPE_SHIELD: i64 = 2;
pub const ITEM_TYPE_BREASTPLATE: i64 = 3;
pub const ITEM_TYPE_FOOTWEAR: i64 = 4;
pub const ITEM_TYPE_GLOVES: i64 = 5;
pub const ITEM_TYPE_HAT: i64 = 6;
pub const ITEM_TYPE_BELT: i64 = 7;
pub const ITEM_TYPE_AMULET: i64 = 8;
pub const ITEM_TYPE_RING: i64 = 9;
pub const ITEM_TYPE_TALISMAN: i64 = 10;
pub const ITEM_TYPE_POTION: i64 = 12;
pub const ITEM_TYPE_GEM: i64 = 15;

/// Highest character level supported by the XP table.
pub const MAX_ITEM_LEVEL: i64 = 392;

/// Base model ids below this value are common artwork. Epics start at 50 and
/// legendaries start at 90, matching the official model-id bands.
pub const EPIC_MODEL_ID_START: i64 = 50;
pub const LEGENDARY_MODEL_ID_START: i64 = 100;
pub const MAX_BASE_MODEL_ID: i64 = 113;

/// 3 main class families: 0 = Warrior, 1 = Mage, 2 = Scout.
pub const MAIN_CLASS_COUNT: i64 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ItemRarity {
    Common,
    Epic,
    Legendary,
}

impl ItemRarity {
    pub const fn for_model(base_model_id: i64) -> Self {
        if base_model_id >= LEGENDARY_MODEL_ID_START {
            Self::Legendary
        } else if base_model_id >= EPIC_MODEL_ID_START {
            Self::Epic
        } else {
            Self::Common
        }
    }

    const fn power_scale(self) -> i64 {
        match self {
            Self::Common => 10,
            Self::Epic => 16,
            Self::Legendary => 25,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemTemplate {
    pub id: i64,
    pub item_type: i64,
    pub base_model_id: i64,
    /// Required main class (0 = Warrior, 1 = Mage, 2 = Scout), or -1 when
    /// the item is unrestricted (accessories, potions, gems).
    pub main_class: i64,
    pub quality: i64,
    pub value1: i64,
    pub value2: i64,
    pub silver: i64,
    pub mushrooms: i64,
    pub required_level: i64,
    pub atr_typ1: i64,
    pub atr_val1: i64,
    pub atr_typ2: i64,
    pub atr_val2: i64,
    pub atr_typ3: i64,
    pub atr_val3: i64,
    pub effect_value: i64,
    pub gem_power: i64,
    /// 0 when the item does not belong to a set.
    pub set_id: i64,
}

impl ItemTemplate {
    pub const fn rarity(&self) -> ItemRarity {
        ItemRarity::for_model(self.base_model_id)
    }

    pub const fn is_epic(&self) -> bool {
        self.base_model_id >= EPIC_MODEL_ID_START
    }

    pub const fn is_legendary(&self) -> bool {
        self.base_model_id >= LEGENDARY_MODEL_ID_START
    }
}

/// A catalog template resolved for a concrete character class. `model_id` is
/// the full wire model id (class prefix + base model id for class items).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GeneratedItem {
    pub template_id: i64,
    pub item_type: i64,
    pub base_model_id: i64,
    pub model_id: i64,
    pub main_class: i64,
    pub quality: i64,
    pub rarity: ItemRarity,
    pub required_level: i64,
    pub value1: i64,
    pub value2: i64,
    pub silver: i64,
    pub mushrooms: i64,
    pub effect_value: i64,
    pub atr_typ1: i64,
    pub atr_val1: i64,
    pub atr_typ2: i64,
    pub atr_val2: i64,
    pub atr_typ3: i64,
    pub atr_val3: i64,
    pub gem_power: i64,
    pub set_id: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PotionTemplate {
    pub model_id: i64,
    pub effect: PotionEffect,
    pub size: PotionSize,
    pub duration_hours: i64,
    pub effect_value: i64,
    pub silver: i64,
    pub mushrooms: i64,
    pub required_level: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PotionSize {
    Small,
    Medium,
    Large,
    Eternal,
}

impl PotionSize {
    pub const fn effect_value(self) -> i64 {
        match self {
            Self::Small => 10,
            Self::Medium => 15,
            Self::Large | Self::Eternal => 25,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PotionEffect {
    Strength,
    Dexterity,
    Intelligence,
    Constitution,
    Luck,
    EternalLife,
}

impl PotionEffect {
    pub const fn attribute_type(self) -> i64 {
        match self {
            Self::Strength => 1,
            Self::Dexterity => 2,
            Self::Intelligence => 3,
            Self::Constitution => 4,
            Self::Luck => 5,
            // Eternal life potions use the special attribute marker 12 on
            // the wire.
            Self::EternalLife => 12,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GemTemplate {
    /// Wire model id of a loose gem (10..=16, 20..=26, 30..=36, 40).
    pub model_id: i64,
    pub effect: GemEffect,
    pub required_level: i64,
    pub power: i64,
    pub silver: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GemEffect {
    Strength,
    Dexterity,
    Intelligence,
    Constitution,
    Luck,
    All,
    Legendary,
}

impl GemEffect {
    pub fn from_model_id(model_id: i64) -> Option<Self> {
        Self::from_model_id_const(model_id)
    }

    const fn from_model_id_const(model_id: i64) -> Option<Self> {
        if model_id < 10 || model_id > 40 {
            return None;
        }
        Some(match model_id % 10 {
            0 => Self::Strength,
            1 => Self::Dexterity,
            2 => Self::Intelligence,
            3 => Self::Constitution,
            4 => Self::Luck,
            5 => Self::All,
            6 => Self::Legendary,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuneTemplate {
    /// Attribute type used on the item wire (31..=42).
    pub attribute_type: i64,
    pub kind: RuneType,
    pub max_value: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuneType {
    QuestGold = 31,
    EpicChance = 32,
    ItemQuality = 33,
    QuestXp = 34,
    ExtraHitPoints = 35,
    FireResistance = 36,
    ColdResistance = 37,
    LightningResistance = 38,
    TotalResistance = 39,
    FireDamage = 40,
    ColdDamage = 41,
    LightningDamage = 42,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnchantmentTemplate {
    /// Wire enchantment id (11, 31, ..., 101).
    pub id: i64,
    pub name: &'static str,
    pub slot_item_type: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemSet {
    pub id: i64,
    pub name: &'static str,
    pub main_class: i64,
    pub item_types: &'static [i64],
    pub bonuses: &'static [ItemSetBonus],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemSetBonus {
    pub pieces: i64,
    pub atr_typ: i64,
    pub atr_val: i64,
}

const GEM_MODEL_IDS: [i64; 21] = [
    10, 11, 12, 13, 14, 15, 16, 20, 21, 22, 23, 24, 25, 26, 30, 31, 32, 33, 34,
    35, 36,
];

const TIER_LEVELS: [i64; 8] = [1, 10, 25, 50, 90, 150, 250, 392];

const RARITY_COUNT: usize = 3;
const RARITY_ORDER: [ItemRarity; RARITY_COUNT] =
    [ItemRarity::Common, ItemRarity::Epic, ItemRarity::Legendary];

const TIER_COUNT: usize = TIER_LEVELS.len();
const VARIANT_COUNT: usize = 3;
const EQUIPMENT_TYPE_MAX: usize = 10;
const EQUIPMENT_TEMPLATE_COUNT: usize =
    EQUIPMENT_TYPE_MAX * VARIANT_COUNT * TIER_COUNT * RARITY_COUNT;
const fn count_potion_templates() -> usize {
    let mut count = 0usize;
    let mut tier_index = 0usize;
    while tier_index < TIER_COUNT {
        let mut model_id = 1i64;
        while model_id <= 16 {
            if TIER_LEVELS[tier_index] >= potion_min_level(model_id) {
                count += 1;
            }
            model_id += 1;
        }
        tier_index += 1;
    }
    count
}

const fn count_gem_templates() -> usize {
    let mut count = 0usize;
    let mut tier_index = 0usize;
    while tier_index < TIER_COUNT {
        let mut model_index = 0usize;
        while model_index < GEM_MODEL_IDS.len() {
            let model_id = GEM_MODEL_IDS[model_index];
            if TIER_LEVELS[tier_index] >= gem_min_level(model_id) {
                count += 1;
            }
            model_index += 1;
        }
        tier_index += 1;
    }
    count
}

const POTION_TEMPLATE_COUNT: usize = count_potion_templates();
const GEM_TEMPLATE_COUNT: usize = count_gem_templates();
const LEGACY_TEMPLATE_COUNT: usize = 9;
const CATALOG_LEN: usize = LEGACY_TEMPLATE_COUNT
    + EQUIPMENT_TEMPLATE_COUNT
    + POTION_TEMPLATE_COUNT
    + GEM_TEMPLATE_COUNT;

const PRIMARY_ATTRS: [i64; 3] = [1, 3, 2];

const LEGACY_TEMPLATES: [ItemTemplate; LEGACY_TEMPLATE_COUNT] = [
    ItemTemplate {
        id: 1,
        item_type: 1,
        base_model_id: 1,
        main_class: 0,
        quality: 1,
        value1: 5,
        value2: 8,
        silver: 50,
        mushrooms: 0,
        required_level: 1,
        atr_typ1: 1,
        atr_val1: 1,
        atr_typ2: 0,
        atr_val2: 0,
        atr_typ3: 0,
        atr_val3: 0,
        effect_value: 0,
        gem_power: 0,
        set_id: 0,
    },
    ItemTemplate {
        id: 2,
        item_type: 2,
        base_model_id: 8,
        main_class: 0,
        quality: 1,
        value1: 5,
        value2: 0,
        silver: 40,
        mushrooms: 0,
        required_level: 1,
        atr_typ1: 4,
        atr_val1: 1,
        atr_typ2: 0,
        atr_val2: 0,
        atr_typ3: 0,
        atr_val3: 0,
        effect_value: 0,
        gem_power: 0,
        set_id: 0,
    },
    ItemTemplate {
        id: 3,
        item_type: 3,
        base_model_id: 2,
        main_class: 0,
        quality: 1,
        value1: 5,
        value2: 0,
        silver: 45,
        mushrooms: 0,
        required_level: 1,
        atr_typ1: 1,
        atr_val1: 2,
        atr_typ2: 0,
        atr_val2: 0,
        atr_typ3: 0,
        atr_val3: 0,
        effect_value: 0,
        gem_power: 0,
        set_id: 0,
    },
    ItemTemplate {
        id: 4,
        item_type: 4,
        base_model_id: 8,
        main_class: 0,
        quality: 1,
        value1: 2,
        value2: 0,
        silver: 30,
        mushrooms: 0,
        required_level: 1,
        atr_typ1: 2,
        atr_val1: 1,
        atr_typ2: 0,
        atr_val2: 0,
        atr_typ3: 0,
        atr_val3: 0,
        effect_value: 0,
        gem_power: 0,
        set_id: 0,
    },
    ItemTemplate {
        id: 5,
        item_type: 5,
        base_model_id: 1,
        main_class: 0,
        quality: 1,
        value1: 2,
        value2: 0,
        silver: 30,
        mushrooms: 0,
        required_level: 1,
        atr_typ1: 2,
        atr_val1: 1,
        atr_typ2: 0,
        atr_val2: 0,
        atr_typ3: 0,
        atr_val3: 0,
        effect_value: 0,
        gem_power: 0,
        set_id: 0,
    },
    ItemTemplate {
        id: 6,
        item_type: 6,
        base_model_id: 7,
        main_class: 0,
        quality: 1,
        value1: 3,
        value2: 0,
        silver: 35,
        mushrooms: 0,
        required_level: 1,
        atr_typ1: 3,
        atr_val1: 1,
        atr_typ2: 0,
        atr_val2: 0,
        atr_typ3: 0,
        atr_val3: 0,
        effect_value: 0,
        gem_power: 0,
        set_id: 0,
    },
    ItemTemplate {
        id: 7,
        item_type: 7,
        base_model_id: 1,
        main_class: 0,
        quality: 1,
        value1: 1,
        value2: 0,
        silver: 25,
        mushrooms: 0,
        required_level: 1,
        atr_typ1: 4,
        atr_val1: 1,
        atr_typ2: 0,
        atr_val2: 0,
        atr_typ3: 0,
        atr_val3: 0,
        effect_value: 0,
        gem_power: 0,
        set_id: 0,
    },
    ItemTemplate {
        id: 8,
        item_type: 8,
        base_model_id: 1,
        main_class: -1,
        quality: 1,
        value1: 0,
        value2: 0,
        silver: 60,
        mushrooms: 0,
        required_level: 1,
        atr_typ1: 5,
        atr_val1: 2,
        atr_typ2: 0,
        atr_val2: 0,
        atr_typ3: 0,
        atr_val3: 0,
        effect_value: 0,
        gem_power: 0,
        set_id: 0,
    },
    ItemTemplate {
        id: 9,
        item_type: 9,
        base_model_id: 5,
        main_class: -1,
        quality: 1,
        value1: 0,
        value2: 0,
        silver: 55,
        mushrooms: 0,
        required_level: 1,
        atr_typ1: 3,
        atr_val1: 2,
        atr_typ2: 0,
        atr_val2: 0,
        atr_typ3: 0,
        atr_val3: 0,
        effect_value: 0,
        gem_power: 0,
        set_id: 0,
    },
];

const PLACEHOLDER_TEMPLATE: ItemTemplate = ItemTemplate {
    id: 0,
    item_type: 0,
    base_model_id: 0,
    main_class: -1,
    quality: 1,
    value1: 0,
    value2: 0,
    silver: 0,
    mushrooms: 0,
    required_level: 1,
    atr_typ1: 0,
    atr_val1: 0,
    atr_typ2: 0,
    atr_val2: 0,
    atr_typ3: 0,
    atr_val3: 0,
    effect_value: 0,
    gem_power: 0,
    set_id: 0,
};

const fn max1(value: i64) -> i64 {
    if value < 1 { 1 } else { value }
}

const fn common_model_count(item_type: i64, variant: usize) -> i64 {
    match item_type {
        1 if variant == 0 => 30,
        8 => 21,
        9 => 16,
        10 => 37,
        _ => 10,
    }
}

const fn epic_model_id(item_type: i64, index: i64) -> i64 {
    if item_type >= 3 {
        let idx = index % 23;
        if idx < 9 { 50 + idx } else { 61 + (idx - 9) }
    } else {
        50 + index % 25
    }
}

const fn legendary_model_count(item_type: i64, variant: usize) -> i64 {
    match item_type {
        1 => 12,
        2 => 12,
        3 if variant == 0 => 14,
        3 => 0,
        4 | 5 | 7 if variant == 0 => 12,
        4 | 5 | 7 => 0,
        6 if variant == 0 => 13,
        6 => 0,
        8 => 14,
        9 => 13,
        10 => 12,
        _ => 0,
    }
}

const fn legendary_model_id(item_type: i64, variant: usize, index: i64) -> i64 {
    let count = legendary_model_count(item_type, variant);
    let idx = index % count;
    if item_type == 6 && idx == 12 {
        113
    } else {
        100 + idx
    }
}

const fn select_model_for_tier(
    item_type: i64,
    variant: usize,
    rarity: ItemRarity,
    tier_index: usize,
) -> i64 {
    let selector = (tier_index * VARIANT_COUNT + variant) as i64;
    match rarity {
        ItemRarity::Common => {
            1 + selector % common_model_count(item_type, variant)
        }
        ItemRarity::Epic => epic_model_id(item_type, selector),
        ItemRarity::Legendary => {
            if legendary_model_count(item_type, variant) == 0 {
                // Some slot/class combinations have no localized legendary
                // artwork; use a localized epic model instead of emitting an
                // unlocalized model id.
                epic_model_id(item_type, selector)
            } else {
                legendary_model_id(item_type, variant, selector)
            }
        }
    }
}

const fn build_equipment_template(
    id: i64,
    type_index: usize,
    tier_index: usize,
    rarity_index: usize,
    variant_index: usize,
) -> ItemTemplate {
    let item_type = type_index as i64 + 1;
    let required_level = TIER_LEVELS[tier_index];
    let base_model_id = select_model_for_tier(
        item_type, variant_index, RARITY_ORDER[rarity_index], tier_index,
    );
    let rarity = ItemRarity::for_model(base_model_id);
    let power = required_level * rarity.power_scale() / 10;
    let primary_attr = if item_type == 2 {
        4
    } else {
        PRIMARY_ATTRS[variant_index]
    };
    let main_attr = 1 + power / 2;
    let (value1, value2) = match item_type {
        1 => (2 + power * 3 / 2, 2 + power * 3),
        2 => (5 + power / 5, 0),
        3 => (5 + power * 2, 0),
        4 | 5 => (3 + power * 2, 0),
        6 => (4 + power * 2, 0),
        7 => (2 + power * 2, 0),
        _ => (2 + power, 0),
    };
    let is_epic = matches_epic_or_legendary(rarity);
    let is_legendary = matches_legendary(rarity);
    let secondary_type = if is_epic { 4 } else { 0 };
    let secondary_value = if is_epic { max1(main_attr / 2) } else { 0 };
    let tertiary_type = if is_legendary { 5 } else { 0 };
    let tertiary_value = if is_legendary { max1(main_attr / 3) } else { 0 };
    let silver =
        10 + required_level * 8 + value1 * 2 + value2 * 3 + main_attr * 12;
    let mushrooms = if is_legendary && required_level >= 50 {
        1 + required_level / 150
    } else {
        0
    };
    let set_id = if item_type == 2 {
        1
    } else {
        variant_index as i64 + 1
    };
    let main_class = if item_type == 2 {
        0
    } else if item_type <= 7 {
        variant_index as i64
    } else {
        -1
    };

    ItemTemplate {
        id,
        item_type,
        base_model_id,
        main_class,
        quality: required_level,
        value1,
        value2,
        silver,
        mushrooms,
        required_level,
        atr_typ1: primary_attr,
        atr_val1: main_attr,
        atr_typ2: secondary_type,
        atr_val2: secondary_value,
        atr_typ3: tertiary_type,
        atr_val3: tertiary_value,
        effect_value: 0,
        gem_power: 0,
        set_id,
    }
}

const fn matches_epic_or_legendary(rarity: ItemRarity) -> bool {
    match rarity {
        ItemRarity::Common => false,
        ItemRarity::Epic | ItemRarity::Legendary => true,
    }
}

const fn matches_legendary(rarity: ItemRarity) -> bool {
    match rarity {
        ItemRarity::Legendary => true,
        ItemRarity::Common | ItemRarity::Epic => false,
    }
}

const fn max_i64(a: i64, b: i64) -> i64 {
    if a > b { a } else { b }
}

const fn potion_size(model_id: i64) -> PotionSize {
    if model_id <= 5 {
        PotionSize::Small
    } else if model_id <= 10 {
        PotionSize::Medium
    } else if model_id <= 15 {
        PotionSize::Large
    } else {
        PotionSize::Eternal
    }
}

const fn potion_effect_for_model(model_id: i64) -> PotionEffect {
    match model_id {
        1 | 6 | 11 => PotionEffect::Strength,
        2 | 7 | 12 => PotionEffect::Dexterity,
        3 | 8 | 13 => PotionEffect::Intelligence,
        4 | 9 | 14 => PotionEffect::Constitution,
        5 | 10 | 15 => PotionEffect::Luck,
        _ => PotionEffect::EternalLife,
    }
}

const fn potion_min_level(model_id: i64) -> i64 {
    match model_id {
        1..=5 => TIER_LEVELS[0],
        6..=10 => TIER_LEVELS[1],
        11..=15 => TIER_LEVELS[2],
        _ => TIER_LEVELS[3],
    }
}

const fn potion_silver(size: PotionSize, required_level: i64) -> i64 {
    match size {
        PotionSize::Small => 50 + required_level * 130,
        PotionSize::Medium => 200 + required_level * 250,
        PotionSize::Large => 500 + required_level * 500,
        PotionSize::Eternal => 1_000_000 + required_level * 40_000,
    }
}

const fn build_potion_metadata(model_id: i64) -> PotionTemplate {
    let size = potion_size(model_id);
    let required_level = potion_min_level(model_id);
    let is_eternal = matches!(size, PotionSize::Eternal);
    PotionTemplate {
        model_id,
        effect: potion_effect_for_model(model_id),
        size,
        duration_hours: if is_eternal { 168 } else { 72 },
        effect_value: size.effect_value(),
        silver: potion_silver(size, required_level),
        mushrooms: if is_eternal { 15 } else { 0 },
        required_level,
    }
}

const fn build_potion_templates() -> [PotionTemplate; 16] {
    let mut out = [PotionTemplate {
        model_id: 0,
        effect: PotionEffect::Strength,
        size: PotionSize::Small,
        duration_hours: 0,
        effect_value: 0,
        silver: 0,
        mushrooms: 0,
        required_level: 0,
    }; 16];
    let mut i = 0usize;
    while i < 16 {
        out[i] = build_potion_metadata(i as i64 + 1);
        i += 1;
    }
    out
}

const fn build_potion_template(
    id: i64,
    tier_index: usize,
    model_id: i64,
) -> ItemTemplate {
    let size = potion_size(model_id);
    let required_level =
        max_i64(TIER_LEVELS[tier_index], potion_min_level(model_id));
    let effect = potion_effect_for_model(model_id);
    let is_eternal = matches!(size, PotionSize::Eternal);
    let duration_hours = if is_eternal { 168 } else { 72 };
    let effect_value = size.effect_value();
    let silver = potion_silver(size, required_level);
    let mushrooms = if is_eternal { 15 } else { 0 };
    ItemTemplate {
        id,
        item_type: ITEM_TYPE_POTION,
        base_model_id: model_id,
        main_class: -1,
        quality: required_level,
        value1: 0,
        value2: 0,
        silver,
        mushrooms,
        required_level,
        atr_typ1: 11,
        atr_val1: duration_hours,
        atr_typ2: effect.attribute_type(),
        atr_val2: effect_value,
        atr_typ3: 0,
        atr_val3: 0,
        effect_value: 0,
        gem_power: 0,
        set_id: 0,
    }
}

const fn gem_min_level(model_id: i64) -> i64 {
    if model_id >= 40 {
        TIER_LEVELS[4]
    } else if model_id >= 30 {
        TIER_LEVELS[2]
    } else if model_id >= 20 {
        TIER_LEVELS[1]
    } else {
        TIER_LEVELS[0]
    }
}

const fn gem_power(model_id: i64, required_level: i64) -> i64 {
    let power_multiplier = if model_id >= 30 {
        3
    } else if model_id >= 20 {
        2
    } else {
        1
    };
    10 + required_level * power_multiplier
}

const fn gem_silver(required_level: i64, power: i64) -> i64 {
    1_000 + required_level * 500 + power * 50
}

const fn build_gem_metadata(model_id: i64) -> GemTemplate {
    let required_level = gem_min_level(model_id);
    let power = gem_power(model_id, required_level);
    GemTemplate {
        model_id,
        effect: match GemEffect::from_model_id_const(model_id) {
            Some(effect) => effect,
            None => GemEffect::Strength,
        },
        required_level,
        power,
        silver: gem_silver(required_level, power),
    }
}

const fn build_gem_templates() -> [GemTemplate; 21] {
    let mut out = [GemTemplate {
        model_id: 0,
        effect: GemEffect::Strength,
        required_level: 0,
        power: 0,
        silver: 0,
    }; 21];
    let mut i = 0usize;
    while i < GEM_MODEL_IDS.len() {
        out[i] = build_gem_metadata(GEM_MODEL_IDS[i]);
        i += 1;
    }
    out
}

const fn build_gem_template(
    id: i64,
    tier_index: usize,
    model_id: i64,
) -> ItemTemplate {
    let required_level =
        max_i64(TIER_LEVELS[tier_index], gem_min_level(model_id));
    let power = gem_power(model_id, required_level);
    let silver = gem_silver(required_level, power);
    ItemTemplate {
        id,
        item_type: ITEM_TYPE_GEM,
        base_model_id: model_id,
        main_class: -1,
        quality: 0,
        value1: 0,
        value2: 0,
        silver,
        mushrooms: 0,
        required_level,
        atr_typ1: 0,
        atr_val1: 0,
        atr_typ2: 0,
        atr_val2: 0,
        atr_typ3: 0,
        atr_val3: 0,
        effect_value: 0,
        gem_power: power,
        set_id: 0,
    }
}

const fn build_catalog() -> [ItemTemplate; CATALOG_LEN] {
    let mut out = [PLACEHOLDER_TEMPLATE; CATALOG_LEN];
    let mut idx = 0usize;
    let mut i = 0usize;
    while i < LEGACY_TEMPLATE_COUNT {
        out[idx] = LEGACY_TEMPLATES[i];
        idx += 1;
        i += 1;
    }

    let mut type_index = 0usize;
    while type_index < EQUIPMENT_TYPE_MAX {
        let mut tier_index = 0usize;
        while tier_index < TIER_COUNT {
            let mut rarity_index = 0usize;
            while rarity_index < RARITY_COUNT {
                let mut variant_index = 0usize;
                while variant_index < VARIANT_COUNT {
                    let id = idx as i64 + 1;
                    out[idx] = build_equipment_template(
                        id, type_index, tier_index, rarity_index, variant_index,
                    );
                    idx += 1;
                    variant_index += 1;
                }
                rarity_index += 1;
            }
            tier_index += 1;
        }
        type_index += 1;
    }

    let mut tier_index = 0usize;
    while tier_index < TIER_COUNT {
        let mut model_id = 1i64;
        while model_id <= 16 {
            if TIER_LEVELS[tier_index] >= potion_min_level(model_id) {
                let id = idx as i64 + 1;
                out[idx] = build_potion_template(id, tier_index, model_id);
                idx += 1;
            }
            model_id += 1;
        }
        tier_index += 1;
    }

    let mut tier_index = 0usize;
    while tier_index < TIER_COUNT {
        let mut model_index = 0usize;
        while model_index < GEM_MODEL_IDS.len() {
            let model_id = GEM_MODEL_IDS[model_index];
            if TIER_LEVELS[tier_index] >= gem_min_level(model_id) {
                let id = idx as i64 + 1;
                out[idx] = build_gem_template(id, tier_index, model_id);
                idx += 1;
            }
            model_index += 1;
        }
        tier_index += 1;
    }
    out
}

static CATALOG: [ItemTemplate; CATALOG_LEN] = build_catalog();

/// Static item catalog. Static content lives here, never in SQLite.
pub const ITEM_TEMPLATES: &[ItemTemplate] = &CATALOG;

static POTION_METADATA: [PotionTemplate; 16] = build_potion_templates();
static GEM_METADATA: [GemTemplate; 21] = build_gem_templates();

pub const POTION_TEMPLATES: &[PotionTemplate] = &POTION_METADATA;
pub const GEM_TEMPLATES: &[GemTemplate] = &GEM_METADATA;

pub const RUNE_TEMPLATES: &[RuneTemplate] = &[
    RuneTemplate {
        attribute_type: 31,
        kind: RuneType::QuestGold,
        max_value: 50,
    },
    RuneTemplate {
        attribute_type: 32,
        kind: RuneType::EpicChance,
        max_value: 50,
    },
    RuneTemplate {
        attribute_type: 33,
        kind: RuneType::ItemQuality,
        max_value: 5,
    },
    RuneTemplate {
        attribute_type: 34,
        kind: RuneType::QuestXp,
        max_value: 10,
    },
    RuneTemplate {
        attribute_type: 35,
        kind: RuneType::ExtraHitPoints,
        max_value: 15,
    },
    RuneTemplate {
        attribute_type: 36,
        kind: RuneType::FireResistance,
        max_value: 75,
    },
    RuneTemplate {
        attribute_type: 37,
        kind: RuneType::ColdResistance,
        max_value: 75,
    },
    RuneTemplate {
        attribute_type: 38,
        kind: RuneType::LightningResistance,
        max_value: 75,
    },
    RuneTemplate {
        attribute_type: 39,
        kind: RuneType::TotalResistance,
        max_value: 75,
    },
    RuneTemplate {
        attribute_type: 40,
        kind: RuneType::FireDamage,
        max_value: 60,
    },
    RuneTemplate {
        attribute_type: 41,
        kind: RuneType::ColdDamage,
        max_value: 60,
    },
    RuneTemplate {
        attribute_type: 42,
        kind: RuneType::LightningDamage,
        max_value: 60,
    },
];

pub const ENCHANTMENT_TEMPLATES: &[EnchantmentTemplate] = &[
    EnchantmentTemplate {
        id: 11,
        name: "Sword of Vengeance",
        slot_item_type: 1,
    },
    EnchantmentTemplate {
        id: 31,
        name: "Mario's Beard",
        slot_item_type: 3,
    },
    EnchantmentTemplate {
        id: 41,
        name: "Many Feet Boots",
        slot_item_type: 4,
    },
    EnchantmentTemplate {
        id: 51,
        name: "Shadow of the Cowboy",
        slot_item_type: 5,
    },
    EnchantmentTemplate {
        id: 61,
        name: "Adventurer's Archaeological Aura",
        slot_item_type: 6,
    },
    EnchantmentTemplate {
        id: 71,
        name: "Thirsty Wanderer",
        slot_item_type: 7,
    },
    EnchantmentTemplate {
        id: 81,
        name: "Unholy Acquisitiveness",
        slot_item_type: 8,
    },
    EnchantmentTemplate {
        id: 91,
        name: "The Grave Robber's Prayer",
        slot_item_type: 9,
    },
    EnchantmentTemplate {
        id: 101,
        name: "Robber Baron Ritual",
        slot_item_type: 10,
    },
];

const WARRIOR_SET_ITEMS: [i64; 10] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
const MAGE_SET_ITEMS: [i64; 10] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
const SCOUT_SET_ITEMS: [i64; 10] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

const WARRIOR_SET_BONUSES: [ItemSetBonus; 2] = [
    ItemSetBonus {
        pieces: 2,
        atr_typ: 1,
        atr_val: 5,
    },
    ItemSetBonus {
        pieces: 4,
        atr_typ: 4,
        atr_val: 10,
    },
];
const MAGE_SET_BONUSES: [ItemSetBonus; 2] = [
    ItemSetBonus {
        pieces: 2,
        atr_typ: 3,
        atr_val: 5,
    },
    ItemSetBonus {
        pieces: 4,
        atr_typ: 4,
        atr_val: 10,
    },
];
const SCOUT_SET_BONUSES: [ItemSetBonus; 2] = [
    ItemSetBonus {
        pieces: 2,
        atr_typ: 2,
        atr_val: 5,
    },
    ItemSetBonus {
        pieces: 4,
        atr_typ: 4,
        atr_val: 10,
    },
];

pub const ITEM_SETS: &[ItemSet] = &[
    ItemSet {
        id: 1,
        name: "Warrior Wargear",
        main_class: 0,
        item_types: &WARRIOR_SET_ITEMS,
        bonuses: &WARRIOR_SET_BONUSES,
    },
    ItemSet {
        id: 2,
        name: "Mage Regalia",
        main_class: 1,
        item_types: &MAGE_SET_ITEMS,
        bonuses: &MAGE_SET_BONUSES,
    },
    ItemSet {
        id: 3,
        name: "Scout Trappings",
        main_class: 2,
        item_types: &SCOUT_SET_ITEMS,
        bonuses: &SCOUT_SET_BONUSES,
    },
];

/// Roll space for regular item generation. Epic rolls are sparse and
/// legendary rolls are effectively one in ten thousand.
pub const RARITY_ROLL_RANGE: u32 = 10_000;
pub const LEGENDARY_ROLL_CHANCE: u32 = 1;
pub const EPIC_ROLL_CHANCE: u32 = 200;

/// Maps a uniform roll in `0..RARITY_ROLL_RANGE` to the generated item
/// rarity. Regular shop/quest offers use this so normal items dominate.
pub fn item_rarity_for_roll(roll: u32) -> ItemRarity {
    let roll = roll % RARITY_ROLL_RANGE;
    if roll < LEGENDARY_ROLL_CHANCE {
        ItemRarity::Legendary
    } else if roll < LEGENDARY_ROLL_CHANCE + EPIC_ROLL_CHANCE {
        ItemRarity::Epic
    } else {
        ItemRarity::Common
    }
}

pub fn potion_template(model_id: i64) -> Option<&'static PotionTemplate> {
    POTION_TEMPLATES.iter().find(|p| p.model_id == model_id)
}

pub fn gem_template(model_id: i64) -> Option<&'static GemTemplate> {
    GEM_TEMPLATES.iter().find(|g| g.model_id == model_id)
}

pub fn rune_template(attribute_type: i64) -> Option<&'static RuneTemplate> {
    RUNE_TEMPLATES
        .iter()
        .find(|r| r.attribute_type == attribute_type)
}

pub fn enchantment_template(id: i64) -> Option<&'static EnchantmentTemplate> {
    ENCHANTMENT_TEMPLATES.iter().find(|e| e.id == id)
}

pub fn item_set(id: i64) -> Option<&'static ItemSet> {
    ITEM_SETS.iter().find(|s| s.id == id)
}

pub fn item_template(id: i64) -> Option<&'static ItemTemplate> {
    ITEM_TEMPLATES.iter().find(|t| t.id == id)
}

pub fn is_valid_base_model_id(base_model_id: i64) -> bool {
    (1..=MAX_BASE_MODEL_ID).contains(&base_model_id)
}

pub fn item_quality_for_level(level: i64) -> i64 {
    level.clamp(1, MAX_ITEM_LEVEL)
}

/// Strict level filter: every returned template requires at most `level`.
pub fn item_templates_for_level(level: i64) -> Vec<&'static ItemTemplate> {
    ITEM_TEMPLATES
        .iter()
        .filter(|t| t.required_level <= level)
        .collect()
}

/// Filters a template by the main class compatibility rules of the given
/// player class (database class id 1..=13).
pub fn template_is_compatible_with_class(
    template: &ItemTemplate,
    class_db: i64,
) -> bool {
    let item_type = template.item_type;
    if !(1..=7).contains(&item_type) || item_slot_for_type(item_type).is_none()
    {
        return true;
    }
    let required_prefix = shop_class_for(class_db, item_type) - 1;
    if template.main_class >= 0 && template.main_class != required_prefix {
        return false;
    }
    if item_is_shield(item_type) && !class_can_wear_shield(class_db) {
        return false;
    }
    let full_model_id = required_prefix * 1000 + template.base_model_id;
    item_can_be_equipped_by(class_db, item_type, full_model_id)
}

pub fn item_templates_for_class_and_level(
    class_db: i64,
    level: i64,
) -> Vec<&'static ItemTemplate> {
    item_templates_for_level(level)
        .into_iter()
        .filter(|t| template_is_compatible_with_class(t, class_db))
        .collect()
}

/// Returns all class-compatible templates from the highest level tier that
/// is available at or below `level`.
pub fn item_templates_for_class_tier(
    class_db: i64,
    level: i64,
) -> Vec<&'static ItemTemplate> {
    let eligible = item_templates_for_class_and_level(class_db, level.max(1));
    let Some(max_level) = eligible.iter().map(|t| t.required_level).max()
    else {
        return item_templates_for_class_and_level(class_db, 1);
    };
    eligible
        .into_iter()
        .filter(|t| t.required_level == max_level)
        .collect()
}

/// Current level-tier templates filtered to one rarity band. Shops and
/// standard quest offers use `Common` templates; epic/legendary templates are
/// available for special rewards and events.
pub fn item_templates_for_class_tier_rarity(
    class_db: i64,
    level: i64,
    rarity: ItemRarity,
) -> Vec<&'static ItemTemplate> {
    item_templates_for_class_tier(class_db, level)
        .into_iter()
        .filter(|t| t.rarity() == rarity)
        .collect()
}

pub fn resolve_model_id(template: &ItemTemplate, class_db: i64) -> i64 {
    if (1..=7).contains(&template.item_type)
        && item_slot_for_type(template.item_type).is_some()
    {
        let main = shop_class_for(class_db, template.item_type).clamp(1, 3);
        (main - 1) * 1000 + template.base_model_id
    } else {
        template.base_model_id
    }
}

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn range(&mut self, lo: i64, hi_inclusive: i64) -> i64 {
        if hi_inclusive <= lo {
            return lo;
        }
        let width = (hi_inclusive - lo + 1) as u64;
        lo + (self.next_u64() % width) as i64
    }
}

fn item_price_base(quality: i64) -> f64 {
    let q = quality.max(1) as f64;
    q.powi(4) / 100.0 + q * 10.0
}

fn template_seed(template: &ItemTemplate, class_db: i64) -> u64 {
    (template.id as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (class_db as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9)
}

/// Resolves a catalog template into an item with banded stat rolls for the
/// given effective item level. The same quality can produce different
/// individual stats because quality only describes the roll band; it is not
/// a deterministic formula.
pub fn generate_item_with_seed(
    template: &ItemTemplate,
    class_db: i64,
    level: i64,
    seed: u64,
) -> GeneratedItem {
    let model_id = resolve_model_id(template, class_db);
    let rarity = template.rarity();
    let mut rng = SplitMix64::new(
        seed ^ (template.id as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15),
    );
    let mut generated = GeneratedItem {
        template_id: template.id,
        item_type: template.item_type,
        base_model_id: template.base_model_id,
        model_id,
        main_class: template.main_class,
        quality: template.quality,
        rarity,
        required_level: template.required_level,
        value1: template.value1,
        value2: template.value2,
        silver: template.silver,
        mushrooms: template.mushrooms,
        effect_value: template.effect_value,
        atr_typ1: template.atr_typ1,
        atr_val1: template.atr_val1,
        atr_typ2: template.atr_typ2,
        atr_val2: template.atr_val2,
        atr_typ3: template.atr_typ3,
        atr_val3: template.atr_val3,
        gem_power: template.gem_power,
        set_id: template.set_id,
    };
    let level = level.max(1);
    if template.item_type == ITEM_TYPE_POTION {
        let roll_factor = 0.85 + 0.15 * rng.unit();
        let quality = (level as f64 * roll_factor).round().max(1.0) as i64;
        let size_factor = match template.base_model_id {
            1..=5 => 0.035,
            6..=10 => 0.07,
            11..=15 => 0.14,
            _ => 0.05,
        };
        generated.quality = quality;
        generated.silver =
            (item_price_base(quality) * size_factor).round() as i64;
        return generated;
    }
    if !(1..=10).contains(&template.item_type) {
        return generated;
    }

    let roll_factor = 0.80 + 0.20 * rng.unit();
    let stat_level = level as f64 * roll_factor;
    let jitter = 0.85 + 0.30 * rng.unit();
    let quality = stat_level.round().max(1.0) as i64;
    generated.quality = quality;

    let class_index = if template.main_class >= 0 {
        template.main_class.min(2)
    } else {
        rng.range(0, 2)
    };

    match template.item_type {
        1 => {
            let weapon_multiplier = match class_index {
                0 => 2.3,
                1 => 5.5,
                _ => 3.0,
            };
            let damage =
                1.0 + (weapon_multiplier * stat_level * jitter).floor();
            let spread =
                2.0 + ((level as f64) * (0.05 + 0.95 * rng.unit())).floor();
            generated.value1 = (damage - spread).max(1.0).round() as i64;
            generated.value2 = (damage + spread)
                .max((generated.value1 + 1) as f64)
                .round() as i64;
        }
        2 => {
            generated.value1 = 25;
            generated.value2 = 0;
        }
        3..=7 => {
            let armor_multiplier = match template.main_class {
                0 => 13.0,
                1 => 3.0,
                _ => 6.0,
            };
            generated.value1 = (armor_multiplier * stat_level * jitter)
                .max(1.0)
                .round() as i64;
            generated.value2 = 0;
        }
        _ => {
            // Accessories provide no armor value in current official items.
            generated.value1 = 0;
            generated.value2 = 0;
        }
    }

    generated.atr_typ1 = 0;
    generated.atr_val1 = 0;
    generated.atr_typ2 = 0;
    generated.atr_val2 = 0;
    generated.atr_typ3 = 0;
    generated.atr_val3 = 0;

    let rarity_boost = match rarity {
        ItemRarity::Legendary => 1.2,
        ItemRarity::Common | ItemRarity::Epic => 1.0,
    };
    match rarity {
        ItemRarity::Common => {
            generated.atr_typ1 = rng.range(1, 5);
            generated.atr_val1 =
                (2.33 * stat_level * jitter).max(1.0).round() as i64;
        }
        ItemRarity::Epic | ItemRarity::Legendary => {
            if rng.range(0, 3) == 0 {
                generated.atr_typ1 = 6;
                generated.atr_val1 = (4.0
                    + 1.27 * stat_level * jitter * rarity_boost)
                    .round() as i64;
            } else {
                let main_attr = if template.main_class >= 0 {
                    match template.main_class {
                        0 => 1,
                        1 => 3,
                        _ => 2,
                    }
                } else {
                    rng.range(1, 3)
                };
                let value = (2.0 + 1.5 * stat_level * jitter * rarity_boost)
                    .round() as i64;
                generated.atr_typ1 = main_attr;
                generated.atr_val1 = value;
                generated.atr_typ2 = 4;
                generated.atr_val2 = value;
                generated.atr_typ3 = 5;
                generated.atr_val3 = value;
            }
        }
    }

    let attr_count =
        [generated.atr_typ1, generated.atr_typ2, generated.atr_typ3]
            .iter()
            .filter(|typ| **typ != 0)
            .count();
    let attr_factor = match attr_count {
        0 | 1 => 1.0,
        2 => 0.75,
        _ => 0.55,
    };
    generated.silver = (item_price_base(quality) * attr_factor).round() as i64;
    generated.mushrooms = if rarity == ItemRarity::Legendary && level >= 50 {
        1 + level / 150
    } else {
        0
    };
    generated
}

/// Resolves a catalog template deterministically for quest previews/rewards.
pub fn generate_item(template: &ItemTemplate, class_db: i64) -> GeneratedItem {
    generate_item_with_seed(
        template,
        class_db,
        template.required_level.max(1),
        template_seed(template, class_db),
    )
}

pub fn generate_item_for_template_id(
    template_id: i64,
    class_db: i64,
) -> Option<GeneratedItem> {
    item_template(template_id).map(|t| generate_item(t, class_db))
}

/// Returns the equipment slot index (0 = Hat .. 9 = Shield) used by the
/// server database and wire equipment section.
pub fn item_slot_for_type(item_type: i64) -> Option<i64> {
    Some(match item_type {
        6 => 0,  // Hat
        3 => 1,  // BreastPlate
        5 => 2,  // Gloves
        4 => 3,  // FootWear
        8 => 4,  // Amulet
        7 => 5,  // Belt
        9 => 6,  // Ring
        10 => 7, // Talisman
        1 => 8,  // Weapon
        2 => 9,  // Shield
        _ => return None,
    })
}

pub fn item_is_weapon(item_type: i64) -> bool {
    item_type == ITEM_TYPE_WEAPON
}

pub fn item_is_shield(item_type: i64) -> bool {
    item_type == ITEM_TYPE_SHIELD
}

/// Returns the required main class (0 = Warrior, 1 = Mage, 2 = Scout) for
/// class-restricted equipment, or `None` for unrestricted slots (rings,
/// amulets, talismans).
pub fn item_class_requirement(
    item_type: i64,
    full_model_id: i64,
) -> Option<i64> {
    if !(1..=7).contains(&item_type) {
        return None;
    }
    Some((full_model_id & 0xFFFF) / 1000)
}

/// Mirrors the class compatibility rules from sf-api for all 13 classes.
pub fn item_can_be_used_by(
    class_db: i64,
    item_type: i64,
    full_model_id: i64,
) -> bool {
    let Some(class_req) = item_class_requirement(item_type, full_model_id)
    else {
        return true;
    };
    let class = class_db - 1;
    let weapon = item_is_weapon(item_type);
    let shield = item_is_shield(item_type);
    if shield && !matches!(class, 0 | 10) {
        return false;
    }
    match class {
        0 | 10 | 12 => class_req == 0,
        5 => class_req == 0 && !shield,
        2 => class_req == 2,
        1 | 9 => class_req == 1,
        3 => (class_req == 0 && weapon) || (class_req == 2 && !weapon),
        7 | 8 => (class_req == 1 && weapon) || (class_req == 2 && !weapon),
        4 | 11 => (class_req == 0 && weapon) || (class_req == 1 && !weapon),
        6 => {
            (class_req == 2 && weapon) || (class_req == 0 && !weapon && !shield)
        }
        _ => false,
    }
}

pub fn item_can_be_equipped_by(
    class_db: i64,
    item_type: i64,
    full_model_id: i64,
) -> bool {
    item_slot_for_type(item_type).is_some()
        && item_can_be_used_by(class_db, item_type, full_model_id)
}

/// Chooses the main class (DB style 1 = Warrior, 2 = Mage, 3 = Scout) a
/// shop should use for an item type so that the given player class can
/// actually equip it.
pub fn shop_class_for(class_db: i64, item_type: i64) -> i64 {
    if item_slot_for_type(item_type).is_none() || !(1..=7).contains(&item_type)
    {
        return 1;
    }
    let class = class_db - 1;
    let weapon = item_is_weapon(item_type);
    let req = match class {
        0 | 5 | 10 | 12 => 0,
        2 => 2,
        1 | 9 => 1,
        3 if weapon => 0,
        3 => 2,
        7 | 8 if weapon => 1,
        7 | 8 => 2,
        4 | 11 if weapon => 0,
        4 | 11 => 1,
        6 if weapon => 2,
        6 => 0,
        _ => 0,
    };
    req + 1
}

pub fn class_can_wear_shield(class_db: i64) -> bool {
    matches!(class_db, 1 | 11)
}

pub fn item_can_be_equipped_by_companion(
    companion_class_db: i64,
    item_type: i64,
    full_model_id: i64,
) -> bool {
    !item_is_shield(item_type)
        && item_slot_for_type(item_type).is_some()
        && item_can_be_used_by(companion_class_db, item_type, full_model_id)
}

/// Small deterministic weighted select used by callers without their own RNG
/// implementation (for example catalog-based loot helpers).
pub fn select_template_weighted(
    candidates: &[&'static ItemTemplate],
    selection: u64,
) -> Option<&'static ItemTemplate> {
    if candidates.is_empty() {
        return None;
    }
    Some(candidates[(selection as usize) % candidates.len()])
}

pub fn equipment_template_ids(item_type: i64) -> Vec<i64> {
    ITEM_TEMPLATES
        .iter()
        .filter(|t| t.item_type == item_type)
        .map(|t| t.id)
        .collect()
}

pub fn potion_raw_type_for_model_id(model_id: i64) -> Option<i64> {
    (1..=16).contains(&model_id).then_some(model_id)
}

// Keep a cheap cached listing for callers that repeatedly filter by class.
static CLASS_TEMPLATE_IDS: OnceLock<[Vec<i64>; 3]> = OnceLock::new();

/// Precomputed template ids for each main class, exposed so data-driven
/// systems do not need to scan the full catalog repeatedly.
pub fn class_template_ids(main_class: i64) -> &'static [i64] {
    let cache = CLASS_TEMPLATE_IDS.get_or_init(|| {
        std::array::from_fn(|main_class| {
            ITEM_TEMPLATES
                .iter()
                .filter(|t| t.main_class == main_class as i64)
                .map(|t| t.id)
                .collect()
        })
    });
    let index = usize::try_from(main_class).unwrap_or(0) % cache.len();
    &cache[index]
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn catalog_covers_every_equipment_slot_and_rarity() {
        for item_type in 1..=10 {
            let templates: Vec<_> = ITEM_TEMPLATES
                .iter()
                .filter(|t| t.item_type == item_type)
                .collect();
            assert!(!templates.is_empty(), "missing item type {item_type}");
            for rarity in
                [ItemRarity::Common, ItemRarity::Epic, ItemRarity::Legendary]
            {
                assert!(
                    templates.iter().any(|t| t.rarity() == rarity),
                    "item type {item_type} missing {rarity:?}"
                );
            }
            assert!(
                templates
                    .iter()
                    .all(|t| { is_valid_base_model_id(t.base_model_id) })
            );
            assert!(templates.iter().all(|t| t.quality >= 1));
            assert!(templates.iter().all(|t| t.silver > 0));
        }
    }

    #[test]
    fn catalog_ids_are_unique_and_lookup_matches() {
        let mut ids = HashSet::new();
        for template in ITEM_TEMPLATES {
            assert!(ids.insert(template.id), "duplicate id {}", template.id);
            assert_eq!(item_template(template.id), Some(template));
        }
        assert_eq!(item_template(i64::MAX), None);
    }

    #[test]
    fn representative_templates_have_expected_wire_fields() {
        // Legacy starter weapon stays stable for existing characters.
        let weapon = item_template(1).unwrap();
        assert_eq!(weapon.item_type, ITEM_TYPE_WEAPON);
        assert_eq!(weapon.base_model_id, 1);
        assert_eq!(weapon.quality, 1);

        // Representative epic armor and legendary accessory.
        let epic_armor = ITEM_TEMPLATES
            .iter()
            .find(|t| t.item_type == ITEM_TYPE_BREASTPLATE && t.is_epic())
            .unwrap();
        assert!(epic_armor.value1 > 0);
        assert!(epic_armor.atr_val1 > 0);
        assert_eq!(epic_armor.rarity(), ItemRarity::Epic);

        let legendary_talisman = ITEM_TEMPLATES
            .iter()
            .find(|t| t.item_type == ITEM_TYPE_TALISMAN && t.is_legendary())
            .unwrap();
        assert_eq!(legendary_talisman.rarity(), ItemRarity::Legendary);
        assert_eq!(legendary_talisman.main_class, -1);

        // Potions and gems live in the same static catalog.
        let potion = ITEM_TEMPLATES
            .iter()
            .find(|t| t.item_type == ITEM_TYPE_POTION && t.base_model_id == 6)
            .unwrap();
        assert_eq!(potion.atr_typ1, 11);
        assert_eq!(potion.atr_typ2, 1);
        assert_eq!(potion.atr_val2, 15);

        let gem = ITEM_TEMPLATES
            .iter()
            .find(|t| t.item_type == ITEM_TYPE_GEM && t.base_model_id == 25)
            .unwrap();
        assert_eq!(gem.quality, 0);
        assert!(gem.gem_power > 0);
    }

    #[test]
    fn generated_items_use_valid_model_ids_and_compatible_classes() {
        for class_db in 1..=13 {
            for template in item_templates_for_class_tier(class_db, 50) {
                let generated = generate_item(template, class_db);
                assert_eq!(generated.model_id % 1000, template.base_model_id);
                assert!(is_valid_base_model_id(template.base_model_id));
                assert_eq!(
                    generated.rarity,
                    ItemRarity::for_model(template.base_model_id)
                );
                if template.item_type == ITEM_TYPE_GEM {
                    assert_eq!(generated.quality, 0);
                } else {
                    assert!(generated.quality >= 1);
                    assert!(
                        generated.quality <= template.required_level.max(1)
                    );
                }
                if (1..=7).contains(&template.item_type) {
                    let prefix = generated.model_id / 1000;
                    assert_eq!(
                        prefix,
                        shop_class_for(class_db, template.item_type) - 1
                    );
                } else {
                    assert_eq!(generated.model_id, template.base_model_id);
                }
                if (1..=10).contains(&template.item_type) {
                    assert!(item_can_be_equipped_by(
                        class_db, generated.item_type, generated.model_id
                    ));
                }
            }
        }
    }

    #[test]
    fn rarity_roll_is_mostly_normal() {
        assert_eq!(item_rarity_for_roll(0), ItemRarity::Legendary);
        assert_eq!(item_rarity_for_roll(1), ItemRarity::Epic);
        assert_eq!(item_rarity_for_roll(200), ItemRarity::Epic);
        assert_eq!(item_rarity_for_roll(201), ItemRarity::Common);
        assert_eq!(
            item_rarity_for_roll(RARITY_ROLL_RANGE - 1),
            ItemRarity::Common
        );
        let commons = (0..RARITY_ROLL_RANGE)
            .filter(|roll| item_rarity_for_roll(*roll) == ItemRarity::Common)
            .count();
        assert_eq!(commons, 9_799);
    }

    #[test]
    fn quality_and_rarity_bands_match_generation() {
        assert_eq!(ItemRarity::for_model(1), ItemRarity::Common);
        assert_eq!(ItemRarity::for_model(49), ItemRarity::Common);
        assert_eq!(ItemRarity::for_model(50), ItemRarity::Epic);
        assert_eq!(ItemRarity::for_model(89), ItemRarity::Epic);
        assert_eq!(ItemRarity::for_model(99), ItemRarity::Epic);
        assert_eq!(ItemRarity::for_model(100), ItemRarity::Legendary);
        assert_eq!(item_quality_for_level(0), 1);
        assert_eq!(item_quality_for_level(50), 50);
        assert_eq!(item_quality_for_level(999), MAX_ITEM_LEVEL);

        let epic = ITEM_TEMPLATES
            .iter()
            .find(|t| {
                t.item_type == ITEM_TYPE_WEAPON
                    && t.rarity() == ItemRarity::Epic
            })
            .unwrap();
        let generated = generate_item(epic, 1);
        assert_eq!(generated.rarity, ItemRarity::Epic);
        assert!(generated.model_id % 1000 >= EPIC_MODEL_ID_START);
        assert!(generated.model_id % 1000 < LEGENDARY_MODEL_ID_START);
    }

    #[test]
    fn level_filtering_is_strict_and_tiers_are_current() {
        for level in [1, 5, 10, 25, 50, 90, 150, 250, 392] {
            let templates = item_templates_for_level(level);
            assert!(!templates.is_empty());
            assert!(templates.iter().all(|t| t.required_level <= level));
            if level > 1 {
                assert!(
                    templates
                        .iter()
                        .any(|t| t.required_level > level - 10 || level < 10)
                );
            }
        }
        assert!(item_templates_for_level(0).is_empty());

        for class_db in 1..=13 {
            for level in [1, 10, 50, 392] {
                let tier = item_templates_for_class_tier(class_db, level);
                assert!(!tier.is_empty());
                let max_level =
                    tier.iter().map(|t| t.required_level).max().unwrap();
                assert!(max_level <= level);
                assert!(tier.iter().all(|t| t.required_level == max_level));
                assert!(
                    tier.iter().all(|t| template_is_compatible_with_class(
                        t, class_db
                    ))
                );
            }
        }
    }

    #[test]
    fn metadata_catalogs_are_complete_and_consistent() {
        assert_eq!(POTION_TEMPLATES.len(), 16);
        for model_id in 1..=16 {
            let potion = potion_template(model_id).unwrap();
            assert!(potion.effect_value > 0);
            assert!(potion.silver > 0);
            assert_eq!(potion_raw_type_for_model_id(model_id), Some(model_id));
        }
        assert!(potion_template(0).is_none());

        assert_eq!(GEM_TEMPLATES.len(), GEM_MODEL_IDS.len());
        for model_id in GEM_MODEL_IDS {
            let gem = gem_template(model_id).unwrap();
            assert_eq!(GemEffect::from_model_id(model_id), Some(gem.effect));
            assert!(gem.power > 0);
            assert!(ITEM_TEMPLATES.iter().any(|t| {
                t.item_type == ITEM_TYPE_GEM && t.base_model_id == model_id
            }));
        }
        assert_eq!(GemEffect::from_model_id(17), None);
        assert_eq!(GemEffect::from_model_id(41), None);

        assert_eq!(RUNE_TEMPLATES.len(), 12);
        for attribute_type in 31..=42 {
            assert!(rune_template(attribute_type).is_some());
            assert_eq!(
                rune_template(attribute_type).unwrap().attribute_type,
                attribute_type
            );
        }

        let mut enchanted_slots = HashSet::new();
        for enchantment in ENCHANTMENT_TEMPLATES {
            assert!(enchantment_template(enchantment.id).is_some());
            assert!(item_slot_for_type(enchantment.slot_item_type).is_some());
            assert!(enchanted_slots.insert(enchantment.slot_item_type));
        }
        assert_eq!(enchanted_slots.len(), 9);

        for template in ITEM_TEMPLATES {
            if template.set_id != 0 {
                let set = item_set(template.set_id).unwrap();
                assert!(set.item_types.contains(&template.item_type));
            }
        }
        for set in ITEM_SETS {
            assert_eq!(item_set(set.id), Some(set));
            assert!(!set.bonuses.is_empty());
        }
    }

    #[test]
    fn class_template_cache_matches_catalog() {
        for main_class in 0..3 {
            let expected: Vec<i64> = ITEM_TEMPLATES
                .iter()
                .filter(|t| t.main_class == main_class)
                .map(|t| t.id)
                .collect();
            assert_eq!(class_template_ids(main_class), expected.as_slice());
        }
    }
    fn model_id_has_localized_name(
        item_type: i64,
        main_class: i64,
        model_id: i64,
    ) -> bool {
        match item_type {
            1 if main_class == 0 => {
                (1..=30).contains(&model_id)
                    || (50..=74).contains(&model_id)
                    || (100..=111).contains(&model_id)
            }
            1 => {
                (1..=10).contains(&model_id)
                    || (50..=74).contains(&model_id)
                    || (100..=111).contains(&model_id)
            }
            2 => {
                main_class == 0
                    && ((1..=10).contains(&model_id)
                        || (50..=74).contains(&model_id)
                        || (100..=111).contains(&model_id))
            }
            3..=7 => {
                let normal = (1..=10).contains(&model_id);
                let epic = if item_type == 3 {
                    matches!(model_id, 50..=58 | 61..=74)
                } else {
                    matches!(model_id, 50..=74)
                };
                let legendary = if main_class == 0 {
                    match item_type {
                        3 => (100..=113).contains(&model_id),
                        6 => matches!(model_id, 100..=111 | 113),
                        _ => (100..=111).contains(&model_id),
                    }
                } else {
                    false
                };
                normal || epic || legendary
            }
            8 => {
                (1..=21).contains(&model_id)
                    || (50..=74).contains(&model_id)
                    || (100..=113).contains(&model_id)
            }
            9 => {
                (1..=16).contains(&model_id)
                    || (50..=74).contains(&model_id)
                    || (100..=112).contains(&model_id)
            }
            10 => {
                (1..=37).contains(&model_id)
                    || (50..=74).contains(&model_id)
                    || (100..=111).contains(&model_id)
            }
            12 => (1..=16).contains(&model_id),
            15 => GEM_MODEL_IDS.contains(&model_id),
            _ => false,
        }
    }

    #[test]
    fn catalog_model_ids_are_localized_by_the_client() {
        for template in ITEM_TEMPLATES {
            assert!(
                model_id_has_localized_name(
                    template.item_type, template.main_class,
                    template.base_model_id
                ),
                "unlocalized model id: type={} class={} model={}",
                template.item_type,
                template.main_class,
                template.base_model_id
            );
        }
    }
    #[test]
    fn banded_rolls_vary_at_the_same_quality_and_scale_with_level() {
        let template = ITEM_TEMPLATES
            .iter()
            .find(|t| {
                t.item_type == ITEM_TYPE_WEAPON
                    && t.main_class == 0
                    && t.rarity() == ItemRarity::Common
            })
            .unwrap();
        let first = generate_item_with_seed(template, 1, 200, 11);
        let second = generate_item_with_seed(template, 1, 200, 22);
        assert!(first.quality > 100);
        assert!(second.quality > 100);
        assert!(first.value2 > 200);
        assert!(second.value2 > 200);
        assert_ne!(
            (first.value1, first.value2, first.atr_typ1, first.atr_val1),
            (
                second.value1, second.value2, second.atr_typ1, second.atr_val1
            )
        );

        let low = generate_item_with_seed(template, 1, 10, 11);
        assert!(low.value2 < first.value2);
        assert!(low.quality < first.quality);
    }
}
