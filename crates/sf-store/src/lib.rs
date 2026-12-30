use std::collections::HashSet;
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use sf_domain::{
    ActiveExpeditionData, ActivityData, ArenaData, CharacterData,
    ExpeditionData, GameError, ItemInstanceData, PollSnapshot, Portrait,
    PortraitData, QuestData, Session, SettingsData, TavernData,
};

#[derive(Debug)]
pub enum StoreError {
    Db(rusqlite::Error),
    Closed,
    Other(String),
    Game(GameError),
    NotFound,
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Db(error) => write!(f, "{error}"),
            Self::Closed => f.write_str("database connection closed"),
            Self::Other(message) => f.write_str(message),
            Self::Game(error) => write!(f, "{error}"),
            Self::NotFound => f.write_str("not found"),
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Db(error) => Some(error),
            Self::Game(error) => Some(error),
            _ => None,
        }
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Db(error)
    }
}

impl From<GameError> for StoreError {
    fn from(error: GameError) -> Self {
        Self::Game(error)
    }
}

/// Maximum gold wager (100 million gold, stored as silver).
pub const MAX_GOLD_GAMBLE_SILVER: i64 = 10_000_000_000;

#[derive(Debug, Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
}

const MIGRATIONS: &[(i64, &str, &str)] = &[
    (1, "init", include_str!("../migrations/0001_init.sql")),
    (2, "items", include_str!("../migrations/0002_items.sql")),
    (3, "arena", include_str!("../migrations/0003_arena.sql")),
    (
        4,
        "arena rotation",
        include_str!("../migrations/0004_arena_rotation.sql"),
    ),
    (
        5,
        "remove arena bots",
        include_str!("../migrations/0005_remove_arena_bots.sql"),
    ),
    (
        6,
        "reset arena rosters",
        include_str!("../migrations/0006_reset_arena_rosters.sql"),
    ),
    (
        7,
        "item movement",
        include_str!("../migrations/0007_item_movement.sql"),
    ),
    (
        8,
        "smithing potions",
        include_str!("../migrations/0008_smithing_potions.sql"),
    ),
    (
        9,
        "reseed shops",
        include_str!("../migrations/0009_reseed_shops.sql"),
    ),
    (
        10,
        "fix item models",
        include_str!("../migrations/0010_fix_item_models.sql"),
    ),
    (
        11,
        "quest lifecycle",
        include_str!("../migrations/0011_quest_lifecycle.sql"),
    ),
    (
        12,
        "reseed catalog shops",
        include_str!("../migrations/0012_reseed_catalog_shops.sql"),
    ),
    (
        13,
        "reseed common shops",
        include_str!("../migrations/0013_reseed_common_shops.sql"),
    ),
    (
        14,
        "reseed rolled shops",
        include_str!("../migrations/0014_reseed_rolled_shops.sql"),
    ),
    (
        15,
        "reseed shops after swap fix",
        include_str!("../migrations/0015_reseed_shops_after_swap_fix.sql"),
    ),
    (
        16,
        "reseed priced shops",
        include_str!("../migrations/0016_reseed_priced_shops.sql"),
    ),
    (
        17,
        "reseed potion ratio",
        include_str!("../migrations/0017_reseed_potion_ratio.sql"),
    ),
];

