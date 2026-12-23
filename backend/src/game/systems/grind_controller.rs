use std::collections::HashSet;

use shared::{
    constants::{ITEM_REWARDS_MAP_MIN_LEVEL, ITEM_REWARDS_MIN_LEVEL, ITEM_REWARDS_RARE_FACTOR},
    data::{
        achievements::AchievementCounter,
        grind::{GrindRewards, QuestReward},
        item::{ItemRarity, ItemSpecs},
    },
};

use crate::{
    app_state::MasterStore,
    game::{
        data::loot_table::LootTable,
        game_data::GameInstanceData,
        systems::{
            inventory_controller,
            loot_generator::{
                self, DEFAULT_LOOT_TEMPLATE, GenerateLootTemplate, MAP_LOOT_TEMPLATE,
            },
        },
    },
    rest::AppError,
};

pub fn pause_grind(game_data: &mut GameInstanceData) {
    game_data.pause_grind = true;
}

pub fn end_grind(master_store: &MasterStore, game_data: &mut GameInstanceData) {
    if !game_data.end_grind {
        game_data.end_grind = true;
        *game_data.grind_rewards.mutate() =
            Some(generate_end_grind_rewards(master_store, game_data));

        // TODO: Move elsewhere? Should we generate events and hook achievements resolver into it?
        if game_data
            .map_item
            .as_ref()
            .is_some_and(|map_item| map_item.modifiers.rarity == ItemRarity::Unique)
            && game_data.area_state.read().max_area_level > ITEM_REWARDS_MIN_LEVEL
        {
            *game_data
                .achievements_counters
                .entry(AchievementCounter::UniqueGrindCompleted)
                .or_default() += 1;
        }

        if game_data.area_state.read().max_area_level > ITEM_REWARDS_MIN_LEVEL {
            *game_data
                .achievements_counters
                .entry(AchievementCounter::GrindCompleted)
                .or_default() += 1;
        }
    }
}

pub fn terminate_grind(
    game_data: &mut GameInstanceData,
    reward_picks: Vec<u8>,
    quest_reward_picked: bool,
) -> Result<(), AppError> {
    if !game_data.end_grind {
        return Err(AppError::UserError("grind not yet ended".into()));
    }

    if game_data.terminate_grind {
        return Err(AppError::UserError("grind already terminated".into()));
    }

    if reward_picks.len() > game_data.area_specs.reward_picks as usize {
        return Err(AppError::UserError("too many reward picks".into()));
    }

    let quest_rewards_amount = (quest_reward_picked
        && game_data
            .grind_rewards
            .read()
            .as_ref()
            .and_then(|rewards| rewards.quest_reward.as_ref())
            .is_some()) as usize;

    if game_data.player_inventory.read().bag.len() + reward_picks.len() + quest_rewards_amount
        > game_data.player_inventory.read().max_bag_size as usize
    {
        return Err(AppError::UserError("Not enough space".into()));
    }

    if let Some(grind_rewards) = game_data.grind_rewards.read() {
        if quest_reward_picked && let Some(quest_reward) = &grind_rewards.quest_reward {
            inventory_controller::store_item_to_bag(
                game_data.player_inventory.mutate(),
                quest_reward.clone(),
            )?;
        }
        for reward_pick in reward_picks.into_iter() {
            if let Some(item_specs) = grind_rewards.item_rewards.get(reward_pick as usize) {
                inventory_controller::store_item_to_bag(
                    game_data.player_inventory.mutate(),
                    item_specs.clone(),
                )?;
            }
        }
    }

    game_data.terminate_grind = true;

    Ok(())
}

