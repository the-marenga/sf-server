-- Allow companion equipment and per-character shop slots in the same item
-- instance table. SQLite cannot drop a CHECK constraint in place, so rebuild
-- the table while preserving all existing rows.
CREATE TABLE character_items_new (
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

INSERT INTO character_items_new
    (id, character_id, container, slot, item_type, gem_type, enchantment,
     model_id, effect_value, value1, value2, atr_typ1, atr_val1, atr_typ2,
     atr_val2, atr_typ3, atr_val3, silver, mushrooms, upgrade_count,
     gem_power, quality, is_washed)
SELECT id, character_id, container, slot, item_type, gem_type, enchantment,
       model_id, effect_value, value1, value2, atr_typ1, atr_val1, atr_typ2,
       atr_val2, atr_typ3, atr_val3, silver, mushrooms, upgrade_count,
       gem_power, quality, is_washed
FROM character_items;

DROP TABLE character_items;
ALTER TABLE character_items_new RENAME TO character_items;
CREATE INDEX character_items_character ON character_items(character_id);
