mod attribute_costs;
mod city_guard;

pub use attribute_costs::{ATTRIBUTE_COST_CAP, attribute_cost};
pub use city_guard::guard_wage_per_hour;

pub const MAX_CLASS: i64 = 13;
pub const MAX_RACE: i64 = 8;
pub const MAX_GENDER: i64 = 2;
pub const EXPEDITION_TARGET_BROKEN_SWORD: i32 = 93;
pub const LOCATION_SPRAWLING_JUNGLE: i32 = 1;
pub const LOCATION_SKULL_ISLAND: i32 = 2;
pub const STARTING_ATTRIBUTES: [i32; 5] = [3, 6, 8, 2, 4];
pub const STARTING_HONOR: i64 = 300;
pub const STARTING_SILVER: i64 = 100;
pub const STARTING_MUSHROOMS: i64 = 30;
pub const STARTING_TFA: i64 = 6000;
pub const MOUNT_DURATION_SECS: i64 = 60 * 60 * 24 * 14;
pub const DEFAULT_QUEST_MONSTER: i64 = 139;
pub const DEFAULT_QUEST_LOCATION: i64 = 1;
pub const DEFAULT_QUEST_LENGTH: i64 = 60;
pub const DEFAULT_QUEST_XP: i64 = 100;
pub const DEFAULT_QUEST_SILVER: i64 = 100;
pub const DEFAULT_QUEST_MUSHROOMS: i64 = 1;
pub const EXPEDITION_DURATIONS_MIN: [i64; 4] = [5, 10, 15, 20];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Portrait {
    pub mouth: i32,
    pub hair: i32,
    pub eyebrows: i32,
    pub eyes: i32,
    pub beard: i32,
    pub nose: i32,
    pub ears: i32,
    pub extra: i32,
    pub horns: i32,
}

impl Portrait {
    pub fn parse(portrait: &str) -> Option<Portrait> {
        let mut vals = Vec::with_capacity(9);
        for part in portrait.split(',') {
            vals.push(part.parse().ok()?);
        }
        if vals.len() != 9 {
            return None;
        }
        Some(Portrait {
            mouth: vals[0],
            hair: vals[1],
            eyebrows: vals[2],
            eyes: vals[3],
            beard: vals[4],
            nose: vals[5],
            ears: vals[6],
            extra: vals[7],
            horns: vals[8],
        })
    }
}

pub fn is_invalid_name(name: &str) -> bool {
    name.len() < 3
        || name.len() > 20
        || name.trim() != name
        || name.chars().all(|c| c.is_ascii_digit())
        || name.chars().any(|c| !(c.is_alphanumeric() || c == ' '))
}

pub fn is_valid_class(raw: i64) -> bool {
    (1..=MAX_CLASS).contains(&raw)
}
pub fn is_valid_race(raw: i64) -> bool {
    (1..=MAX_RACE).contains(&raw)
}
pub fn is_valid_gender(raw: i64) -> bool {
    (1..=MAX_GENDER).contains(&raw)
}

pub fn effective_mount(mount: i64, mount_end: i64, now: i64) -> f32 {
    if mount_end > 0 && (mount_end < now || mount == 0) {
        return 1.0;
    }
    match mount {
        0 => 1.0,
        1 => 0.9,
        2 => 0.8,
        3 => 0.7,
        _ => 0.5,
    }
}

