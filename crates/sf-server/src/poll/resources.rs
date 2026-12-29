use sf_domain::PollSnapshot;
use sf_protocol::{WireSection, WireShape};

#[derive(Debug, Clone, WireShape, WireSection)]
#[wire(key = "resources")]
pub struct ResourcesSection {
    pub unknown_leading: i64,
    pub mushrooms: i64,
    pub silver: i64,
    pub lucky_coins: i64,
    pub quicksand: i64,
    pub wood: i64,
    pub unused_6: i64,
    pub stone: i64,
    pub unused_8: i64,
    pub metal: i64,
    pub arcane: i64,
    pub souls: i64,
    pub fruits: [i64; 6],
}

impl ResourcesSection {
    pub fn from_snapshot(snap: &PollSnapshot) -> Self {
        let c = &snap.character;
        Self {
            unknown_leading: c.id,
            mushrooms: c.mushrooms,
            silver: c.silver,
            lucky_coins: 0,
            quicksand: snap.tavern.quicksand,
            wood: 0,
            unused_6: 0,
            stone: 0,
            unused_8: 0,
            metal: c.metal,
            arcane: c.arcane,
            souls: 0,
            fruits: [0; 6],
        }
    }
}

#[derive(Debug, Clone, WireShape, WireSection)]
#[wire(key = "ownplayersavepotions")]
pub struct PotionsSection {
    pub unknown_leading: i64,
    pub rest: [i64; 9],
}

impl PotionsSection {
    pub fn from_snapshot(snap: &PollSnapshot) -> Self {
        Self {
            unknown_leading: snap.character.id,
            rest: [
                snap.active_potions[0], snap.active_potions[1],
                snap.active_potions[2], 0, 0, 0, 0, 0, 0,
            ],
        }
    }
}

#[derive(Debug, Clone, WireShape, WireSection)]
#[wire(key = "usersettings")]
pub struct UserSettingsSection {
    pub lang: String,
    pub unknown_1: i64,
    pub unknown_2: i64,
    pub unknown_3: i64,
    pub quest_pref: String,
    pub unknown_5: String,
    pub unknown_6: i64,
    pub unknown_7: i64,
}

impl UserSettingsSection {
    pub fn from_snapshot(snap: &PollSnapshot) -> Self {
        Self {
            lang: snap.settings.lang.clone(),
            unknown_1: 0,
            unknown_2: 31,
            unknown_3: 0,
            quest_pref: snap.settings.quest_pref.clone(),
            unknown_5: "a".to_string(),
            unknown_6: 1,
            unknown_7: 0,
        }
    }
}
