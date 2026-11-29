use anyhow::Result;

use serde::{Deserialize, Serialize};
use shared::{
    computations,
    constants::PLAYER_LIFE_PER_LEVEL,
    data::{
        area::{AreaSpecs, AreaState, AreaThreat},
        character::{CharacterId, CharacterSize},
        item::{ItemSlot, ItemSpecs},
        modifier::{BaseModifiableValue, Modifier},
        monster::{MonsterRarity, MonsterSpecs},
        player::{
            EquippedSlot, PlayerBaseSkill, PlayerBaseSpecs, PlayerInventory, PlayerResources,
            PlayerSpecs, PlayerState,
        },
        skill::{BaseSkillSpecs, SkillType},
        values::NonNegative,
    },
};

use crate::{
    app_state::MasterStore,
    game::{
        data::{
            event::EventsQueue,
            master_store::{SkillsStore, StatusesStore},
        },
        systems::{characters_controller, inventory_controller, player_updater, stats_updater},
        utils::LazySyncer,
    },
    rest::AppError,
};

use super::{characters_controller::Target, items_controller, skills_controller};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PlayerController {
    pub auto_skills: LazySyncer<Vec<bool>>,

    #[serde(skip_serializing, skip_deserializing)]
    pub use_skills: Vec<usize>,
}

impl PlayerController {
    pub fn init(specs: &PlayerBaseSpecs) -> Self {
        PlayerController {
            auto_skills: Vec::with_capacity(specs.max_skills as usize).into(),
            use_skills: Vec::with_capacity(specs.max_skills as usize),
        }
    }

