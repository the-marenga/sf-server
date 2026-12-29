-- Regenerate shop stock with calibrated level^4-ish item prices.
DELETE FROM character_items
WHERE container IN ('shop_weapon', 'shop_magic');