fn run_migrations(conn: &mut Connection) -> Result<(), StoreError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS _sqlx_migrations (
            version BIGINT PRIMARY KEY,
            description TEXT NOT NULL,
            installed_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
            success BOOLEAN NOT NULL,
            checksum BLOB NOT NULL,
            execution_time BIGINT NOT NULL
        )",
    )?;
    let mut stmt =
        conn.prepare("SELECT version FROM _sqlx_migrations WHERE success = 1")?;
    let applied = stmt
        .query_map([], |row| row.get::<_, i64>(0))?
        .collect::<Result<HashSet<_>, _>>()?;
    drop(stmt);
    for &(version, description, sql) in MIGRATIONS {
        if applied.contains(&version) {
            continue;
        }
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute(
            "INSERT INTO _sqlx_migrations
             (version, description, success, checksum, execution_time)
             VALUES (?, ?, 1, ?, 0)",
            params![version, description, Vec::<u8>::new()],
        )?;
        tx.commit()?;
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct NewCharacter {
    pub world_id: i64,
    pub name: String,
    pub mail: String,
    pub pw_hash: String,
    pub class: i64,
    pub race: i64,
    pub gender: i64,
    pub crypto_key: String,
    pub portrait: Portrait,
}

#[derive(Debug, Clone)]
pub struct LoginRecord {
    pub id: i64,
    pub world_id: i64,
    pub name: String,
    pub pw_hash: String,
    pub crypto_key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestSkip {
    None,
    Mushroom,
    Quicksand,
}

#[derive(Debug, Clone)]
pub struct FinishQuestResult {
    pub silver: i64,
    pub mushrooms: i64,
    pub xp: i64,
    pub honor: i64,
    pub location: i64,
    pub monster: i64,
    pub level: i64,
    pub experience: i64,
    pub item_template_id: Option<i64>,
    pub item_lost: bool,
}

#[derive(Debug, Clone)]
pub struct ArenaFightUpdate {
    pub world_id: i64,
    pub player_id: i64,
    pub opponent_id: i64,
    pub silver_change: i64,
    pub xp_change: i64,
    pub honor_change: i64,
    pub opponent_honor_change: i64,
    pub use_mushroom: bool,
    pub now: i64,
    pub next_free_fight: i64,
    pub increment_fights_for_xp: bool,
}

#[derive(Debug, Clone)]
pub struct ArenaFightApplied {
    pub rank_pre: i64,
    pub rank_post: i64,
    pub silver_change: i64,
    pub xp_change: i64,
    pub honor_change: i64,
    pub level: i64,
    pub experience: i64,
    pub mushrooms_spent: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct ItemIdent {
    pub item_type: i64,
    pub model_id: i64,
    pub price: i64,
    pub mushroom_price: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct ItemMove {
    pub from_place: i64,
    pub from_pos: i64,
    pub to_place: i64,
    pub to_pos: i64,
    pub ident: ItemIdent,
}

fn item_from_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<ItemInstanceData> {
    Ok(ItemInstanceData {
        id: row.get("id")?,
        container: row.get("container")?,
        slot: row.get("slot")?,
        item_type: row.get("item_type")?,
        gem_type: row.get("gem_type")?,
        enchantment: row.get("enchantment")?,
        model_id: row.get("model_id")?,
        effect_value: row.get("effect_value")?,
        value1: row.get("value1")?,
        value2: row.get("value2")?,
        atr_typ1: row.get("atr_typ1")?,
        atr_val1: row.get("atr_val1")?,
        atr_typ2: row.get("atr_typ2")?,
        atr_val2: row.get("atr_val2")?,
        atr_typ3: row.get("atr_typ3")?,
        atr_val3: row.get("atr_val3")?,
        silver: row.get("silver")?,
        mushrooms: row.get("mushrooms")?,
        upgrade_count: row.get("upgrade_count")?,
        gem_power: row.get("gem_power")?,
        quality: row.get("quality")?,
        is_washed: row.get("is_washed")?,
    })
}

fn insert_item_tx(
    tx: &Transaction<'_>,
    character_id: i64,
    container: &str,
    slot: i64,
    item: &ItemInstanceData,
) -> Result<(), StoreError> {
    tx.execute(
        "INSERT INTO character_items
         (character_id, container, slot, item_type, gem_type, enchantment, model_id,
          effect_value, value1, value2, atr_typ1, atr_val1, atr_typ2, atr_val2,
          atr_typ3, atr_val3, silver, mushrooms, upgrade_count, gem_power, quality, is_washed)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                 ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)",
        params![
            character_id,
            container,
            slot,
            item.item_type,
            item.gem_type,
            item.enchantment,
            item.model_id,
            item.effect_value,
            item.value1,
            item.value2,
            item.atr_typ1,
            item.atr_val1,
            item.atr_typ2,
            item.atr_val2,
            item.atr_typ3,
            item.atr_val3,
            item.silver,
            item.mushrooms,
            item.upgrade_count,
            item.gem_power,
            item.quality,
            item.is_washed,
        ],
    )?;
    Ok(())
}

fn load_item_tx(
    tx: &Transaction<'_>,
    character_id: i64,
    container: &str,
    slot: i64,
) -> Result<Option<ItemInstanceData>, StoreError> {
    let item = tx
        .query_row(
            "SELECT id, container, slot, item_type, gem_type, enchantment, model_id,
                    effect_value, value1, value2, atr_typ1, atr_val1, atr_typ2,
                    atr_val2, atr_typ3, atr_val3, silver, mushrooms, upgrade_count,
                    gem_power, quality, is_washed
             FROM character_items
             WHERE character_id = ?1 AND container = ?2 AND slot = ?3",
            params![character_id, container, slot],
            item_from_row,
        )
        .optional()?;
    Ok(item)
}

fn delete_item_tx(
    tx: &Transaction<'_>,
    character_id: i64,
    container: &str,
    slot: i64,
) -> Result<(), StoreError> {
    tx.execute(
        "DELETE FROM character_items
         WHERE character_id = ?1 AND container = ?2 AND slot = ?3",
        params![character_id, container, slot],
    )?;
    Ok(())
}

fn place_to_container(place: i64) -> Option<&'static str> {
    Some(match place {
        1 => "equipment",
        2 => "bag",
        3 => "shop_weapon",
        4 => "shop_magic",
        101 => "warrior_companion",
        102 => "mage_companion",
        103 => "scout_companion",
        401 => "reward",
        _ => return None,
    })
}

fn container_slot_limit(container: &str) -> i64 {
    match container {
        "bag" => 5,
        "equipment" | "warrior_companion" | "mage_companion"
        | "scout_companion" => 10,
        "shop_weapon" | "shop_magic" => 6,
        "reward" => 20,
        _ => 0,
    }
}

fn is_shop_container(container: &str) -> bool {
    matches!(container, "shop_weapon" | "shop_magic")
}

fn companion_class_for(container: &str) -> Option<i64> {
    Some(match container {
        "warrior_companion" => 1,
        "mage_companion" => 2,
        "scout_companion" => 3,
        _ => return None,
    })
}

fn is_player_owned_container(container: &str) -> bool {
    matches!(
        container,
        "bag"
            | "equipment"
            | "warrior_companion"
            | "mage_companion"
            | "scout_companion"
    )
}

fn item_attributes(item: &ItemInstanceData) -> [u32; 5] {
    let mut attrs = [0u32; 5];
    for (typ, val) in [
        (item.atr_typ1, item.atr_val1),
        (item.atr_typ2, item.atr_val2),
        (item.atr_typ3, item.atr_val3),
    ] {
        if typ == 0 || val <= 0 {
            continue;
        }
        let val = val.min(i64::from(u32::MAX)) as u32;
        match typ {
            1..=5 => {
                let idx = (typ - 1) as usize;
                attrs[idx] = attrs[idx].saturating_add(val);
            }
            6 => {
                for attr in &mut attrs {
                    *attr = attr.saturating_add(val);
                }
            }
            21 => {
                for idx in [0usize, 3, 4] {
                    attrs[idx] = attrs[idx].saturating_add(val);
                }
            }
            22 => {
                for idx in [1usize, 3, 4] {
                    attrs[idx] = attrs[idx].saturating_add(val);
                }
            }
            23 => {
                for idx in [2usize, 3, 4] {
                    attrs[idx] = attrs[idx].saturating_add(val);
                }
            }
            _ => {}
        }
    }
    attrs
}

fn dismantle_reward(item: &ItemInstanceData) -> (i64, i64) {
    let attrs = item_attributes(item);
    let item_stats = attrs.iter().filter(|v| **v > 0).count();
    let mut attribute_val = f64::from(attrs.iter().copied().max().unwrap_or(0));
    let class_req =
        sf_data::item_class_requirement(item.item_type, item.model_id);
    let is_scout_or_mage_weapon =
        matches!(class_req, Some(1 | 2)) && item.item_type == 1;
    if item.silver != 0 {
        for _ in 0..item.upgrade_count.clamp(0, 20) {
            attribute_val = (attribute_val / 1.04).round();
        }
    }
    if item_stats >= 4 {
        attribute_val *= 1.2;
    }
    if is_scout_or_mage_weapon {
        attribute_val /= 2.0;
    }
    if item_stats == 1 && attribute_val > 66.0 {
        attribute_val = attribute_val.round() * 0.75;
    }
    attribute_val = attribute_val.round().powf(1.2).floor();
    let (wmin, wmax) = match item.item_type {
        1 => (item.value1.max(0), item.value2.max(0)),
        2 => (25, 0),
        _ => (item.value1.max(0), 0),
    };
    let price = item.item_type.saturating_mul(37)
        + item.model_id.saturating_mul(83)
        + wmin.saturating_mul(1731)
        + wmax.saturating_mul(162);
    let (metal_price, arcane_price) = match item_stats {
        1 => (75 + price.rem_euclid(26), price.rem_euclid(2)),
        2 => (50 + price.rem_euclid(31), 5 + price.rem_euclid(6)),
        _ => (25 + price.rem_euclid(26), 50 + price.rem_euclid(51)),
    };
    let calc = |rng: i64| -> i64 {
        ((attribute_val * rng as f64) / 100.0).floor() as i64
    };
    let mut metal = calc(metal_price);
    let mut arcane = calc(arcane_price);
    if is_scout_or_mage_weapon {
        metal = metal.saturating_mul(2);
        arcane = arcane.saturating_mul(2);
    }
    (metal.saturating_mul(2), arcane.saturating_mul(2))
}

fn potion_raw_type(item: &ItemInstanceData) -> Option<i64> {
    if item.item_type != 12 {
        return None;
    }
    let id = item.model_id & 0xFF;
    (1..=16).contains(&id).then_some(id)
}

fn item_matches_ident(item: &ItemInstanceData, ident: &ItemIdent) -> bool {
    item.item_type == ident.item_type
        && item.model_id == ident.model_id
        && item.silver == ident.price
        && item.mushrooms == ident.mushroom_price
}

fn validate_item_placement(
    item: &ItemInstanceData,
    container: &str,
    slot: i64,
    class_db: i64,
) -> bool {
    if !(0..container_slot_limit(container)).contains(&slot) {
        return false;
    }
    match container {
        "bag" => true,
        "equipment" => {
            sf_data::item_slot_for_type(item.item_type) == Some(slot)
                && sf_data::item_can_be_equipped_by(
                    class_db, item.item_type, item.model_id,
                )
        }
        "warrior_companion" | "mage_companion" | "scout_companion" => {
            let comp_class = companion_class_for(container).unwrap_or_default();
            sf_data::item_slot_for_type(item.item_type) == Some(slot)
                && sf_data::item_can_be_equipped_by_companion(
                    comp_class, item.item_type, item.model_id,
                )
        }
        "shop_weapon" | "shop_magic" => true,
        _ => false,
    }
}

fn generate_shop_offers(
    container: &str,
    class_db: i64,
    level: i64,
) -> Vec<ItemInstanceData> {
    let templates = sf_data::item_templates_for_class_tier_rarity(
        class_db,
        level,
        sf_data::ItemRarity::Common,
    );
    let weapon_shop = container == "shop_weapon";
    let mut rng = Rng::new();
    let effective_level = level.max(4);

    let pools: Vec<&sf_data::ItemTemplate> = if weapon_shop {
        templates
            .iter()
            .copied()
            .filter(|t| {
                (1..=7).contains(&t.item_type)
                    && (!sf_data::item_is_shield(t.item_type)
                        || sf_data::class_can_wear_shield(class_db))
            })
            .collect()
    } else {
        Vec::new()
    };

    let mut offers: Vec<ItemInstanceData> = Vec::with_capacity(6);
    if weapon_shop {
        let mut order: Vec<&sf_data::ItemTemplate> = pools;
        if order.is_empty() {
            order = templates.to_vec();
        }
        for i in (1..order.len()).rev() {
            let j = rng.range_inclusive_usize(0, i);
            order.swap(i, j);
        }
        if let Some(pos) = order.iter().position(|t| t.item_type == 1) {
            order.swap(0, pos);
        }
        if let Some(pos) = order.iter().position(|t| t.item_type == 2) {
            let target = 1.min(order.len().saturating_sub(1));
            order.swap(target, pos);
        }
        for slot in 0..6usize {
            let template = order
                .get(slot % order.len().max(1))
                .copied()
                .or_else(|| sf_data::ITEM_TEMPLATES.first())
                .expect("item catalog is not empty");
            let seed = next_item_seed(&mut rng);
            offers.push(sf_domain::item_instance_from_template_at_level(
                template, class_db, effective_level, seed,
            ));
        }
    } else {
        let accessories: Vec<&sf_data::ItemTemplate> = templates
            .iter()
            .copied()
            .filter(|t| matches!(t.item_type, 8..=10))
            .collect();
        let potions: Vec<&sf_data::ItemTemplate> = templates
            .iter()
            .copied()
            .filter(|t| t.item_type == 12)
            .collect();
        for _ in 0..6 {
            let choose_potion = !potions.is_empty()
                && (accessories.is_empty() || rng.range_usize(0, 6) == 0);
            let pool = if choose_potion {
                &potions
            } else if !accessories.is_empty() {
                &accessories
            } else {
                &potions
            };
            let template = if pool.is_empty() {
                sf_data::ITEM_TEMPLATES
                    .first()
                    .expect("item catalog is not empty")
            } else {
                pool[rng.range_usize(0, pool.len())]
            };
            let seed = next_item_seed(&mut rng);
            offers.push(sf_domain::item_instance_from_template_at_level(
                template, class_db, effective_level, seed,
            ));
        }
    }

    for offer in &mut offers {
        let roll = rng.range_u32(0, sf_data::RARITY_ROLL_RANGE);
        let rarity = sf_data::item_rarity_for_roll(roll);
        if rarity == sf_data::ItemRarity::Common {
            continue;
        }
        let candidates: Vec<&sf_data::ItemTemplate> =
            sf_data::item_templates_for_class_tier_rarity(
                class_db, level, rarity,
            )
            .into_iter()
            .filter(|t| t.item_type == offer.item_type)
            .collect();
        if let Some(template) = candidates
            .get(rng.range_usize(0, candidates.len().max(1)))
            .copied()
        {
            let seed = next_item_seed(&mut rng);
            *offer = sf_domain::item_instance_from_template_at_level(
                template, class_db, effective_level, seed,
            );
        }
    }
    offers
}

fn next_item_seed(rng: &mut Rng) -> u64 {
    rng.next_u64()
}

struct InsertCharacter<'a> {
    world_id: i64,
    name: &'a str,
    mail: &'a str,
    pw_hash: &'a str,
    class: i64,
    race: i64,
    gender: i64,
    crypto_key: &'a str,
    portrait: &'a Portrait,
    attributes: [i64; 5],
    level: i64,
    is_bot: bool,
    created_at: i64,
}

struct QuestOffer {
    monster: i64,
    location: i64,
    length: i64,
    xp: i64,
    silver: i64,
    mushrooms: i64,
    item: Option<i64>,
}

fn roll_quest_offer(level: i64, class_db: i64) -> QuestOffer {
    let mut rng = Rng::new();
    let monster = sf_data::QUEST_MONSTERS
        [rng.range_usize(0, sf_data::QUEST_MONSTERS.len())];
    let location = sf_data::QUEST_LOCATIONS
        [rng.range_usize(0, sf_data::QUEST_LOCATIONS.len())];
    let base_len = sf_data::QUEST_LENGTHS
        [rng.range_usize(0, sf_data::QUEST_LENGTHS.len())];
    let rarity = sf_data::item_rarity_for_roll(
        rng.range_u32(0, sf_data::RARITY_ROLL_RANGE),
    );
    let mut templates =
        sf_data::item_templates_for_class_tier_rarity(class_db, level, rarity);
    if templates.is_empty() {
        templates = sf_data::item_templates_for_class_tier_rarity(
            class_db,
            level,
            sf_data::ItemRarity::Common,
        );
    }
    let item = templates
        .get(rng.range_usize(0, templates.len().max(1)))
        .map(|t| t.id);
    QuestOffer {
        monster,
        location,
        length: base_len + (level - 1).max(0) * 5,
        xp: 80 + level * 40 + rng.range_i64(0, 20),
        silver: 80 + level * 30 + rng.range_i64(0, 20),
        mushrooms: i64::from(rng.random_bool(0.2)),
        item,
    }
}

#[derive(Debug, Clone)]
pub struct HofEntry {
    pub rank: i64,
    pub name: String,
    pub guild: String,
    pub level: i64,
    pub honor: i64,
    pub class: i64,
}

#[derive(Debug, Clone)]
pub struct GroupHofEntry {
    pub rank: i64,
    pub name: String,
    pub leader: String,
    pub member_count: i64,
    pub honor: i64,
    pub attacking: bool,
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn refresh_tavern_daily_tx(
    tx: &Transaction<'_>,
    character_id: i64,
    now: i64,
) -> Result<(), StoreError> {
    let today: String = tx.query_row(
        "SELECT date(?1, 'unixepoch', 'localtime')",
        params![now],
        |row| row.get(0),
    )?;
    tx.execute(
        "UPDATE taverns
         SET tfa = ?1, beer_drunk = 0, day = ?2
         WHERE character_id = ?3 AND day <> ?2",
        params![sf_data::STARTING_TFA, today, character_id],
    )?;
    Ok(())
}

struct Rng {
    state: u64,
}

impl Rng {
    fn new() -> Self {
        use ring::rand::SecureRandom;
        let mut bytes = [0u8; 8];
        let _ = ring::rand::SystemRandom::new().fill(&mut bytes);
        Self {
            state: u64::from_le_bytes(bytes),
        }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    fn below(&mut self, bound: u64) -> u64 {
        if bound <= 1 {
            return 0;
        }
        ((u128::from(self.next_u64()) * u128::from(bound)) >> 64) as u64
    }

    fn range_usize(&mut self, start: usize, end: usize) -> usize {
        if end <= start {
            return start;
        }
        start + self.below((end - start) as u64) as usize
    }

    fn range_inclusive_usize(&mut self, start: usize, end: usize) -> usize {
        self.range_usize(start, end + 1)
    }

    fn range_i64(&mut self, start: i64, end: i64) -> i64 {
        if end <= start {
            return start;
        }
        start + self.below((end - start) as u64) as i64
    }

    fn range_u32(&mut self, start: u32, end: u32) -> u32 {
        if end <= start {
            return start;
        }
        start + self.below(u64::from(end - start)) as u32
    }

    fn random_bool(&mut self, probability: f64) -> bool {
        let unit = (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
        unit < probability
    }
}

fn random_string(len: usize) -> String {
    use ring::rand::SecureRandom;
    const ALPHABET: &[u8] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let rng = ring::rand::SystemRandom::new();
    let mut result = String::with_capacity(len);
    let mut buf = [0u8; 64];
    while result.len() < len {
        let _ = rng.fill(&mut buf);
        for byte in buf {
            if usize::from(byte) < 248 {
                result
                    .push(ALPHABET[usize::from(byte) % ALPHABET.len()] as char);
                if result.len() == len {
                    break;
                }
            }
        }
    }
    result
}

pub fn random_crypto_key() -> String {
    random_string(16)
}

pub fn random_session_token() -> String {
    random_string(32)
}

pub fn random_crypto_id() -> String {
    format!("0-{}", random_string(14))
}

pub fn random_expedition_duration() -> i64 {
    let choices = [5, 10, 15, 20];
    let idx = Rng::new().range_usize(0, choices.len());
    choices[idx] * 60
}

impl Store {
    async fn call<T, F>(&self, f: F) -> Result<T, StoreError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T, StoreError> + Send + 'static,
    {
        let conn = Arc::clone(&self.conn);
        tokio::task::spawn_blocking(move || {
            let mut conn = conn.lock().map_err(|_| StoreError::Closed)?;
            f(&mut conn)
        })
        .await
        .map_err(|error| StoreError::Other(error.to_string()))?
    }

    pub async fn connect(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = tokio::task::spawn_blocking(move || {
            let mut conn = Connection::open(path)?;
            conn.busy_timeout(Duration::from_secs(5))?;
            conn.pragma_update(None, "journal_mode", "WAL")?;
            conn.pragma_update(None, "foreign_keys", "ON")?;
            run_migrations(&mut conn)?;
            Ok::<_, StoreError>(conn)
        })
        .await
        .map_err(|error| StoreError::Other(error.to_string()))??;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub async fn ensure_world(
        &self,
        ident: &str,
        name: &str,
    ) -> Result<i64, StoreError> {
        let ident = ident.to_string();
        let name = name.to_string();
        self.call(move |conn| {
            if let Some(id) = conn
                .query_row(
                    "SELECT id FROM worlds WHERE ident = ?1",
                    params![ident],
                    |row| row.get::<_, i64>(0),
                )
                .optional()?
            {
                return Ok(id);
            }
            let id = conn.query_row(
                "INSERT INTO worlds (ident, name) VALUES (?1, ?2) RETURNING id",
                params![ident, name],
                |row| row.get::<_, i64>(0),
            )?;
            Ok(id)
        })
        .await
    }

    pub async fn name_exists(
        &self,
        world_id: i64,
        name: &str,
    ) -> Result<bool, StoreError> {
        let name = name.to_string();
        self.call(move |conn| {
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM characters WHERE world_id = ?1 AND lower(name) = lower(?2)",
                params![world_id, name],
                |row| row.get(0),
            )?;
            Ok(count > 0)
        })
        .await
    }

    fn insert_character_tx(
        tx: &Transaction<'_>,
        input: &InsertCharacter<'_>,
    ) -> Result<i64, StoreError> {
        let id = tx.query_row(
            "INSERT INTO characters
             (world_id, name, mail, pw_hash, class, race, gender, level,
              crypto_key, created_at, is_bot)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) RETURNING id",
            params![
                input.world_id,
                input.name,
                input.mail,
                input.pw_hash,
                input.class,
                input.race,
                input.gender,
                input.level,
                input.crypto_key,
                input.created_at,
                i64::from(input.is_bot),
            ],
            |row| row.get(0),
        )?;

        tx.execute(
            "INSERT INTO character_attributes
             (character_id, strength, dexterity, intelligence, stamina, luck)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id, input.attributes[0], input.attributes[1],
                input.attributes[2], input.attributes[3], input.attributes[4],
            ],
        )?;

        tx.execute(
            "INSERT INTO portraits
             (character_id, mouth, hair, brows, eyes, beards, nose, ears, extra, horns)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                id,
                input.portrait.mouth,
                input.portrait.hair,
                input.portrait.eyebrows,
                input.portrait.eyes,
                input.portrait.beard,
                input.portrait.nose,
                input.portrait.ears,
                input.portrait.extra,
                input.portrait.horns,
            ],
        )?;

        tx.execute(
            "INSERT INTO activities (character_id) VALUES (?1)",
            params![id],
        )?;

        let mut quest_ids = [0i64; 3];
        for (idx, slot) in (1..=3).enumerate() {
            let offer = roll_quest_offer(input.level, input.class);
            quest_ids[idx] = tx.query_row(
                "INSERT INTO quests
                 (character_id, slot, flavor1, flavor2, monster, location, length, xp, silver, mushrooms, item)
                 VALUES (?1, ?2, 1, 1, ?3, ?4, ?5, ?6, ?7, ?8, ?9) RETURNING id",
                params![
                    id,
                    slot,
                    offer.monster,
                    offer.location,
                    offer.length,
                    offer.xp,
                    offer.silver,
                    offer.mushrooms,
                    offer.item,
                ],
                |row| row.get(0),
            )?;
        }

        tx.execute(
            "INSERT INTO taverns
             (character_id, quest1, quest2, quest3, tfa, beer_drunk, quicksand, dice_games_remaining)
             VALUES (?1, ?2, ?3, ?4, 6000, 0, 60, 10)",
            params![id, quest_ids[0], quest_ids[1], quest_ids[2]],
        )?;

        for _ in 0..2 {
            tx.execute(
                "INSERT INTO expeditions
                 (character_id, target, alu_sec, location_1, location_2)
                 VALUES (?1, 93, ?2, 1, 2)",
                params![id, random_expedition_duration()],
            )?;
        }

        tx.execute(
            "INSERT INTO settings (character_id) VALUES (?1)",
            params![id],
        )?;

        tx.execute(
            "INSERT INTO arenas (character_id) VALUES (?1)",
            params![id],
        )?;

        Self::ensure_shops_tx(tx, id, input.class, input.level)?;

        Ok(id)
    }

    fn ensure_shops_tx(
        tx: &Transaction<'_>,
        character_id: i64,
        class_db: i64,
        level: i64,
    ) -> Result<(), StoreError> {
        for container in ["shop_weapon", "shop_magic"] {
            let count: i64 = tx.query_row(
                "SELECT COUNT(*) FROM character_items
                 WHERE character_id = ?1 AND container = ?2",
                params![character_id, container],
                |row| row.get(0),
            )?;
            if count == 6 {
                continue;
            }
            tx.execute(
                "DELETE FROM character_items
                 WHERE character_id = ?1 AND container = ?2",
                params![character_id, container],
            )?;
            let offers = generate_shop_offers(container, class_db, level);
            for (slot, item) in offers.iter().enumerate() {
                insert_item_tx(tx, character_id, container, slot as i64, item)?;
            }
        }
        Ok(())
    }

    pub async fn ensure_shops(
        &self,
        character_id: i64,
    ) -> Result<(), StoreError> {
        self.call(move |conn| {
            let tx = conn.transaction()?;
            let (class_db, level): (i64, i64) = tx
                .query_row(
                    "SELECT class, level FROM characters WHERE id = ?1",
                    params![character_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?
                .ok_or(StoreError::Game(GameError::BadRequest))?;
            Self::ensure_shops_tx(&tx, character_id, class_db, level)?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    pub async fn apply_item_move(
        &self,
        character_id: i64,
        mv: &ItemMove,
    ) -> Result<(), StoreError> {
        let from_container = place_to_container(mv.from_place)
            .ok_or(StoreError::Game(GameError::BadRequest))?;
        let from_slot = mv
            .from_pos
            .checked_sub(1)
            .ok_or(StoreError::Game(GameError::BadRequest))?;
        if !(0..container_slot_limit(from_container)).contains(&from_slot) {
            return Err(StoreError::Game(GameError::BadRequest));
        }
        let mv = *mv;
        let from_container = from_container.to_string();
        self.call(move |conn| {
            let tx = conn.transaction()?;
            let char_row: Option<(i64, i64, i64, i64, i64, i64)> = tx
                .query_row(
                    "SELECT class, level, silver, mushrooms, metal, arcane
                     FROM characters WHERE id = ?1",
                    params![character_id],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                            row.get(5)?,
                        ))
                    },
                )
                .optional()?;
            let (class_db, level, silver, mushrooms, metal, arcane) =
                char_row.ok_or(StoreError::Game(GameError::BadRequest))?;

            Self::ensure_shops_tx(&tx, character_id, class_db, level)?;

            let mut source =
                load_item_tx(&tx, character_id, &from_container, from_slot)?
                    .ok_or(StoreError::Game(GameError::BadRequest))?;
            if !item_matches_ident(&source, &mv.ident) {
                return Err(StoreError::Game(GameError::BadRequest));
            }

            // Blacksmith pseudo-destination: `<action>` / `-1`.
            if matches!(mv.to_place, 201 | 202 | 203 | 212 | 213)
                && mv.to_pos == -1
            {
                if !is_player_owned_container(&from_container)
                    || sf_data::item_slot_for_type(source.item_type).is_none()
                {
                    return Err(StoreError::Game(GameError::BadRequest));
                }
                match mv.to_place {
                    201 => {
                        delete_item_tx(
                            &tx, character_id, &from_container, from_slot,
                        )?;
                        let (metal_gain, arcane_gain) = dismantle_reward(&source);
                        tx.execute(
                            "UPDATE characters
                             SET metal = metal + ?1, arcane = arcane + ?2
                             WHERE id = ?3",
                            params![metal_gain, arcane_gain, character_id],
                        )?;
                    }
                    202 | 203 | 212 | 213 => {
                        let socket = matches!(mv.to_place, 202 | 212);
                        if socket {
                            if source.gem_type != 0 {
                                return Err(StoreError::Game(
                                    GameError::BadRequest,
                                ));
                            }
                        } else if source.gem_type < 10 {
                            return Err(StoreError::Game(GameError::BadRequest));
                        }
                        let (metal_cost, arcane_cost, mushroom_cost) =
                            match mv.to_place {
                                202 => (2, 0, 0),
                                212 => (0, 0, 1),
                                203 => (1, 0, 0),
                                213 => (0, 0, 1),
                                _ => unreachable!(),
                            };
                        if metal < metal_cost
                            || arcane < arcane_cost
                            || mushrooms < mushroom_cost
                        {
                            return Err(StoreError::Game(
                                GameError::NotEnoughMoney,
                            ));
                        }
                        tx.execute(
                            "UPDATE characters
                             SET metal = ?1, arcane = ?2, mushrooms = ?3
                             WHERE id = ?4",
                            params![
                                metal - metal_cost,
                                arcane - arcane_cost,
                                mushrooms - mushroom_cost,
                                character_id,
                            ],
                        )?;
                        source.gem_type = 1;
                        source.gem_power = 0;
                        delete_item_tx(
                            &tx, character_id, &from_container, from_slot,
                        )?;
                        insert_item_tx(
                            &tx, character_id, &from_container, from_slot,
                            &source,
                        )?;
                    }
                    _ => unreachable!(),
                }
                tx.commit()?;
                return Ok(());
            }

            // Potion-use pseudo-destination: `1/0`.
            if mv.to_place == 1 && mv.to_pos == 0 {
                if !is_player_owned_container(&from_container) {
                    return Err(StoreError::Game(GameError::BadRequest));
                }
                let raw_type = potion_raw_type(&source)
                    .ok_or(StoreError::Game(GameError::BadRequest))?;
                let slots: Vec<i64> = {
                    let mut stmt = tx.prepare(
                        "SELECT slot FROM active_potions WHERE character_id = ?1",
                    )?;
                    let rows = stmt.query_map(params![character_id], |row| {
                        row.get(0)
                    })?;
                    rows.collect::<Result<Vec<_>, _>>()?
                };
                let free_slot = (0..3).find(|slot| !slots.contains(slot));
                let Some(free_slot) = free_slot else {
                    return Err(StoreError::Game(GameError::BadRequest));
                };
                delete_item_tx(&tx, character_id, &from_container, from_slot)?;
                tx.execute(
                    "INSERT INTO active_potions
                     (character_id, slot, raw_type, expires)
                     VALUES (?1, ?2, ?3, 0)",
                    params![character_id, free_slot, raw_type],
                )?;
                tx.commit()?;
                return Ok(());
            }

            let to_container = place_to_container(mv.to_place)
                .ok_or(StoreError::Game(GameError::BadRequest))?;
            let to_slot = mv
                .to_pos
                .checked_sub(1)
                .ok_or(StoreError::Game(GameError::BadRequest))?;
            if !(0..container_slot_limit(to_container)).contains(&to_slot) {
                return Err(StoreError::Game(GameError::BadRequest));
            }
            let source_is_shop = is_shop_container(&from_container);
            let dest_is_shop = is_shop_container(to_container);
            if source_is_shop && dest_is_shop {
                return Err(StoreError::Game(GameError::BadRequest));
            }

            if from_container == "reward" {
                if !is_player_owned_container(to_container) {
                    return Err(StoreError::Game(GameError::BadRequest));
                }
                let dest = load_item_tx(
                    &tx, character_id, to_container, to_slot,
                )?;
                if dest.is_some()
                    || !validate_item_placement(
                        &source, to_container, to_slot, class_db,
                    )
                {
                    return Err(StoreError::Game(GameError::BadRequest));
                }
                delete_item_tx(&tx, character_id, &from_container, from_slot)?;
                insert_item_tx(
                    &tx, character_id, to_container, to_slot, &source,
                )?;
                tx.commit()?;
                return Ok(());
            }
            if to_container == "reward" {
                return Err(StoreError::Game(GameError::BadRequest));
            }

            if source_is_shop {
                if !is_player_owned_container(to_container) {
                    return Err(StoreError::Game(GameError::BadRequest));
                }
                let dest = load_item_tx(
                    &tx, character_id, to_container, to_slot,
                )?;
                if !validate_item_placement(
                    &source, to_container, to_slot, class_db,
                ) {
                    return Err(StoreError::Game(GameError::BadRequest));
                }
                if source.silver > silver || source.mushrooms > mushrooms {
                    return Err(StoreError::Game(GameError::NotEnoughMoney));
                }
                let free_bag_slot = if dest.is_some() {
                    let used: Vec<i64> = {
                        let mut stmt = tx.prepare(
                            "SELECT slot FROM character_items
                             WHERE character_id = ?1 AND container = 'bag'",
                        )?;
                        let rows = stmt.query_map(params![character_id], |row| {
                            row.get(0)
                        })?;
                        rows.collect::<Result<Vec<_>, _>>()?
                    };
                    Some(
                        (0..sf_data::BAG_SLOTS)
                            .find(|slot| !used.contains(slot))
                            .ok_or(StoreError::Game(GameError::InventoryFull))?,
                    )
                } else {
                    None
                };
                tx.execute(
                    "UPDATE characters SET silver = ?1, mushrooms = ?2 WHERE id = ?3",
                    params![
                        silver - source.silver,
                        mushrooms - source.mushrooms,
                        character_id,
                    ],
                )?;
                delete_item_tx(&tx, character_id, &from_container, from_slot)?;
                if let Some(dest_item) = dest {
                    delete_item_tx(&tx, character_id, to_container, to_slot)?;
                    let bag_slot = free_bag_slot
                        .ok_or(StoreError::Game(GameError::Internal))?;
                    insert_item_tx(
                        &tx, character_id, "bag", bag_slot, &dest_item,
                    )?;
                }
                insert_item_tx(
                    &tx, character_id, to_container, to_slot, &source,
                )?;
                let offers =
                    generate_shop_offers(&from_container, class_db, level);
                let replacement = offers
                    .get(from_slot as usize)
                    .ok_or(StoreError::Game(GameError::BadRequest))?;
                insert_item_tx(
                    &tx,
                    character_id,
                    &from_container,
                    from_slot,
                    replacement,
                )?;
            } else if dest_is_shop {
                if !is_player_owned_container(&from_container) {
                    return Err(StoreError::Game(GameError::BadRequest));
                }
                delete_item_tx(&tx, character_id, &from_container, from_slot)?;
                let sale = source.silver.max(0);
                tx.execute(
                    "UPDATE characters SET silver = silver + ?1 WHERE id = ?2",
                    params![sale, character_id],
                )?;
            } else {
                if !is_player_owned_container(&from_container)
                    || !is_player_owned_container(to_container)
                {
                    return Err(StoreError::Game(GameError::BadRequest));
                }
                if from_container == to_container && from_slot == to_slot {
                    tx.commit()?;
                    return Ok(());
                }
                let dest = load_item_tx(
                    &tx, character_id, to_container, to_slot,
                )?;
                if !validate_item_placement(
                    &source, to_container, to_slot, class_db,
                ) {
                    return Err(StoreError::Game(GameError::BadRequest));
                }
                if let Some(dest_item) = &dest
                    && !validate_item_placement(
                        dest_item, &from_container, from_slot, class_db,
                    )
                {
                    return Err(StoreError::Game(GameError::BadRequest));
                }
                delete_item_tx(&tx, character_id, &from_container, from_slot)?;
                if dest.is_some() {
                    delete_item_tx(&tx, character_id, to_container, to_slot)?;
                }
                insert_item_tx(
                    &tx, character_id, to_container, to_slot, &source,
                )?;
                if let Some(dest_item) = dest {
                    insert_item_tx(
                        &tx,
                        character_id,
                        &from_container,
                        from_slot,
                        &dest_item,
                    )?;
                }
            }
            tx.commit()?;
            Ok(())
        })
        .await
    }

    /// Inserts a transient reward item into the legendary-dungeon reward
    /// container (`place 401`) for a later `PlayerItemMove:401/...`.
    /// Inserts a transient reward item into the legendary-dungeon reward
    /// container (`place 401`) for a later `PlayerItemMove:401/...`.
    pub async fn add_reward_item(
        &self,
        character_id: i64,
        item: &ItemInstanceData,
    ) -> Result<i64, StoreError> {
        let item = item.clone();
        self.call(move |conn| {
            let tx = conn.transaction()?;
            let used: Vec<i64> = {
                let mut stmt = tx.prepare(
                    "SELECT slot FROM character_items
                     WHERE character_id = ?1 AND container = 'reward'",
                )?;
                let rows =
                    stmt.query_map(params![character_id], |row| row.get(0))?;
                rows.collect::<Result<Vec<_>, _>>()?
            };
            let slot = (0..container_slot_limit("reward"))
                .find(|slot| !used.contains(slot))
                .ok_or(StoreError::Game(GameError::BadRequest))?;
            insert_item_tx(&tx, character_id, "reward", slot, &item)?;
            tx.commit()?;
            Ok(slot)
        })
        .await
    }

    pub async fn refresh_shop(
        &self,
        character_id: i64,
        shop_arg: i64,
    ) -> Result<(), StoreError> {
        let container = match shop_arg {
            1 => "shop_weapon",
            2 => "shop_magic",
            _ => return Err(StoreError::Game(GameError::BadRequest)),
        };
        self.call(move |conn| {
            let tx = conn.transaction()?;
            let row: Option<(i64, i64, i64)> = tx
                .query_row(
                    "SELECT class, level, mushrooms FROM characters WHERE id = ?1",
                    params![character_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .optional()?;
            let (class_db, level, mushrooms) =
                row.ok_or(StoreError::Game(GameError::BadRequest))?;
            if mushrooms < 1 {
                return Err(StoreError::Game(GameError::NotEnoughMoney));
            }
            Self::ensure_shops_tx(&tx, character_id, class_db, level)?;
            tx.execute(
                "UPDATE characters SET mushrooms = mushrooms - 1 WHERE id = ?1",
                params![character_id],
            )?;
            tx.execute(
                "DELETE FROM character_items
                 WHERE character_id = ?1 AND container = ?2",
                params![character_id, container],
            )?;
            let offers = generate_shop_offers(container, class_db, level);
            for (slot, item) in offers.iter().enumerate() {
                insert_item_tx(&tx, character_id, container, slot as i64, item)?;
            }
            tx.commit()?;
            Ok(())
        })
        .await
    }

    pub async fn create_character(
        &self,
        input: NewCharacter,
    ) -> Result<(), StoreError> {
        let world_id = input.world_id;
        let (id, created_at) = self
            .call(move |conn| {
                let tx = conn.transaction()?;
                let exists: i64 = tx.query_row(
                    "SELECT COUNT(*) FROM characters WHERE world_id = ?1 AND lower(name) = lower(?2)",
                    params![input.world_id, &input.name],
                    |row| row.get(0),
                )?;
                if exists > 0 {
                    return Err(StoreError::Game(GameError::CharacterExists));
                }
                let created_at = now_unix();
                let id = Self::insert_character_tx(
                    &tx,
                    &InsertCharacter {
                        world_id: input.world_id,
                        name: &input.name,
                        mail: &input.mail,
                        pw_hash: &input.pw_hash,
                        class: input.class,
                        race: input.race,
                        gender: input.gender,
                        crypto_key: &input.crypto_key,
                        portrait: &input.portrait,
                        attributes: [3, 6, 8, 2, 4],
                        level: 1,
                        is_bot: false,
                        created_at,
                    },
                )?;
                tx.commit()?;
                Ok((id, created_at))
            })
            .await?;
        // Populate the arena roster immediately so a fresh world has
        // opponents available on the first Poll.
        let _ = self.refresh_arena(id, world_id, created_at).await?;
        Ok(())
    }

    /// Ensures the character has an arena row and three opponents. Real
    /// characters in the same world are preferred; hidden bot characters are
    /// created only when the world is too small.
    pub async fn refresh_arena(
        &self,
        character_id: i64,
        world_id: i64,
        now: i64,
    ) -> Result<ArenaData, StoreError> {
        let _ = now;
        self.call(move |conn| {
            let tx = conn.transaction()?;
            let today: String =
                tx.query_row("SELECT date('now','localtime')", [], |row| {
                    row.get(0)
                })?;
            tx.execute(
                "INSERT OR IGNORE INTO arenas (character_id) VALUES (?1)",
                params![character_id],
            )?;
            let row: (i64, i64, i64, i64, i64, String, i64) = tx.query_row(
                "SELECT next_free_fight, fights_for_xp, enemy1, enemy2, enemy3,
                        enemy_day, enemy_pending
                 FROM arenas WHERE character_id = ?1",
                params![character_id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                        row.get(6)?,
                    ))
                },
            )?;
            let next_free_fight = row.0;
            let fights_for_xp = row.1;
            let current = [row.2, row.3, row.4];
            let enemy_day = row.5;
            let enemy_pending = row.6;

            let stale = enemy_pending != 0 || enemy_day != today;
            if !stale {
                let nonzero = current.iter().filter(|id| **id != 0).count();
                let valid: i64 = tx.query_row(
                    "SELECT COUNT(*) FROM characters
                     WHERE world_id = ?1 AND is_bot = 0
                       AND id IN (?2, ?3, ?4)",
                    params![world_id, current[0], current[1], current[2]],
                    |row| row.get(0),
                )?;
                let has_opponent: i64 = if nonzero == 0 {
                    tx.query_row(
                        "SELECT COUNT(*) FROM characters
                         WHERE world_id = ?1 AND id != ?2 AND is_bot = 0",
                        params![world_id, character_id],
                        |row| row.get(0),
                    )?
                } else {
                    i64::from(valid as usize == nonzero)
                };
                let must_refresh = if nonzero == 0 {
                    has_opponent > 0
                } else {
                    valid as usize != nonzero
                };
                if !must_refresh {
                    tx.commit()?;
                    return Ok(ArenaData {
                        next_free_fight,
                        fights_for_xp,
                        enemy_ids: current,
                    });
                }
            }

            let level: i64 = tx.query_row(
                "SELECT level FROM characters WHERE id = ?1",
                params![character_id],
                |row| row.get(0),
            )?;
            let mut opponents: Vec<i64> = {
                let mut stmt = tx.prepare(
                    "SELECT id FROM characters
                     WHERE world_id = ?1 AND id != ?2 AND is_bot = 0
                     ORDER BY abs(level - ?3) ASC, honor DESC, id ASC",
                )?;
                let rows = stmt.query_map(
                    params![world_id, character_id, level],
                    |row| row.get(0),
                )?;
                rows.collect::<Result<Vec<_>, _>>()?
            };

            let enemies = {
                let mut rng = Rng::new();
                let take = opponents.len().min(3);
                for i in 0..take {
                    let j = rng.range_usize(i, opponents.len());
                    opponents.swap(i, j);
                }
                let mut out = [0i64; 3];
                for (idx, id) in opponents.into_iter().take(3).enumerate() {
                    out[idx] = id;
                }
                out
            };
            tx.execute(
                "UPDATE arenas
                 SET enemy1 = ?1, enemy2 = ?2, enemy3 = ?3,
                     enemy_day = ?4, enemy_pending = 0
                 WHERE character_id = ?5",
                params![
                    enemies[0], enemies[1], enemies[2], today, character_id
                ],
            )?;
            tx.commit()?;
            Ok(ArenaData {
                next_free_fight,
                fights_for_xp,
                enemy_ids: enemies,
            })
        })
        .await
    }

    pub async fn character_id_by_ident(
        &self,
        world_id: i64,
        ident: &str,
    ) -> Result<Option<i64>, StoreError> {
        let ident = ident.to_string();
        self.call(move |conn| {
            let found = if let Ok(id) = ident.parse::<i64>() {
                conn.query_row(
                    "SELECT id FROM characters WHERE world_id = ?1 AND id = ?2",
                    params![world_id, id],
                    |row| row.get(0),
                )
                .optional()?
            } else {
                conn.query_row(
                    "SELECT id FROM characters WHERE world_id = ?1 AND lower(name) = lower(?2)",
                    params![world_id, ident],
                    |row| row.get(0),
                )
                .optional()?
            };
            Ok(found)
        })
        .await
    }

    pub async fn apply_arena_fight(
        &self,
        update: &ArenaFightUpdate,
    ) -> Result<ArenaFightApplied, StoreError> {
        let update = update.clone();
        self.call(move |conn| {
            let tx = conn.transaction()?;
            let row: Option<(i64, i64, i64, i64, i64, i64, i64)> = tx
                .query_row(
                    "SELECT c.silver, c.mushrooms, c.honor, c.level, c.experience,
                            COALESCE(a.next_free_fight, 0),
                            COALESCE(a.fights_for_xp, 0)
                     FROM characters c
                     LEFT JOIN arenas a ON a.character_id = c.id
                     WHERE c.id = ?1 AND c.world_id = ?2",
                    params![update.player_id, update.world_id],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                            row.get(5)?,
                            row.get(6)?,
                        ))
                    },
                )
                .optional()?;
            let (silver, mushrooms, honor, level, experience, next_free_fight, fights_for_xp) =
                row.ok_or(StoreError::NotFound)?;

            let waiting = update.now < next_free_fight;
            if waiting && !update.use_mushroom {
                return Err(StoreError::Game(GameError::StillBusy));
            }
            let mushrooms_spent = if waiting && update.use_mushroom {
                if mushrooms < 1 {
                    return Err(StoreError::Game(GameError::NotEnoughMoney));
                }
                1
            } else {
                0
            };

            let rank_pre = Self::world_rank_with_honor(
                &tx,
                update.world_id,
                update.player_id,
                honor,
            )?;

            let new_honor = (honor + update.honor_change).max(0);
            let actual_honor = new_honor - honor;
            let new_silver = (silver + update.silver_change).max(0);
            let actual_silver = new_silver - silver;
            let xp = update.xp_change.max(0);
            let (new_level, new_experience) =
                sf_domain::apply_experience(level, experience, xp);
            let actual_xp = if new_level == level {
                new_experience - experience
            } else {
                xp
            };

            tx.execute(
                "UPDATE characters
                 SET silver = ?1, mushrooms = ?2, honor = ?3, level = ?4, experience = ?5
                 WHERE id = ?6",
                params![
                    new_silver,
                    mushrooms - mushrooms_spent,
                    new_honor,
                    new_level,
                    new_experience,
                    update.player_id
                ],
            )?;

            tx.execute(
                "UPDATE characters
                 SET honor = max(0, honor + ?1)
                 WHERE id = ?2 AND world_id = ?3",
                params![
                    update.opponent_honor_change,
                    update.opponent_id,
                    update.world_id
                ],
            )?;

            let fights_for_xp = if update.increment_fights_for_xp {
                (fights_for_xp + 1).min(10)
            } else {
                fights_for_xp
            };
            tx.execute(
                "UPDATE arenas
                 SET next_free_fight = ?1, fights_for_xp = ?2, enemy_pending = 1
                 WHERE character_id = ?3",
                params![update.next_free_fight, fights_for_xp, update.player_id],
            )?;

            let rank_post = Self::world_rank_with_honor(
                &tx,
                update.world_id,
                update.player_id,
                new_honor,
            )?;
            tx.commit()?;

            Ok(ArenaFightApplied {
                rank_pre,
                rank_post,
                silver_change: actual_silver,
                xp_change: actual_xp,
                honor_change: actual_honor,
                level: new_level,
                experience: new_experience,
                mushrooms_spent,
            })
        })
        .await
    }

    fn world_rank_with_honor(
        tx: &Transaction<'_>,
        world_id: i64,
        player_id: i64,
        honor: i64,
    ) -> Result<i64, StoreError> {
        let rank: i64 = tx.query_row(
            "SELECT COUNT(*) FROM characters x
             WHERE x.world_id = ?1 AND x.is_bot = 0
               AND (x.honor > ?2 OR (x.honor = ?2 AND x.id <= ?3))",
            params![world_id, honor, player_id],
            |row| row.get(0),
        )?;
        Ok(rank)
    }

    pub async fn find_login(
        &self,
        world_id: i64,
        name: &str,
    ) -> Result<Option<LoginRecord>, StoreError> {
        let name = name.to_string();
        self.call(move |conn| {
            let row: Option<(i64, i64, String, String, String)> = conn
                .query_row(
                    "SELECT id, world_id, name, pw_hash, crypto_key
                     FROM characters
                     WHERE world_id = ?1 AND is_bot = 0 AND lower(name) = lower(?2)",
                    params![world_id, name],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                        ))
                    },
                )
                .optional()?;
            Ok(row.map(|(id, world_id, name, pw_hash, crypto_key)| {
                LoginRecord {
                    id,
                    world_id,
                    name,
                    pw_hash,
                    crypto_key,
                }
            }))
        })
        .await
    }

    pub async fn create_session(
        &self,
        record: &LoginRecord,
    ) -> Result<Session, StoreError> {
        let world_id = record.world_id;
        let player_id = record.id;
        let crypto_key = record.crypto_key.clone();
        self.call(move |conn| {
            let now = now_unix();
            let expires_at = now + 60 * 60 * 24 * 30;
            for _ in 0..8 {
                let session_id = random_session_token();
                let crypto_id = random_crypto_id();
                let result = conn.execute(
                    "INSERT INTO sessions
                     (world_id, character_id, session_id, crypto_id, login_count, created_at, expires_at)
                     VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6)",
                    params![
                        world_id,
                        player_id,
                        session_id,
                        crypto_id,
                        now,
                        expires_at
                    ],
                );
                if result.is_ok() {
                    return Ok(Session {
                        player_id,
                        world_id,
                        session_id,
                        crypto_id,
                        crypto_key,
                        login_count: 1,
                    });
                }
            }
            Err(StoreError::Other(
                "failed to allocate unique session".to_string(),
            ))
        })
        .await
    }

    pub async fn session_by_crypto_id(
        &self,
        world_id: i64,
        crypto_id: &str,
    ) -> Result<Option<Session>, StoreError> {
        let crypto_id = crypto_id.to_string();
        self.call(move |conn| {
            let row: Option<(
                i64,
                i64,
                String,
                String,
                i64,
                i64,
                String,
            )> = conn
                .query_row(
                    "SELECT s.character_id, s.world_id, s.session_id, s.crypto_id,
                            s.login_count, s.expires_at, c.crypto_key
                     FROM sessions s
                     JOIN characters c ON c.id = s.character_id
                     WHERE s.world_id = ?1 AND s.crypto_id = ?2",
                    params![world_id, crypto_id],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                            row.get(5)?,
                            row.get(6)?,
                        ))
                    },
                )
                .optional()?;
            let Some((
                player_id,
                world_id,
                session_id,
                crypto_id,
                login_count,
                expires_at,
                crypto_key,
            )) = row
            else {
                return Ok(None);
            };
            if expires_at < now_unix() {
                return Ok(None);
            }
            Ok(Some(Session {
                player_id,
                world_id,
                session_id,
                crypto_id,
                crypto_key,
                login_count,
            }))
        })
        .await
    }

    pub async fn delete_character(&self, id: i64) -> Result<(), StoreError> {
        self.call(move |conn| {
            conn.execute("DELETE FROM characters WHERE id = ?1", params![id])?;
            Ok(())
        })
        .await
    }

    pub async fn load_poll_snapshot(
        &self,
        character_id: i64,
    ) -> Result<PollSnapshot, StoreError> {
        self.call(move |conn| {
            let snapshot = conn
                .query_row(
                    "SELECT c.id, c.name, c.mail, c.class, c.race, c.gender, c.level,
                            c.experience, c.honor, c.silver, c.mushrooms, c.description,
                            c.mount, c.mount_end, c.tutorial_status, c.created_at,
                            c.metal, c.arcane,
                            COALESCE((SELECT raw_type FROM active_potions ap WHERE ap.character_id = c.id AND ap.slot = 0), 0) AS potion1,
                            COALESCE((SELECT raw_type FROM active_potions ap WHERE ap.character_id = c.id AND ap.slot = 1), 0) AS potion2,
                            COALESCE((SELECT raw_type FROM active_potions ap WHERE ap.character_id = c.id AND ap.slot = 2), 0) AS potion3,
                            p.mouth, p.hair, p.brows, p.eyes, p.beards, p.nose, p.ears, p.extra, p.horns, p.influencer,
                            at.strength, at.dexterity, at.intelligence, at.stamina, at.luck,
                            at.bought_strength, at.bought_dexterity, at.bought_intelligence,
                            at.bought_stamina, at.bought_luck,
                            act.typ AS act_typ, act.sub_type AS act_sub_type, act.started AS act_started,
                            act.busy_until AS act_busy_until,
                            t.tfa, t.beer_drunk, t.quicksand, t.dice_games_remaining, t.dice_next_free,
                            q1.flavor1 AS q1_f1, q1.flavor2 AS q1_f2, q1.monster AS q1_monster,
                            q1.location AS q1_location, q1.length AS q1_length, q1.xp AS q1_xp,
                            q1.silver AS q1_silver, q1.mushrooms AS q1_mushrooms, q1.item AS q1_item,
                            q2.flavor1 AS q2_f1, q2.flavor2 AS q2_f2, q2.monster AS q2_monster,
                            q2.location AS q2_location, q2.length AS q2_length, q2.xp AS q2_xp,
                            q2.silver AS q2_silver, q2.mushrooms AS q2_mushrooms, q2.item AS q2_item,
                            q3.flavor1 AS q3_f1, q3.flavor2 AS q3_f2, q3.monster AS q3_monster,
                            q3.location AS q3_location, q3.length AS q3_length, q3.xp AS q3_xp,
                            q3.silver AS q3_silver, q3.mushrooms AS q3_mushrooms, q3.item AS q3_item,
                            st.lang, st.quest_pref,
                            COALESCE((SELECT json_group_array(json_object(
                                'target', e.target, 'alu_sec', e.alu_sec,
                                'location_1', e.location_1, 'location_2', e.location_2))
                                FROM expeditions e WHERE e.character_id = c.id), '[]') AS expeditions_json,
                            ae.target AS ae_target, ae.target_current AS ae_target_current,
                            ae.target_amount AS ae_target_amount, ae.item1 AS ae_item1,
                            ae.item2 AS ae_item2, ae.item3 AS ae_item3, ae.item4 AS ae_item4,
                            ae.current_floor AS ae_current_floor, ae.heroism AS ae_heroism,
                            ae.floor_stage AS ae_floor_stage, ae.encounter1 AS ae_encounter1,
                            ae.encounter2 AS ae_encounter2, ae.encounter3 AS ae_encounter3,
                            ae.encounter4 AS ae_encounter4, ae.boss_id AS ae_boss_id,
                            ae.reward1_type AS ae_r1t, ae.reward1_amount AS ae_r1a,
                            ae.reward2_type AS ae_r2t, ae.reward2_amount AS ae_r2a,
                            ae.reward3_type AS ae_r3t, ae.reward3_amount AS ae_r3a,
                            (SELECT COUNT(*) FROM characters x
                             WHERE x.world_id = c.world_id AND x.is_bot = 0
                               AND (x.honor > c.honor OR (x.honor = c.honor AND x.id <= c.id))) AS rank,
                            (SELECT COUNT(*) FROM characters x WHERE x.world_id = c.world_id AND x.is_bot = 0) AS max_rank,
                            COALESCE(ar.next_free_fight, 0) AS arena_next_free,
                            COALESCE(ar.fights_for_xp, 0) AS arena_fights_for_xp,
                            COALESCE(ar.enemy1, 0) AS arena_enemy1,
                            COALESCE(ar.enemy2, 0) AS arena_enemy2,
                            COALESCE(ar.enemy3, 0) AS arena_enemy3,
                            COALESCE((SELECT json_group_array(json_object(
                                'id', ci.id, 'container', ci.container, 'slot', ci.slot,
                                'item_type', ci.item_type, 'gem_type', ci.gem_type,
                                'enchantment', ci.enchantment, 'model_id', ci.model_id,
                                'effect_value', ci.effect_value, 'value1', ci.value1, 'value2', ci.value2,
                                'atr_typ1', ci.atr_typ1, 'atr_val1', ci.atr_val1,
                                'atr_typ2', ci.atr_typ2, 'atr_val2', ci.atr_val2,
                                'atr_typ3', ci.atr_typ3, 'atr_val3', ci.atr_val3,
                                'silver', ci.silver, 'mushrooms', ci.mushrooms,
                                'upgrade_count', ci.upgrade_count, 'gem_power', ci.gem_power,
                                'quality', ci.quality, 'is_washed', ci.is_washed))
                                FROM character_items ci WHERE ci.character_id = c.id), '[]') AS items_json
                     FROM characters c
                     JOIN portraits p ON p.character_id = c.id
                     JOIN character_attributes at ON at.character_id = c.id
                     JOIN activities act ON act.character_id = c.id
                     JOIN taverns t ON t.character_id = c.id
                     JOIN quests q1 ON q1.id = t.quest1
                     JOIN quests q2 ON q2.id = t.quest2
                     JOIN quests q3 ON q3.id = t.quest3
                     JOIN settings st ON st.character_id = c.id
                     LEFT JOIN active_expeditions ae ON ae.character_id = c.id
                     LEFT JOIN arenas ar ON ar.character_id = c.id
                     WHERE c.id = ?1",
                    params![character_id],
                    |row| {
                        let get =
                            |name: &str| -> rusqlite::Result<i64> { row.get(name) };
                        let quest = |prefix: &str| -> rusqlite::Result<QuestData> {
                            Ok(QuestData {
                                flavor1: row.get(
                                    format!("{prefix}_f1").as_str(),
                                )?,
                                flavor2: row.get(
                                    format!("{prefix}_f2").as_str(),
                                )?,
                                monster: row.get(
                                    format!("{prefix}_monster").as_str(),
                                )?,
                                location: row.get(
                                    format!("{prefix}_location").as_str(),
                                )?,
                                length: row.get(
                                    format!("{prefix}_length").as_str(),
                                )?,
                                xp: row.get(format!("{prefix}_xp").as_str())?,
                                silver: row.get(
                                    format!("{prefix}_silver").as_str(),
                                )?,
                                mushrooms: row.get(
                                    format!("{prefix}_mushrooms").as_str(),
                                )?,
                                item: row.get::<_, Option<i64>>(
                                    format!("{prefix}_item").as_str(),
                                )?,
                            })
                        };

                        let exp_json: String = row.get("expeditions_json")?;
                        let mut expeditions = Vec::new();
                        if let Ok(values) = json::parse(&exp_json) {
                            for item in values.members() {
                                expeditions.push(ExpeditionData {
                                    target: item["target"]
                                        .as_i64()
                                        .unwrap_or(0),
                                    alu_sec: item["alu_sec"]
                                        .as_i64()
                                        .unwrap_or(0),
                                    location_1: item["location_1"]
                                        .as_i64()
                                        .unwrap_or(0),
                                    location_2: item["location_2"]
                                        .as_i64()
                                        .unwrap_or(0),
                                });
                            }
                        }

                        let active_target: Option<i64> =
                            row.get("ae_target")?;
                        let active_expedition =
                            active_target.map(|target| {
                                Ok::<_, rusqlite::Error>(ActiveExpeditionData {
                                    current_floor: row
                                        .get::<_, Option<i64>>("ae_current_floor")?
                                        .unwrap_or(1),
                                    floor_stage: row
                                        .get::<_, Option<i64>>("ae_floor_stage")?
                                        .unwrap_or(1),
                                    target,
                                    target_current: row
                                        .get::<_, Option<i64>>("ae_target_current")?
                                        .unwrap_or(0),
                                    target_amount: row
                                        .get::<_, Option<i64>>("ae_target_amount")?
                                        .unwrap_or(0),
                                    item1: row.get("ae_item1")?,
                                    item2: row.get("ae_item2")?,
                                    item3: row.get("ae_item3")?,
                                    item4: row.get("ae_item4")?,
                                    heroism: row
                                        .get::<_, Option<i64>>("ae_heroism")?
                                        .unwrap_or(0),
                                    boss_id: row
                                        .get::<_, Option<i64>>("ae_boss_id")?
                                        .unwrap_or(100),
                                    encounter1: row
                                        .get::<_, Option<i64>>("ae_encounter1")?
                                        .unwrap_or(0),
                                    encounter2: row
                                        .get::<_, Option<i64>>("ae_encounter2")?
                                        .unwrap_or(0),
                                    encounter3: row
                                        .get::<_, Option<i64>>("ae_encounter3")?
                                        .unwrap_or(0),
                                    encounter4: row
                                        .get::<_, Option<i64>>("ae_encounter4")?
                                        .unwrap_or(0),
                                    reward1_type: row
                                        .get::<_, Option<i64>>("ae_r1t")?
                                        .unwrap_or(0),
                                    reward1_amount: row
                                        .get::<_, Option<i64>>("ae_r1a")?
                                        .unwrap_or(0),
                                    reward2_type: row
                                        .get::<_, Option<i64>>("ae_r2t")?
                                        .unwrap_or(0),
                                    reward2_amount: row
                                        .get::<_, Option<i64>>("ae_r2a")?
                                        .unwrap_or(0),
                                    reward3_type: row
                                        .get::<_, Option<i64>>("ae_r3t")?
                                        .unwrap_or(0),
                                    reward3_amount: row
                                        .get::<_, Option<i64>>("ae_r3a")?
                                        .unwrap_or(0),
                                })
                            })
                            .transpose()?;

                        let items_json: String = row.get("items_json")?;
                        let mut items = Vec::new();
                        if let Ok(values) = json::parse(&items_json) {
                            for item in values.members() {
                                let get_i = |name: &str| {
                                    item[name].as_i64().unwrap_or(0)
                                };
                                items.push(ItemInstanceData {
                                    id: get_i("id"),
                                    container: item["container"]
                                        .as_str()
                                        .unwrap_or("bag")
                                        .to_string(),
                                    slot: get_i("slot"),
                                    item_type: get_i("item_type"),
                                    gem_type: get_i("gem_type"),
                                    enchantment: get_i("enchantment"),
                                    model_id: get_i("model_id"),
                                    effect_value: get_i("effect_value"),
                                    value1: get_i("value1"),
                                    value2: get_i("value2"),
                                    atr_typ1: get_i("atr_typ1"),
                                    atr_val1: get_i("atr_val1"),
                                    atr_typ2: get_i("atr_typ2"),
                                    atr_val2: get_i("atr_val2"),
                                    atr_typ3: get_i("atr_typ3"),
                                    atr_val3: get_i("atr_val3"),
                                    silver: get_i("silver"),
                                    mushrooms: get_i("mushrooms"),
                                    upgrade_count: get_i("upgrade_count"),
                                    gem_power: get_i("gem_power"),
                                    quality: get_i("quality"),
                                    is_washed: get_i("is_washed"),
                                });
                            }
                        }

                        Ok(PollSnapshot {
                            arena: ArenaData {
                                next_free_fight: get("arena_next_free")?,
                                fights_for_xp: get("arena_fights_for_xp")?,
                                enemy_ids: [
                                    get("arena_enemy1")?,
                                    get("arena_enemy2")?,
                                    get("arena_enemy3")?,
                                ],
                            },
                            character: CharacterData {
                                id: get("id")?,
                                name: row.get("name")?,
                                mail: row.get("mail")?,
                                class: get("class")?,
                                race: get("race")?,
                                gender: get("gender")?,
                                level: get("level")?,
                                experience: get("experience")?,
                                honor: get("honor")?,
                                silver: get("silver")?,
                                mushrooms: get("mushrooms")?,
                                description: row.get("description")?,
                                mount: get("mount")?,
                                mount_end: get("mount_end")?,
                                tutorial_status: get("tutorial_status")?,
                                created_at: get("created_at")?,
                                attributes: [
                                    get("strength")?,
                                    get("dexterity")?,
                                    get("intelligence")?,
                                    get("stamina")?,
                                    get("luck")?,
                                ],
                                attribute_additions: [0; 5],
                                attribute_times_bought: [
                                    get("bought_strength")?,
                                    get("bought_dexterity")?,
                                    get("bought_intelligence")?,
                                    get("bought_stamina")?,
                                    get("bought_luck")?,
                                ],
                                rank: get("rank")?,
                                max_rank: get("max_rank")?,
                                metal: get("metal")?,
                                arcane: get("arcane")?,
                            },
                            portrait: PortraitData {
                                mouth: row.get::<_, i64>("mouth")? as i32,
                                hair: row.get::<_, i64>("hair")? as i32,
                                brows: row.get::<_, i64>("brows")? as i32,
                                eyes: row.get::<_, i64>("eyes")? as i32,
                                beards: row.get::<_, i64>("beards")? as i32,
                                nose: row.get::<_, i64>("nose")? as i32,
                                ears: row.get::<_, i64>("ears")? as i32,
                                extra: row.get::<_, i64>("extra")? as i32,
                                horns: row.get::<_, i64>("horns")? as i32,
                                influencer: get("influencer")?,
                            },
                            activity: ActivityData {
                                typ: get("act_typ")?,
                                sub_type: get("act_sub_type")?,
                                started: get("act_started")?,
                                busy_until: get("act_busy_until")?,
                            },
                            tavern: TavernData {
                                tfa: get("tfa")?,
                                beer_drunk: get("beer_drunk")?,
                                quicksand: get("quicksand")?,
                                dice_games_remaining: get("dice_games_remaining")?,
                                dice_next_free: get("dice_next_free")?,
                            },
                            quests: [
                                quest("q1")?,
                                quest("q2")?,
                                quest("q3")?,
                            ],
                            expeditions,
                            active_expedition,
                            settings: SettingsData {
                                lang: row.get("lang")?,
                                quest_pref: row.get("quest_pref")?,
                            },
                            active_potions: [
                                get("potion1")?,
                                get("potion2")?,
                                get("potion3")?,
                            ],
                            items,
                        })
                    },
                )
                .optional()?
                .ok_or(StoreError::NotFound)?;
            Ok(snapshot)
        })
        .await
    }

    pub async fn set_tutorial(
        &self,
        character_id: i64,
        status: i64,
    ) -> Result<(), StoreError> {
        self.call(move |conn| {
            conn.execute(
                "UPDATE characters SET tutorial_status = ?1 WHERE id = ?2",
                params![status, character_id],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn set_description(
        &self,
        character_id: i64,
        description: &str,
    ) -> Result<(), StoreError> {
        let description = description.to_string();
        self.call(move |conn| {
            conn.execute(
                "UPDATE characters SET description = ?1 WHERE id = ?2",
                params![description, character_id],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn set_face(
        &self,
        character_id: i64,
        race: i64,
        gender: i64,
        portrait: &Portrait,
    ) -> Result<(), StoreError> {
        let portrait = portrait.clone();
        self.call(move |conn| {
            let tx = conn.transaction()?;
            let mushrooms: i64 = tx.query_row(
                "SELECT mushrooms FROM characters WHERE id = ?1",
                params![character_id],
                |row| row.get(0),
            )?;
            if mushrooms < 1 {
                return Err(StoreError::Game(GameError::NotEnoughMoney));
            }
            tx.execute(
                "UPDATE characters SET race = ?1, gender = ?2, mushrooms = mushrooms - 1 WHERE id = ?3",
                params![race, gender, character_id],
            )?;
            tx.execute(
                "UPDATE portraits SET mouth = ?1, hair = ?2, brows = ?3, eyes = ?4, beards = ?5,
                 nose = ?6, ears = ?7, extra = ?8, horns = ?9 WHERE character_id = ?10",
                params![
                    portrait.mouth,
                    portrait.hair,
                    portrait.eyebrows,
                    portrait.eyes,
                    portrait.beard,
                    portrait.nose,
                    portrait.ears,
                    portrait.extra,
                    portrait.horns,
                    character_id
                ],
            )?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    pub async fn buy_mount(
        &self,
        character_id: i64,
        mount: i64,
        now: i64,
    ) -> Result<(), StoreError> {
        let (silver_cost, mushroom_cost) = sf_domain::mount_cost(mount)
            .map_err(|_| StoreError::Game(GameError::BadRequest))?;
        self.call(move |conn| {
            let tx = conn.transaction()?;
            let row: (i64, i64, i64, i64) = tx.query_row(
                "SELECT silver, mushrooms, mount, mount_end FROM characters WHERE id = ?1",
                params![character_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )?;
            let (silver, mushrooms, current_mount, current_end) = row;
            if silver < silver_cost || mushrooms < mushroom_cost {
                return Err(StoreError::Game(GameError::NotEnoughMoney));
            }
            let mount_end = if mount != current_mount || current_end < now {
                now + sf_data::MOUNT_DURATION_SECS
            } else {
                current_end + sf_data::MOUNT_DURATION_SECS
            };
            tx.execute(
                "UPDATE characters SET silver = ?1, mushrooms = ?2, mount = ?3, mount_end = ?4 WHERE id = ?5",
                params![
                    silver - silver_cost,
                    mushrooms - mushroom_cost,
                    mount,
                    mount_end,
                    character_id
                ],
            )?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    pub async fn buy_attribute(
        &self,
        character_id: i64,
        attribute_type: i64,
    ) -> Result<(), StoreError> {
        if !(1..=5).contains(&attribute_type) {
            return Err(StoreError::Game(GameError::BadRequest));
        }
        let idx = usize::try_from(attribute_type - 1)
            .map_err(|_| StoreError::Game(GameError::BadRequest))?;
        self.call(move |conn| {
            let tx = conn.transaction()?;
            let row: Option<(i64, [i64; 5], [i64; 5])> = tx
                .query_row(
                    "SELECT c.silver,
                            at.strength, at.dexterity, at.intelligence,
                            at.stamina, at.luck,
                            at.bought_strength, at.bought_dexterity,
                            at.bought_intelligence, at.bought_stamina,
                            at.bought_luck
                     FROM characters c
                     JOIN character_attributes at ON at.character_id = c.id
                     WHERE c.id = ?1",
                    params![character_id],
                    |row| {
                        Ok((
                            row.get(0)?,
                            [
                                row.get(1)?,
                                row.get(2)?,
                                row.get(3)?,
                                row.get(4)?,
                                row.get(5)?,
                            ],
                            [
                                row.get(6)?,
                                row.get(7)?,
                                row.get(8)?,
                                row.get(9)?,
                                row.get(10)?,
                            ],
                        ))
                    },
                )
                .optional()?;
            let (silver, mut attributes, mut bought) =
                row.ok_or(StoreError::Game(GameError::BadRequest))?;
            let next = attributes[idx]
                .checked_add(1)
                .ok_or(StoreError::Game(GameError::BadRequest))?;
            let cost = sf_data::attribute_cost(bought[idx]);
            if silver < cost {
                return Err(StoreError::Game(GameError::NotEnoughMoney));
            }
            let next_bought = bought[idx]
                .checked_add(1)
                .ok_or(StoreError::Game(GameError::BadRequest))?;
            attributes[idx] = next;
            bought[idx] = next_bought;
            tx.execute(
                "UPDATE characters SET silver = ?1 WHERE id = ?2",
                params![silver - cost, character_id],
            )?;
            tx.execute(
                "UPDATE character_attributes
                 SET strength = ?1, dexterity = ?2, intelligence = ?3,
                     stamina = ?4, luck = ?5,
                     bought_strength = ?6, bought_dexterity = ?7,
                     bought_intelligence = ?8, bought_stamina = ?9,
                     bought_luck = ?10
                 WHERE character_id = ?11",
                params![
                    attributes[0], attributes[1], attributes[2], attributes[3],
                    attributes[4], bought[0], bought[1], bought[2], bought[3],
                    bought[4], character_id
                ],
            )?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    pub fn roll_shell_game_win() -> bool {
        Rng::new().range_usize(0, 3) == 0
    }

    pub async fn gamble_gold(
        &self,
        character_id: i64,
        amount: i64,
        won: bool,
    ) -> Result<i64, StoreError> {
        if amount <= 0 || amount > MAX_GOLD_GAMBLE_SILVER {
            return Err(StoreError::Game(GameError::BadRequest));
        }
        self.call(move |conn| {
            let tx = conn.transaction()?;
            let silver: Option<i64> = tx
                .query_row(
                    "SELECT silver FROM characters WHERE id = ?1",
                    params![character_id],
                    |row| row.get(0),
                )
                .optional()?;
            let silver =
                silver.ok_or(StoreError::Game(GameError::BadRequest))?;
            if silver < amount {
                return Err(StoreError::Game(GameError::NotEnoughMoney));
            }
            let (new_silver, delta) = if won {
                (
                    silver
                        .checked_add(amount)
                        .ok_or(StoreError::Game(GameError::BadRequest))?,
                    amount,
                )
            } else {
                (silver - amount, -amount)
            };
            tx.execute(
                "UPDATE characters SET silver = ?1 WHERE id = ?2",
                params![new_silver, character_id],
            )?;
            tx.commit()?;
            Ok(delta)
        })
        .await
    }

    pub async fn gamble_mushrooms(
        &self,
        character_id: i64,
        amount: i64,
        won: bool,
    ) -> Result<i64, StoreError> {
        if amount <= 0 {
            return Err(StoreError::Game(GameError::BadRequest));
        }
        self.call(move |conn| {
            let tx = conn.transaction()?;
            let mushrooms: Option<i64> = tx
                .query_row(
                    "SELECT mushrooms FROM characters WHERE id = ?1",
                    params![character_id],
                    |row| row.get(0),
                )
                .optional()?;
            let mushrooms =
                mushrooms.ok_or(StoreError::Game(GameError::BadRequest))?;
            if mushrooms < amount {
                return Err(StoreError::Game(GameError::NotEnoughCoins));
            }
            let (new_mushrooms, delta) = if won {
                (
                    mushrooms
                        .checked_add(amount)
                        .ok_or(StoreError::Game(GameError::BadRequest))?,
                    amount,
                )
            } else {
                (mushrooms - amount, -amount)
            };
            tx.execute(
                "UPDATE characters SET mushrooms = ?1 WHERE id = ?2",
                params![new_mushrooms, character_id],
            )?;
            tx.commit()?;
            Ok(delta)
        })
        .await
    }

    pub async fn start_work(
        &self,
        character_id: i64,
        hours: i64,
        now: i64,
    ) -> Result<(), StoreError> {
        if !(1..=10).contains(&hours) {
            return Err(StoreError::Game(GameError::BadRequest));
        }
        let duration = hours
            .checked_mul(3600)
            .ok_or(StoreError::Game(GameError::BadRequest))?;
        let busy_until = now
            .checked_add(duration)
            .ok_or(StoreError::Game(GameError::BadRequest))?;
        self.call(move |conn| {
            let tx = conn.transaction()?;
            let typ: Option<i64> = tx
                .query_row(
                    "SELECT typ FROM activities WHERE character_id = ?1",
                    params![character_id],
                    |row| row.get(0),
                )
                .optional()?;
            let typ = typ.ok_or(StoreError::Game(GameError::BadRequest))?;
            if typ != 0 {
                return Err(StoreError::Game(GameError::StillBusy));
            }
            tx.execute(
                "UPDATE activities
                 SET typ = 1, sub_type = ?1, started = ?2, busy_until = ?3
                 WHERE character_id = ?4",
                params![hours, now, busy_until, character_id],
            )?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    pub async fn stop_work(&self, character_id: i64) -> Result<(), StoreError> {
        self.call(move |conn| {
            let tx = conn.transaction()?;
            let typ: Option<i64> = tx
                .query_row(
                    "SELECT typ FROM activities WHERE character_id = ?1",
                    params![character_id],
                    |row| row.get(0),
                )
                .optional()?;
            let typ = typ.ok_or(StoreError::Game(GameError::BadRequest))?;
            if typ != 1 {
                return Err(StoreError::Game(GameError::NotWorking));
            }
            tx.execute(
                "UPDATE activities
                 SET typ = 0, sub_type = 0, started = 0, busy_until = 0
                 WHERE character_id = ?1",
                params![character_id],
            )?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    pub async fn finish_work(
        &self,
        character_id: i64,
        now: i64,
    ) -> Result<i64, StoreError> {
        self.call(move |conn| {
            let tx = conn.transaction()?;
            let row: Option<(i64, i64, i64, i64)> = tx
                .query_row(
                    "SELECT a.typ, a.sub_type, a.busy_until, c.level
                     FROM characters c
                     JOIN activities a ON a.character_id = c.id
                     WHERE c.id = ?1",
                    params![character_id],
                    |row| {
                        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
                    },
                )
                .optional()?;
            let (typ, hours, busy_until, level) =
                row.ok_or(StoreError::Game(GameError::BadRequest))?;
            if typ != 1 {
                return Err(StoreError::Game(GameError::NotWorking));
            }
            if busy_until > now {
                return Err(StoreError::Game(GameError::StillBusy));
            }
            if !(1..=10).contains(&hours) {
                return Err(StoreError::Game(GameError::BadRequest));
            }
            let reward = sf_data::guard_wage_per_hour(level)
                .checked_mul(hours)
                .ok_or(StoreError::Game(GameError::BadRequest))?;
            tx.execute(
                "UPDATE activities
                 SET typ = 0, sub_type = 0, started = 0, busy_until = 0
                 WHERE character_id = ?1",
                params![character_id],
            )?;
            tx.execute(
                "UPDATE characters SET silver = silver + ?1 WHERE id = ?2",
                params![reward, character_id],
            )?;
            tx.commit()?;
            Ok(reward)
        })
        .await
    }

    pub async fn start_quest(
        &self,
        character_id: i64,
        quest: i64,
        now: i64,
    ) -> Result<(), StoreError> {
        self.start_quest_with_overwrite(character_id, quest, false, now)
            .await
    }

    pub async fn start_quest_with_overwrite(
        &self,
        character_id: i64,
        quest: i64,
        overwrite_inv: bool,
        now: i64,
    ) -> Result<(), StoreError> {
        if !(1..=3).contains(&quest) {
            return Err(StoreError::Game(GameError::BadRequest));
        }
        self.call(move |conn| {
            let tx = conn.transaction()?;
            refresh_tavern_daily_tx(&tx, character_id, now)?;
            let row = tx.query_row(
                "SELECT c.mount, c.mount_end, a.typ, t.tfa,
                        q1.length AS ql1, q1.item AS qi1,
                        q2.length AS ql2, q2.item AS qi2,
                        q3.length AS ql3, q3.item AS qi3
                 FROM characters c
                 JOIN activities a ON a.character_id = c.id
                 JOIN taverns t ON t.character_id = c.id
                 JOIN quests q1 ON q1.id = t.quest1
                 JOIN quests q2 ON q2.id = t.quest2
                 JOIN quests q3 ON q3.id = t.quest3
                 WHERE c.id = ?1",
                params![character_id],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, Option<i64>>(5)?,
                        row.get::<_, i64>(6)?,
                        row.get::<_, Option<i64>>(7)?,
                        row.get::<_, i64>(8)?,
                        row.get::<_, Option<i64>>(9)?,
                    ))
                },
            )?;
            let (
                mount,
                mount_end,
                typ,
                tfa,
                ql1,
                qi1,
                ql2,
                qi2,
                ql3,
                qi3,
            ) = row;
            if typ != 0 {
                return Err(StoreError::Game(GameError::StillBusy));
            }
            let factor = sf_data::effective_mount(mount, mount_end, now);
            let (base_len, quest_item) = match quest {
                1 => (ql1, qi1),
                2 => (ql2, qi2),
                3 => (ql3, qi3),
                _ => return Err(StoreError::Game(GameError::BadRequest)),
            };
            if !overwrite_inv && quest_item.is_some() {
                let used: i64 = tx.query_row(
                    "SELECT COUNT(*) FROM character_items
                     WHERE character_id = ?1 AND container = 'bag'
                       AND slot >= 0 AND slot < ?2",
                    params![character_id, sf_data::BAG_SLOTS],
                    |row| row.get(0),
                )?;
                if used >= sf_data::BAG_SLOTS {
                    return Err(StoreError::Game(GameError::InventoryFull));
                }
            }
            let length = (base_len as f32 * factor).ceil().max(0.0) as i64;
            if tfa < length {
                return Err(StoreError::Game(GameError::NotEnoughAdventure));
            }
            tx.execute(
                "UPDATE activities SET typ = 2, sub_type = ?1, started = ?2, busy_until = ?3 WHERE character_id = ?4",
                params![quest, now, now + length, character_id],
            )?;
            tx.execute(
                "UPDATE taverns SET tfa = max(0, tfa - ?1) WHERE character_id = ?2",
                params![length, character_id],
            )?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    pub async fn stop_quest(
        &self,
        character_id: i64,
    ) -> Result<(), StoreError> {
        self.call(move |conn| {
            let tx = conn.transaction()?;
            let typ: Option<i64> = tx
                .query_row(
                    "SELECT typ FROM activities WHERE character_id = ?1",
                    params![character_id],
                    |row| row.get(0),
                )
                .optional()?;
            let typ = typ.ok_or(StoreError::Game(GameError::BadRequest))?;
            if typ != 2 {
                return Err(StoreError::Game(GameError::NotOnQuest));
            }
            tx.execute(
                "UPDATE activities
                 SET typ = 0, sub_type = 0, started = 0, busy_until = 0
                 WHERE character_id = ?1",
                params![character_id],
            )?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    pub async fn finish_quest(
        &self,
        character_id: i64,
        now: i64,
    ) -> Result<FinishQuestResult, StoreError> {
        self.finish_quest_with_skip(character_id, QuestSkip::None, now)
            .await
    }

    pub async fn finish_quest_with_skip(
        &self,
        character_id: i64,
        skip: QuestSkip,
        now: i64,
    ) -> Result<FinishQuestResult, StoreError> {
        self.call(move |conn| {
            let tx = conn.transaction()?;
            refresh_tavern_daily_tx(&tx, character_id, now)?;
            struct RowData {
                typ: i64,
                sub_type: i64,
                busy_until: i64,
                level: i64,
                experience: i64,
                class: i64,
                mushrooms: i64,
                quicksand: i64,
                locations: [i64; 3],
                monsters: [i64; 3],
                xps: [i64; 3],
                silvers: [i64; 3],
                mushroom_rewards: [i64; 3],
                items: [Option<i64>; 3],
            }
            let row = tx.query_row(
                "SELECT a.typ, a.sub_type, a.busy_until,
                        c.level, c.experience, c.class, c.mushrooms,
                        t.quicksand,
                        q1.location AS q1_loc, q1.monster AS q1_mon, q1.xp AS q1_xp,
                        q1.silver AS q1_silver, q1.mushrooms AS q1_mush, q1.item AS q1_item,
                        q2.location AS q2_loc, q2.monster AS q2_mon, q2.xp AS q2_xp,
                        q2.silver AS q2_silver, q2.mushrooms AS q2_mush, q2.item AS q2_item,
                        q3.location AS q3_loc, q3.monster AS q3_mon, q3.xp AS q3_xp,
                        q3.silver AS q3_silver, q3.mushrooms AS q3_mush, q3.item AS q3_item
                 FROM characters c
                 JOIN activities a ON a.character_id = c.id
                 JOIN taverns t ON t.character_id = c.id
                 JOIN quests q1 ON q1.id = t.quest1
                 JOIN quests q2 ON q2.id = t.quest2
                 JOIN quests q3 ON q3.id = t.quest3
                 WHERE c.id = ?1",
                params![character_id],
                |row| {
                    Ok(RowData {
                        typ: row.get(0)?,
                        sub_type: row.get(1)?,
                        busy_until: row.get(2)?,
                        level: row.get(3)?,
                        experience: row.get(4)?,
                        class: row.get(5)?,
                        mushrooms: row.get(6)?,
                        quicksand: row.get(7)?,
                        locations: [row.get(8)?, row.get(14)?, row.get(20)?],
                        monsters: [row.get(9)?, row.get(15)?, row.get(21)?],
                        xps: [row.get(10)?, row.get(16)?, row.get(22)?],
                        silvers: [row.get(11)?, row.get(17)?, row.get(23)?],
                        mushroom_rewards: [
                            row.get(12)?,
                            row.get(18)?,
                            row.get(24)?,
                        ],
                        items: [row.get(13)?, row.get(19)?, row.get(25)?],
                    })
                },
            )?;
            if row.typ != 2 {
                return Err(StoreError::Game(GameError::NotOnQuest));
            }
            let remaining = (row.busy_until - now).max(0);
            match skip {
                QuestSkip::None => {
                    if remaining > 0 {
                        return Err(StoreError::Game(
                            GameError::AdventureStillRunning,
                        ));
                    }
                }
                QuestSkip::Mushroom => {
                    if remaining > 0 {
                        // One mushroom covers each started 10 minute block of
                        // remaining quest time.
                        let cost = (remaining + 599) / 600;
                        if row.mushrooms < cost {
                            return Err(StoreError::Game(
                                GameError::NotEnoughCoins,
                            ));
                        }
                        tx.execute(
                            "UPDATE characters SET mushrooms = mushrooms - ?1 WHERE id = ?2",
                            params![cost, character_id],
                        )?;
                    }
                }
                QuestSkip::Quicksand => {
                    if remaining > 0 {
                        if row.quicksand < 1 {
                            return Err(StoreError::Game(
                                GameError::BadRequest,
                            ));
                        }
                        tx.execute(
                            "UPDATE taverns SET quicksand = quicksand - 1 WHERE character_id = ?1",
                            params![character_id],
                        )?;
                    }
                }
            }
            let idx = match row.sub_type {
                1 => 0usize,
                2 => 1,
                3 => 2,
                _ => return Err(StoreError::Game(GameError::BadRequest)),
            };
            let location = row.locations[idx];
            let monster = row.monsters[idx];
            let xp = row.xps[idx];
            let silver = row.silvers[idx];
            let mushrooms = row.mushroom_rewards[idx];
            let item_template_id = row.items[idx];
            let (new_level, new_xp) =
                sf_domain::apply_experience(row.level, row.experience, xp);
            let honor = 10;
            tx.execute(
                "UPDATE activities SET typ = 0, sub_type = 0, started = 0, busy_until = 0 WHERE character_id = ?1",
                params![character_id],
            )?;
            tx.execute(
                "UPDATE characters SET silver = silver + ?1, mushrooms = mushrooms + ?2,
                 honor = honor + ?3, level = ?4, experience = ?5 WHERE id = ?6",
                params![silver, mushrooms, honor, new_level, new_xp, character_id],
            )?;
            let mut item_lost = false;
            if let Some(template_id) = item_template_id
                && let Some(template) = sf_data::item_template(template_id)
            {
                let used: Vec<i64> = {
                    let mut stmt = tx.prepare(
                        "SELECT slot FROM character_items WHERE character_id = ?1 AND container = 'bag'",
                    )?;
                    let rows = stmt.query_map(params![character_id], |row| {
                        row.get(0)
                    })?;
                    rows.collect::<Result<Vec<_>, _>>()?
                };
                let free =
                    (0..sf_data::BAG_SLOTS).find(|slot| !used.contains(slot));
                if let Some(slot) = free {
                    let item =
                        sf_domain::item_instance_from_template(template, row.class);
                    insert_item_tx(&tx, character_id, "bag", slot, &item)?;
                } else {
                    item_lost = true;
                }
            }
            for slot in 1..=3i64 {
                let offer = roll_quest_offer(new_level, row.class);
                tx.execute(
                    "UPDATE quests SET flavor1 = 1, flavor2 = 1, monster = ?1, location = ?2,
                     length = ?3, xp = ?4, silver = ?5, mushrooms = ?6, item = ?7
                     WHERE character_id = ?8 AND slot = ?9",
                    params![
                        offer.monster,
                        offer.location,
                        offer.length,
                        offer.xp,
                        offer.silver,
                        offer.mushrooms,
                        offer.item,
                        character_id,
                        slot
                    ],
                )?;
            }
            tx.commit()?;
            Ok(FinishQuestResult {
                silver,
                mushrooms,
                xp,
                honor,
                location,
                monster,
                level: new_level,
                experience: new_xp,
                item_template_id,
                item_lost,
            })
        })
        .await
    }

    pub async fn refresh_tavern_daily(
        &self,
        character_id: i64,
        now: i64,
    ) -> Result<(), StoreError> {
        self.call(move |conn| {
            let tx = conn.transaction()?;
            refresh_tavern_daily_tx(&tx, character_id, now)?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    pub async fn start_expedition(
        &self,
        character_id: i64,
        expedition_index: i64,
        now: i64,
    ) -> Result<(), StoreError> {
        self.call(move |conn| {
            let tx = conn.transaction()?;
            let row: (i64, i64, i64, i64, i64, i64) = tx.query_row(
                "SELECT c.mount, c.mount_end, a.typ, t.tfa,
                        e.target, e.alu_sec
                 FROM characters c
                 JOIN activities a ON a.character_id = c.id
                 JOIN taverns t ON t.character_id = c.id
                 JOIN expeditions e ON e.character_id = c.id
                 WHERE c.id = ?1
                 ORDER BY e.id
                 LIMIT 1 OFFSET ?2",
                params![
                    character_id,
                    expedition_index.saturating_sub(1).max(0)
                ],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                },
            )?;
            let (mount, mount_end, typ, tfa, target, alu_sec) = row;
            if typ != 0 {
                return Err(StoreError::Game(GameError::StillBusy));
            }
            let factor = sf_data::effective_mount(mount, mount_end, now);
            let length = (alu_sec as f32 * factor).ceil().max(0.0) as i64;
            if tfa < length {
                return Err(StoreError::Game(GameError::StillBusy));
            }
            tx.execute(
                "DELETE FROM active_expeditions WHERE character_id = ?1",
                params![character_id],
            )?;
            tx.execute(
                "INSERT INTO active_expeditions
                 (character_id, target, encounter1, encounter2, encounter3, encounter4,
                  boss_id, floor_stage)
                 VALUES (?1, ?2, 1, 1, 1, 1, 100, 1)",
                params![character_id, target],
            )?;
            tx.execute(
                "UPDATE activities SET typ = 3, sub_type = ?1, started = ?2, busy_until = ?3 WHERE character_id = ?4",
                params![expedition_index, now, now + length, character_id],
            )?;
            tx.execute(
                "UPDATE taverns SET tfa = max(0, tfa - ?1) WHERE character_id = ?2",
                params![length, character_id],
            )?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    pub async fn update_settings(
        &self,
        character_id: i64,
        lang: Option<&str>,
        quest_pref: Option<&str>,
    ) -> Result<(), StoreError> {
        let lang = lang.map(str::to_string);
        let quest_pref = quest_pref.map(str::to_string);
        self.call(move |conn| {
            if let Some(lang) = lang {
                conn.execute(
                    "UPDATE settings SET lang = ?1 WHERE character_id = ?2",
                    params![lang, character_id],
                )?;
            }
            if let Some(pref) = quest_pref {
                conn.execute(
                    "UPDATE settings SET quest_pref = ?1 WHERE character_id = ?2",
                    params![pref, character_id],
                )?;
            }
            Ok(())
        })
        .await
    }

    pub async fn player_hof_by_name(
        &self,
        world_id: i64,
        name: &str,
    ) -> Result<Vec<HofEntry>, StoreError> {
        let name = name.to_string();
        self.call(move |conn| {
            let row: Option<(i64, String, Option<String>, i64, i64, i64)> = conn
                .query_row(
                    "SELECT c.id, c.name, c.level, c.honor, c.class,
                            (SELECT g.name FROM guild_members gm
                             JOIN guilds g ON g.id = gm.guild_id
                             WHERE gm.character_id = c.id) AS guild,
                            (SELECT COUNT(*) FROM characters x
                             WHERE x.world_id = c.world_id
                               AND (x.honor > c.honor OR (x.honor = c.honor AND x.id <= c.id))) AS rank
                     FROM characters c
                     WHERE c.world_id = ?1 AND c.is_bot = 0 AND lower(c.name) = lower(?2)",
                    params![world_id, name],
                    |row| {
                        Ok((
                            row.get(6)?,
                            row.get(1)?,
                            row.get(5)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                        ))
                    },
                )
                .optional()?;
            Ok(row
                .map(|(rank, name, guild, level, honor, class)| HofEntry {
                    rank,
                    name,
                    guild: guild.unwrap_or_default(),
                    level,
                    honor,
                    class,
                })
                .into_iter()
                .collect())
        })
        .await
    }

    pub async fn player_hof_page(
        &self,
        world_id: i64,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<HofEntry>, StoreError> {
        self.call(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT c.name, c.level, c.honor, c.class,
                        (SELECT g.name FROM guild_members gm
                         JOIN guilds g ON g.id = gm.guild_id
                         WHERE gm.character_id = c.id) AS guild
                 FROM characters c
                 WHERE c.world_id = ?1 AND c.is_bot = 0
                 ORDER BY c.honor DESC, c.id ASC
                 LIMIT ?2 OFFSET ?3",
            )?;
            let rows =
                stmt.query_map(params![world_id, limit, offset], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, Option<String>>(4)?,
                    ))
                })?;
            let mut entries = Vec::new();
            for (idx, row) in rows.enumerate() {
                let (name, level, honor, class, guild) = row?;
                entries.push(HofEntry {
                    rank: offset + idx as i64 + 1,
                    name,
                    guild: guild.unwrap_or_default(),
                    level,
                    honor,
                    class,
                });
            }
            Ok(entries)
        })
        .await
    }

    pub async fn group_hof(
        &self,
        world_id: i64,
        offset: i64,
        limit: i64,
    ) -> Result<(i64, Vec<GroupHofEntry>), StoreError> {
        self.call(move |conn| {
            let max_rank: i64 = conn.query_row(
                "SELECT COUNT(*) FROM guilds WHERE world_id = ?1",
                params![world_id],
                |row| row.get(0),
            )?;
            let mut stmt = conn.prepare(
                "SELECT g.name, c.name AS leader, g.honor,
                        (SELECT COUNT(*) FROM guild_members gm2 WHERE gm2.guild_id = g.id) AS member_count,
                        g.attacking IS NOT NULL AS attacking
                 FROM guilds g
                 JOIN guild_members gm ON gm.guild_id = g.id AND gm.rank = 3
                 JOIN characters c ON c.id = gm.character_id
                 WHERE g.world_id = ?1
                 ORDER BY g.honor DESC, g.id ASC
                 LIMIT ?2 OFFSET ?3",
            )?;
            let rows = stmt.query_map(params![world_id, limit, offset], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            })?;
            let mut entries = Vec::new();
            for (idx, row) in rows.enumerate() {
                let (name, leader, honor, member_count, attacking) = row?;
                entries.push(GroupHofEntry {
                    rank: offset + idx as i64 + 1,
                    name,
                    leader,
                    member_count,
                    honor,
                    attacking: attacking != 0,
                });
            }
            Ok((max_rank, entries))
        })
        .await
    }
}

impl Store {
    pub async fn list_worlds(&self) -> Result<Vec<(i64, String)>, StoreError> {
        self.call(move |conn| {
            let mut stmt =
                conn.prepare("SELECT id, ident FROM worlds ORDER BY id")?;
            let rows =
                stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
            let mut worlds = Vec::new();
            for row in rows {
                worlds.push(row?);
            }
            Ok(worlds)
        })
        .await
    }

    pub async fn world_counts(
        &self,
        world_id: i64,
    ) -> Result<(i64, i64), StoreError> {
        self.call(move |conn| {
            let characters: i64 = conn.query_row(
                "SELECT COUNT(*) FROM characters WHERE world_id = ?1 AND is_bot = 0",
                params![world_id],
                |row| row.get(0),
            )?;
            let guilds: i64 = conn.query_row(
                "SELECT COUNT(*) FROM guilds WHERE world_id = ?1",
                params![world_id],
                |row| row.get(0),
            )?;
            Ok((characters, guilds))
        })
        .await
    }
}
