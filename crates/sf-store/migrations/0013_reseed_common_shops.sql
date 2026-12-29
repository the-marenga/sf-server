-- Regenerate shop stock again so high-level shops use common model ids
-- instead of the previously generated legendary-tier models.
DELETE FROM character_items
WHERE container IN ('shop_weapon', 'shop_magic');
