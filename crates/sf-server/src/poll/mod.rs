pub mod arena;
pub mod character;
pub mod expeditions;
pub mod header;
pub mod items;
pub mod resources;
pub mod shops;
pub mod static_sections;
pub mod tavern;

use std::collections::HashMap;
use std::sync::Mutex;

use sf_domain::{PollSnapshot, Session};
use sf_protocol::wire::Response;

use self::arena::ArenaSection;
use self::character::{CharacterSaveSection, CharacterStatusSection};
use self::expeditions::ExpeditionsSection;
use self::resources::{PotionsSection, ResourcesSection, UserSettingsSection};
use self::shops::{CompanionEquipmentSection, ShopLevelSection, ShopSection};
use self::tavern::AdventureSection;

pub const MANDATORY_KEYS: &[&str] = &[
    "events", "wagesperhour", "messagelist.r", "newslist.r",
    "systemmessagelist.r", "subscriptionexpiredlist.r", "receiptlist.r",
    "resources", "dailytasklist", "eventtasklist", "petsdefensetype",
    "witchshop", "attbonus1(3)", "attbonus2(3)", "attbonus3(3)",
    "attbonus4(3)", "attbonus5(3)", "timestamp", "ownplayersavecharacter",
    "ownplayersavepotions", "itemlevelshop",
];

pub const EVENTS_DEFAULT: &str = "0/0/-1/0/-1/0/0/0/0/0/0/";

pub fn compose_full(
    snapshot: &PollSnapshot,
    session: &Session,
    tracking: Option<&str>,
    now: i64,
) -> Response {
    let mut resp = Response::new();
    header::push_header(&mut resp, session, tracking);

    resp.push(&CharacterSaveSection::from_snapshot(snapshot));
    resp.push(&items::EquipmentSection::from_snapshot(snapshot));
    resp.push(&items::BackpackSection::from_snapshot(snapshot));
    resp.push(&items::QuestItemsSection::from_snapshot(snapshot));
    resp.push(&ShopSection::from_snapshot(
        snapshot, "shop_weapon", "storeitemsshakes",
    ));
    resp.push(&ShopSection::from_snapshot(
        snapshot, "shop_magic", "storeitemsfidget",
    ));
    resp.push(&ShopLevelSection {
        level: snapshot.character.level.max(4),
    });
    resp.push(&CompanionEquipmentSection::from_snapshot(snapshot));
    resp.push(&ArenaSection::from_snapshot(snapshot));
    resp.push(&ResourcesSection::from_snapshot(snapshot));
    resp.push(&PotionsSection::from_snapshot(snapshot));
    resp.push(&UserSettingsSection::from_snapshot(snapshot));
    resp.push(&AdventureSection::from_snapshot(snapshot));
    resp.push(&ExpeditionsSection::from_snapshot(snapshot));
    expeditions::push_active_expedition(&mut resp, snapshot, session, now);
    resp.push(&CharacterStatusSection::from_snapshot(snapshot, now));

    resp.push_raw(
        "wagesperhour",
        sf_data::guard_wage_per_hour(snapshot.character.level).to_string(),
    );
    resp.push_raw("events", EVENTS_DEFAULT);
    resp.push_raw("timestamp", now.to_string());
    resp.push_raw("maxrank", snapshot.character.max_rank.to_string());
    resp.push_raw("ownplayername.r", snapshot.character.name.clone());
    resp.push_raw(
        "owndescription.s",
        sf_domain::to_sf_string(&snapshot.character.description),
    );

    for (key, value) in static_sections::STATIC_SECTIONS {
        resp.push_raw(*key, *value);
    }

    resp
}

