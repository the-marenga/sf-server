use sf_domain::PollSnapshot;
use sf_protocol::{WireSection, WireShape};

#[derive(Debug, Clone, WireShape)]
pub struct AdventureQuest {
    pub flavor1: i64,
    pub flavor2: i64,
    pub negative_monster: i64,
    pub location: i64,
    pub length: i64,
    pub xp: i64,
    pub silver: i64,
}

#[derive(Debug, Clone, WireShape, WireSection)]
#[wire(key = "adventure")]
pub struct AdventureSection {
    pub header_0: i64,
    pub header_1: i64,
    pub quests: [AdventureQuest; 3],
}

impl AdventureSection {
    pub fn from_snapshot(snap: &PollSnapshot) -> Self {
        let mut quests = Vec::with_capacity(3);
        for q in &snap.quests {
            quests.push(AdventureQuest {
                flavor1: q.flavor1,
                flavor2: q.flavor2,
                negative_monster: -q.monster,
                location: q.location,
                length: q.length,
                xp: q.xp,
                silver: q.silver,
            });
        }
        let quests: [AdventureQuest; 3] =
            quests.try_into().unwrap_or_else(|_| {
                let mut arr = Vec::new();
                for _ in 0..3 {
                    arr.push(AdventureQuest {
                        flavor1: 1,
                        flavor2: 1,
                        negative_monster: -139,
                        location: 1,
                        length: 60,
                        xp: 100,
                        silver: 100,
                    });
                }
                arr.try_into().expect("three entries")
            });
        Self {
            header_0: 0,
            header_1: 0,
            quests,
        }
    }
}
