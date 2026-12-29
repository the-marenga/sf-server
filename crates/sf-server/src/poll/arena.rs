use sf_domain::{ArenaData, PollSnapshot};
use sf_protocol::{WireSection, WireShape};

#[derive(Debug, Clone, WireShape, WireSection)]
#[wire(key = "arena")]
pub struct ArenaSection {
    pub next_free_fight: i64,
    pub fights_for_xp: i64,
    pub enemy1: i64,
    pub enemy2: i64,
    pub enemy3: i64,
    pub unknown5: i64,
    pub unknown6: i64,
}

impl ArenaSection {
    pub fn from_snapshot(snap: &PollSnapshot) -> Self {
        Self::from_data(&snap.arena, 0)
    }

    pub fn from_data(a: &ArenaData, unknown6: i64) -> Self {
        Self {
            next_free_fight: a.next_free_fight,
            fights_for_xp: a.fights_for_xp,
            enemy1: a.enemy_ids[0],
            enemy2: a.enemy_ids[1],
            enemy3: a.enemy_ids[2],
            unknown5: 1,
            unknown6,
        }
    }
}