fn hash_section(value: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in value.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[derive(Debug, Default)]
pub struct PollCache {
    sessions: Mutex<HashMap<String, HashMap<String, u64>>>,
}

impl PollCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn remember_full(&self, session_id: &str, response: &Response) {
        let mut cache = self.sessions.lock().expect("poll cache lock");
        let entry = cache.entry(session_id.to_string()).or_default();
        entry.clear();
        for (key, value) in response.sections() {
            entry.insert(key.to_string(), hash_section(value));
        }
    }

    pub fn filter_delta(&self, session_id: &str, full: Response) -> Response {
        let mut cache = self.sessions.lock().expect("poll cache lock");
        let Some(previous) = cache.get_mut(session_id) else {
            let mut fresh = HashMap::new();
            for (key, value) in full.sections() {
                fresh.insert(key.to_string(), hash_section(value));
            }
            cache.insert(session_id.to_string(), fresh);
            return full;
        };

        let mut delta = Response::new();
        for (key, value) in full.into_sections() {
            let hash = hash_section(&value);
            let mandatory = MANDATORY_KEYS.contains(&key.as_ref());
            let changed = previous.get(key.as_ref()) != Some(&hash);
            if mandatory || changed {
                previous.insert(key.to_string(), hash);
                delta.push_raw(key, value);
            }
        }
        delta
    }

    pub fn clear(&self, session_id: &str) {
        if let Ok(mut cache) = self.sessions.lock() {
            cache.remove(session_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::poll::character::{
        CharacterSaveSection, CharacterStatusSection,
    };
    use crate::poll::resources::{
        PotionsSection, ResourcesSection, UserSettingsSection,
    };
    use crate::poll::tavern::AdventureSection;
    use sf_protocol::wire::{Response, WireCursor, WireValue, split_sections};

    const OFFICIAL_LOGIN: &str =
        include_str!("../../../../fixtures/client-32.700/account_login.txt");

    fn section_value<'a>(body: &'a str, key: &str) -> &'a str {
        split_sections(body)
            .into_iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v)
            .unwrap_or_else(|| panic!("missing section {key}"))
    }

    fn decode<T: WireValue>(value: &str) -> (T, usize) {
        let fields: Vec<&str> = value.split('/').collect();
        let mut cursor = WireCursor::new(&fields);
        let decoded = T::decode(&mut cursor).expect("decode fixture section");
        assert!(cursor.is_empty(), "unconsumed fixture fields");
        (decoded, fields.len())
    }

    #[test]
    fn dynamic_sections_decode_official_fixture() {
        let (char_save, char_len) = decode::<CharacterSaveSection>(
            section_value(OFFICIAL_LOGIN, "ownplayersavecharacter"),
        );
        assert_eq!(char_len, 70);
        assert_eq!(char_save.wire_len(), 70);

        let (status, status_len) = decode::<CharacterStatusSection>(
            section_value(OFFICIAL_LOGIN, "characterstatus"),
        );
        assert_eq!(status_len, 33);
        assert_eq!(status.wire_len(), 33);

        let (resources, res_len) = decode::<ResourcesSection>(section_value(
            OFFICIAL_LOGIN, "resources",
        ));
        assert_eq!(res_len, 18);
        assert_eq!(resources.wire_len(), 18);

        let (potions, potions_len) = decode::<PotionsSection>(section_value(
            OFFICIAL_LOGIN, "ownplayersavepotions",
        ));
        assert_eq!(potions_len, 10);
        assert_eq!(potions.wire_len(), 10);

        let (settings, settings_len) = decode::<UserSettingsSection>(
            section_value(OFFICIAL_LOGIN, "usersettings"),
        );
        assert_eq!(settings_len, 8);
        assert_eq!(settings.wire_len(), 8);

        let (adventure, adventure_len) = decode::<AdventureSection>(
            section_value(OFFICIAL_LOGIN, "adventure"),
        );
        assert_eq!(adventure_len, 23);
        assert_eq!(adventure.wire_len(), 23);

        let (expeditions, exp_len) =
            decode::<crate::poll::expeditions::ExpeditionsSection>(
                section_value(OFFICIAL_LOGIN, "expeditions"),
            );
        assert_eq!(exp_len, 16);
        assert_eq!(expeditions.entries.len(), 2);
        assert_eq!(expeditions.wire_len(), 16);
    }

    #[test]
    fn wages_section_scales_with_character_level() {
        let mut snapshot = PollSnapshot::default();
        snapshot.character.level = 100;
        let session = Session {
            player_id: 1,
            world_id: 1,
            session_id: "s".to_string(),
            crypto_id: "0-00000000000000".to_string(),
            crypto_key: "k".to_string(),
            login_count: 1,
        };
        let body = compose_full(&snapshot, &session, None, 1).finish();
        assert_eq!(section_value(&body, "wagesperhour"), "65100");
    }

    #[test]
    fn composed_full_contains_all_mandatory_keys() {
        let snapshot = PollSnapshot::default();
        let session = Session {
            player_id: 1,
            world_id: 1,
            session_id: "s".to_string(),
            crypto_id: "0-00000000000000".to_string(),
            crypto_key: "k".to_string(),
            login_count: 1,
        };
        let body = compose_full(&snapshot, &session, None, 1).finish();
        let keys: std::collections::BTreeSet<String> = split_sections(&body)
            .into_iter()
            .map(|(key, _)| key.to_string())
            .collect();
        for key in MANDATORY_KEYS {
            assert!(keys.contains(*key), "missing mandatory poll key: {key}");
        }
    }

    #[test]
    fn composed_login_contains_official_key_set() {
        let snapshot = PollSnapshot::default();
        let session = Session {
            player_id: 1,
            world_id: 1,
            session_id: "s".to_string(),
            crypto_id: "0-00000000000000".to_string(),
            crypto_key: "k".to_string(),
            login_count: 1,
        };
        let response =
            compose_full(&snapshot, &session, Some("accountlogin"), 1);
        let our_keys: std::collections::BTreeSet<String> = response
            .sections()
            .iter()
            .map(|(k, _)| k.to_string())
            .collect();
        let official_keys: std::collections::BTreeSet<String> =
            split_sections(OFFICIAL_LOGIN)
                .into_iter()
                .map(|(k, _)| k.to_string())
                .collect();
        let missing: Vec<_> = official_keys.difference(&our_keys).collect();
        assert!(missing.is_empty(), "missing official keys: {missing:?}");
    }

    #[test]
    fn item_sections_match_official_shapes() {
        use crate::poll::items::{
            BackpackSection, EquipmentSection, QuestItemsSection,
        };
        use sf_protocol::wire::ResponseSection;

        let snapshot = PollSnapshot::default();
        let equipment = EquipmentSection::from_snapshot(&snapshot);
        let backpack = BackpackSection::from_snapshot(&snapshot);
        let quest_items = QuestItemsSection::from_snapshot(&snapshot);

        let official_equipment =
            section_value(OFFICIAL_LOGIN, "ownplayersaveequipment");
        let official_backpack = section_value(OFFICIAL_LOGIN, "backpack");
        let official_quest_items =
            section_value(OFFICIAL_LOGIN, "questofferitems");

        assert_eq!(
            equipment.value().split('/').count(),
            official_equipment.split('/').count()
        );
        assert_eq!(
            backpack.value().split('/').count(),
            official_backpack.split('/').count()
        );
        assert_eq!(
            quest_items.value().split('/').count(),
            official_quest_items.split('/').count()
        );
        assert!(equipment.value().ends_with('/'));
        assert!(backpack.value().ends_with('/'));
        assert!(quest_items.value().ends_with('/'));
    }

    #[test]
    fn delta_filter_emits_mandatory_and_changed_sections() {
        let cache = PollCache::new();
        let mut first = Response::new();
        first.push_raw("resources", "1");
        first.push_raw("events", "e");
        first.push_raw("characterstatus", "1");
        cache.remember_full("session", &first);

        let mut second = Response::new();
        second.push_raw("resources", "2");
        second.push_raw("events", "e");
        second.push_raw("characterstatus", "1");
        second.push_raw("newsection", "n");
        let delta = cache.filter_delta("session", second);
        let keys: Vec<String> = delta
            .sections()
            .iter()
            .map(|(k, _)| k.to_string())
            .collect();
        assert!(keys.contains(&"resources".to_string()));
        assert!(keys.contains(&"events".to_string()));
        assert!(keys.contains(&"newsection".to_string()));
        assert!(!keys.contains(&"characterstatus".to_string()));
    }
}
