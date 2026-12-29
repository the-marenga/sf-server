use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rand::RngExt;
use rand::distr::Alphanumeric;
use sf_domain::{
    ActiveExpeditionData, ActivityData, ArenaData, CharacterData,
    ExpeditionData, GameError, ItemInstanceData, PollSnapshot, Portrait,
    PortraitData, QuestData, Session, SettingsData, TavernData,
};
use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions,
};
use sqlx::{Row, SqlitePool};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error(transparent)]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error(transparent)]
    Game(#[from] GameError),
    #[error("not found")]
    NotFound,
}

/// Maximum gold wager (100 million gold, stored as silver).
pub const MAX_GOLD_GAMBLE_SILVER: i64 = 10_000_000_000;

#[derive(Debug, Clone)]
pub struct Store {
    pool: SqlitePool,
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
    row: &sqlx::sqlite::SqliteRow,
) -> Result<ItemInstanceData, sqlx::Error> {
    Ok(ItemInstanceData {
        id: row.try_get("id")?,
        container: row.try_get("container")?,
        slot: row.try_get("slot")?,
        item_type: row.try_get("item_type")?,
        gem_type: row.try_get("gem_type")?,
        enchantment: row.try_get("enchantment")?,
        model_id: row.try_get("model_id")?,
        effect_value: row.try_get("effect_value")?,
        value1: row.try_get("value1")?,
        value2: row.try_get("value2")?,
        atr_typ1: row.try_get("atr_typ1")?,
        atr_val1: row.try_get("atr_val1")?,
        atr_typ2: row.try_get("atr_typ2")?,
        atr_val2: row.try_get("atr_val2")?,
        atr_typ3: row.try_get("atr_typ3")?,
        atr_val3: row.try_get("atr_val3")?,
        silver: row.try_get("silver")?,
        mushrooms: row.try_get("mushrooms")?,
        upgrade_count: row.try_get("upgrade_count")?,
        gem_power: row.try_get("gem_power")?,
        quality: row.try_get("quality")?,
        is_washed: row.try_get("is_washed")?,
    })
}

async fn insert_item_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    character_id: i64,
    container: &str,
    slot: i64,
    item: &ItemInstanceData,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO character_items
         (character_id, container, slot, item_type, gem_type, enchantment, model_id,
          effect_value, value1, value2, atr_typ1, atr_val1, atr_typ2, atr_val2,
          atr_typ3, atr_val3, silver, mushrooms, upgrade_count, gem_power, quality, is_washed)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(character_id)
    .bind(container)
    .bind(slot)
    .bind(item.item_type)
    .bind(item.gem_type)
    .bind(item.enchantment)
    .bind(item.model_id)
    .bind(item.effect_value)
    .bind(item.value1)
    .bind(item.value2)
    .bind(item.atr_typ1)
    .bind(item.atr_val1)
    .bind(item.atr_typ2)
    .bind(item.atr_val2)
    .bind(item.atr_typ3)
    .bind(item.atr_val3)
    .bind(item.silver)
    .bind(item.mushrooms)
    .bind(item.upgrade_count)
    .bind(item.gem_power)
    .bind(item.quality)
    .bind(item.is_washed)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn load_item_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    character_id: i64,
    container: &str,
    slot: i64,
) -> Result<Option<ItemInstanceData>, StoreError> {
    let row = sqlx::query(
        "SELECT id, container, slot, item_type, gem_type, enchantment, model_id,
                effect_value, value1, value2, atr_typ1, atr_val1, atr_typ2,
                atr_val2, atr_typ3, atr_val3, silver, mushrooms, upgrade_count,
                gem_power, quality, is_washed
         FROM character_items
         WHERE character_id = ? AND container = ? AND slot = ?",
    )
    .bind(character_id)
    .bind(container)
    .bind(slot)
    .fetch_optional(&mut **tx)
    .await?;
    row.as_ref()
        .map(item_from_row)
        .transpose()
        .map_err(Into::into)
}

