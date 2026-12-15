// use std::{collections::HashMap, time::Duration};

// use anyhow::Context;
// use serde::{Deserialize, Serialize};
// use sqlx::Transaction;

// use shared::data::{
//     area::AreaLevel,
//     character::{CharacterAttrs, CharacterStatic},
//     game_stats::GameStats,
//     grind::GrindRewards,
//     item::{ItemModifiers, ItemSlot, ItemSlotSet, ItemSpecs},
//     loot::QueuedLoot,
//     passive::PassivesTreeState,
//     player::{EquippedSlot, PlayerBaseSkill, PlayerBaseSpecs, PlayerInventory, PlayerResources},
//     realms::RealmId,
//     skill::BaseSkillSpecs,
//     skill_mastery::PlayerSkillMasteries,
//     stat_effect::StatEffect,
//     user::UserCharacterId,
//     values::{MovementCooldown, NonNegative},
// };

// use crate::{
//     db::{
//         characters_data::CharacterDataEntry,
//         game_instances::SavedGameInstance,
//         pool::{Database, DbPool},
//     },
//     game::{
//         data::inventory_data::InventoryData, game_data::SavedGameData,
//         systems::player_controller::PlayerController,
//     },
// };

// const TARGET_DATA_VERSION: &str = "0.4.01";

// pub async fn migrate(db_pool: &DbPool) -> anyhow::Result<()> {
//     let mut tx = db_pool.begin().await?;

//     migrate_character_data(&mut tx).await?;
//     migrate_game_instances(&mut tx).await?;

//     tx.commit().await?;
//     Ok(())
// }

// async fn migrate_character_data(
//     executor: &mut Transaction<'static, Database>,
// ) -> anyhow::Result<()> {
//     let characters_data = sqlx::query_as!(
//         CharacterDataEntry,
//         r#"
//         SELECT
//             character_id as "character_id: UserCharacterId",
//             data_version,
//             inventory_data,
//             passives_data,
//             benedictions_data,
//             skill_masteries_data,
//             pets_data,
//             created_at,
//             updated_at
//          FROM characters_data
//          WHERE data_version < $1
//          "#,
//         TARGET_DATA_VERSION
//     )
//     .fetch_all(&mut **executor)
//     .await?;

//     for character_data in characters_data {
//         let old_inventory: OldInventoryData = rmp_serde::from_slice(&character_data.inventory_data)
//             .with_context(|| format!("inventory of '{}'", character_data.character_id))?;
//         let inventory: InventoryData = old_inventory.into();
//         let inventory_data = rmp_serde::to_vec(&inventory)?;

//         sqlx::query!(
//             r#"
//             UPDATE characters_data
//             SET inventory_data = $2,
//                 data_version = $3,
//                 updated_at = CURRENT_TIMESTAMP
//             WHERE character_id = $1
//             "#,
//             character_data.character_id,
//             inventory_data,
//             TARGET_DATA_VERSION,
//         )
//         .execute(&mut **executor)
//         .await?;
//     }

//     Ok(())
// }

// async fn migrate_game_instances(
//     executor: &mut Transaction<'static, Database>,
// ) -> anyhow::Result<()> {
//     let game_instances_data = sqlx::query_as!(
//         SavedGameInstance,
//         r#"SELECT
//                 character_id as "character_id: UserCharacterId",
//                 area_id,
//                 area_level as "area_level: i32",
//                 saved_at,
//                 data_version,
//                 game_data
//             FROM saved_game_instances
//          WHERE data_version < $1
//         "#,
//         TARGET_DATA_VERSION
//     )
//     .fetch_all(&mut **executor)
//     .await?;

//     for instance in game_instances_data {
//         let old_saved_game = rmp_serde::from_slice::<OldSavedGameData>(&instance.game_data)?;
//         let saved_game: SavedGameData = old_saved_game.into();
//         let saved_game_data = rmp_serde::to_vec(&saved_game)?;

//         sqlx::query!(
//             r#"
//             UPDATE saved_game_instances
//             SET game_data = $2,
//                 data_version = $3
//             WHERE character_id = $1
//             "#,
//             instance.character_id,
//             saved_game_data,
//             TARGET_DATA_VERSION,
//         )
//         .execute(&mut **executor)
//         .await?;
//     }

//     Ok(())
// }

// #[derive(Serialize, Deserialize, Debug, Clone, Default)]
// pub struct OldInventoryData {
//     pub equipped: HashMap<ItemSlot, ItemModifiers>,
//     pub bag: Vec<ItemModifiers>,
//     pub max_bag_size: u8,

//     // TODO: Remove (deprecated)
//     #[serde(default, skip_serializing)]
//     pub sheathed: ItemSlotSet,
// }

// impl From<OldInventoryData> for InventoryData {
//     fn from(value: OldInventoryData) -> Self {
//         Self {
//             equipped: value.equipped,
//             bag: value.bag,
//             max_bag_size: value.max_bag_size,
//         }
//     }
// }

