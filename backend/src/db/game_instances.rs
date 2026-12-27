use anyhow;
use chrono::{DateTime, Utc};
use sqlx::FromRow;

use shared::{
    constants::DATA_VERSION,
    data::{
        realms::RealmId,
        user::{UserCharacterId, UserId},
    },
};

use crate::{
    app_state::MasterStore,
    db::{character_achievements, characters, characters_data, utc_datetime::UtcDateTime},
    game::{
        data::{inventory_data, master_store},
        game_data::GameInstanceData,
    },
};

use super::pool::{DbExecutor, DbPool};

#[derive(Debug, FromRow)]
pub struct SavedGameInstance {
    pub character_id: UserCharacterId,

    pub area_id: String,
    pub area_level: i32,

    pub saved_at: UtcDateTime,
    pub data_version: String,
    pub game_data: Vec<u8>,
}

pub async fn save_game_instance_data<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
    game_instance_data: GameInstanceData,
) -> anyhow::Result<()> {
    Ok(upsert_saved_game_instance(
        executor,
        character_id,
        &game_instance_data.area_id.clone(),
        game_instance_data.area_state.read().area_level as i32,
        game_instance_data.to_bytes()?,
    )
    .await?)
}

async fn upsert_saved_game_instance<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
    area_id: &str,
    area_level: i32,
    game_data: Vec<u8>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO saved_game_instances
            (character_id, area_id, area_level, data_version, game_data)
            VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT(character_id) DO UPDATE SET
            area_id = EXCLUDED.area_id,
            area_level = EXCLUDED.area_level,
            game_data = EXCLUDED.game_data,
            data_version = EXCLUDED.data_version,
            saved_at = CURRENT_TIMESTAMP",
        character_id,
        area_id,
        area_level,
        DATA_VERSION,
        game_data
    )
    .execute(executor)
    .await?;

    Ok(())
}

pub async fn load_game_instance_data(
    db_pool: &DbPool,
    master_store: &master_store::MasterStore,
    character_id: &UserCharacterId,
) -> anyhow::Result<Option<(GameInstanceData, DateTime<Utc>)>> {
    let Some(saved_game_instance) = load_saved_game_instance(db_pool, character_id).await? else {
        return Ok(None);
    };
    let achievements_counters =
        character_achievements::read_counters(db_pool, character_id).await?;
    let achievements = character_achievements::read_achievements(db_pool, character_id).await?;
    let old_areas_statistics =
        characters::read_character_areas_completed(db_pool, character_id).await?;
    let Some(player_inventory_data) =
        characters_data::load_inventory_data(db_pool, character_id).await?
    else {
        return Ok(None);
    };
    let player_inventory = inventory_data::inventory_data_to_player_inventory(
        &master_store.items_store,
        player_inventory_data,
    );
    Ok(Some((
        GameInstanceData::from_bytes(
            master_store,
            &saved_game_instance.game_data,
            old_areas_statistics,
            player_inventory,
            achievements_counters,
            achievements,
        )?,
        saved_game_instance.saved_at.into(),
    )))
}

async fn load_saved_game_instance<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
) -> Result<Option<SavedGameInstance>, sqlx::Error> {
    let instance = sqlx::query_as!(
        SavedGameInstance,
        r#"SELECT
                character_id as "character_id: UserCharacterId",
                area_id,
                area_level as "area_level: i32",
                saved_at,
                data_version,
                game_data
            FROM saved_game_instances
            WHERE character_id = $1"#,
        character_id
    )
    .fetch_optional(executor)
    .await?;

    Ok(instance)
}

pub async fn delete_game_instance_data<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM saved_game_instances WHERE character_id = $1",
        character_id
    )
    .execute(executor)
    .await?;

    Ok(())
}

pub async fn peek_game_instances(
    db_pool: &DbPool,
    master_store: &MasterStore,
) -> anyhow::Result<()> {
    let entries = sqlx::query!(
        r#"SELECT character_id as "character_id: UserCharacterId" FROM saved_game_instances LIMIT 10"#
    )
    .fetch_all(db_pool)
    .await?;

    for entry in entries {
        load_game_instance_data(db_pool, master_store, &entry.character_id).await?;
    }

    Ok(())
}

pub async fn is_user_instance_running(
    db_pool: &DbPool,
    user_id: &UserId,
    realm_id: &RealmId,
    character_id: &UserCharacterId,
) -> anyhow::Result<bool> {
    let count = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) as "count!"
        FROM characters c
        WHERE c.user_id = $1
          AND c.realm_id = $2
          AND c.character_id != $3
          AND (
              EXISTS (
                  SELECT 1
                  FROM saved_game_instances sgi
                  WHERE sgi.character_id = c.character_id
              )
              OR EXISTS (
                  SELECT 1
                  FROM game_sessions gs
                  WHERE gs.character_id = c.character_id
                    AND gs.ended_at = '9999-01-01 23:59:59'
              )
          )
        "#,
        user_id,
        realm_id,
        character_id
    )
    .fetch_one(db_pool)
    .await?;

    Ok(count > 0)
}
