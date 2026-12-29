use std::borrow::Cow;

use sf_data::{ItemTemplate, item_template};
use sf_domain::{ItemInstanceData, PollSnapshot};
use sf_protocol::WireShape;
use sf_protocol::wire::{ResponseSection, ValueWriter, WireValue};

#[derive(Debug, Clone, WireShape)]
pub struct ItemWire {
    pub item_type: i64,
    pub gem_type: i64,
    pub enchantment: i64,
    pub model_id: i64,
    pub effect_value: i64,
    pub value1: i64,
    pub value2: i64,
    pub atr_typ1: i64,
    pub atr_typ2: i64,
    pub atr_typ3: i64,
    pub atr_val1: i64,
    pub atr_val2: i64,
    pub atr_val3: i64,
    pub silver: i64,
    pub mushrooms: i64,
    pub upgrade_count: i64,
    pub gem_power: i64,
    pub quality: i64,
    pub is_washed: i64,
}

impl ItemWire {
    pub fn empty() -> Self {
        Self {
            item_type: 0,
            gem_type: 0,
            enchantment: 0,
            model_id: 0,
            effect_value: 0,
            value1: 0,
            value2: 0,
            atr_typ1: 0,
            atr_typ2: 0,
            atr_typ3: 0,
            atr_val1: 0,
            atr_val2: 0,
            atr_val3: 0,
            silver: 0,
            mushrooms: 0,
            upgrade_count: 0,
            gem_power: 0,
            quality: 1,
            is_washed: 0,
        }
    }

    pub fn from_instance(item: &ItemInstanceData) -> Self {
        Self {
            item_type: item.item_type,
            gem_type: item.gem_type,
            enchantment: item.enchantment,
            model_id: item.model_id,
            effect_value: item.effect_value,
            value1: item.value1,
            value2: item.value2,
            atr_typ1: item.atr_typ1,
            atr_typ2: item.atr_typ2,
            atr_typ3: item.atr_typ3,
            atr_val1: item.atr_val1,
            atr_val2: item.atr_val2,
            atr_val3: item.atr_val3,
            silver: item.silver,
            mushrooms: item.mushrooms,
            upgrade_count: item.upgrade_count,
            gem_power: item.gem_power,
            quality: item.quality,
            is_washed: item.is_washed,
        }
    }

    pub fn from_template(template: &ItemTemplate, class: i64) -> Self {
        let main_class = sf_data::shop_class_for(class, template.item_type);
        let model_id = (main_class - 1).max(0) * 1000 + template.base_model_id;
        Self {
            item_type: template.item_type,
            gem_type: 0,
            enchantment: 0,
            model_id,
            effect_value: 0,
            value1: template.value1,
            value2: template.value2,
            atr_typ1: template.atr_typ1,
            atr_typ2: template.atr_typ2,
            atr_typ3: template.atr_typ3,
            atr_val1: template.atr_val1,
            atr_val2: template.atr_val2,
            atr_val3: template.atr_val3,
            silver: template.silver,
            mushrooms: template.mushrooms,
            upgrade_count: 0,
            gem_power: 0,
            quality: 1,
            is_washed: 0,
        }
    }
}

pub(crate) fn write_slots(slots: &[ItemWire], out: &mut ValueWriter) {
    for slot in slots {
        slot.write(out);
    }
    // The official server terminates item slot lists with a trailing slash.
    out.push_raw("");
}

pub struct EquipmentSection {
    pub slots: [ItemWire; 10],
}

impl EquipmentSection {
    pub fn from_snapshot(snap: &PollSnapshot) -> Self {
        let mut slots = std::array::from_fn(|_| ItemWire::empty());
        for item in &snap.items {
            if item.container == "equipment" && (0..10).contains(&item.slot) {
                slots[item.slot as usize] = ItemWire::from_instance(item);
            }
        }
        Self { slots }
    }
}

impl EquipmentSection {
    /// The `PlayerLookAt` response encodes the same ten 19-field item
    /// records without the trailing empty slot marker used by the own
    /// equipment section.
    pub fn value_without_trailing(&self) -> String {
        let mut out = ValueWriter::new();
        for slot in &self.slots {
            slot.write(&mut out);
        }
        out.finish()
    }
}

impl ResponseSection for EquipmentSection {
    fn key(&self) -> Cow<'static, str> {
        Cow::Borrowed("ownplayersaveequipment")
    }
    fn write_value(&self, out: &mut ValueWriter) {
        write_slots(&self.slots, out);
    }
}

pub struct BackpackSection {
    pub slots: [ItemWire; 5],
}

impl BackpackSection {
    pub fn from_snapshot(snap: &PollSnapshot) -> Self {
        let mut slots = std::array::from_fn(|_| ItemWire::empty());
        for item in &snap.items {
            if item.container == "bag" && (0..5).contains(&item.slot) {
                slots[item.slot as usize] = ItemWire::from_instance(item);
            }
        }
        Self { slots }
    }
}

impl ResponseSection for BackpackSection {
    fn key(&self) -> Cow<'static, str> {
        Cow::Borrowed("backpack")
    }
    fn write_value(&self, out: &mut ValueWriter) {
        write_slots(&self.slots, out);
    }
}

pub struct QuestItemsSection {
    pub slots: [ItemWire; 3],
}

impl QuestItemsSection {
    pub fn from_snapshot(snap: &PollSnapshot) -> Self {
        let slots = std::array::from_fn(|idx| {
            snap.quests[idx].item.and_then(item_template).map_or_else(
                ItemWire::empty,
                |template| {
                    ItemWire::from_template(template, snap.character.class)
                },
            )
        });
        Self { slots }
    }
}

impl ResponseSection for QuestItemsSection {
    fn key(&self) -> Cow<'static, str> {
        Cow::Borrowed("questofferitems")
    }
    fn write_value(&self, out: &mut ValueWriter) {
        write_slots(&self.slots, out);
    }
}
