pub mod combat;

use std::fmt;

use sf_data::xp_for_next_level;

pub use sf_data::Portrait;

#[derive(Debug)]
pub enum GameError {
    InvalidName,
    CharacterExists,
    BadRequest,
    WrongPassword,
    InvalidAuth,
    UnknownRequest(Box<str>),
    MissingArgument(&'static str),
    NotEnoughMoney,
    NotEnoughCoins,
    StillBusy,
    NotWorking,
    AdventureStillRunning,
    NotOnQuest,
    NotEnoughAdventure,
    InventoryFull,
    Internal,
}

impl fmt::Display for GameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName => f.write_str("name is not available"),
            Self::CharacterExists => f.write_str("character exists"),
            Self::BadRequest => f.write_str("bad request"),
            Self::WrongPassword => f.write_str("wrong pass"),
            Self::InvalidAuth => f.write_str("command requires valid session"),
            Self::UnknownRequest(request) => {
                write!(f, "unknown request: {request}")
            }
            Self::MissingArgument(argument) => {
                write!(f, "command missing argument: {argument}")
            }
            Self::NotEnoughMoney => f.write_str("need more gold"),
            Self::NotEnoughCoins => f.write_str("need more coins"),
            Self::StillBusy => f.write_str("still busy"),
            Self::NotWorking => f.write_str("you are not working"),
            Self::AdventureStillRunning => {
                f.write_str("adventure still running")
            }
            Self::NotOnQuest => f.write_str("you are not on an adventure"),
            Self::NotEnoughAdventure => f.write_str("need more adventurelust"),
            Self::InventoryFull => f.write_str("your backpack is full"),
            Self::Internal => f.write_str("internal server error"),
        }
    }
}

impl std::error::Error for GameError {}

impl GameError {
    pub fn protocol_message(&self) -> String {
        self.to_string()
    }
}

#[derive(Debug, Clone)]
pub struct Session {
    pub player_id: i64,
    pub world_id: i64,
    pub session_id: String,
    pub crypto_id: String,
    pub crypto_key: String,
    pub login_count: i64,
}

impl Session {
    pub fn can_request(&self, command: &str) -> bool {
        self.player_id > 0
            || [
                "AccountCreate", "AccountLogin", "AccountCheck",
                "AccountDelete", "PlayerHelpshiftAuthtoken",
                "PlayerTwitchAuthtoken", "getserverversion",
            ]
            .contains(&command)
    }
}

#[derive(Debug, Clone, Default)]
pub struct CharacterData {
    pub id: i64,
    pub name: String,
    pub mail: String,
    pub class: i64,
    pub race: i64,
    pub gender: i64,
    pub level: i64,
    pub experience: i64,
    pub honor: i64,
    pub silver: i64,
    pub mushrooms: i64,
    pub description: String,
    pub mount: i64,
    pub mount_end: i64,
    pub tutorial_status: i64,
    pub created_at: i64,
    pub attributes: [i64; 5],
    pub attribute_additions: [i64; 5],
    pub attribute_times_bought: [i64; 5],
    pub rank: i64,
    pub max_rank: i64,
    pub metal: i64,
    pub arcane: i64,
}

#[derive(Debug, Clone, Default)]
pub struct PortraitData {
    pub mouth: i32,
    pub hair: i32,
    pub brows: i32,
    pub eyes: i32,
    pub beards: i32,
    pub nose: i32,
    pub ears: i32,
    pub extra: i32,
    pub horns: i32,
    pub influencer: i64,
}

#[derive(Debug, Clone, Default)]
pub struct ActivityData {
    pub typ: i64,
    pub sub_type: i64,
    pub started: i64,
    pub busy_until: i64,
}

#[derive(Debug, Clone, Default)]
pub struct TavernData {
    pub tfa: i64,
    pub beer_drunk: i64,
    pub quicksand: i64,
    pub dice_games_remaining: i64,
    pub dice_next_free: i64,
}

