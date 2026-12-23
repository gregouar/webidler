use anyhow::Context;
use serde::Deserialize;
use std::time::Duration;

use shared::data::{
    area::AreaLevel,
    game_stats::GameStats,
    grind::GrindRewards,
    item::ItemSpecs,
    loot::QueuedLoot,
    passive::PassivesTreeState,
    player::{PlayerBaseSpecs, PlayerInventory, PlayerResources},
    realms::RealmId,
    user::UserCharacterId,
};

use crate::{
    db::pool::DbPool,
    game::{game_data::SavedGameData, systems::player_controller::PlayerController},
};

const SOURCE_DATA_VERSION: &str = "0.4.04";
const TARGET_DATA_VERSION: &str = "0.4.05";

pub async fn migrate(db_pool: &DbPool) -> anyhow::Result<()> {
    let mut tx = db_pool.begin().await?;
    let instances = sqlx::query_as::<_, (UserCharacterId, Vec<u8>)>(
        "SELECT character_id, game_data FROM saved_game_instances WHERE data_version = $1",
    )
    .bind(SOURCE_DATA_VERSION)
    .fetch_all(&mut *tx)
    .await?;

    for (character_id, old_game_data) in instances {
        let game: SavedGameData = rmp_serde::from_slice::<OldSavedGameData>(&old_game_data)
            .map(Into::into)
            .with_context(|| format!("decode saved game for character '{character_id}'"))?;
        let game_data = rmp_serde::to_vec(&game)
            .with_context(|| format!("encode saved game for character '{character_id}'"))?;

        sqlx::query(
            "UPDATE saved_game_instances
             SET game_data = $2, data_version = $3
             WHERE character_id = $1 AND data_version = $4",
        )
        .bind(character_id)
        .bind(game_data)
        .bind(TARGET_DATA_VERSION)
        .bind(SOURCE_DATA_VERSION)
        .execute(&mut *tx)
        .await
        .with_context(|| format!("update saved game for character '{character_id}'"))?;
    }

    tx.commit().await?;
    Ok(())
}

#[derive(Deserialize)]
struct OldSavedGameData {
    pub realm_id: RealmId,
    pub area_id: String,
    pub map_item: Option<ItemSpecs>,
    pub area_level: AreaLevel,
    pub max_area_level_ever: AreaLevel,
    pub max_power_shard_level_ever: AreaLevel,
    pub passives_tree_id: String,
    pub passives_tree_state: PassivesTreeState,
    pub player_resources: PlayerResources,
    pub player_base_specs: PlayerBaseSpecs,
    pub player_inventory: PlayerInventory,
    pub player_controller: PlayerController,
    pub queued_loot: Vec<QueuedLoot>,
    pub game_stats: GameStats,
    pub last_incense_drop: AreaLevel,
    pub auto_progress: bool,
    pub max_area_level: AreaLevel,
    pub player_stamina: Duration,

    pub end_grind: bool,
    pub grind_rewards: Option<GrindRewards>,
    pub quest_completed: bool,
    pub demonic_incense: u16,
    pub incense_lit: bool,
}

impl From<OldSavedGameData> for SavedGameData {
    fn from(value: OldSavedGameData) -> Self {
        let OldSavedGameData {
            realm_id,
            area_id,
            map_item,
            area_level,
            max_area_level_ever,
            max_power_shard_level_ever,
            passives_tree_id,
            passives_tree_state,
            player_resources,
            player_base_specs,
            player_inventory,
            player_controller,
            queued_loot,
            game_stats,
            last_incense_drop,
            auto_progress,
            max_area_level,
            player_stamina,
            end_grind,
            grind_rewards,
            quest_completed,
            demonic_incense,
            incense_lit,
        } = value;
        let _ = player_inventory;
        Self {
            realm_id,
            area_id,
            map_item,
            area_level,
            max_area_level_ever,
            max_power_shard_level_ever,
            passives_tree_id,
            passives_tree_state,
            player_resources,
            player_base_specs,
            player_controller,
            queued_loot,
            game_stats,
            last_incense_drop,
            auto_progress,
            max_area_level,
            player_stamina,
            end_grind,
            grind_rewards,
            quest_completed,
            demonic_incense,
            incense_lit,
        }
    }
}