static LOOKUP: [i64; 392] = [
    400, 900, 1400, 1800, 2200, 2890, 3580, 4405, 5355, 6435, 7515, 8925,
    10335, 11975, 13715, 15730, 17745, 20250, 22755, 25620, 28660, 32060,
    35460, 39535, 43610, 48155, 52935, 58260, 63585, 69760, 75935, 82785,
    89905, 97695, 105485, 114465, 123445, 133260, 143425, 154545, 165665,
    178210, 190755, 204430, 218540, 233785, 249030, 266140, 283250, 301715,
    320685, 341170, 361655, 384360, 407065, 431545, 456650, 483530, 510410,
    540065, 569720, 601435, 633910, 668670, 703430, 741410, 779390, 819970,
    861400, 905425, 949450, 997485, 1045520, 1096550, 1148600, 1203920,
    1259240, 1319085, 1378930, 1442480, 1507225, 1575675, 1644125, 1718090,
    1792055, 1870205, 1949685, 2033720, 2117755, 2208040, 2298325, 2393690,
    2490600, 2592590, 2694580, 2803985, 2913390, 3028500, 3145390, 3268435,
    3391480, 3522795, 3654110, 3792255, 3932345, 4079265, 4226185, 4382920,
    4539655, 4703955, 4870500, 5045205, 5219910, 5405440, 5590970, 5785460,
    5982490, 6188480, 6394470, 6613125, 6831780, 7060320, 7291640, 7533530,
    7775420, 8031275, 8287130, 8554570, 8825145, 9107305, 9389465, 9687705,
    9985945, 10296845, 10611275, 10939230, 11267185, 11612760, 11958335,
    12318585, 12682650, 13061390, 13440130, 13839160, 14238190, 14653230,
    15072545, 15508870, 15945195, 16403485, 16861775, 17338505, 17819980,
    18319895, 18819810, 19344795, 19869780, 20414715, 20964770, 21536005,
    22107240, 22705735, 23304230, 23925545, 24552535, 25202340, 25852145,
    26532725, 27213305, 27918540, 28630050, 29367610, 30105170, 30875945,
    31646720, 32445505, 33251010, 34084530, 34918050, 35789075, 36660100,
    37561220, 38469755, 39410080, 40350405, 41330960, 42311515, 43326065,
    44348735, 45405405, 46462075, 47563900, 48665725, 49804020, 50951005,
    52136360, 53321715, 54555530, 55789345, 57064175, 58348500, 59673840,
    60999180, 62378435, 63757690, 65180715, 66614100, 68093535, 69572970,
    71110105, 72647240, 74233350, 75830465, 77476555, 79122645, 80832985,
    82543325, 84305910, 86080505, 87909870, 89739235, 91636870, 93534505,
    95490375, 97459260, 99486380, 101513500, 103616290, 105719080, 107883715,
    110062180, 112305475, 114548770, 116872700, 119196630, 121589225,
    123996780, 126473000, 128949220, 131514215, 134079210, 136717090,
    139371155, 142101400, 144831645, 147656105, 150480565, 153385655,
    156307860, 159310695, 162313530, 165420140, 168526750, 171718645,
    174929030, 178228565, 181528100, 184937365, 188346630, 191849945,
    195373130, 198990370, 202607610, 206345275, 210082940, 213920015,
    217778100, 221739815, 225701530, 229790630, 233879730, 238078150,
    242299140, 246629445, 250959750, 255429090, 259898430, 264482960,
    269091720, 273820565, 278549410, 283425105, 288300800, 293302740,
    298330180, 303483865, 308637550, 313951595, 319265640, 324712695,
    330187105, 335799860, 341412615, 347193920, 352975225, 358901970,
    364857940, 370959350, 377060760, 383345695, 389630630, 396068325,
    402536785, 409164155, 415791525, 422612215, 429432905, 436420230,
    443440385, 450627180, 457813975, 465210300, 472606625, 480177945,
    487784290, 495572280, 503360270, 511368340, 519376410, 527574890,
    535810100, 544235725, 552661350, 561325655, 569989960, 578853765,
    587756750, 596866840, 605976930, 615337095, 624697260, 634274025,
    643892430, 653727435, 663562440, 673667980, 683773520, 694105920,
    704481995, 715093150, 725704305, 736599015, 747493725, 758634285,
    769821230, 781254025, 792686820, 804425165, 816163510, 828158780,
    840203305, 852514095, 864824885, 877455675, 890086465, 902995095,
    915995220, 929193185, 942431150, 956014120, 969597090, 983470400,
    997398375, 1011626725, 1025885075, 1040443405, 1055031735, 1069933505,
    1084893105, 1100166150, 1115439195, 1131099560, 1146759925, 1162747145,
    1178794835, 1195180710, 1211566585, 1228357310, 1245148035, 1262290985,
    1279497900, 1297057040, 1314616180, 1332609455, 1350602730, 1368963280,
    1387391470, 1406199095, 1425006720, 1444267210, 1463527700, 1483183310,
];
pub fn xp_for_next_level(level: i64) -> i64 {
    (level - 1)
        .try_into()
        .ok()
        .and_then(|idx: usize| LOOKUP.get(idx).copied())
        .unwrap_or(1_500_000_000)
}

pub const BAG_SLOTS: i64 = 5;
pub const EQUIPMENT_SLOTS: i64 = 10;

