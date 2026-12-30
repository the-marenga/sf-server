CREATE TABLE worlds (
    id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
    ident TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL
);

CREATE TABLE characters (
    id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
    world_id INTEGER NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    mail TEXT NOT NULL,
    pw_hash TEXT NOT NULL,
    class INTEGER NOT NULL,
    race INTEGER NOT NULL,
    gender INTEGER NOT NULL,
    level INTEGER NOT NULL DEFAULT 1,
    experience INTEGER NOT NULL DEFAULT 0,
    honor INTEGER NOT NULL DEFAULT 300,
    silver INTEGER NOT NULL DEFAULT 100,
    mushrooms INTEGER NOT NULL DEFAULT 30,
    description TEXT NOT NULL DEFAULT '',
    mount INTEGER NOT NULL DEFAULT 0,
    mount_end INTEGER NOT NULL DEFAULT 0,
    tutorial_status INTEGER NOT NULL DEFAULT 0,
    crypto_key TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    is_bot INTEGER NOT NULL DEFAULT 0,
    metal INTEGER NOT NULL DEFAULT 0,
    arcane INTEGER NOT NULL DEFAULT 0,
    UNIQUE(world_id, name)
);

CREATE INDEX characters_world_name
    ON characters(world_id, name COLLATE NOCASE);
CREATE INDEX characters_hof
    ON characters(world_id, honor DESC, id ASC);