async fn delete_item_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    character_id: i64,
    container: &str,
    slot: i64,
) -> Result<(), StoreError> {
    sqlx::query(
        "DELETE FROM character_items
         WHERE character_id = ? AND container = ? AND slot = ?",
    )
    .bind(character_id)
    .bind(container)
    .bind(slot)
    .execute(&mut **tx)
    .await?;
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
    let mut rng = rand::rng();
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
            let j = rng.random_range(0..=i);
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
                && (accessories.is_empty() || rng.random_range(0..6) == 0);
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
                pool[rng.random_range(0..pool.len())]
            };
            let seed = next_item_seed(&mut rng);
            offers.push(sf_domain::item_instance_from_template_at_level(
                template, class_db, effective_level, seed,
            ));
        }
    }

    for offer in &mut offers {
        let roll = rng.random_range(0..sf_data::RARITY_ROLL_RANGE);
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
            .get(rng.random_range(0..candidates.len().max(1)))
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

fn next_item_seed<R: rand::Rng>(rng: &mut R) -> u64 {
    u64::from(rng.random_range(0..=u32::MAX)) << 32
        | u64::from(rng.random_range(0..=u32::MAX))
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
    let mut rng = rand::rng();
    let monster = sf_data::QUEST_MONSTERS
        [rng.random_range(0..sf_data::QUEST_MONSTERS.len())];
    let location = sf_data::QUEST_LOCATIONS
        [rng.random_range(0..sf_data::QUEST_LOCATIONS.len())];
    let base_len = sf_data::QUEST_LENGTHS
        [rng.random_range(0..sf_data::QUEST_LENGTHS.len())];
    let rarity = sf_data::item_rarity_for_roll(
        rng.random_range(0..sf_data::RARITY_ROLL_RANGE),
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
        .get(rng.random_range(0..templates.len().max(1)))
        .map(|t| t.id);
    QuestOffer {
        monster,
        location,
        length: base_len + (level - 1).max(0) * 5,
        xp: 80 + level * 40 + rng.random_range(0..20),
        silver: 80 + level * 30 + rng.random_range(0..20),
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

async fn refresh_tavern_daily_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    character_id: i64,
    now: i64,
) -> Result<(), StoreError> {
    let today: String =
        sqlx::query_scalar("SELECT date(?, 'unixepoch', 'localtime')")
            .bind(now)
            .fetch_one(&mut **tx)
            .await?;
    sqlx::query(
        "UPDATE taverns
         SET tfa = ?, beer_drunk = 0, day = ?
         WHERE character_id = ? AND day <> ?",
    )
    .bind(sf_data::STARTING_TFA)
    .bind(&today)
    .bind(character_id)
    .bind(&today)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

fn random_string(len: usize) -> String {
    rand::rng()
        .sample_iter(&Alphanumeric)
        .take(len)
        .map(char::from)
        .collect()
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
    let idx = rand::rng().random_range(0..choices.len());
    choices[idx] * 60
}

impl Store {
    pub async fn connect(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(8)
            .connect_with(options)
            .await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        Ok(Self { pool })
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub async fn ensure_world(
        &self,
        ident: &str,
        name: &str,
    ) -> Result<i64, StoreError> {
        if let Some(id) = sqlx::query_scalar::<_, i64>(
            "SELECT id FROM worlds WHERE ident = ?",
        )
        .bind(ident)
        .fetch_optional(&self.pool)
        .await?
        {
            return Ok(id);
        }
        let id = sqlx::query_scalar::<_, i64>(
            "INSERT INTO worlds (ident, name) VALUES (?, ?) RETURNING id",
        )
        .bind(ident)
        .bind(name)
        .fetch_one(&self.pool)
        .await?;
        Ok(id)
    }

    pub async fn name_exists(
        &self,
        world_id: i64,
        name: &str,
    ) -> Result<bool, StoreError> {
        let count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM characters WHERE world_id = ? AND lower(name) = lower(?)",
        )
        .bind(world_id)
        .bind(name)
        .fetch_one(&self.pool)
        .await?;
        Ok(count > 0)
    }

    async fn insert_character_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        input: &InsertCharacter<'_>,
    ) -> Result<i64, StoreError> {
        let id = sqlx::query_scalar::<_, i64>(
            "INSERT INTO characters
             (world_id, name, mail, pw_hash, class, race, gender, level,
              crypto_key, created_at, is_bot)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(input.world_id)
        .bind(input.name)
        .bind(input.mail)
        .bind(input.pw_hash)
        .bind(input.class)
        .bind(input.race)
        .bind(input.gender)
        .bind(input.level)
        .bind(input.crypto_key)
        .bind(input.created_at)
        .bind(i64::from(input.is_bot))
        .fetch_one(&mut **tx)
        .await?;

        sqlx::query(
            "INSERT INTO character_attributes
             (character_id, strength, dexterity, intelligence, stamina, luck)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(input.attributes[0])
        .bind(input.attributes[1])
        .bind(input.attributes[2])
        .bind(input.attributes[3])
        .bind(input.attributes[4])
        .execute(&mut **tx)
        .await?;

        sqlx::query(
            "INSERT INTO portraits
             (character_id, mouth, hair, brows, eyes, beards, nose, ears, extra, horns)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(input.portrait.mouth)
        .bind(input.portrait.hair)
        .bind(input.portrait.eyebrows)
        .bind(input.portrait.eyes)
        .bind(input.portrait.beard)
        .bind(input.portrait.nose)
        .bind(input.portrait.ears)
        .bind(input.portrait.extra)
        .bind(input.portrait.horns)
        .execute(&mut **tx)
        .await?;

        sqlx::query("INSERT INTO activities (character_id) VALUES (?)")
            .bind(id)
            .execute(&mut **tx)
            .await?;

        let mut quest_ids = [0i64; 3];
        for (idx, slot) in (1..=3).enumerate() {
            let offer = roll_quest_offer(input.level, input.class);
            quest_ids[idx] = sqlx::query_scalar::<_, i64>(
                "INSERT INTO quests
                 (character_id, slot, flavor1, flavor2, monster, location, length, xp, silver, mushrooms, item)
                 VALUES (?, ?, 1, 1, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
            )
            .bind(id)
            .bind(slot)
            .bind(offer.monster)
            .bind(offer.location)
            .bind(offer.length)
            .bind(offer.xp)
            .bind(offer.silver)
            .bind(offer.mushrooms)
            .bind(offer.item)
            .fetch_one(&mut **tx)
            .await?;
        }

        sqlx::query(
            "INSERT INTO taverns
             (character_id, quest1, quest2, quest3, tfa, beer_drunk, quicksand, dice_games_remaining)
             VALUES (?, ?, ?, ?, 6000, 0, 60, 10)",
        )
        .bind(id)
        .bind(quest_ids[0])
        .bind(quest_ids[1])
        .bind(quest_ids[2])
        .execute(&mut **tx)
        .await?;

        for _ in 0..2 {
            sqlx::query(
                "INSERT INTO expeditions
                 (character_id, target, alu_sec, location_1, location_2)
                 VALUES (?, 93, ?, 1, 2)",
            )
            .bind(id)
            .bind(random_expedition_duration())
            .execute(&mut **tx)
            .await?;
        }

        sqlx::query("INSERT INTO settings (character_id) VALUES (?)")
            .bind(id)
            .execute(&mut **tx)
            .await?;

        sqlx::query("INSERT INTO arenas (character_id) VALUES (?)")
            .bind(id)
            .execute(&mut **tx)
            .await?;

        Self::ensure_shops_tx(tx, id, input.class, input.level).await?;

        Ok(id)
    }

    async fn ensure_shops_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        character_id: i64,
        class_db: i64,
        level: i64,
    ) -> Result<(), StoreError> {
        for container in ["shop_weapon", "shop_magic"] {
            let count: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM character_items
                 WHERE character_id = ? AND container = ?",
            )
            .bind(character_id)
            .bind(container)
            .fetch_one(&mut **tx)
            .await?;
            if count == 6 {
                continue;
            }
            sqlx::query(
                "DELETE FROM character_items
                 WHERE character_id = ? AND container = ?",
            )
            .bind(character_id)
            .bind(container)
            .execute(&mut **tx)
            .await?;
            let offers = generate_shop_offers(container, class_db, level);
            for (slot, item) in offers.iter().enumerate() {
                insert_item_tx(tx, character_id, container, slot as i64, item)
                    .await?;
            }
        }
        Ok(())
    }

    pub async fn ensure_shops(
        &self,
        character_id: i64,
    ) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        let row =
            sqlx::query("SELECT class, level FROM characters WHERE id = ?")
                .bind(character_id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or(StoreError::Game(GameError::BadRequest))?;
        let class_db: i64 = row.try_get("class")?;
        let level: i64 = row.try_get("level")?;
        Self::ensure_shops_tx(&mut tx, character_id, class_db, level).await?;
        tx.commit().await?;
        Ok(())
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

        let mut tx = self.pool.begin().await?;
        let char_row = sqlx::query(
            "SELECT class, level, silver, mushrooms, metal, arcane
             FROM characters WHERE id = ?",
        )
        .bind(character_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::Game(GameError::BadRequest))?;
        let class_db: i64 = char_row.try_get("class")?;
        let level: i64 = char_row.try_get("level")?;
        let silver: i64 = char_row.try_get("silver")?;
        let mushrooms: i64 = char_row.try_get("mushrooms")?;
        let metal: i64 = char_row.try_get("metal")?;
        let arcane: i64 = char_row.try_get("arcane")?;

        Self::ensure_shops_tx(&mut tx, character_id, class_db, level).await?;

        let mut source =
            load_item_tx(&mut tx, character_id, from_container, from_slot)
                .await?
                .ok_or(StoreError::Game(GameError::BadRequest))?;
        if !item_matches_ident(&source, &mv.ident) {
            return Err(StoreError::Game(GameError::BadRequest));
        }

        // Blacksmith pseudo-destination: `<action>` / `-1`.
        if matches!(mv.to_place, 201 | 202 | 203 | 212 | 213) && mv.to_pos == -1
        {
            if !is_player_owned_container(from_container)
                || sf_data::item_slot_for_type(source.item_type).is_none()
            {
                return Err(StoreError::Game(GameError::BadRequest));
            }
            match mv.to_place {
                201 => {
                    delete_item_tx(
                        &mut tx, character_id, from_container, from_slot,
                    )
                    .await?;
                    let (metal_gain, arcane_gain) = dismantle_reward(&source);
                    sqlx::query(
                        "UPDATE characters
                         SET metal = metal + ?, arcane = arcane + ?
                         WHERE id = ?",
                    )
                    .bind(metal_gain)
                    .bind(arcane_gain)
                    .bind(character_id)
                    .execute(&mut *tx)
                    .await?;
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
                    sqlx::query(
                        "UPDATE characters
                         SET metal = ?, arcane = ?, mushrooms = ?
                         WHERE id = ?",
                    )
                    .bind(metal - metal_cost)
                    .bind(arcane - arcane_cost)
                    .bind(mushrooms - mushroom_cost)
                    .bind(character_id)
                    .execute(&mut *tx)
                    .await?;
                    source.gem_type = 1;
                    source.gem_power = 0;
                    delete_item_tx(
                        &mut tx, character_id, from_container, from_slot,
                    )
                    .await?;
                    insert_item_tx(
                        &mut tx, character_id, from_container, from_slot,
                        &source,
                    )
                    .await?;
                }
                _ => unreachable!(),
            }
            tx.commit().await?;
            return Ok(());
        }

        // Potion-use pseudo-destination: `1/0`.
        if mv.to_place == 1 && mv.to_pos == 0 {
            if !is_player_owned_container(from_container) {
                return Err(StoreError::Game(GameError::BadRequest));
            }
            let raw_type = potion_raw_type(&source)
                .ok_or(StoreError::Game(GameError::BadRequest))?;
            let slots: Vec<i64> = sqlx::query_scalar(
                "SELECT slot FROM active_potions WHERE character_id = ?",
            )
            .bind(character_id)
            .fetch_all(&mut *tx)
            .await?;
            let free_slot = (0..3).find(|slot| !slots.contains(slot));
            let Some(free_slot) = free_slot else {
                return Err(StoreError::Game(GameError::BadRequest));
            };
            delete_item_tx(&mut tx, character_id, from_container, from_slot)
                .await?;
            sqlx::query(
                "INSERT INTO active_potions
                 (character_id, slot, raw_type, expires)
                 VALUES (?, ?, ?, 0)",
            )
            .bind(character_id)
            .bind(free_slot)
            .bind(raw_type)
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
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
        let source_is_shop = is_shop_container(from_container);
        let dest_is_shop = is_shop_container(to_container);
        if source_is_shop && dest_is_shop {
            return Err(StoreError::Game(GameError::BadRequest));
        }

        if from_container == "reward" {
            if !is_player_owned_container(to_container) {
                return Err(StoreError::Game(GameError::BadRequest));
            }
            let dest =
                load_item_tx(&mut tx, character_id, to_container, to_slot)
                    .await?;
            if dest.is_some()
                || !validate_item_placement(
                    &source, to_container, to_slot, class_db,
                )
            {
                return Err(StoreError::Game(GameError::BadRequest));
            }
            delete_item_tx(&mut tx, character_id, from_container, from_slot)
                .await?;
            insert_item_tx(
                &mut tx, character_id, to_container, to_slot, &source,
            )
            .await?;
            tx.commit().await?;
            return Ok(());
        }
        if to_container == "reward" {
            return Err(StoreError::Game(GameError::BadRequest));
        }

        if source_is_shop {
            if !is_player_owned_container(to_container) {
                return Err(StoreError::Game(GameError::BadRequest));
            }
            let dest =
                load_item_tx(&mut tx, character_id, to_container, to_slot)
                    .await?;
            if !validate_item_placement(
                &source, to_container, to_slot, class_db,
            ) {
                return Err(StoreError::Game(GameError::BadRequest));
            }
            if source.silver > silver || source.mushrooms > mushrooms {
                return Err(StoreError::Game(GameError::NotEnoughMoney));
            }
            let free_bag_slot = if dest.is_some() {
                let used: Vec<i64> = sqlx::query_scalar(
                    "SELECT slot FROM character_items
                     WHERE character_id = ? AND container = 'bag'",
                )
                .bind(character_id)
                .fetch_all(&mut *tx)
                .await?;
                Some(
                    (0..sf_data::BAG_SLOTS)
                        .find(|slot| !used.contains(slot))
                        .ok_or(StoreError::Game(GameError::InventoryFull))?,
                )
            } else {
                None
            };
            sqlx::query(
                "UPDATE characters SET silver = ?, mushrooms = ? WHERE id = ?",
            )
            .bind(silver - source.silver)
            .bind(mushrooms - source.mushrooms)
            .bind(character_id)
            .execute(&mut *tx)
            .await?;
            delete_item_tx(&mut tx, character_id, from_container, from_slot)
                .await?;
            if let Some(dest_item) = dest {
                delete_item_tx(&mut tx, character_id, to_container, to_slot)
                    .await?;
                let bag_slot = free_bag_slot
                    .ok_or(StoreError::Game(GameError::Internal))?;
                insert_item_tx(
                    &mut tx, character_id, "bag", bag_slot, &dest_item,
                )
                .await?;
            }
            insert_item_tx(
                &mut tx, character_id, to_container, to_slot, &source,
            )
            .await?;
            // Buying an item only re-rolls the purchased shop slot; player
            // inventory items never become shop offers.
            let offers = generate_shop_offers(from_container, class_db, level);
            let replacement = offers
                .get(from_slot as usize)
                .ok_or(StoreError::Game(GameError::BadRequest))?;
            insert_item_tx(
                &mut tx, character_id, from_container, from_slot, replacement,
            )
            .await?;
        } else if dest_is_shop {
            if !is_player_owned_container(from_container) {
                return Err(StoreError::Game(GameError::BadRequest));
            }
            delete_item_tx(&mut tx, character_id, from_container, from_slot)
                .await?;
            let sale = source.silver.max(0);
            sqlx::query(
                "UPDATE characters SET silver = silver + ? WHERE id = ?",
            )
            .bind(sale)
            .bind(character_id)
            .execute(&mut *tx)
            .await?;
        } else {
            if !is_player_owned_container(from_container)
                || !is_player_owned_container(to_container)
            {
                return Err(StoreError::Game(GameError::BadRequest));
            }
            if from_container == to_container && from_slot == to_slot {
                tx.commit().await?;
                return Ok(());
            }
            let dest =
                load_item_tx(&mut tx, character_id, to_container, to_slot)
                    .await?;
            if !validate_item_placement(
                &source, to_container, to_slot, class_db,
            ) {
                return Err(StoreError::Game(GameError::BadRequest));
            }
            if let Some(dest_item) = &dest
                && !validate_item_placement(
                    dest_item, from_container, from_slot, class_db,
                )
            {
                return Err(StoreError::Game(GameError::BadRequest));
            }
            delete_item_tx(&mut tx, character_id, from_container, from_slot)
                .await?;
            if dest.is_some() {
                delete_item_tx(&mut tx, character_id, to_container, to_slot)
                    .await?;
            }
            insert_item_tx(
                &mut tx, character_id, to_container, to_slot, &source,
            )
            .await?;
            if let Some(dest_item) = dest {
                insert_item_tx(
                    &mut tx, character_id, from_container, from_slot,
                    &dest_item,
                )
                .await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }

    /// Inserts a transient reward item into the legendary-dungeon reward
    /// container (`place 401`) for a later `PlayerItemMove:401/...`.
    pub async fn add_reward_item(
        &self,
        character_id: i64,
        item: &ItemInstanceData,
    ) -> Result<i64, StoreError> {
        let mut tx = self.pool.begin().await?;
        let used: Vec<i64> = sqlx::query_scalar(
            "SELECT slot FROM character_items
             WHERE character_id = ? AND container = 'reward'",
        )
        .bind(character_id)
        .fetch_all(&mut *tx)
        .await?;
        let slot = (0..container_slot_limit("reward"))
            .find(|slot| !used.contains(slot))
            .ok_or(StoreError::Game(GameError::BadRequest))?;
        insert_item_tx(&mut tx, character_id, "reward", slot, item).await?;
        tx.commit().await?;
        Ok(slot)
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
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query(
            "SELECT class, level, mushrooms FROM characters WHERE id = ?",
        )
        .bind(character_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::Game(GameError::BadRequest))?;
        let class_db: i64 = row.try_get("class")?;
        let level: i64 = row.try_get("level")?;
        let mushrooms: i64 = row.try_get("mushrooms")?;
        if mushrooms < 1 {
            return Err(StoreError::Game(GameError::NotEnoughMoney));
        }
        Self::ensure_shops_tx(&mut tx, character_id, class_db, level).await?;
        sqlx::query(
            "UPDATE characters SET mushrooms = mushrooms - 1 WHERE id = ?",
        )
        .bind(character_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "DELETE FROM character_items
             WHERE character_id = ? AND container = ?",
        )
        .bind(character_id)
        .bind(container)
        .execute(&mut *tx)
        .await?;
        let offers = generate_shop_offers(container, class_db, level);
        for (slot, item) in offers.iter().enumerate() {
            insert_item_tx(&mut tx, character_id, container, slot as i64, item)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn create_character(
        &self,
        input: NewCharacter,
    ) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        let exists = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM characters WHERE world_id = ? AND lower(name) = lower(?)",
        )
        .bind(input.world_id)
        .bind(&input.name)
        .fetch_one(&mut *tx)
        .await?;
        if exists > 0 {
            return Err(StoreError::Game(GameError::CharacterExists));
        }
        let created_at = now_unix();
        let id = Self::insert_character_tx(
            &mut tx,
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
        )
        .await?;
        tx.commit().await?;
        // Populate the arena roster immediately so a fresh world has
        // opponents available on the first Poll.
        let _ = self.refresh_arena(id, input.world_id, created_at).await?;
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
        let mut tx = self.pool.begin().await?;
        let today: String =
            sqlx::query_scalar("SELECT date('now','localtime')")
                .fetch_one(&mut *tx)
                .await?;
        sqlx::query("INSERT OR IGNORE INTO arenas (character_id) VALUES (?)")
            .bind(character_id)
            .execute(&mut *tx)
            .await?;
        let row = sqlx::query(
            "SELECT next_free_fight, fights_for_xp, enemy1, enemy2, enemy3,
                    enemy_day, enemy_pending
             FROM arenas WHERE character_id = ?",
        )
        .bind(character_id)
        .fetch_one(&mut *tx)
        .await?;
        let next_free_fight: i64 = row.try_get("next_free_fight")?;
        let fights_for_xp: i64 = row.try_get("fights_for_xp")?;
        let current = [
            row.try_get::<i64, _>("enemy1")?,
            row.try_get::<i64, _>("enemy2")?,
            row.try_get::<i64, _>("enemy3")?,
        ];
        let enemy_day: String = row.try_get("enemy_day")?;
        let enemy_pending: i64 = row.try_get("enemy_pending")?;

        let stale = enemy_pending != 0 || enemy_day != today;
        if !stale {
            let nonzero = current.iter().filter(|id| **id != 0).count();
            let valid: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM characters
                 WHERE world_id = ? AND is_bot = 0
                   AND id IN (?, ?, ?)",
            )
            .bind(world_id)
            .bind(current[0])
            .bind(current[1])
            .bind(current[2])
            .fetch_one(&mut *tx)
            .await?;
            let has_opponent: i64 = if nonzero == 0 {
                sqlx::query_scalar(
                    "SELECT COUNT(*) FROM characters
                     WHERE world_id = ? AND id != ? AND is_bot = 0",
                )
                .bind(world_id)
                .bind(character_id)
                .fetch_one(&mut *tx)
                .await?
            } else {
                i64::from(valid as usize == nonzero)
            };
            let must_refresh = if nonzero == 0 {
                has_opponent > 0
            } else {
                valid as usize != nonzero
            };
            if !must_refresh {
                tx.commit().await?;
                return Ok(ArenaData {
                    next_free_fight,
                    fights_for_xp,
                    enemy_ids: current,
                });
            }
        }

        let mut opponents: Vec<i64> = sqlx::query_scalar(
            "SELECT id FROM characters
             WHERE world_id = ? AND id != ? AND is_bot = 0
             ORDER BY abs(level - ?) ASC, honor DESC, id ASC",
        )
        .bind(world_id)
        .bind(character_id)
        .bind(
            sqlx::query_scalar::<_, i64>(
                "SELECT level FROM characters WHERE id = ?",
            )
            .bind(character_id)
            .fetch_one(&mut *tx)
            .await?,
        )
        .fetch_all(&mut *tx)
        .await?;

        let enemies = {
            let mut rng = rand::rng();
            let take = opponents.len().min(3);
            for i in 0..take {
                let j = rng.random_range(i..opponents.len());
                opponents.swap(i, j);
            }
            let mut out = [0i64; 3];
            for (idx, id) in opponents.into_iter().take(3).enumerate() {
                out[idx] = id;
            }
            out
        };
        sqlx::query(
            "UPDATE arenas
             SET enemy1 = ?, enemy2 = ?, enemy3 = ?,
                 enemy_day = ?, enemy_pending = 0
             WHERE character_id = ?",
        )
        .bind(enemies[0])
        .bind(enemies[1])
        .bind(enemies[2])
        .bind(&today)
        .bind(character_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(ArenaData {
            next_free_fight,
            fights_for_xp,
            enemy_ids: enemies,
        })
    }

    pub async fn character_id_by_ident(
        &self,
        world_id: i64,
        ident: &str,
    ) -> Result<Option<i64>, StoreError> {
        let found = if let Ok(id) = ident.parse::<i64>() {
            sqlx::query_scalar::<_, i64>(
                "SELECT id FROM characters WHERE world_id = ? AND id = ?",
            )
            .bind(world_id)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
        } else {
            sqlx::query_scalar::<_, i64>(
                "SELECT id FROM characters WHERE world_id = ? AND lower(name) = lower(?)",
            )
            .bind(world_id)
            .bind(ident)
            .fetch_optional(&self.pool)
            .await?
        };
        Ok(found)
    }

    pub async fn apply_arena_fight(
        &self,
        update: &ArenaFightUpdate,
    ) -> Result<ArenaFightApplied, StoreError> {
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query(
            "SELECT c.silver, c.mushrooms, c.honor, c.level, c.experience,
                    COALESCE(a.next_free_fight, 0) AS next_free_fight,
                    COALESCE(a.fights_for_xp, 0) AS fights_for_xp
             FROM characters c
             LEFT JOIN arenas a ON a.character_id = c.id
             WHERE c.id = ? AND c.world_id = ?",
        )
        .bind(update.player_id)
        .bind(update.world_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::NotFound)?;
        let silver: i64 = row.try_get("silver")?;
        let mushrooms: i64 = row.try_get("mushrooms")?;
        let honor: i64 = row.try_get("honor")?;
        let level: i64 = row.try_get("level")?;
        let experience: i64 = row.try_get("experience")?;
        let next_free_fight: i64 = row.try_get("next_free_fight")?;
        let fights_for_xp: i64 = row.try_get("fights_for_xp")?;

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
            &mut tx, update.world_id, update.player_id, honor,
        )
        .await?;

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

        sqlx::query(
            "UPDATE characters
             SET silver = ?, mushrooms = ?, honor = ?, level = ?, experience = ?
             WHERE id = ?",
        )
        .bind(new_silver)
        .bind(mushrooms - mushrooms_spent)
        .bind(new_honor)
        .bind(new_level)
        .bind(new_experience)
        .bind(update.player_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE characters
             SET honor = max(0, honor + ?)
             WHERE id = ? AND world_id = ?",
        )
        .bind(update.opponent_honor_change)
        .bind(update.opponent_id)
        .bind(update.world_id)
        .execute(&mut *tx)
        .await?;

        let fights_for_xp = if update.increment_fights_for_xp {
            (fights_for_xp + 1).min(10)
        } else {
            fights_for_xp
        };
        sqlx::query(
            "UPDATE arenas
             SET next_free_fight = ?, fights_for_xp = ?, enemy_pending = 1
             WHERE character_id = ?",
        )
        .bind(update.next_free_fight)
        .bind(fights_for_xp)
        .bind(update.player_id)
        .execute(&mut *tx)
        .await?;

        let rank_post = Self::world_rank_with_honor(
            &mut tx, update.world_id, update.player_id, new_honor,
        )
        .await?;
        tx.commit().await?;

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
    }

    async fn world_rank_with_honor(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        world_id: i64,
        player_id: i64,
        honor: i64,
    ) -> Result<i64, StoreError> {
        let rank: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM characters x
             WHERE x.world_id = ? AND x.is_bot = 0
               AND (x.honor > ? OR (x.honor = ? AND x.id <= ?))",
        )
        .bind(world_id)
        .bind(honor)
        .bind(honor)
        .bind(player_id)
        .fetch_one(&mut **tx)
        .await?;
        Ok(rank)
    }

    pub async fn find_login(
        &self,
        world_id: i64,
        name: &str,
    ) -> Result<Option<LoginRecord>, StoreError> {
        let row = sqlx::query(
            "SELECT id, world_id, name, pw_hash, crypto_key
             FROM characters
             WHERE world_id = ? AND is_bot = 0 AND lower(name) = lower(?)",
        )
        .bind(world_id)
        .bind(name)
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        Ok(Some(LoginRecord {
            id: row.try_get("id")?,
            world_id: row.try_get("world_id")?,
            name: row.try_get("name")?,
            pw_hash: row.try_get("pw_hash")?,
            crypto_key: row.try_get("crypto_key")?,
        }))
    }

    pub async fn create_session(
        &self,
        record: &LoginRecord,
    ) -> Result<Session, StoreError> {
        let now = now_unix();
        let expires_at = now + 60 * 60 * 24 * 30;
        for _ in 0..8 {
            let session_id = random_session_token();
            let crypto_id = random_crypto_id();
            let result = sqlx::query(
                "INSERT INTO sessions
                 (world_id, character_id, session_id, crypto_id, login_count, created_at, expires_at)
                 VALUES (?, ?, ?, ?, 1, ?, ?)",
            )
            .bind(record.world_id)
            .bind(record.id)
            .bind(&session_id)
            .bind(&crypto_id)
            .bind(now)
            .bind(expires_at)
            .execute(&self.pool)
            .await;
            match result {
                Ok(_) => {
                    return Ok(Session {
                        player_id: record.id,
                        world_id: record.world_id,
                        session_id,
                        crypto_id,
                        crypto_key: record.crypto_key.clone(),
                        login_count: 1,
                    });
                }
                Err(_) => continue,
            }
        }
        Err(StoreError::Db(sqlx::Error::Protocol(
            "failed to allocate unique session".into(),
        )))
    }

    pub async fn session_by_crypto_id(
        &self,
        world_id: i64,
        crypto_id: &str,
    ) -> Result<Option<Session>, StoreError> {
        let row = sqlx::query(
            "SELECT s.character_id, s.world_id, s.session_id, s.crypto_id,
                    s.login_count, s.expires_at, c.crypto_key
             FROM sessions s
             JOIN characters c ON c.id = s.character_id
             WHERE s.world_id = ? AND s.crypto_id = ?",
        )
        .bind(world_id)
        .bind(crypto_id)
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let expires_at: i64 = row.try_get("expires_at")?;
        if expires_at < now_unix() {
            return Ok(None);
        }
        Ok(Some(Session {
            player_id: row.try_get("character_id")?,
            world_id: row.try_get("world_id")?,
            session_id: row.try_get("session_id")?,
            crypto_id: row.try_get("crypto_id")?,
            crypto_key: row.try_get("crypto_key")?,
            login_count: row.try_get("login_count")?,
        }))
    }

    pub async fn delete_character(&self, id: i64) -> Result<(), StoreError> {
        sqlx::query("DELETE FROM characters WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn load_poll_snapshot(
        &self,
        character_id: i64,
    ) -> Result<PollSnapshot, StoreError> {
        let row = sqlx::query(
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
             WHERE c.id = ?",
        )
        .bind(character_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(StoreError::NotFound)?;

        let get =
            |name: &str| -> Result<i64, StoreError> { Ok(row.try_get(name)?) };
        let quest = |prefix: &str| -> Result<QuestData, StoreError> {
            Ok(QuestData {
                flavor1: get(&format!("{prefix}_f1"))?,
                flavor2: get(&format!("{prefix}_f2"))?,
                monster: get(&format!("{prefix}_monster"))?,
                location: get(&format!("{prefix}_location"))?,
                length: get(&format!("{prefix}_length"))?,
                xp: get(&format!("{prefix}_xp"))?,
                silver: get(&format!("{prefix}_silver"))?,
                mushrooms: get(&format!("{prefix}_mushrooms"))?,
                item: {
                    let col = format!("{prefix}_item");
                    row.try_get::<Option<i64>, _>(col.as_str())?
                },
            })
        };

        let exp_json: String = row.try_get("expeditions_json")?;
        let mut expeditions = Vec::new();
        if let Ok(values) = serde_json::from_str::<serde_json::Value>(&exp_json)
            && let Some(arr) = values.as_array()
        {
            for item in arr {
                expeditions.push(ExpeditionData {
                    target: item
                        .get("target")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0),
                    alu_sec: item
                        .get("alu_sec")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0),
                    location_1: item
                        .get("location_1")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0),
                    location_2: item
                        .get("location_2")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0),
                });
            }
        }

        let active_target: Option<i64> = row.try_get("ae_target")?;
        let active_expedition =
            active_target.map(|target| ActiveExpeditionData {
                current_floor: row.try_get("ae_current_floor").unwrap_or(1),
                floor_stage: row.try_get("ae_floor_stage").unwrap_or(1),
                target,
                target_current: row.try_get("ae_target_current").unwrap_or(0),
                target_amount: row.try_get("ae_target_amount").unwrap_or(0),
                item1: row.try_get("ae_item1").unwrap_or(None),
                item2: row.try_get("ae_item2").unwrap_or(None),
                item3: row.try_get("ae_item3").unwrap_or(None),
                item4: row.try_get("ae_item4").unwrap_or(None),
                heroism: row.try_get("ae_heroism").unwrap_or(0),
                boss_id: row.try_get("ae_boss_id").unwrap_or(100),
                encounter1: row.try_get("ae_encounter1").unwrap_or(0),
                encounter2: row.try_get("ae_encounter2").unwrap_or(0),
                encounter3: row.try_get("ae_encounter3").unwrap_or(0),
                encounter4: row.try_get("ae_encounter4").unwrap_or(0),
                reward1_type: row.try_get("ae_r1t").unwrap_or(0),
                reward1_amount: row.try_get("ae_r1a").unwrap_or(0),
                reward2_type: row.try_get("ae_r2t").unwrap_or(0),
                reward2_amount: row.try_get("ae_r2a").unwrap_or(0),
                reward3_type: row.try_get("ae_r3t").unwrap_or(0),
                reward3_amount: row.try_get("ae_r3a").unwrap_or(0),
            });

        let items_json: String = row.try_get("items_json")?;
        let mut items = Vec::new();
        if let Ok(values) =
            serde_json::from_str::<serde_json::Value>(&items_json)
            && let Some(arr) = values.as_array()
        {
            for item in arr {
                let get_i = |name: &str| {
                    item.get(name).and_then(|v| v.as_i64()).unwrap_or(0)
                };
                items.push(ItemInstanceData {
                    id: get_i("id"),
                    container: item
                        .get("container")
                        .and_then(|v| v.as_str())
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
                name: row.try_get("name")?,
                mail: row.try_get("mail")?,
                class: get("class")?,
                race: get("race")?,
                gender: get("gender")?,
                level: get("level")?,
                experience: get("experience")?,
                honor: get("honor")?,
                silver: get("silver")?,
                mushrooms: get("mushrooms")?,
                description: row.try_get("description")?,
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
                mouth: row.try_get::<i64, _>("mouth")? as i32,
                hair: row.try_get::<i64, _>("hair")? as i32,
                brows: row.try_get::<i64, _>("brows")? as i32,
                eyes: row.try_get::<i64, _>("eyes")? as i32,
                beards: row.try_get::<i64, _>("beards")? as i32,
                nose: row.try_get::<i64, _>("nose")? as i32,
                ears: row.try_get::<i64, _>("ears")? as i32,
                extra: row.try_get::<i64, _>("extra")? as i32,
                horns: row.try_get::<i64, _>("horns")? as i32,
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
            quests: [quest("q1")?, quest("q2")?, quest("q3")?],
            expeditions,
            active_expedition,
            settings: SettingsData {
                lang: row.try_get("lang")?,
                quest_pref: row.try_get("quest_pref")?,
            },
            active_potions: [get("potion1")?, get("potion2")?, get("potion3")?],
            items,
        })
    }

    pub async fn set_tutorial(
        &self,
        character_id: i64,
        status: i64,
    ) -> Result<(), StoreError> {
        sqlx::query("UPDATE characters SET tutorial_status = ? WHERE id = ?")
            .bind(status)
            .bind(character_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn set_description(
        &self,
        character_id: i64,
        description: &str,
    ) -> Result<(), StoreError> {
        sqlx::query("UPDATE characters SET description = ? WHERE id = ?")
            .bind(description)
            .bind(character_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn set_face(
        &self,
        character_id: i64,
        race: i64,
        gender: i64,
        portrait: &Portrait,
    ) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        let mushrooms: i64 =
            sqlx::query_scalar("SELECT mushrooms FROM characters WHERE id = ?")
                .bind(character_id)
                .fetch_one(&mut *tx)
                .await?;
        if mushrooms < 1 {
            return Err(StoreError::Game(GameError::NotEnoughMoney));
        }
        sqlx::query(
            "UPDATE characters SET race = ?, gender = ?, mushrooms = mushrooms - 1 WHERE id = ?",
        )
        .bind(race)
        .bind(gender)
        .bind(character_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE portraits SET mouth = ?, hair = ?, brows = ?, eyes = ?, beards = ?,
             nose = ?, ears = ?, extra = ?, horns = ? WHERE character_id = ?",
        )
        .bind(portrait.mouth)
        .bind(portrait.hair)
        .bind(portrait.eyebrows)
        .bind(portrait.eyes)
        .bind(portrait.beard)
        .bind(portrait.nose)
        .bind(portrait.ears)
        .bind(portrait.extra)
        .bind(portrait.horns)
        .bind(character_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn buy_mount(
        &self,
        character_id: i64,
        mount: i64,
        now: i64,
    ) -> Result<(), StoreError> {
        let (silver_cost, mushroom_cost) = sf_domain::mount_cost(mount)
            .map_err(|_| StoreError::Game(GameError::BadRequest))?;
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query(
            "SELECT silver, mushrooms, mount, mount_end FROM characters WHERE id = ?",
        )
        .bind(character_id)
        .fetch_one(&mut *tx)
        .await?;
        let silver: i64 = row.try_get("silver")?;
        let mushrooms: i64 = row.try_get("mushrooms")?;
        let current_mount: i64 = row.try_get("mount")?;
        let current_end: i64 = row.try_get("mount_end")?;
        if silver < silver_cost || mushrooms < mushroom_cost {
            return Err(StoreError::Game(GameError::NotEnoughMoney));
        }
        let mount_end = if mount != current_mount || current_end < now {
            now + sf_data::MOUNT_DURATION_SECS
        } else {
            current_end + sf_data::MOUNT_DURATION_SECS
        };
        sqlx::query(
            "UPDATE characters SET silver = ?, mushrooms = ?, mount = ?, mount_end = ? WHERE id = ?",
        )
        .bind(silver - silver_cost)
        .bind(mushrooms - mushroom_cost)
        .bind(mount)
        .bind(mount_end)
        .bind(character_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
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
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query(
            "SELECT c.silver,
                    at.strength, at.dexterity, at.intelligence,
                    at.stamina, at.luck,
                    at.bought_strength, at.bought_dexterity,
                    at.bought_intelligence, at.bought_stamina,
                    at.bought_luck
             FROM characters c
             JOIN character_attributes at ON at.character_id = c.id
             WHERE c.id = ?",
        )
        .bind(character_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::Game(GameError::BadRequest))?;
        let silver: i64 = row.try_get("silver")?;
        let mut attributes = [
            row.try_get::<i64, _>("strength")?,
            row.try_get::<i64, _>("dexterity")?,
            row.try_get::<i64, _>("intelligence")?,
            row.try_get::<i64, _>("stamina")?,
            row.try_get::<i64, _>("luck")?,
        ];
        let mut bought = [
            row.try_get::<i64, _>("bought_strength")?,
            row.try_get::<i64, _>("bought_dexterity")?,
            row.try_get::<i64, _>("bought_intelligence")?,
            row.try_get::<i64, _>("bought_stamina")?,
            row.try_get::<i64, _>("bought_luck")?,
        ];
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
        sqlx::query("UPDATE characters SET silver = ? WHERE id = ?")
            .bind(silver - cost)
            .bind(character_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "UPDATE character_attributes
             SET strength = ?, dexterity = ?, intelligence = ?,
                 stamina = ?, luck = ?,
                 bought_strength = ?, bought_dexterity = ?,
                 bought_intelligence = ?, bought_stamina = ?,
                 bought_luck = ?
             WHERE character_id = ?",
        )
        .bind(attributes[0])
        .bind(attributes[1])
        .bind(attributes[2])
        .bind(attributes[3])
        .bind(attributes[4])
        .bind(bought[0])
        .bind(bought[1])
        .bind(bought[2])
        .bind(bought[3])
        .bind(bought[4])
        .bind(character_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub fn roll_shell_game_win() -> bool {
        rand::rng().random_range(0..3) == 0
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
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query("SELECT silver FROM characters WHERE id = ?")
            .bind(character_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(StoreError::Game(GameError::BadRequest))?;
        let silver: i64 = row.try_get("silver")?;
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
        sqlx::query("UPDATE characters SET silver = ? WHERE id = ?")
            .bind(new_silver)
            .bind(character_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(delta)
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
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query("SELECT mushrooms FROM characters WHERE id = ?")
            .bind(character_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(StoreError::Game(GameError::BadRequest))?;
        let mushrooms: i64 = row.try_get("mushrooms")?;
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
        sqlx::query("UPDATE characters SET mushrooms = ? WHERE id = ?")
            .bind(new_mushrooms)
            .bind(character_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(delta)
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
        let mut tx = self.pool.begin().await?;
        let row =
            sqlx::query("SELECT typ FROM activities WHERE character_id = ?")
                .bind(character_id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or(StoreError::Game(GameError::BadRequest))?;
        let typ: i64 = row.try_get("typ")?;
        if typ != 0 {
            return Err(StoreError::Game(GameError::StillBusy));
        }
        sqlx::query(
            "UPDATE activities
             SET typ = 1, sub_type = ?, started = ?, busy_until = ?
             WHERE character_id = ?",
        )
        .bind(hours)
        .bind(now)
        .bind(busy_until)
        .bind(character_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn stop_work(&self, character_id: i64) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        let row =
            sqlx::query("SELECT typ FROM activities WHERE character_id = ?")
                .bind(character_id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or(StoreError::Game(GameError::BadRequest))?;
        let typ: i64 = row.try_get("typ")?;
        if typ != 1 {
            return Err(StoreError::Game(GameError::NotWorking));
        }
        sqlx::query(
            "UPDATE activities
             SET typ = 0, sub_type = 0, started = 0, busy_until = 0
             WHERE character_id = ?",
        )
        .bind(character_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn finish_work(
        &self,
        character_id: i64,
        now: i64,
    ) -> Result<i64, StoreError> {
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query(
            "SELECT a.typ, a.sub_type, a.busy_until, c.level
             FROM characters c
             JOIN activities a ON a.character_id = c.id
             WHERE c.id = ?",
        )
        .bind(character_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::Game(GameError::BadRequest))?;
        let typ: i64 = row.try_get("typ")?;
        if typ != 1 {
            return Err(StoreError::Game(GameError::NotWorking));
        }
        let busy_until: i64 = row.try_get("busy_until")?;
        if busy_until > now {
            return Err(StoreError::Game(GameError::StillBusy));
        }
        let hours: i64 = row.try_get("sub_type")?;
        if !(1..=10).contains(&hours) {
            return Err(StoreError::Game(GameError::BadRequest));
        }
        let level: i64 = row.try_get("level")?;
        let reward = sf_data::guard_wage_per_hour(level)
            .checked_mul(hours)
            .ok_or(StoreError::Game(GameError::BadRequest))?;
        sqlx::query(
            "UPDATE activities
             SET typ = 0, sub_type = 0, started = 0, busy_until = 0
             WHERE character_id = ?",
        )
        .bind(character_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE characters SET silver = silver + ? WHERE id = ?")
            .bind(reward)
            .bind(character_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(reward)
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
        let mut tx = self.pool.begin().await?;
        refresh_tavern_daily_tx(&mut tx, character_id, now).await?;
        let row = sqlx::query(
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
             WHERE c.id = ?",
        )
        .bind(character_id)
        .fetch_one(&mut *tx)
        .await?;
        let typ: i64 = row.try_get("typ")?;
        if typ != 0 {
            return Err(StoreError::Game(GameError::StillBusy));
        }
        let mount: i64 = row.try_get("mount")?;
        let mount_end: i64 = row.try_get("mount_end")?;
        let factor = sf_data::effective_mount(mount, mount_end, now);
        let (base_len, quest_item) = match quest {
            1 => (
                row.try_get::<i64, _>("ql1")?,
                row.try_get::<Option<i64>, _>("qi1")?,
            ),
            2 => (
                row.try_get::<i64, _>("ql2")?,
                row.try_get::<Option<i64>, _>("qi2")?,
            ),
            3 => (
                row.try_get::<i64, _>("ql3")?,
                row.try_get::<Option<i64>, _>("qi3")?,
            ),
            _ => return Err(StoreError::Game(GameError::BadRequest)),
        };
        if !overwrite_inv && quest_item.is_some() {
            let used: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM character_items
                 WHERE character_id = ? AND container = 'bag'
                   AND slot >= 0 AND slot < ?",
            )
            .bind(character_id)
            .bind(sf_data::BAG_SLOTS)
            .fetch_one(&mut *tx)
            .await?;
            if used >= sf_data::BAG_SLOTS {
                return Err(StoreError::Game(GameError::InventoryFull));
            }
        }
        let length = (base_len as f32 * factor).ceil().max(0.0) as i64;
        let tfa: i64 = row.try_get("tfa")?;
        if tfa < length {
            return Err(StoreError::Game(GameError::NotEnoughAdventure));
        }
        sqlx::query(
            "UPDATE activities SET typ = 2, sub_type = ?, started = ?, busy_until = ? WHERE character_id = ?",
        )
        .bind(quest)
        .bind(now)
        .bind(now + length)
        .bind(character_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE taverns SET tfa = max(0, tfa - ?) WHERE character_id = ?",
        )
        .bind(length)
        .bind(character_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn stop_quest(
        &self,
        character_id: i64,
    ) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        let row =
            sqlx::query("SELECT typ FROM activities WHERE character_id = ?")
                .bind(character_id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or(StoreError::Game(GameError::BadRequest))?;
        let typ: i64 = row.try_get("typ")?;
        if typ != 2 {
            return Err(StoreError::Game(GameError::NotOnQuest));
        }
        sqlx::query(
            "UPDATE activities
             SET typ = 0, sub_type = 0, started = 0, busy_until = 0
             WHERE character_id = ?",
        )
        .bind(character_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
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
        let mut tx = self.pool.begin().await?;
        refresh_tavern_daily_tx(&mut tx, character_id, now).await?;
        let row = sqlx::query(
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
             WHERE c.id = ?",
        )
        .bind(character_id)
        .fetch_one(&mut *tx)
        .await?;
        let typ: i64 = row.try_get("typ")?;
        if typ != 2 {
            return Err(StoreError::Game(GameError::NotOnQuest));
        }
        let busy_until: i64 = row.try_get("busy_until")?;
        let remaining = (busy_until - now).max(0);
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
                    let mushrooms: i64 = row.try_get("mushrooms")?;
                    if mushrooms < cost {
                        return Err(StoreError::Game(
                            GameError::NotEnoughCoins,
                        ));
                    }
                    sqlx::query(
                        "UPDATE characters SET mushrooms = mushrooms - ? WHERE id = ?",
                    )
                    .bind(cost)
                    .bind(character_id)
                    .execute(&mut *tx)
                    .await?;
                }
            }
            QuestSkip::Quicksand => {
                if remaining > 0 {
                    let quicksand: i64 = row.try_get("quicksand")?;
                    if quicksand < 1 {
                        return Err(StoreError::Game(GameError::BadRequest));
                    }
                    sqlx::query(
                        "UPDATE taverns SET quicksand = quicksand - 1 WHERE character_id = ?",
                    )
                    .bind(character_id)
                    .execute(&mut *tx)
                    .await?;
                }
            }
        }
        let sub_type: i64 = row.try_get("sub_type")?;
        let prefix = match sub_type {
            1 => "q1",
            2 => "q2",
            3 => "q3",
            _ => return Err(StoreError::Game(GameError::BadRequest)),
        };
        let location: i64 = {
            let col = format!("{prefix}_loc");
            row.try_get(col.as_str())?
        };
        let monster: i64 = {
            let col = format!("{prefix}_mon");
            row.try_get(col.as_str())?
        };
        let xp: i64 = {
            let col = format!("{prefix}_xp");
            row.try_get(col.as_str())?
        };
        let silver: i64 = {
            let col = format!("{prefix}_silver");
            row.try_get(col.as_str())?
        };
        let mushrooms: i64 = {
            let col = format!("{prefix}_mush");
            row.try_get(col.as_str())?
        };
        let level: i64 = row.try_get("level")?;
        let experience: i64 = row.try_get("experience")?;
        let class: i64 = row.try_get("class")?;
        let item_col = format!("{prefix}_item");
        let item_template_id =
            row.try_get::<Option<i64>, _>(item_col.as_str())?;
        let (new_level, new_xp) =
            sf_domain::apply_experience(level, experience, xp);
        let honor = 10;
        sqlx::query(
            "UPDATE activities SET typ = 0, sub_type = 0, started = 0, busy_until = 0 WHERE character_id = ?",
        )
        .bind(character_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE characters SET silver = silver + ?, mushrooms = mushrooms + ?,
             honor = honor + ?, level = ?, experience = ? WHERE id = ?",
        )
        .bind(silver)
        .bind(mushrooms)
        .bind(honor)
        .bind(new_level)
        .bind(new_xp)
        .bind(character_id)
        .execute(&mut *tx)
        .await?;
        let mut item_lost = false;
        if let Some(template_id) = item_template_id
            && let Some(template) = sf_data::item_template(template_id)
        {
            let used_rows = sqlx::query(
                "SELECT slot FROM character_items WHERE character_id = ? AND container = 'bag'",
            )
            .bind(character_id)
            .fetch_all(&mut *tx)
            .await?;
            let used: Vec<i64> = used_rows
                .into_iter()
                .map(|row| row.try_get("slot"))
                .collect::<Result<_, _>>()?;
            let free =
                (0..sf_data::BAG_SLOTS).find(|slot| !used.contains(slot));
            if let Some(slot) = free {
                let item =
                    sf_domain::item_instance_from_template(template, class);
                insert_item_tx(&mut tx, character_id, "bag", slot, &item)
                    .await?;
            } else {
                item_lost = true;
            }
        }
        for slot in 1..=3 {
            let offer = roll_quest_offer(new_level, class);
            sqlx::query(
                "UPDATE quests SET flavor1 = 1, flavor2 = 1, monster = ?, location = ?,
                 length = ?, xp = ?, silver = ?, mushrooms = ?, item = ?
                 WHERE character_id = ? AND slot = ?",
            )
            .bind(offer.monster)
            .bind(offer.location)
            .bind(offer.length)
            .bind(offer.xp)
            .bind(offer.silver)
            .bind(offer.mushrooms)
            .bind(offer.item)
            .bind(character_id)
            .bind(slot)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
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
    }

    pub async fn refresh_tavern_daily(
        &self,
        character_id: i64,
        now: i64,
    ) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        refresh_tavern_daily_tx(&mut tx, character_id, now).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn start_expedition(
        &self,
        character_id: i64,
        expedition_index: i64,
        now: i64,
    ) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query(
            "SELECT c.mount, c.mount_end, a.typ, t.tfa,
                    e.target, e.alu_sec, e.location_1, e.location_2
             FROM characters c
             JOIN activities a ON a.character_id = c.id
             JOIN taverns t ON t.character_id = c.id
             JOIN expeditions e ON e.character_id = c.id
             WHERE c.id = ?
             ORDER BY e.id
             LIMIT 1 OFFSET ?",
        )
        .bind(character_id)
        .bind(expedition_index.saturating_sub(1).max(0))
        .fetch_one(&mut *tx)
        .await?;
        let typ: i64 = row.try_get("typ")?;
        if typ != 0 {
            return Err(StoreError::Game(GameError::StillBusy));
        }
        let mount: i64 = row.try_get("mount")?;
        let mount_end: i64 = row.try_get("mount_end")?;
        let factor = sf_data::effective_mount(mount, mount_end, now);
        let alu_sec: i64 = row.try_get("alu_sec")?;
        let length = (alu_sec as f32 * factor).ceil().max(0.0) as i64;
        let tfa: i64 = row.try_get("tfa")?;
        if tfa < length {
            return Err(StoreError::Game(GameError::StillBusy));
        }
        let target: i64 = row.try_get("target")?;
        sqlx::query("DELETE FROM active_expeditions WHERE character_id = ?")
            .bind(character_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO active_expeditions
             (character_id, target, encounter1, encounter2, encounter3, encounter4,
              boss_id, floor_stage)
             VALUES (?, ?, 1, 1, 1, 1, 100, 1)",
        )
        .bind(character_id)
        .bind(target)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE activities SET typ = 3, sub_type = ?, started = ?, busy_until = ? WHERE character_id = ?",
        )
        .bind(expedition_index)
        .bind(now)
        .bind(now + length)
        .bind(character_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE taverns SET tfa = max(0, tfa - ?) WHERE character_id = ?",
        )
        .bind(length)
        .bind(character_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn update_settings(
        &self,
        character_id: i64,
        lang: Option<&str>,
        quest_pref: Option<&str>,
    ) -> Result<(), StoreError> {
        if let Some(lang) = lang {
            sqlx::query("UPDATE settings SET lang = ? WHERE character_id = ?")
                .bind(lang)
                .bind(character_id)
                .execute(&self.pool)
                .await?;
        }
        if let Some(pref) = quest_pref {
            sqlx::query(
                "UPDATE settings SET quest_pref = ? WHERE character_id = ?",
            )
            .bind(pref)
            .bind(character_id)
            .execute(&self.pool)
            .await?;
        }
        Ok(())
    }

    pub async fn player_hof_by_name(
        &self,
        world_id: i64,
        name: &str,
    ) -> Result<Vec<HofEntry>, StoreError> {
        let row = sqlx::query(
            "SELECT c.id, c.name, c.level, c.honor, c.class,
                    (SELECT g.name FROM guild_members gm
                     JOIN guilds g ON g.id = gm.guild_id
                     WHERE gm.character_id = c.id) AS guild,
                    (SELECT COUNT(*) FROM characters x
                     WHERE x.world_id = c.world_id
                       AND (x.honor > c.honor OR (x.honor = c.honor AND x.id <= c.id))) AS rank
             FROM characters c
             WHERE c.world_id = ? AND c.is_bot = 0 AND lower(c.name) = lower(?)",
        )
        .bind(world_id)
        .bind(name)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row
            .map(|r| {
                Ok::<_, sqlx::Error>(HofEntry {
                    rank: r.try_get("rank")?,
                    name: r.try_get("name")?,
                    guild: r
                        .try_get::<Option<String>, _>("guild")?
                        .unwrap_or_default(),
                    level: r.try_get("level")?,
                    honor: r.try_get("honor")?,
                    class: r.try_get("class")?,
                })
            })
            .transpose()?
            .into_iter()
            .collect())
    }

    pub async fn player_hof_page(
        &self,
        world_id: i64,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<HofEntry>, StoreError> {
        let rows = sqlx::query(
            "SELECT c.name, c.level, c.honor, c.class,
                    (SELECT g.name FROM guild_members gm
                     JOIN guilds g ON g.id = gm.guild_id
                     WHERE gm.character_id = c.id) AS guild
             FROM characters c
             WHERE c.world_id = ? AND c.is_bot = 0
             ORDER BY c.honor DESC, c.id ASC
             LIMIT ? OFFSET ?",
        )
        .bind(world_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .enumerate()
            .map(|(idx, r)| {
                Ok(HofEntry {
                    rank: offset + idx as i64 + 1,
                    name: r.try_get("name")?,
                    guild: r
                        .try_get::<Option<String>, _>("guild")?
                        .unwrap_or_default(),
                    level: r.try_get("level")?,
                    honor: r.try_get("honor")?,
                    class: r.try_get("class")?,
                })
            })
            .collect()
    }

    pub async fn group_hof(
        &self,
        world_id: i64,
        offset: i64,
        limit: i64,
    ) -> Result<(i64, Vec<GroupHofEntry>), StoreError> {
        let max_rank: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM guilds WHERE world_id = ?",
        )
        .bind(world_id)
        .fetch_one(&self.pool)
        .await?;
        let rows = sqlx::query(
            "SELECT g.name, c.name AS leader, g.honor,
                    (SELECT COUNT(*) FROM guild_members gm2 WHERE gm2.guild_id = g.id) AS member_count,
                    g.attacking IS NOT NULL AS attacking
             FROM guilds g
             JOIN guild_members gm ON gm.guild_id = g.id AND gm.rank = 3
             JOIN characters c ON c.id = gm.character_id
             WHERE g.world_id = ?
             ORDER BY g.honor DESC, g.id ASC
             LIMIT ? OFFSET ?",
        )
        .bind(world_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;
        let entries = rows
            .into_iter()
            .enumerate()
            .map(|(idx, r)| {
                Ok(GroupHofEntry {
                    rank: offset + idx as i64 + 1,
                    name: r.try_get("name")?,
                    leader: r.try_get("leader")?,
                    member_count: r.try_get("member_count")?,
                    honor: r.try_get("honor")?,
                    attacking: r.try_get::<i64, _>("attacking")? != 0,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()?;
        Ok((max_rank, entries))
    }
}

impl Store {
    pub async fn list_worlds(&self) -> Result<Vec<(i64, String)>, StoreError> {
        let rows = sqlx::query("SELECT id, ident FROM worlds ORDER BY id")
            .fetch_all(&self.pool)
            .await?;
        let mut worlds = Vec::with_capacity(rows.len());
        for row in rows {
            worlds.push((row.try_get("id")?, row.try_get("ident")?));
        }
        Ok(worlds)
    }

    pub async fn world_counts(
        &self,
        world_id: i64,
    ) -> Result<(i64, i64), StoreError> {
        let characters = sqlx::query_scalar(
            "SELECT COUNT(*) FROM characters WHERE world_id = ? AND is_bot = 0",
        )
        .bind(world_id)
        .fetch_one(&self.pool)
        .await?;
        let guilds = sqlx::query_scalar(
            "SELECT COUNT(*) FROM guilds WHERE world_id = ?",
        )
        .bind(world_id)
        .fetch_one(&self.pool)
        .await?;
        Ok((characters, guilds))
    }
}
