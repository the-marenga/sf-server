pub mod combat;

use sf_data::xp_for_next_level;
use thiserror::Error;

pub use sf_data::Portrait;

#[derive(Debug, Error)]
pub enum GameError {
    #[error("name is not available")]
    InvalidName,
    #[error("character exists")]
    CharacterExists,
    #[error("bad request")]
    BadRequest,
    #[error("wrong pass")]
    WrongPassword,
    #[error("command requires valid session")]
    InvalidAuth,
    #[error("unknown request: {0}")]
    UnknownRequest(Box<str>),
    #[error("command missing argument: {0}")]
    MissingArgument(&'static str),
    #[error("need more gold")]
    NotEnoughMoney,
    #[error("need more coins")]
    NotEnoughCoins,
    #[error("still busy")]
    StillBusy,
    #[error("you are not working")]
    NotWorking,
    #[error("you are not on a quest")]
    NotOnQuest,
    #[error("not enough thirst for adventure")]
    NotEnoughAdventure,
    #[error("not enough quicksand glasses")]
    NotEnoughQuicksand,
    #[error("inventory is full")]
    InventoryFull,
    #[error("internal server error")]
    Internal,
}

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

pub fn item_instance_from_template(
    template: &sf_data::ItemTemplate,
    class_db: i64,
) -> ItemInstanceData {
    let main_class = sf_data::shop_class_for(class_db, template.item_type);
    ItemInstanceData {
        id: 0,
        container: String::new(),
        slot: 0,
        item_type: template.item_type,
        gem_type: 0,
        enchantment: 0,
        model_id: (main_class - 1).max(0) * 1000 + template.base_model_id,
        effect_value: 0,
        value1: template.value1,
        value2: template.value2,
        atr_typ1: template.atr_typ1,
        atr_val1: template.atr_val1,
        atr_typ2: template.atr_typ2,
        atr_val2: template.atr_val2,
        atr_typ3: template.atr_typ3,
        atr_val3: template.atr_val3,
        silver: template.silver,
        mushrooms: template.mushrooms,
        upgrade_count: 0,
        gem_power: 0,
        quality: 1,
        is_washed: 0,
    }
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
        assert_eq!(warrior.silver, template.silver);

        let mage = item_instance_from_template(template, 2);
        assert_eq!(mage.model_id, 1001);
    }
}
