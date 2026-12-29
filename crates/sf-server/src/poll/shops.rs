use std::borrow::Cow;

use sf_domain::PollSnapshot;
use sf_protocol::wire::{ResponseSection, ValueWriter, WireValue};

use super::items::{ItemWire, write_slots};

pub struct ShopSection {
    key: &'static str,
    items: [ItemWire; 6],
}

impl ShopSection {
    pub fn from_snapshot(
        snap: &PollSnapshot,
        container: &str,
        key: &'static str,
    ) -> Self {
        let mut slots = std::array::from_fn(|_| ItemWire::empty());
        for item in &snap.items {
            if item.container == container && (0..6).contains(&item.slot) {
                slots[item.slot as usize] = ItemWire::from_instance(item);
            }
        }
        Self { key, items: slots }
    }
}

impl ResponseSection for ShopSection {
    fn key(&self) -> Cow<'static, str> {
        Cow::Borrowed(self.key)
    }
    fn write_value(&self, out: &mut ValueWriter) {
        write_slots(&self.items, out);
    }
}

pub struct ShopLevelSection {
    pub level: i64,
}

impl ResponseSection for ShopLevelSection {
    fn key(&self) -> Cow<'static, str> {
        Cow::Borrowed("itemlevelshop")
    }
    fn write_value(&self, out: &mut ValueWriter) {
        out.push(self.level);
    }
}

pub struct CompanionEquipmentSection {
    sets: [[ItemWire; 10]; 3],
}

impl CompanionEquipmentSection {
    pub fn from_snapshot(snap: &PollSnapshot) -> Self {
        let containers =
            ["warrior_companion", "mage_companion", "scout_companion"];
        let mut sets =
            std::array::from_fn(|_| std::array::from_fn(|_| ItemWire::empty()));
        for item in &snap.items {
            let Some(set_idx) =
                containers.iter().position(|c| *c == item.container)
            else {
                continue;
            };
            if (0..10).contains(&item.slot) {
                sets[set_idx][item.slot as usize] =
                    ItemWire::from_instance(item);
            }
        }
        Self { sets }
    }
}

impl ResponseSection for CompanionEquipmentSection {
    fn key(&self) -> Cow<'static, str> {
        Cow::Borrowed("companionequipment")
    }
    fn write_value(&self, out: &mut ValueWriter) {
        for set in &self.sets {
            for slot in set {
                slot.write(out);
            }
        }
        out.push_raw("");
    }
}
