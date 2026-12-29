use sf_domain::PollSnapshot;
use sf_protocol::{WireSection, WireShape};

#[derive(Debug, Clone, WireShape, WireSection)]
#[wire(key = "ownplayersavecharacter")]
pub struct CharacterSaveSection {
    pub unknown_0: i64,
    pub player_id: i64,
    pub unknown_2: i64,
    pub level: i64,
    pub experience: i64,
    pub next_level_xp: i64,
    pub honor: i64,
    pub rank: i64,
    pub mouth: i32,
    pub hair: i32,
    pub brows: i32,
    pub eyes: i32,
    pub beards: i32,
    pub nose: i32,
    pub ears: i32,
    pub extra: i32,
    pub horns: i32,
    pub influencer: i64,
    pub race: i64,
    pub gender: i64,
    pub class: i64,
    pub mount: i64,
    pub unknown_22: i64,
    pub armor: i64,
    pub min_damage: i64,
    pub max_damage: i64,
    pub portal_damage_bonus: i64,
    pub unknown_27: i64,
    pub hp_bonus: i64,
    pub mount_end: i64,
    pub attributes: [i64; 5],
    pub attribute_additions: [i64; 5],
    pub attribute_times_bought: [i64; 5],
    pub tail: [i64; 25],
}

impl CharacterSaveSection {
    pub fn from_snapshot(snap: &PollSnapshot) -> Self {
        let c = &snap.character;
        let p = &snap.portrait;
        let mut armor = 0;
        let mut min_damage = 0;
        let mut max_damage = 0;
        for item in &snap.items {
            if item.container != "equipment" {
                continue;
            }
            if (3..=10).contains(&item.item_type) {
                armor += item.value1.max(0);
            }
            if item.slot == 8 && item.item_type == 1 {
                min_damage = item.value1.max(0);
                max_damage = item.value2.max(0);
            }
        }
        Self {
            unknown_0: c.created_at,
            player_id: c.id,
            unknown_2: 0,
            level: c.level,
            experience: c.experience,
            next_level_xp: snap.next_level_xp(),
            honor: c.honor,
            rank: c.rank,
            mouth: p.mouth,
            hair: p.hair,
            brows: p.brows,
            eyes: p.eyes,
            beards: p.beards,
            nose: p.nose,
            ears: p.ears,
            extra: p.extra,
            horns: p.horns,
            influencer: p.influencer,
            race: c.race,
            gender: c.gender,
            class: c.class,
            mount: c.mount,
            unknown_22: 0,
            armor,
            min_damage,
            max_damage,
            portal_damage_bonus: 0,
            unknown_27: 0,
            hp_bonus: 0,
            mount_end: c.mount_end,
            attributes: c.attributes,
            attribute_additions: c.attribute_additions,
            attribute_times_bought: c.attribute_times_bought,
            tail: [0; 25],
        }
    }
}

#[derive(Debug, Clone, WireShape, WireSection)]
#[wire(key = "characterstatus")]
pub struct CharacterStatusSection {
    pub unknown_0: i64,
    pub current_action: i64,
    pub action_secondary: i64,
    pub busy_until: i64,
    pub busy_since: i64,
    pub beer_max: i64,
    pub adventure_thirst: i64,
    pub beer_drunk: i64,
    pub calendar_collected: i64,
    pub calendar_next: i64,
    pub unknown_10_19: [i64; 10],
    pub next_free_pet_exploration: i64,
    pub next_dungeon_fight: i64,
    pub healing_start: i64,
    pub tail: [i64; 10],
}

impl CharacterStatusSection {
    pub fn from_snapshot(snap: &PollSnapshot, now: i64) -> Self {
        let a = &snap.activity;
        let t = &snap.tavern;
        Self {
            unknown_0: 1,
            current_action: a.typ,
            action_secondary: a.sub_type,
            busy_until: a.busy_until,
            busy_since: a.started,
            beer_max: 10,
            adventure_thirst: t.tfa,
            beer_drunk: t.beer_drunk,
            calendar_collected: 0,
            calendar_next: 1798502401,
            unknown_10_19: [0; 10],
            next_free_pet_exploration: 0,
            next_dungeon_fight: 0,
            healing_start: now,
            tail: [0; 10],
        }
    }
}
