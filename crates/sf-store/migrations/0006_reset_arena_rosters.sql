-- Bots may have been referenced by saved arena rosters; clear all rosters so
-- they are repopulated from real players only.
UPDATE arenas
SET enemy1 = 0, enemy2 = 0, enemy3 = 0, enemy_day = '', enemy_pending = 0;
