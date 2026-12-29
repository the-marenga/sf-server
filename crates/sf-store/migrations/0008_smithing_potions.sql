ALTER TABLE characters ADD COLUMN metal INTEGER NOT NULL DEFAULT 0;
ALTER TABLE characters ADD COLUMN arcane INTEGER NOT NULL DEFAULT 0;

CREATE TABLE active_potions (
    character_id INTEGER NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    slot INTEGER NOT NULL CHECK(slot >= 0 AND slot < 3),
    raw_type INTEGER NOT NULL,
    expires INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY(character_id, slot)
);