#[derive(Debug, Clone, Default)]
pub struct QuestData {
    pub flavor1: i64,
    pub flavor2: i64,
    pub monster: i64,
    pub location: i64,
    pub length: i64,
    pub xp: i64,
    pub silver: i64,
    pub mushrooms: i64,
    pub item: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct ExpeditionData {
    pub target: i64,
    pub alu_sec: i64,
    pub location_1: i64,
    pub location_2: i64,
}

#[derive(Debug, Clone, Default)]
pub struct ActiveExpeditionData {
    pub current_floor: i64,
    pub floor_stage: i64,
    pub target: i64,
    pub target_current: i64,
    pub target_amount: i64,
    pub item1: Option<i64>,
    pub item2: Option<i64>,
    pub item3: Option<i64>,
    pub item4: Option<i64>,
    pub heroism: i64,
    pub boss_id: i64,
    pub encounter1: i64,
    pub encounter2: i64,
    pub encounter3: i64,
    pub encounter4: i64,
    pub reward1_type: i64,
    pub reward1_amount: i64,
    pub reward2_type: i64,
    pub reward2_amount: i64,
    pub reward3_type: i64,
    pub reward3_amount: i64,
}

#[derive(Debug, Clone, Default)]
pub struct ItemInstanceData {
    pub id: i64,
    pub container: String,
    pub slot: i64,
    pub item_type: i64,
    pub gem_type: i64,
    pub enchantment: i64,
    pub model_id: i64,
    pub effect_value: i64,
    pub value1: i64,
    pub value2: i64,
    pub atr_typ1: i64,
    pub atr_val1: i64,
    pub atr_typ2: i64,
    pub atr_val2: i64,
    pub atr_typ3: i64,
    pub atr_val3: i64,
    pub silver: i64,
    pub mushrooms: i64,
    pub upgrade_count: i64,
    pub gem_power: i64,
    pub quality: i64,
    pub is_washed: i64,
}

#[derive(Debug, Clone, Default)]
pub struct SettingsData {
    pub lang: String,
    pub quest_pref: String,
}

#[derive(Debug, Clone, Default)]
pub struct ArenaData {
    pub next_free_fight: i64,
    pub fights_for_xp: i64,
    pub enemy_ids: [i64; 3],
}

#[derive(Debug, Clone, Default)]
pub struct PollSnapshot {
    pub character: CharacterData,
    pub arena: ArenaData,
    pub portrait: PortraitData,
    pub activity: ActivityData,
    pub tavern: TavernData,
    pub quests: [QuestData; 3],
    pub expeditions: Vec<ExpeditionData>,
    pub active_expedition: Option<ActiveExpeditionData>,
    pub settings: SettingsData,
    pub active_potions: [i64; 3],
    pub items: Vec<ItemInstanceData>,
}

impl PollSnapshot {
    pub fn next_level_xp(&self) -> i64 {
        xp_for_next_level(self.character.level)
    }
}

pub fn item_instance_from_generated(
    generated: &sf_data::GeneratedItem,
) -> ItemInstanceData {
    ItemInstanceData {
        id: 0,
        container: String::new(),
        slot: 0,
        item_type: generated.item_type,
        gem_type: 0,
        enchantment: 0,
        model_id: generated.model_id,
        effect_value: generated.effect_value,
        value1: generated.value1,
        value2: generated.value2,
        atr_typ1: generated.atr_typ1,
        atr_val1: generated.atr_val1,
        atr_typ2: generated.atr_typ2,
        atr_val2: generated.atr_val2,
        atr_typ3: generated.atr_typ3,
        atr_val3: generated.atr_val3,
        silver: generated.silver,
        mushrooms: generated.mushrooms,
        upgrade_count: 0,
        gem_power: generated.gem_power,
        quality: generated.quality,
        is_washed: 0,
    }
}

/// Shared conversion path for every item instance created from the static
/// catalog (shops, quest previews, quest rewards, rewards/dungeons).
pub fn item_instance_from_template(
    template: &sf_data::ItemTemplate,
    class_db: i64,
) -> ItemInstanceData {
    let generated = sf_data::generate_item(template, class_db);
    item_instance_from_generated(&generated)
}

/// Same shared conversion path, using an explicit effective item level and
/// RNG seed so shop offers get per-roll stat bands and quality variance.
pub fn item_instance_from_template_at_level(
    template: &sf_data::ItemTemplate,
    class_db: i64,
    level: i64,
    seed: u64,
) -> ItemInstanceData {
    let generated =
        sf_data::generate_item_with_seed(template, class_db, level, seed);
    item_instance_from_generated(&generated)
}

pub fn from_sf_string(val: &str) -> String {
    let mut new = String::with_capacity(val.len());
    let mut is_escaped = false;
    for ch in val.chars() {
        if ch == '$' {
            is_escaped = true;
            continue;
        }
        let escaped = match ch {
            x if !is_escaped => x,
            'b' => '\n',
            'c' => ':',
            'P' => '%',
            's' => '/',
            'p' => '|',
            '+' => '&',
            'q' => '"',
            'r' => '#',
            'C' => ',',
            'S' => ';',
            'd' => '$',
            x => x,
        };
        new.push(escaped);
        is_escaped = false;
    }
    new
}

pub fn to_sf_string(val: &str) -> String {
    let mut new = String::with_capacity(val.len());
    for ch in val.chars() {
        match ch {
            '\n' => new.push_str("$b"),
            ':' => new.push_str("$c"),
            '%' => new.push_str("$P"),
            '/' => new.push_str("$s"),
            '|' => new.push_str("$p"),
            '&' => new.push_str("$+"),
            '"' => new.push_str("$q"),
            '#' => new.push_str("$r"),
            ',' => new.push_str("$C"),
            ';' => new.push_str("$S"),
            '$' => new.push_str("$d"),
            _ => new.push(ch),
        }
    }
    new
}

pub fn mount_cost(mount: i64) -> Result<(i64, i64), GameError> {
    Ok(match mount {
        0 => (0, 0),
        1 => (100, 0),
        2 => (500, 0),
        3 => (1000, 1),
        4 => (0, 25),
        _ => return Err(GameError::BadRequest),
    })
}

pub fn apply_experience(
    level: i64,
    experience: i64,
    gained: i64,
) -> (i64, i64) {
    let mut level = level;
    let mut total = experience + gained;
    let mut required = xp_for_next_level(level);
    while total >= required && level < 392 {
        total -= required;
        level += 1;
        required = xp_for_next_level(level);
    }
    (level, total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_instance_from_template_uses_class_prefix_and_defaults() {
        let template = sf_data::item_template(1).unwrap();
        let warrior = item_instance_from_template(template, 13);
        assert_eq!(warrior.item_type, 1);
        assert_eq!(warrior.model_id, 1);
        assert_eq!(warrior.quality, 1);
        assert!(warrior.silver > 0);

        let mage = item_instance_from_template(template, 2);
        assert_eq!(mage.model_id, 1001);
    }

    #[test]
    fn item_instance_from_generated_preserves_quality_and_metadata() {
        let epic = sf_data::ITEM_TEMPLATES
            .iter()
            .find(|t| {
                t.item_type == 1 && t.rarity() == sf_data::ItemRarity::Epic
            })
            .unwrap();
        let generated = sf_data::generate_item(epic, 12);
        let instance = item_instance_from_generated(&generated);
        assert_eq!(instance.model_id, generated.model_id);
        assert_eq!(instance.quality, generated.quality);
        assert_eq!(instance.value1, generated.value1);
        assert_eq!(instance.silver, generated.silver);
        assert_eq!(instance.atr_typ1, generated.atr_typ1);

        let potion = sf_data::ITEM_TEMPLATES
            .iter()
            .find(|t| {
                t.item_type == sf_data::ITEM_TYPE_POTION && t.base_model_id == 6
            })
            .unwrap();
        let potion_instance = item_instance_from_template(potion, 2);
        assert_eq!(potion_instance.model_id, 6);
        assert_eq!(potion_instance.atr_typ1, 11);
        assert_eq!(potion_instance.atr_typ2, 1);
        assert_eq!(potion_instance.atr_val2, 15);
    }
}
