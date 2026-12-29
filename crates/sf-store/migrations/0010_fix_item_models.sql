-- Regenerate items that were created with the old synthetic base model ids
-- (11,21,31,...). Preserve the class prefix for player/equipment/companion
-- items, but correct it to a class-compatible main class, and fix quality.
UPDATE character_items
SET model_id =
    (SELECT CASE
        WHEN item_type >= 8 THEN 0
        WHEN c.class IN (1, 6, 11, 13) THEN 0
        WHEN c.class IN (2, 10) THEN 1
        WHEN c.class = 3 THEN 2
        WHEN c.class = 4 THEN CASE WHEN item_type = 1 THEN 0 ELSE 2 END
        WHEN c.class = 5 THEN CASE WHEN item_type = 1 THEN 0 ELSE 1 END
        WHEN c.class = 7 THEN CASE WHEN item_type = 1 THEN 2 ELSE 0 END
        WHEN c.class IN (8, 9) THEN CASE WHEN item_type = 1 THEN 1 ELSE 2 END
        WHEN c.class = 12 THEN CASE WHEN item_type = 1 THEN 0 ELSE 1 END
        ELSE 0
     END
     FROM characters c
     WHERE c.id = character_items.character_id) * 1000
    + CASE character_items.item_type
        WHEN 1 THEN 1
        WHEN 2 THEN 8
        WHEN 3 THEN 2
        WHEN 4 THEN 8
        WHEN 5 THEN 1
        WHEN 6 THEN 7
        WHEN 7 THEN 1
        WHEN 8 THEN 1
        WHEN 9 THEN 5
        ELSE character_items.model_id % 1000
      END
WHERE character_items.item_type BETWEEN 1 AND 9
  AND (character_items.model_id % 1000) = character_items.item_type * 10 + 1;

UPDATE character_items SET quality = 1 WHERE quality = 0;
DELETE FROM character_items WHERE container IN ('shop_weapon', 'shop_magic');
