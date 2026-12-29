-- Regenerate shop stock so existing shops pick up level-based rolled stats
-- and quality values from the probability-band generator.
DELETE FROM character_items
WHERE container IN ('shop_weapon', 'shop_magic');
