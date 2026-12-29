-- Remove shop rows that were polluted by the old buy/swap behavior and
-- regenerate them with the corrected reroll path.
DELETE FROM character_items
WHERE container IN ('shop_weapon', 'shop_magic');
