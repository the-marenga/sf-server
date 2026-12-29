-- Regenerate shop stock after fixing localized item model ids and the item
-- catalog. Existing rows were generated with unlocalized model ids.
DELETE FROM character_items
WHERE container IN ('shop_weapon', 'shop_magic');