fn generate_end_grind_rewards(
    master_store: &MasterStore,
    game_data: &GameInstanceData,
) -> GrindRewards {
    let area_level = game_data.area_state.read().max_area_level;

    let rewards_amount = if area_level >= ITEM_REWARDS_MIN_LEVEL && !game_data.area_specs.training {
        game_data.area_specs.reward_slots
    } else {
        0
    };

    // Up to 4 rewards max, with rare one first; first 2 rewards are always normal
    let (amount_normal_rewards, amount_rare_rewards) = if rewards_amount >= 6 {
        (0, 4)
    } else if rewards_amount == 5 {
        (1, 3)
    } else if rewards_amount >= 2 {
        (2, rewards_amount - 2)
    } else {
        (rewards_amount, 0)
    };

    // // Up to 2 rewards are edict, only 1 if only 2 rewards available.
    let amount_map_rewards = if area_level >= ITEM_REWARDS_MAP_MIN_LEVEL {
        if rewards_amount > 2 { 2 } else { 1 }
    } else {
        0
    }
    .min(amount_normal_rewards);
    let amount_normal_rewards = amount_normal_rewards - amount_map_rewards;

    let item_level = area_level
        .saturating_add(*game_data.area_specs.item_level_modifier)
        .saturating_add(*game_data.area_specs.power_level);

    let mut prevent_roll = HashSet::new();

    let mut item_rewards = Vec::new();
    for _ in 0..amount_map_rewards {
        let item = loot_generator::generate_loot(
            &game_data.area_blueprint.loot_table,
            &master_store.items_store,
            &MAP_LOOT_TEMPLATE,
            item_level,
            0,
            false,
            *game_data.area_specs.loot_rarity,
            0.0,
            Some(&prevent_roll),
        );
        if let Some(item) = item {
            if item.modifiers.rarity == ItemRarity::Unique {
                prevent_roll.insert(item.modifiers.base_item_id.clone());
            }
            item_rewards.push(item);
        }
    }
    for _ in 0..amount_normal_rewards {
        let item = loot_generator::generate_loot(
            &game_data.area_blueprint.loot_table,
            &master_store.items_store,
            &DEFAULT_LOOT_TEMPLATE,
            item_level,
            0,
            false,
            *game_data.area_specs.loot_rarity,
            0.0,
            Some(&prevent_roll),
        );
        if let Some(item) = item {
            if item.modifiers.rarity == ItemRarity::Unique {
                prevent_roll.insert(item.modifiers.base_item_id.clone());
            }
            item_rewards.push(item);
        }
    }
    for _ in 0..amount_rare_rewards {
        let item = if let Some(reward_loot_table) = &game_data.area_blueprint.reward_loot_table {
            loot_generator::roll_item(
                reward_loot_table,
                &master_store.items_store,
                &DEFAULT_LOOT_TEMPLATE,
                item_level,
                0,
                true,
                ItemRarity::Unique,
                0.0,
                Some(&prevent_roll),
            )
        } else {
            loot_generator::generate_loot(
                &game_data.area_blueprint.loot_table,
                &master_store.items_store,
                &DEFAULT_LOOT_TEMPLATE,
                item_level,
                0,
                true,
                *game_data.area_specs.loot_rarity * ITEM_REWARDS_RARE_FACTOR,
                0.0,
                Some(&prevent_roll),
            )
        };
        if let Some(item) = item {
            if item.modifiers.rarity == ItemRarity::Unique {
                prevent_roll.insert(item.modifiers.base_item_id.clone());
            }
            item_rewards.push(item);
        }
    }

    let quest_reward = generate_quest_reward(master_store, game_data);

    GrindRewards {
        item_rewards,
        quest_reward,
    }
}

fn generate_quest_reward(
    master_store: &MasterStore,
    game_data: &GameInstanceData,
) -> Option<ItemSpecs> {
    let quest = game_data.area_specs.quest.as_ref()?;
    if game_data.quest_completed || game_data.area_state.read().max_area_level < quest.area_level {
        return None;
    }

    let reward = match &quest.reward {
        QuestReward::Item {
            item_id,
            level,
            item_rarity,
            max_affixes,
        } => {
            let item_base = master_store.items_store.items.get(item_id)?;
            let rarity = if item_base.rarity == ItemRarity::Unique {
                ItemRarity::Unique
            } else {
                item_rarity.unwrap_or(item_base.rarity)
            };
            Some(loot_generator::roll_item_stats(
                &master_store.items_store,
                item_id.clone(),
                item_base,
                rarity,
                *level,
                0,
                *max_affixes,
                0.0,
            ))
        }
        QuestReward::Loot {
            level,
            loot_tables,
            item_rarity,
            item_category,
            max_base,
            max_affixes,
        } => {
            let custom_loot_table;
            let loot_table = if let Some(loot_table_ids) = loot_tables {
                custom_loot_table = LootTable {
                    area_specific: false,
                    entries: loot_table_ids
                        .iter()
                        .filter_map(|id| master_store.loot_tables_store.get(id))
                        .flat_map(|table| table.entries.iter().cloned())
                        .collect(),
                };
                &custom_loot_table
            } else {
                &game_data.area_blueprint.loot_table
            };
            let template = GenerateLootTemplate {
                allow_unique: true,
                max_base: *max_base,
                max_affixes: *max_affixes,
                filter_category: *item_category,
                prevent_categories: &[],
            };

            match item_rarity {
                Some(rarity) => loot_generator::roll_item(
                    loot_table,
                    &master_store.items_store,
                    &template,
                    *level,
                    0,
                    true,
                    *rarity,
                    0.0,
                    None,
                ),
                None => loot_generator::generate_loot(
                    loot_table,
                    &master_store.items_store,
                    &template,
                    *level,
                    0,
                    true,
                    *game_data.area_specs.loot_rarity,
                    0.0,
                    None,
                ),
            }
        }
    };

    if reward.is_none() {
        tracing::error!(
            "failed to generate quest reward for area '{}' at quest level {}",
            game_data.area_id,
            quest.area_level
        );
    }
    reward
}