CREATE TABLE character_attributes (
    character_id INTEGER PRIMARY KEY NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    strength INTEGER NOT NULL DEFAULT 0,
    dexterity INTEGER NOT NULL DEFAULT 0,
    intelligence INTEGER NOT NULL DEFAULT 0,
    stamina INTEGER NOT NULL DEFAULT 0,
    luck INTEGER NOT NULL DEFAULT 0,
    bought_strength INTEGER NOT NULL DEFAULT 0,
    bought_dexterity INTEGER NOT NULL DEFAULT 0,
    bought_intelligence INTEGER NOT NULL DEFAULT 0,
    bought_stamina INTEGER NOT NULL DEFAULT 0,
    bought_luck INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE portraits (
    character_id INTEGER PRIMARY KEY NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    mouth INTEGER NOT NULL DEFAULT 1,
    hair INTEGER NOT NULL DEFAULT 1,
    brows INTEGER NOT NULL DEFAULT 1,
    eyes INTEGER NOT NULL DEFAULT 1,
    beards INTEGER NOT NULL DEFAULT 1,
    nose INTEGER NOT NULL DEFAULT 1,
    ears INTEGER NOT NULL DEFAULT 1,
    extra INTEGER NOT NULL DEFAULT 1,
    horns INTEGER NOT NULL DEFAULT 1,
    influencer INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE activities (
    character_id INTEGER PRIMARY KEY NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    typ INTEGER NOT NULL DEFAULT 0,
    sub_type INTEGER NOT NULL DEFAULT 0,
    started INTEGER NOT NULL DEFAULT 0,
    busy_until INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE quests (
    id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
    character_id INTEGER NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    slot INTEGER NOT NULL,
    flavor1 INTEGER NOT NULL DEFAULT 1,
    flavor2 INTEGER NOT NULL DEFAULT 1,
    monster INTEGER NOT NULL,
    location INTEGER NOT NULL,
    length INTEGER NOT NULL,
    xp INTEGER NOT NULL,
    silver INTEGER NOT NULL,
    mushrooms INTEGER NOT NULL DEFAULT 0,
    item INTEGER,
    UNIQUE(character_id, slot)
);

CREATE TABLE taverns (
    character_id INTEGER PRIMARY KEY NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    quest1 INTEGER NOT NULL,
    quest2 INTEGER NOT NULL,
    quest3 INTEGER NOT NULL,
    tfa INTEGER NOT NULL DEFAULT 6000,
    beer_drunk INTEGER NOT NULL DEFAULT 0,
    quicksand INTEGER NOT NULL DEFAULT 60,
    dice_games_remaining INTEGER NOT NULL DEFAULT 10,
    dice_next_free INTEGER NOT NULL DEFAULT 0,
    day TEXT NOT NULL DEFAULT ''
);

CREATE TABLE expeditions (
    id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
    character_id INTEGER NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    target INTEGER NOT NULL,
    alu_sec INTEGER NOT NULL,
    location_1 INTEGER NOT NULL,
    location_2 INTEGER NOT NULL
);

CREATE INDEX expeditions_character ON expeditions(character_id);

CREATE TABLE active_expeditions (
    character_id INTEGER PRIMARY KEY NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    target INTEGER NOT NULL,
    target_current INTEGER NOT NULL DEFAULT 0,
    target_amount INTEGER NOT NULL DEFAULT 0,
    item1 INTEGER,
    item2 INTEGER,
    item3 INTEGER,
    item4 INTEGER,
    current_floor INTEGER NOT NULL DEFAULT 1,
    heroism INTEGER NOT NULL DEFAULT 0,
    floor_stage INTEGER NOT NULL DEFAULT 1,
    encounter1 INTEGER NOT NULL DEFAULT 0,
    encounter2 INTEGER NOT NULL DEFAULT 0,
    encounter3 INTEGER NOT NULL DEFAULT 0,
    encounter4 INTEGER NOT NULL DEFAULT 0,
    boss_id INTEGER NOT NULL,
    reward1_type INTEGER NOT NULL DEFAULT 0,
    reward1_amount INTEGER NOT NULL DEFAULT 0,
    reward2_type INTEGER NOT NULL DEFAULT 0,
    reward2_amount INTEGER NOT NULL DEFAULT 0,
    reward3_type INTEGER NOT NULL DEFAULT 0,
    reward3_amount INTEGER NOT NULL DEFAULT 0,
    reward4_type INTEGER NOT NULL DEFAULT 0,
    reward4_amount INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE character_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
    character_id INTEGER NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    container TEXT NOT NULL,
    slot INTEGER NOT NULL,
    item_type INTEGER NOT NULL DEFAULT 0,
    gem_type INTEGER NOT NULL DEFAULT 0,
    enchantment INTEGER NOT NULL DEFAULT 0,
    model_id INTEGER NOT NULL DEFAULT 0,
    effect_value INTEGER NOT NULL DEFAULT 0,
    value1 INTEGER NOT NULL DEFAULT 0,
    value2 INTEGER NOT NULL DEFAULT 0,
    atr_typ1 INTEGER NOT NULL DEFAULT 0,
    atr_val1 INTEGER NOT NULL DEFAULT 0,
    atr_typ2 INTEGER NOT NULL DEFAULT 0,
    atr_val2 INTEGER NOT NULL DEFAULT 0,
    atr_typ3 INTEGER NOT NULL DEFAULT 0,
    atr_val3 INTEGER NOT NULL DEFAULT 0,
    silver INTEGER NOT NULL DEFAULT 0,
    mushrooms INTEGER NOT NULL DEFAULT 0,
    upgrade_count INTEGER NOT NULL DEFAULT 0,
    gem_power INTEGER NOT NULL DEFAULT 0,
    quality INTEGER NOT NULL DEFAULT 0,
    is_washed INTEGER NOT NULL DEFAULT 0,
    UNIQUE(character_id, container, slot)
);

CREATE INDEX character_items_character ON character_items(character_id);

CREATE TABLE active_potions (
    character_id INTEGER NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    slot INTEGER NOT NULL CHECK(slot >= 0 AND slot < 3),
    raw_type INTEGER NOT NULL,
    expires INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY(character_id, slot)
);

CREATE TABLE arenas (
    character_id INTEGER PRIMARY KEY NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    next_free_fight INTEGER NOT NULL DEFAULT 0,
    fights_for_xp INTEGER NOT NULL DEFAULT 0,
    enemy1 INTEGER NOT NULL DEFAULT 0,
    enemy2 INTEGER NOT NULL DEFAULT 0,
    enemy3 INTEGER NOT NULL DEFAULT 0,
    enemy_day TEXT NOT NULL DEFAULT '',
    enemy_pending INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE settings (
    character_id INTEGER PRIMARY KEY NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    lang TEXT NOT NULL DEFAULT 'en',
    quest_pref TEXT NOT NULL DEFAULT 'a'
);

CREATE TABLE sessions (
    id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
    world_id INTEGER NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    character_id INTEGER NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    session_id TEXT NOT NULL UNIQUE,
    crypto_id TEXT NOT NULL UNIQUE,
    login_count INTEGER NOT NULL DEFAULT 1,
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL
);

CREATE INDEX sessions_character ON sessions(character_id);
CREATE INDEX sessions_crypto ON sessions(world_id, crypto_id);

CREATE TABLE guilds (
    id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
    world_id INTEGER NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    emblem TEXT NOT NULL DEFAULT '',
    honor INTEGER NOT NULL DEFAULT 200,
    attacking INTEGER,
    UNIQUE(world_id, name)
);

CREATE TABLE guild_members (
    character_id INTEGER PRIMARY KEY NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    guild_id INTEGER NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    rank INTEGER NOT NULL CHECK(rank < 4),
    joined_at INTEGER NOT NULL DEFAULT 0,
    last_active_at INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX guild_members_guild ON guild_members(guild_id);
