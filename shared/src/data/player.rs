use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator;

use crate::data::{
    area::AreaLevel,
    character::{CharacterAttrs, CharacterStatic},
    passive::PurchasedNodes,
    skill::BaseSkillSpecs,
    skill_mastery::PlayerSkillMasteries,
    stat_effect::StatEffect,
    values::{MovementCooldown, NonNegative},
};

pub use super::character::{CharacterSpecs, CharacterState};
use super::item::{ItemSlot, ItemSlotSet, ItemSpecs};

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct PlayerBaseSpecs {
    pub character_static: CharacterStatic,
    pub character_attrs: CharacterAttrs,
    pub effects: Vec<StatEffect>,

    pub max_skills: u8,
    pub skills: HashMap<String, PlayerBaseSkill>,
    // TODO: Remove (deprecated)
    pub skills_in_use: Vec<String>,
    pub skill_masteries: PlayerSkillMasteries,

    pub level: u8,
    pub experience_needed: NonNegative,
    pub max_level: u8,

    pub movement_cooldown: MovementCooldown,
    pub gold_find: NonNegative,
    pub threat_gain: NonNegative,

    pub max_area_level: AreaLevel,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct PlayerSpecs {
    pub character_specs: CharacterSpecs,

    pub max_level: u8,

    pub movement_cooldown: MovementCooldown,
    pub gold_find: NonNegative,
    pub threat_gain: NonNegative,

    #[serde(default, skip_serializing, skip_deserializing)]
    pub purchased_nodes: PurchasedNodes,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PlayerBaseSkill {
    pub base_skill_specs: BaseSkillSpecs,
    // TODO: Remove (deprecated)
    pub item_slot: Option<ItemSlot>,

    pub upgrade_level: u16,
    pub next_upgrade_cost: NonNegative,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct PlayerState {
    pub character_state: CharacterState,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct PlayerResources {
    pub experience: NonNegative,
    pub passive_points: u16,

    pub gold: NonNegative,
    pub gems: NonNegative,
    pub shards: NonNegative,

    pub gold_total: NonNegative,

    pub skill_masteries_experience: HashMap<String, NonNegative>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum EquippedSlot {
    MainSlot(Box<ItemSpecs>),
    ExtraSlot(ItemSlot), // Link to main slot taking the extra slot
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct PlayerInventory {
    pub equipped: HashMap<ItemSlot, EquippedSlot>,

    pub bag: Vec<ItemSpecs>,
    pub max_bag_size: u8,

    // TODO: Remove (deprecated)
    #[serde(default, skip_serializing)]
    pub sheathed: ItemSlotSet,
}

impl PlayerInventory {
    pub fn get_equipped_item(&self, slot: ItemSlot) -> Option<&ItemSpecs> {
        match self.equipped.get(&slot) {
            Some(EquippedSlot::MainSlot(x)) => Some(x),
            Some(EquippedSlot::ExtraSlot(slot)) => self.get_equipped_item(*slot),
            None => None,
        }
    }

    // Get equipped items, preserving slot order
    pub fn equipped_items(&self) -> impl Iterator<Item = (ItemSlot, &Box<ItemSpecs>)> + Clone {
        ItemSlot::iter().filter_map(|slot| match self.equipped.get(&slot) {
            Some(EquippedSlot::MainSlot(item_specs)) => Some((slot, item_specs)),
            _ => None,
        })
    }
    // pub fn equipped_items(&self) -> impl Iterator<Item = (ItemSlot, &Box<ItemSpecs>)> + Clone {
    //     self.equipped
    //         .iter()
    //         .filter_map(|(slot, equipped_slot)| match equipped_slot {
    //             EquippedSlot::MainSlot(item_specs) => Some((*slot, item_specs)),
    //             EquippedSlot::ExtraSlot(_) => None,
    //         })
    // }

    pub fn equipped_items_mut(&mut self) -> impl Iterator<Item = (ItemSlot, &mut Box<ItemSpecs>)> {
        self.equipped
            .iter_mut()
            .filter_map(|(slot, equipped_slot)| match equipped_slot {
                EquippedSlot::MainSlot(item_specs) => Some((*slot, item_specs)),
                EquippedSlot::ExtraSlot(_) => None,
            })
    }

    pub fn all_items(&self) -> impl Iterator<Item = &ItemSpecs> + Clone {
        self.bag.iter().chain(
            self.equipped_items()
                .map(|(_, item_specs)| item_specs.as_ref()),
        )
    }

    pub fn all_items_mut(&mut self) -> impl Iterator<Item = &mut ItemSpecs> {
        self.bag.iter_mut().chain(
            self.equipped
                .iter_mut()
                .filter_map(|(slot, equipped_slot)| match equipped_slot {
                    EquippedSlot::MainSlot(item_specs) => Some((*slot, item_specs)),
                    EquippedSlot::ExtraSlot(_) => None,
                })
                .map(|(_, item_specs)| item_specs.as_mut()),
        )
    }
}