    pub fn reset(&mut self) {
        self.use_skills.clear();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn control_player<'a>(
        &mut self,
        statuses_store: &StatusesStore,
        events_queue: &mut EventsQueue,
        area_threat: &AreaThreat,
        player_base_specs: &'a PlayerBaseSpecs,
        player_specs: &'a PlayerSpecs,
        player_inventory: &PlayerInventory,
        player_state: &'a mut PlayerState,
        monsters: &mut [Target<'a>],
        prevent_attack: bool,
    ) {
        if !player_state.character_state.is_alive || player_state.character_state.is_stunned() {
            return;
        }

        let no_auto_use: Vec<_> = player_specs
            .character_specs
            .skills_specs
            .iter()
            .map(|skill_specs| {
                skill_specs.auto_use_conditions.iter().any(|condition| {
                    stats_updater::check_condition(
                        statuses_store,
                        area_threat,
                        &player_specs.character_specs.character_attrs,
                        &player_state.character_state,
                        Some(player_inventory),
                        condition,
                    ) == 0.0
                }) || (prevent_attack
                    && matches!(skill_specs.skill_type, SkillType::Attack | SkillType::Spell))
            })
            .collect();

        let mut mana_available = characters_controller::mana_available(
            &player_specs.character_specs.character_attrs,
            &player_state.character_state,
        );

        let mut player = (
            CharacterId::Player,
            (
                &player_specs.character_specs,
                &mut player_state.character_state,
            ),
        );

        let mut friends = vec![];

        skills_controller::repeat_skills(
            statuses_store,
            events_queue,
            &mut player,
            &mut friends,
            monsters,
        );

        let min_mana_needed = if player_specs
            .character_specs
            .character_attrs
            .take_from_mana_before_life
            .get()
            > 0.0
            || player_specs
                .character_specs
                .character_attrs
                .take_from_life_before_mana
                .get()
                > 0.0
        {
            0.0
        } else {
            let max_skill_mana = player_specs
                .character_specs
                .skills_specs
                .iter()
                .take(player_base_specs.max_skills as usize)
                .map(|s| s.mana_cost.get())
                .max_by(|a, b| a.total_cmp(b))
                .unwrap_or_default();
            if max_skill_mana * 2.0 > (player_specs.character_specs.character_attrs.max_mana.get())
            {
                0.0
            } else {
                max_skill_mana
            }
        };

        for (i, (skill_specs, no_auto_use)) in player_specs
            .character_specs
            .skills_specs
            .iter()
            .zip(no_auto_use)
            .take(player_base_specs.max_skills as usize)
            .enumerate()
        {
            // Always keep enough mana for a manual trigger, could be optional
            if (!self.auto_skills.read().get(i).unwrap_or(&false)
                || no_auto_use
                || (skill_specs.mana_cost.get() > 0.0
                    && mana_available.get() < min_mana_needed + skill_specs.mana_cost.get()))
                && !self.use_skills.contains(&i)
            {
                continue;
            }

            mana_available = skills_controller::use_skill(
                statuses_store,
                events_queue,
                i,
                &mut player,
                &mut friends,
                monsters,
            );
        }

        self.reset();
    }
}

pub fn reward_player(
    player_resources: &mut PlayerResources,
    player_specs: &PlayerSpecs,
    monster_specs: &MonsterSpecs,
    area_specs: &AreaSpecs,
    area_state: &mut AreaState,
) -> (NonNegative, NonNegative) {
    let gold_reward = if area_specs.can_reward_gold() {
        let mut gold_reward = monster_specs.gold_reward;
        gold_reward.apply_modifier(player_specs.gold_find.get() - 100.0, Modifier::More);
        *gold_reward
    } else {
        Default::default()
    };
    let gems_reward = if let MonsterRarity::Champion = monster_specs.rarity
        && area_specs.can_reward_gems()
    {
        (((area_state.area_level + *area_specs.item_level_modifier + *area_specs.power_level)
            as f64
            / 10.0
            * *area_specs.gems_find
            * 0.01)
            .floor()
            + 1.0)
            * match monster_specs.character_specs.character_static.size {
                CharacterSize::Small => 1.0,
                CharacterSize::Large | CharacterSize::Tall => 2.0,
                CharacterSize::Huge => 4.0,
                CharacterSize::Gargantuan => 6.0,
            }
    } else {
        Default::default()
    }
    .into();

    player_resources.gold += gold_reward;
    player_resources.gold_total += gold_reward;
    player_resources.gems += gems_reward;
    player_resources.experience += monster_specs.experience_reward.round();

    let skill_reward = monster_specs.skill_reward.round();
    for skill_id in player_specs
        .character_specs
        .skills_specs
        .iter()
        .take(4)
        .map(|x| &x.skill_id)
    {
        if let Some(entry) = player_resources
            .skill_masteries_experience
            .get_mut(skill_id)
        {
            *entry += skill_reward;
        } else {
            player_resources
                .skill_masteries_experience
                .insert(skill_id.clone(), skill_reward);
        }
    }

    (gold_reward, gems_reward)
}

pub fn level_up(
    player_base_specs: &mut PlayerBaseSpecs,
    player_specs: &PlayerSpecs,
    player_state: &mut PlayerState,
    player_resources: &mut PlayerResources,
) -> bool {
    if player_resources.experience.get() < player_base_specs.experience_needed.get()
        || player_base_specs.level >= player_specs.max_level
    {
        return false;
    }

    player_resources.experience -= player_base_specs.experience_needed;
    level_up_no_cost(player_base_specs, Some(player_state), player_resources);

    true
}

pub fn level_up_no_cost(
    player_base_specs: &mut PlayerBaseSpecs,
    player_state: Option<&mut PlayerState>,
    player_resources: &mut PlayerResources,
) {
    player_base_specs.level += 1;
    player_base_specs.experience_needed = computations::player_level_up_cost(player_base_specs);

    player_resources.passive_points += 1;
    if let Some(player_state) = player_state {
        player_state.character_state.life += PLAYER_LIFE_PER_LEVEL.into();
    }
    player_base_specs.character_attrs =
        player_updater::base_player_character_attrs(player_base_specs.level);
}

pub fn equip_item_from_bag(
    master_store: &MasterStore,
    player_base_specs: &mut PlayerBaseSpecs,
    player_inventory: &mut PlayerInventory,
    player_state: &mut PlayerState,
    player_controller: &mut PlayerController,
    item_index: u8,
) -> Result<(), AppError> {
    let (new_item, old_item) = inventory_controller::equip_item_from_bag(
        player_base_specs.max_area_level,
        player_inventory,
        item_index,
    )?;

    if let Some(old_item) = old_item
        && let Some(slot) = old_item.slot
    {
        unequip_weapon(player_base_specs, player_state, player_controller, slot);
    }

    if new_item.weapon_specs.is_some()
        && let Some(slot) = new_item.slot
    {
        equip_weapon(
            &master_store.skills_store,
            player_base_specs,
            player_inventory,
            player_state,
            player_controller,
            slot,
        );
    }

    characters_controller::reset_statuses(
        &master_store.statuses_store,
        &mut player_state.character_state,
        false,
    );

    Ok(())
}

pub fn unequip_item_to_bag(
    statuses_store: &StatusesStore,
    player_base_specs: &mut PlayerBaseSpecs,
    player_inventory: &mut PlayerInventory,
    player_state: &mut PlayerState,
    player_controller: &mut PlayerController,
    item_slot: ItemSlot,
) -> Result<(), AppError> {
    inventory_controller::unequip_item_to_bag(player_inventory, item_slot)?;
    if !player_inventory.sheathed.remove(item_slot) {
        unequip_weapon(
            player_base_specs,
            player_state,
            player_controller,
            item_slot,
        );
    }

    characters_controller::reset_statuses(statuses_store, &mut player_state.character_state, false);

    Ok(())
}

pub fn toggle_sheathe_item(
    skills_store: &SkillsStore,
    player_base_specs: &mut PlayerBaseSpecs,
    player_state: &mut PlayerState,
    player_controller: &mut PlayerController,
    player_inventory: &mut PlayerInventory,
    item_slot: ItemSlot,
) -> Result<(), AppError> {
    let Some(EquippedSlot::MainSlot(item_specs)) = player_inventory.equipped.get(&item_slot) else {
        return Err(AppError::NotFound);
    };

    if item_specs.weapon_specs.is_none() {
        return Err(AppError::UserError("item is not a weapon".into()));
    };

    if !player_inventory.sheathed.contains(item_slot) {
        player_inventory.sheathed.insert(item_slot);
        unequip_weapon(
            player_base_specs,
            player_state,
            player_controller,
            item_slot,
        )
    } else if !equip_weapon(
        skills_store,
        player_base_specs,
        player_inventory,
        player_state,
        player_controller,
        item_slot,
    ) {
        return Err(AppError::UserError(
            "No empty Skill Slot is available.".into(),
        ));
    }

    Ok(())
}

pub fn sell_item_from_bag(
    player_inventory: &mut PlayerInventory,
    player_resources: &mut PlayerResources,
    item_index: u8,
    is_ssf: bool,
) {
    let item_index = item_index as usize;
    if item_index < player_inventory.bag.len() {
        sell_item(
            player_resources,
            &player_inventory.bag.remove(item_index),
            is_ssf,
        );
    }
}

/// Return (Gold,Gems)
pub fn sell_item(
    player_resources: &mut PlayerResources,
    item_specs: &ItemSpecs,
    is_ssf: bool,
) -> (NonNegative, NonNegative) {
    let gems_reward = computations::item_gems_price(
        item_specs.modifiers.level,
        item_specs.modifiers.rarity,
        is_ssf,
    );

    player_resources.gold += item_specs.gold_price;
    player_resources.gold_total += item_specs.gold_price;
    player_resources.gems += gems_reward;

    (item_specs.gold_price, gems_reward)
}

pub fn init_skills_from_inventory(
    skills_store: &SkillsStore,
    player_base_specs: &mut PlayerBaseSpecs,
    player_inventory: &mut PlayerInventory,
    player_state: &mut PlayerState,
    player_controller: &mut PlayerController,
) {
    let weapons = player_inventory
        .equipped_items()
        .filter(|(_, equipped_item)| equipped_item.weapon_specs.is_some())
        .map(|(item_slot, _)| item_slot)
        .collect::<Vec<_>>();

    for item_slot in weapons {
        if !player_inventory.sheathed.contains(item_slot)
            && !equip_weapon(
                skills_store,
                player_base_specs,
                player_inventory,
                player_state,
                player_controller,
                item_slot,
            )
        {
            player_inventory.sheathed.insert(item_slot);
        }
    }
}

fn unequip_weapon(
    player_base_specs: &mut PlayerBaseSpecs,
    player_state: &mut PlayerState,
    player_controller: &mut PlayerController,
    item_slot: ItemSlot,
) {
    let to_remove: Vec<_> = player_base_specs
        .skills_in_use
        .iter()
        .enumerate()
        .flat_map(|(i, skill_id)| Some(i).zip(player_base_specs.skills.get(skill_id)))
        .filter_map(|(i, player_skill)| (player_skill.item_slot? == item_slot).then_some(i))
        .collect();

    for skill_index in to_remove.into_iter().rev() {
        unequip_base_skill(
            player_base_specs,
            player_state,
            player_controller,
            skill_index,
        );
    }
}

fn equip_weapon(
    skills_store: &SkillsStore,
    player_base_specs: &mut PlayerBaseSpecs,
    player_inventory: &mut PlayerInventory,
    player_state: &mut PlayerState,
    player_controller: &mut PlayerController,
    item_slot: ItemSlot,
) -> bool {
    if let Some((skill_id, base_skill_specs)) =
        items_controller::make_weapon_skill(skills_store, item_slot)
    {
        if equip_base_skill(
            player_base_specs,
            player_state,
            player_controller,
            skill_id,
            base_skill_specs,
            true,
            Some(item_slot),
        ) {
            player_inventory.sheathed.remove(item_slot);
            true
        } else {
            player_inventory.sheathed.insert(item_slot);
            false
        }
    } else {
        true
    }
}

pub fn equip_base_skill(
    player_base_specs: &mut PlayerBaseSpecs,
    player_state: &mut PlayerState,
    player_controller: &mut PlayerController,
    skill_id: String,
    base_skill_specs: BaseSkillSpecs,
    auto_use: bool,
    item_slot: Option<ItemSlot>,
) -> bool {
    if player_base_specs.skills_in_use.len() >= player_base_specs.max_skills as usize {
        return false;
    }

    let index = if item_slot.is_some() {
        0
    } else {
        player_base_specs.skills_in_use.len()
    };

    player_base_specs
        .skills
        .entry(skill_id.clone())
        .and_modify(|player_base_skill| {
            player_base_skill.base_skill_specs = base_skill_specs.clone()
        })
        .or_insert(PlayerBaseSkill {
            item_slot,
            upgrade_level: 1,
            next_upgrade_cost: base_skill_specs.upgrade_cost,
            base_skill_specs,
        });

    player_state
        .character_state
        .skills_states
        .insert(index, Default::default());

    player_base_specs.skills_in_use.insert(index, skill_id);

    player_controller
        .auto_skills
        .mutate()
        .insert(index, auto_use);

    true
}

pub fn unequip_base_skill(
    player_base_specs: &mut PlayerBaseSpecs,
    player_state: &mut PlayerState,
    player_controller: &mut PlayerController,
    skill_index: usize,
) {
    if skill_index < player_base_specs.skills_in_use.len() {
        player_base_specs.skills_in_use.remove(skill_index);
    }

    if skill_index < player_state.character_state.skills_states.len() {
        player_state
            .character_state
            .skills_states
            .remove(skill_index);
    }

    if skill_index < player_controller.auto_skills.read().len() {
        player_controller.auto_skills.mutate().remove(skill_index);
    }
}

pub fn add_skill(
    skills_store: &SkillsStore,
    player_base_specs: &mut PlayerBaseSpecs,
    player_state: &mut PlayerState,
    player_controller: &mut PlayerController,
    skill_id: &str,
) -> bool {
    if player_base_specs.skills.contains_key(skill_id) {
        return false;
    }

    if let Some(base_skill_specs) = skills_store.get(skill_id)
        && !base_skill_specs.hidden
    {
        equip_base_skill(
            player_base_specs,
            player_state,
            player_controller,
            skill_id.to_string(),
            base_skill_specs.clone(),
            true,
            None,
        )
    } else {
        false
    }
}
