-- Regenerate magic shops after fixing the potion offer weighting.
DELETE FROM character_items
WHERE container IN ('shop_weapon', 'shop_magic');