pub const QUEST_MONSTERS: &[i64] = &[91, 45, 132, 84, 60, 31, 15, 21, 26, 38];
pub const QUEST_LOCATIONS: &[i64] = &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
pub const QUEST_LENGTHS: &[i64] = &[60, 120, 180];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemTemplate {
    pub id: i64,
    pub item_type: i64,
    pub base_model_id: i64,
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
}

/// Minimal starter catalog. Static content lives here, never in SQLite.
pub const ITEM_TEMPLATES: &[ItemTemplate] = &[
    ItemTemplate {
        id: 1,
        item_type: 1, // weapon
        base_model_id: 1,
        value1: 5, // min damage
        value2: 8, // max damage
        silver: 50,
        mushrooms: 0,
        required_level: 1,
        atr_typ1: 1,
        atr_val1: 1,
        atr_typ2: 0,
        atr_val2: 0,
        atr_typ3: 0,
        atr_val3: 0,
    },
    ItemTemplate {
        id: 2,
        item_type: 2, // shield
        base_model_id: 8,
        value1: 5, // block chance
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
    },
    ItemTemplate {
        id: 3,
        item_type: 3, // breastplate
        base_model_id: 2,
        value1: 5, // armor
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
    },
    ItemTemplate {
        id: 4,
        item_type: 4, // footwear
        base_model_id: 8,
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
    },
    ItemTemplate {
        id: 5,
        item_type: 5, // gloves
        base_model_id: 1,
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
    },
    ItemTemplate {
        id: 6,
        item_type: 6, // hat
        base_model_id: 7,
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
    },
    ItemTemplate {
        id: 7,
        item_type: 7, // belt
        base_model_id: 1,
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
    },
    ItemTemplate {
        id: 8,
        item_type: 8, // amulet
        base_model_id: 1,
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
    },
    ItemTemplate {
        id: 9,
        item_type: 9, // ring
        base_model_id: 5,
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
    },
];

pub fn item_template(id: i64) -> Option<&'static ItemTemplate> {
    ITEM_TEMPLATES.iter().find(|t| t.id == id)
}

pub fn item_templates_for_level(level: i64) -> Vec<&'static ItemTemplate> {
    let eligible: Vec<_> = ITEM_TEMPLATES
        .iter()
        .filter(|t| t.required_level <= level)
        .collect();
    if eligible.is_empty() {
        ITEM_TEMPLATES.iter().collect()
    } else {
        eligible
    }
}

/// Maps an item type id to the internal equipment slot index used by the
/// server database and the wire equipment section (Hat=0 .. Shield=9).
/// Returns `None` for non-equipment items.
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
    item_type == 1
}

pub fn item_is_shield(item_type: i64) -> bool {
    item_type == 2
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

#[cfg(test)]
mod item_rule_tests {
    use super::*;

    #[test]
    fn slot_mapping_matches_equipment_wire_order() {
        assert_eq!(item_slot_for_type(6), Some(0));
        assert_eq!(item_slot_for_type(1), Some(8));
        assert_eq!(item_slot_for_type(2), Some(9));
        assert_eq!(item_slot_for_type(8), Some(4));
        assert_eq!(item_slot_for_type(12), None);
    }

    #[test]
    fn class_restrictions_match_official_rules() {
        // Warrior can use a Warrior-class weapon.
        assert!(item_can_be_equipped_by(1, 1, 11));
        // Mage cannot use a Warrior weapon.
        assert!(!item_can_be_equipped_by(2, 1, 11));
        // BattleMage can use Warrior weapons and Mage armor.
        assert!(item_can_be_equipped_by(5, 1, 11));
        assert!(item_can_be_equipped_by(5, 6, 1061));
        // Rings/amulets are unrestricted.
        assert!(item_can_be_equipped_by(13, 9, 91));
        // Companions cannot equip shields.
        assert!(!item_can_be_equipped_by_companion(1, 2, 21));
        assert!(item_can_be_equipped_by_companion(2, 1, 1011));
    }

    #[test]
    fn shop_classes_are_always_usable_by_the_player_class() {
        for class_db in 1..=13 {
            for item_type in 1..=10 {
                let shop_class = shop_class_for(class_db, item_type);
                let model = (shop_class - 1) * 1000 + 11;
                if item_is_shield(item_type) && !class_can_wear_shield(class_db)
                {
                    continue;
                }
                assert!(
                    item_can_be_equipped_by(class_db, item_type, model),
                    "class {class_db} should equip type {item_type} model {model}"
                );
            }
        }
    }
}
