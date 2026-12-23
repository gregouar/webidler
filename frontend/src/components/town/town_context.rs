use chrono::{DateTime, Utc};
use leptos::{prelude::*, task::spawn_local};
use std::collections::HashMap;

use shared::data::{
    cosmetics::CharacterCosmetics,
    passive::{PassivesTreeAscension, PurchasedNodes},
    pets::PlayerPets,
    player::PlayerInventory,
    skill::{SkillId, SkillSpecs},
    skill_mastery::PlayerSkillMasteries,
    stash::{Stash, StashType},
    temple::PlayerBenedictions,
    user::{UserCharacter, UserCharacterActivity, UserGrindArea, UserUnlocks},
};

use crate::components::shared::inventory::InventoryEquipFilter;

#[derive(Clone, Copy)]
pub struct TownContext {
    pub character: RwSignal<UserCharacter>,
    pub character_cosmetics: RwSignal<CharacterCosmetics>,
    pub player_pets: RwSignal<PlayerPets>,
    pub areas: RwSignal<Vec<UserGrindArea>>,
    pub inventory: RwSignal<PlayerInventory>,
    inventory_busy: RwSignal<bool>,
    pub user_unlocks: RwSignal<UserUnlocks>,
    pub achievements: RwSignal<HashMap<String, DateTime<Utc>>>,
    pub achievements_progress: RwSignal<HashMap<String, u64>>,

    pub character_stash: RwSignal<Stash>,
    pub user_stash: RwSignal<Stash>,
    pub market_stash: RwSignal<Stash>,

    pub passives_tree_ascension: RwSignal<PassivesTreeAscension>,
    pub passives_tree_build: RwSignal<PurchasedNodes>,

    pub player_benedictions: RwSignal<PlayerBenedictions>,

    pub player_skill_masteries: RwSignal<PlayerSkillMasteries>,
    pub skill_mastery_skill_specs: RwSignal<HashMap<SkillId, SkillSpecs>>,
    pub selected_skill_mastery: RwSignal<Option<SkillId>>,

    // pub last_grind: RwSignal<Option<GrindStats>>,
    pub selected_item_index: RwSignal<Option<u8>>,
    pub equip_filter: RwSignal<InventoryEquipFilter>,

    // TODO: Is this really the correct place? Should we have a UI context?
    // TODO: enum ?
    pub open_inventory: RwSignal<bool>,
    pub open_stash: RwSignal<bool>,
    pub open_ascend: RwSignal<bool>,
    pub open_market: RwSignal<bool>,
    pub open_forge: RwSignal<bool>,
    pub open_temple: RwSignal<bool>,
    pub open_skill_masteries: RwSignal<bool>,
    pub open_skill_mastery_details: RwSignal<bool>,
    pub open_settings: RwSignal<bool>,
    pub open_achievements: RwSignal<bool>,
    pub open_almanac: RwSignal<bool>,
    pub open_pets: RwSignal<bool>,
}

impl Default for TownContext {
    fn default() -> Self {
        Self {
            character: Default::default(),
            character_cosmetics: Default::default(),
            player_pets: Default::default(),
            areas: Default::default(),
            inventory: Default::default(),
            inventory_busy: Default::default(),
            user_unlocks: Default::default(),
            achievements: Default::default(),
            achievements_progress: Default::default(),
            character_stash: RwSignal::new(Stash {
                stash_type: StashType::Character,
                ..Default::default()
            }),
            user_stash: RwSignal::new(Stash {
                stash_type: StashType::User,
                ..Default::default()
            }),
            market_stash: RwSignal::new(Stash {
                stash_type: StashType::Market,
                ..Default::default()
            }),
            passives_tree_ascension: Default::default(),
            passives_tree_build: Default::default(),
            player_benedictions: Default::default(),
            player_skill_masteries: Default::default(),
            skill_mastery_skill_specs: Default::default(),
            selected_skill_mastery: Default::default(),
            // last_grind: Default::default(),
            selected_item_index: Default::default(),
            equip_filter: Default::default(),
            open_inventory: Default::default(),
            open_stash: Default::default(),
            open_ascend: Default::default(),
            open_market: Default::default(),
            open_forge: Default::default(),
            open_temple: Default::default(),
            open_skill_masteries: Default::default(),
            open_skill_mastery_details: Default::default(),
            open_settings: Default::default(),
            open_achievements: Default::default(),
            open_almanac: Default::default(),
            open_pets: Default::default(),
        }
    }
}

impl TownContext {
    // TODO: Signal?
    pub fn character_in_area(&self) -> bool {
        matches!(
            self.character.read_untracked().activity,
            UserCharacterActivity::Grinding(_, _)
        )
    }
    pub fn inventory_busy(self) -> Signal<bool> {
        self.inventory_busy.read_only().into()
    }

    pub fn spawn_inventory_request(self, request: impl Future<Output = ()> + 'static) {
        if self.inventory_busy.try_get_untracked().unwrap_or(true) {
            return;
        }
        self.inventory_busy.set(true);
        spawn_local(async move {
            request.await;
            self.inventory_busy.try_set(false);
        });
    }

    pub fn close_all_panels(self) {
        self.open_inventory.set(false);
        self.open_stash.set(false);
        self.open_ascend.set(false);
        self.open_market.set(false);
        self.open_forge.set(false);
        self.open_temple.set(false);
        self.open_skill_masteries.set(false);
        self.open_skill_mastery_details.set(false);
        self.open_settings.set(false);
        self.open_achievements.set(false);
        self.open_almanac.set(false);
        self.open_pets.set(false);
    }
}
