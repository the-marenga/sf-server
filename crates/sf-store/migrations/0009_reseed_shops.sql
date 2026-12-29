-- Regenerate shop offers so existing characters receive class-compatible
-- items from the updated shop generator.
DELETE FROM character_items
WHERE container IN ('shop_weapon', 'shop_magic');
