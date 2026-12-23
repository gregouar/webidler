// use anyhow::{Context, ensure};
// use sqlx::Transaction;

// use shared::data::{
//     item::{ItemModifiers, ItemSpecs},
//     user::UserCharacterId,
// };

// use crate::{
//     db::pool::{Database, DbPool},
//     game::{data::inventory_data::InventoryData, game_data::SavedGameData},
// };

// const TARGET_DATA_VERSION: &str = "0.4.03";

// pub async fn migrate(db_pool: &DbPool) -> anyhow::Result<()> {
//     let mut tx = db_pool.begin().await?;
//     migrate_character_inventories(&mut tx).await?;
//     migrate_saved_game_instances(&mut tx).await?;
//     tx.commit().await?;
//     Ok(())
// }

// async fn migrate_character_inventories(tx: &mut Transaction<'_, Database>) -> anyhow::Result<()> {
//     let inventories = sqlx::query_as::<_, (UserCharacterId, Vec<u8>)>(
//         "SELECT character_id, inventory_data FROM characters_data WHERE data_version < $1",
//     )
//     .bind(TARGET_DATA_VERSION)
//     .fetch_all(&mut **tx)
//     .await?;

//     for (character_id, old_inventory_data) in inventories {
//         let mut inventory: InventoryData = rmp_serde::from_slice(&old_inventory_data)
//             .with_context(|| format!("decode inventory for character '{character_id}'"))?;

//         for item in inventory.equipped.values_mut().chain(&mut inventory.bag) {
//             migrate_item_modifiers(item);
//         }

//         sqlx::query(
//             "UPDATE characters_data
//              SET inventory_data = $2, data_version = $3, updated_at = CURRENT_TIMESTAMP
//              WHERE character_id = $1 AND data_version < $3 AND inventory_data = $4",
//         )
//         .bind(character_id)
//         .bind(rmp_serde::to_vec(&inventory)?)
//         .bind(TARGET_DATA_VERSION)
//         .bind(old_inventory_data)
//         .execute(&mut **tx)
//         .await?;
//     }

//     Ok(())
// }

// async fn migrate_saved_game_instances(tx: &mut Transaction<'_, Database>) -> anyhow::Result<()> {
//     let instances = sqlx::query_as::<_, (UserCharacterId, Vec<u8>)>(
//         "SELECT character_id, game_data FROM saved_game_instances WHERE data_version < $1",
//     )
//     .bind(TARGET_DATA_VERSION)
//     .fetch_all(&mut **tx)
//     .await?;

//     for (character_id, old_game_data) in instances {
//         let mut game: SavedGameData = rmp_serde::from_slice(&old_game_data)
//             .with_context(|| format!("decode saved game for character '{character_id}'"))?;

//         for item in game
//             .player_inventory
//             .all_items_mut()
//             .chain(game.queued_loot.iter_mut().map(|loot| &mut loot.item_specs))
//         {
//             migrate_item_specs(item);
//         }
//         if let Some(rewards) = &mut game.grind_rewards {
//             for item in rewards
//                 .item_rewards
//                 .iter_mut()
//                 .chain(&mut rewards.quest_reward)
//             {
//                 migrate_item_specs(item);
//             }
//         }

//         let result = sqlx::query(
//             "UPDATE saved_game_instances
//              SET game_data = $2, data_version = $3
//              WHERE character_id = $1 AND data_version < $3 AND game_data = $4",
//         )
//         .bind(character_id)
//         .bind(rmp_serde::to_vec(&game)?)
//         .bind(TARGET_DATA_VERSION)
//         .bind(old_game_data)
//         .execute(&mut **tx)
//         .await?;
//         ensure!(
//             result.rows_affected() == 1,
//             "saved game for character '{character_id}' changed during migration"
//         );
//     }

//     Ok(())
// }

// fn migrate_item_modifiers(item: &mut ItemModifiers) {
//     for affix in &mut item.affixes {
//         if affix.base_item_id.is_none() {
//             migrate_affix_id(&mut affix.affix_id);
//         }
//     }
// }

// fn migrate_item_specs(item: &mut ItemSpecs) {
//     migrate_item_modifiers(&mut item.modifiers);
//     for affix in &mut item.affixes {
//         if affix.base_item_id.is_none() {
//             migrate_affix_id(&mut affix.affix_id);
//         }
//     }
// }

// fn migrate_affix_id(affix_id: &mut String) {
//     let tier = affix_id
//         .strip_prefix("item_inc_crit_chance_local_t")
//         .or_else(|| affix_id.strip_prefix("item_inc_crit_damage_local_t"));

//     if matches!(
//         tier,
//         Some("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "10")
//     ) {
//         affix_id.insert_str("item_".len(), "weapon_");
//     }
// }
