-- Track the local day of the last daily tavern reset (thirst and beer count).
ALTER TABLE taverns ADD COLUMN day TEXT NOT NULL DEFAULT '';