// #[derive(Debug, Clone, Serialize, Deserialize)]
// pub struct OldSavedGameData {
//     realm_id: RealmId,
//     area_id: String,
//     map_item: Option<ItemSpecs>,
//     area_level: AreaLevel,
//     max_area_level_ever: AreaLevel,
//     max_power_shard_level_ever: AreaLevel,
//     passives_tree_id: String,
//     passives_tree_state: PassivesTreeState,
//     player_resources: PlayerResources,
//     player_base_specs: OldPlayerBaseSpecs,
//     player_inventory: OldPlayerInventory,
//     player_controller: PlayerController,
//     queued_loot: Vec<QueuedLoot>,
//     game_stats: GameStats,
//     last_incense_drop: AreaLevel,
//     auto_progress: bool,
//     max_area_level: AreaLevel,
//     player_stamina: Duration,

//     end_grind: bool,
//     grind_rewards: Option<GrindRewards>,
//     quest_completed: bool,
//     demonic_incense: u16,
//     incense_lit: bool,
// }

// impl From<OldSavedGameData> for SavedGameData {
//     fn from(value: OldSavedGameData) -> Self {
//         let OldSavedGameData {
//             realm_id,
//             area_id,
//             map_item,
//             area_level,
//             max_area_level_ever,
//             max_power_shard_level_ever,
//             passives_tree_id,
//             passives_tree_state,
//             player_resources,
//             player_base_specs,
//             player_inventory,
//             player_controller,
//             queued_loot,
//             game_stats,
//             last_incense_drop,
//             auto_progress,
//             max_area_level,
//             player_stamina,
//             end_grind,
//             grind_rewards,
//             quest_completed,
//             demonic_incense,
//             incense_lit,
//         } = value;
//         Self {
//             realm_id,
//             area_id,
//             map_item,
//             area_level,
//             max_area_level_ever,
//             max_power_shard_level_ever,
//             passives_tree_id,
//             passives_tree_state,
//             player_resources,
//             player_base_specs: player_base_specs.into(),
//             player_inventory: player_inventory.into(),
//             player_controller,
//             queued_loot,
//             game_stats,
//             last_incense_drop,
//             auto_progress,
//             max_area_level,
//             player_stamina,
//             end_grind,
//             grind_rewards,
//             quest_completed,
//             demonic_incense,
//             incense_lit,
//         }
//     }
// }

// #[derive(Serialize, Deserialize, Debug, Clone, Default)]
// pub struct OldPlayerInventory {
//     pub equipped: HashMap<ItemSlot, EquippedSlot>,

//     pub bag: Vec<ItemSpecs>,
//     pub max_bag_size: u8,

//     // TODO: Remove (deprecated)
//     #[serde(default, skip_serializing)]
//     pub sheathed: ItemSlotSet,
// }

// impl From<OldPlayerInventory> for PlayerInventory {
//     fn from(value: OldPlayerInventory) -> Self {
//         Self {
//             equipped: value.equipped,
//             bag: value.bag,
//             max_bag_size: value.max_bag_size,
//         }
//     }
// }

// #[derive(Serialize, Deserialize, Debug, Clone, Default)]
// pub struct OldPlayerBaseSpecs {
//     pub character_static: CharacterStatic,
//     pub character_attrs: CharacterAttrs,
//     pub effects: Vec<StatEffect>,

//     pub max_skills: u8,
//     pub skills: HashMap<String, OldPlayerBaseSkill>,
//     // TODO: Remove (deprecated)
//     pub skills_in_use: Vec<String>,
//     pub skill_masteries: PlayerSkillMasteries,

//     pub level: u8,
//     pub experience_needed: NonNegative,
//     pub max_level: u8,

//     pub movement_cooldown: MovementCooldown,
//     pub gold_find: NonNegative,
//     pub threat_gain: NonNegative,

//     pub max_area_level: AreaLevel,
// }

// impl From<OldPlayerBaseSpecs> for PlayerBaseSpecs {
//     fn from(value: OldPlayerBaseSpecs) -> Self {
//         let OldPlayerBaseSpecs {
//             character_static,
//             character_attrs,
//             effects,
//             max_skills,
//             skills,
//             skills_in_use,
//             skill_masteries,
//             level,
//             experience_needed,
//             max_level,
//             movement_cooldown,
//             gold_find,
//             threat_gain,
//             max_area_level,
//         } = value;
//         Self {
//             character_static,
//             character_attrs,
//             effects,
//             max_skills,
//             skills: skills_in_use
//                 .into_iter()
//                 .filter_map(|skill_id| {
//                     skills
//                         .get(&skill_id)
//                         .cloned()
//                         .map(|skill| (skill_id, skill.into()))
//                 })
//                 .collect(),
//             skill_masteries,
//             level,
//             experience_needed,
//             max_level,
//             movement_cooldown,
//             gold_find,
//             threat_gain,
//             power_level: max_area_level,
//         }
//     }
// }

// #[derive(Serialize, Deserialize, Debug, Clone)]
// pub struct OldPlayerBaseSkill {
//     pub base_skill_specs: BaseSkillSpecs,
//     // TODO: Remove (deprecated)
//     pub item_slot: Option<ItemSlot>,

//     pub upgrade_level: u16,
//     pub next_upgrade_cost: NonNegative,
// }

// impl From<OldPlayerBaseSkill> for PlayerBaseSkill {
//     fn from(value: OldPlayerBaseSkill) -> Self {
//         Self {
//             base_skill_specs: value.base_skill_specs,
//             upgrade_level: value.upgrade_level,
//             next_upgrade_cost: value.next_upgrade_cost,
//         }
//     }
// }
