use sqlx::{FromRow, Transaction};

use shared::data::{
    cosmetics::CharacterCosmetics,
    realms::{Realm, RealmId},
    user::{UserCharacterId, UserId},
    values::NonNegative,
};

use crate::{
    db::{self, pool::Database},
    rest::AppError,
};

use super::{
    pool::{DbExecutor, DbPool},
    utc_datetime::UtcDateTime,
};

#[derive(Debug, FromRow)]
pub struct CharacterEntry {
    pub character_id: UserCharacterId,
    pub realm_id: RealmId,
    pub user_id: UserId,

    pub is_ssf: bool,

    pub character_name: String,
    pub portrait: String,
    pub cosmetic_title: Option<String>,
    pub cosmetic_badge: Option<String>,
    pub max_area_level: i32,
    pub resource_gems: f64,
    pub resource_shards: f64,
    pub resource_gold: f64,
    pub resource_stamina: f64,
    pub played_time_seconds: f64,

    pub created_at: UtcDateTime,
    pub updated_at: UtcDateTime,
    pub deleted_at: Option<UtcDateTime>,

    // Joined
    pub area_id: Option<String>,
    pub area_level: Option<i32>,
    pub in_session: bool,
}

#[derive(Debug, FromRow)]
pub struct CharacterResourcesEntry {
    pub resource_gems: f64,
    pub resource_shards: f64,
    pub resource_gold: f64,
    pub played_time_seconds: f64,
}

#[derive(Debug, FromRow)]
pub struct CharacterResources {
    pub resource_gems: NonNegative,
    pub resource_shards: NonNegative,
    pub resource_gold: NonNegative,
    pub played_time_seconds: f64,
}

#[derive(Debug, Clone, FromRow)]
pub struct CharacterAreaEntry {
    pub character_id: UserCharacterId,
    pub area_id: String,
    pub max_area_level: i32,
    pub max_power_shard_level: i32,
    pub quest_completed: bool,

    pub monsters_killed: i64,
    pub champion_monsters_killed: i64,
    pub bosses_killed: i64,
    pub areas_completed: i64,
    pub edicts_spent: i64,
    pub gems_obtained: i64,
    pub player_deaths: i64,
    pub elapsed_time_seconds: i64,

    pub created_at: UtcDateTime,
    pub updated_at: UtcDateTime,
}

pub struct CharacterAreaProgressUpdate {
    pub max_area_level_ever: i32,
    pub max_power_shard_level_ever: i32,
    pub quest_completed: bool,
    pub monsters_killed: i64,
    pub champion_monsters_killed: i64,
    pub bosses_killed: i64,
    pub areas_completed: i64,
    pub edicts_spent: i64,
    pub gems_obtained: i64,
    pub player_deaths: i64,
    pub elapsed_time_seconds: i64,
}

pub async fn create_character<'c>(
    executor: impl DbExecutor<'c>,
    user_id: &UserId,
    name: &str,
    portrait: &str,
    realm: Realm,
    is_ssf: bool,
) -> Result<Option<UserCharacterId>, sqlx::Error> {
    let character_id = uuid::Uuid::new_v4();

    let realm_id = realm.realm_id();

    let res = sqlx::query!(
        r#"
        INSERT INTO characters (character_id, user_id, character_name, portrait, realm_id, is_ssf)
        VALUES ($1, $2, $3, $4, $5 , $6)
        "#,
        character_id,
        user_id,
        name,
        portrait,
        realm_id,
        is_ssf
    )
    .execute(executor)
    .await;

    match res {
        Ok(_) => Ok(Some(character_id)),
        Err(sqlx::Error::Database(db_err)) if db_err.is_unique_violation() => Ok(None),
        Err(e) => Err(e),
    }
}

pub async fn get_character_by_name<'c>(
    executor: impl DbExecutor<'c>,
    character_name: &str,
) -> Result<Option<UserCharacterId>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"
        SELECT
            character_id as "character_id: UserCharacterId"
        FROM characters
        WHERE LOWER(character_name) = LOWER($1) AND deleted_at IS NULL
        "#,
        character_name
    )
    .fetch_optional(executor)
    .await
}

pub async fn read_character<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
) -> Result<Option<CharacterEntry>, sqlx::Error> {
    sqlx::query_as!(
        CharacterEntry,
        r#"
        SELECT
            characters.character_id as "character_id: UserCharacterId",
            user_id as "user_id: UserId",
            realm_id as "realm_id!",
            is_ssf as "is_ssf!",
            character_name,
            portrait,
            cosmetic_title,
            cosmetic_badge,
            max_area_level as "max_area_level!: i32",
            resource_gems,
            resource_shards,
            resource_gold,
            resource_stamina,
            played_time_seconds,
            characters.created_at,
            updated_at,
            deleted_at as "deleted_at?: UtcDateTime",
            saved_game_instances.area_id as "area_id?",
            saved_game_instances.area_level as "area_level?: i32",
            game_sessions.session_id IS NOT NULL as "in_session!: bool"
        FROM characters
        LEFT OUTER JOIN saved_game_instances
        ON characters.character_id = saved_game_instances.character_id
        LEFT OUTER JOIN game_sessions
        ON characters.character_id = game_sessions.character_id
        AND game_sessions.ended_at = '9999-01-01 23:59:59'
        WHERE characters.character_id = $1
        "#,
        character_id
    )
    .fetch_optional(executor)
    .await
}

pub async fn read_character_cosmetics<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
) -> Result<Option<CharacterCosmetics>, sqlx::Error> {
    sqlx::query_as!(
        CharacterCosmetics,
        r#"
        SELECT
            cosmetic_title as title,
            cosmetic_badge as badge
        FROM characters
        WHERE characters.character_id = $1
        "#,
        character_id
    )
    .fetch_optional(executor)
    .await
}

pub async fn read_character_area_completed<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
    area_id: &str,
) -> Result<Option<CharacterAreaEntry>, sqlx::Error> {
    sqlx::query_as!(
        CharacterAreaEntry,
        r#"
        SELECT
            character_id as "character_id: UserCharacterId",
            area_id,
            max_area_level as "max_area_level!: i32",
            max_power_shard_level as "max_power_shard_level!: i32",
            quest_completed as "quest_completed!: bool",
            monsters_killed as "monsters_killed!: i64",
            champion_monsters_killed as "champion_monsters_killed!: i64",
            bosses_killed as "bosses_killed!: i64",
            areas_completed as "areas_completed!: i64",
            edicts_spent as "edicts_spent!: i64",
            gems_obtained as "gems_obtained!: i64",
            player_deaths as "player_deaths!: i64",
            elapsed_time_seconds as "elapsed_time_seconds!: i64",
            created_at,
            updated_at
         FROM character_area_completed
         WHERE character_id = $1 AND area_id = $2
         "#,
        character_id,
        area_id
    )
    .fetch_optional(executor)
    .await
}

pub async fn read_character_areas_completed<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
) -> Result<Vec<CharacterAreaEntry>, sqlx::Error> {
    sqlx::query_as!(
        CharacterAreaEntry,
        r#"
        SELECT
            character_id as "character_id: UserCharacterId",
            area_id,
            max_area_level as "max_area_level!: i32",
            max_power_shard_level as "max_power_shard_level!: i32",
            quest_completed as "quest_completed!: bool",
            monsters_killed as "monsters_killed!: i64",
            champion_monsters_killed as "champion_monsters_killed!: i64",
            bosses_killed as "bosses_killed!: i64",
            areas_completed as "areas_completed!: i64",
            edicts_spent as "edicts_spent!: i64",
            gems_obtained as "gems_obtained!: i64",
            player_deaths as "player_deaths!: i64",
            elapsed_time_seconds as "elapsed_time_seconds!: i64",
            created_at,
            updated_at
         FROM character_area_completed WHERE character_id = $1
         "#,
        character_id
    )
    .fetch_all(executor)
    .await
}

pub async fn read_all_user_characters<'c>(
    executor: impl DbExecutor<'c>,
    user_id: &UserId,
) -> Result<Vec<CharacterEntry>, sqlx::Error> {
    sqlx::query_as!(
        CharacterEntry,
        r#"
        SELECT
            characters.character_id as "character_id: UserCharacterId",
            user_id as "user_id: UserId",
            realm_id as "realm_id!",
            is_ssf as "is_ssf!",
            character_name,
            portrait,
            cosmetic_title,
            cosmetic_badge,
            max_area_level as "max_area_level!: i32",
            resource_gems,
            resource_shards,
            resource_gold,
            resource_stamina,
            played_time_seconds,
            characters.created_at,
            updated_at,
            deleted_at as "deleted_at: UtcDateTime",
            saved_game_instances.area_id as "area_id?",
            saved_game_instances.area_level as "area_level?: i32",
            game_sessions.session_id IS NOT NULL as "in_session!: bool"
        FROM characters
        LEFT OUTER JOIN saved_game_instances
        ON characters.character_id = saved_game_instances.character_id
        LEFT OUTER JOIN game_sessions
        ON characters.character_id = game_sessions.character_id
        AND game_sessions.ended_at = '9999-01-01 23:59:59'
        WHERE user_id = $1 AND deleted_at IS NULL
        ORDER BY characters.created_at ASC
        "#,
        user_id
    )
    .fetch_all(executor)
    .await
}

pub async fn count_user_characters<'c>(
    executor: impl DbExecutor<'c>,
    user_id: &UserId,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"
        SELECT
        COUNT(*) as "count!"
        FROM characters WHERE user_id = $1 AND deleted_at IS NULL
        "#,
        user_id
    )
    .fetch_one(executor)
    .await
}

pub async fn update_character<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
    name: &str,
    portrait: &str,
    cosmetics: &CharacterCosmetics,
) -> Result<Option<()>, sqlx::Error> {
    let res = sqlx::query!(
        r#"
        UPDATE characters
        SET
            character_name = $2,
            portrait = $3,
            cosmetic_title = $4,
            cosmetic_badge = $5
        WHERE
            character_id = $1
        "#,
        character_id,
        name,
        portrait,
        cosmetics.title,
        cosmetics.badge
    )
    .execute(executor)
    .await;

    match res {
        Ok(_) => Ok(Some(())),
        Err(sqlx::Error::Database(db_err)) if db_err.is_unique_violation() => Ok(None),
        Err(e) => Err(e),
    }
}

/// Add/remove resources and played time to character.pub async fn update_character_resources<'c>(
pub async fn update_character_resources<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
    resource_gems: f64,
    resource_shards: f64,
    resource_gold: f64,
    played_time_seconds: f64,
) -> Result<CharacterResources, AppError> {
    if !resource_gems.is_finite()
        || !resource_shards.is_finite()
        || !resource_gold.is_finite()
        || !played_time_seconds.is_finite()
    {
        return Err(anyhow::anyhow!("non-finite character resource update").into());
    }

    let CharacterResourcesEntry {
        resource_gems,
        resource_shards,
        resource_gold,
        played_time_seconds,
    } = sqlx::query_as!(
        CharacterResourcesEntry,
        r#"
        UPDATE characters
        SET
            resource_gems = resource_gems + $2,
            resource_shards = resource_shards + $3,
            resource_gold = resource_gold + $4,
            played_time_seconds = played_time_seconds + $5,
            updated_at = CURRENT_TIMESTAMP
        WHERE character_id = $1
        RETURNING resource_gems, resource_shards, resource_gold, played_time_seconds
        "#,
        character_id,
        resource_gems,
        resource_shards,
        resource_gold,
        played_time_seconds,
    )
    .fetch_one(executor)
    .await?;

    if !resource_gems.is_finite()
        || !resource_shards.is_finite()
        || !resource_gold.is_finite()
        || !played_time_seconds.is_finite()
    {
        return Err(anyhow::anyhow!("non-finite character resources").into());
    }

    if resource_gold < 0.0 {
        return Err(AppError::UserError("not enough gold".to_string()));
    }
    if resource_gems < 0.0 {
        return Err(AppError::UserError("not enough gems".to_string()));
    }
    if resource_shards < 0.0 {
        return Err(AppError::UserError("not enough power shards".to_string()));
    }

    Ok(CharacterResources {
        resource_gems: resource_gems.into(),
        resource_shards: resource_shards.into(),
        resource_gold: resource_gold.into(),
        played_time_seconds,
    })
}

// pub async fn update_character_resources<'c>(
//     executor: impl DbExecutor<'c>,
//     character_id: &UserCharacterId,
//     resource_gems: Finite,
//     resource_shards: Finite,
//     resource_gold: Finite,
//     played_time_seconds: f64,
// ) -> Result<CharacterResources, sqlx::Error> {
//     let resources = sqlx::query_as!(
//         CharacterResourcesEntry,
//         r#"
//         UPDATE characters
//         SET
//             resource_gems = resource_gems + $2,
//             resource_shards = resource_shards + $3,
//             resource_gold = resource_gold + $4,
//             played_time_seconds = played_time_seconds + $5,
//             updated_at = CURRENT_TIMESTAMP
//         WHERE character_id = $1
//         RETURNING resource_gems, resource_shards, resource_gold, played_time_seconds
//         "#,
//         character_id,
//         resource_gems.get(),
//         resource_shards.get(),
//         resource_gold.get(),
//         played_time_seconds,
//     )
//     .fetch_one(executor)
//     .await
// }

pub async fn set_character_stamina<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
    resource_stamina: f64,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"
        UPDATE characters
        SET
            resource_stamina = $2,
            updated_at = CURRENT_TIMESTAMP
        WHERE character_id = $1
        "#,
        character_id,
        resource_stamina,
    )
    .execute(executor)
    .await?;

    Ok(())
}

pub async fn update_character_power_level<'c>(
    executor: &mut Transaction<'c, Database>,
    character_id: &UserCharacterId,
    power_level: i32,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"
        UPDATE characters
        SET
            max_area_level = CASE WHEN max_area_level > $2 THEN max_area_level ELSE $2 END,
            updated_at = CURRENT_TIMESTAMP
        WHERE character_id = $1
        "#,
        character_id,
        power_level,
    )
    .execute(&mut **executor)
    .await?;

    Ok(())
}

pub async fn update_character_area_progress<'c>(
    executor: &mut Transaction<'c, Database>,
    character_id: &UserCharacterId,
    area_id: &str,
    progress: &CharacterAreaProgressUpdate,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO character_area_completed (
            character_id, area_id, max_area_level, max_power_shard_level, quest_completed,
            monsters_killed, champion_monsters_killed, bosses_killed, areas_completed,
            edicts_spent, gems_obtained, player_deaths, elapsed_time_seconds
         ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
         ON CONFLICT(character_id, area_id) DO UPDATE
         SET max_area_level = CASE
            WHEN EXCLUDED.max_area_level > character_area_completed.max_area_level
            THEN EXCLUDED.max_area_level
            ELSE character_area_completed.max_area_level
         END,
         max_power_shard_level = CASE
            WHEN EXCLUDED.max_power_shard_level > character_area_completed.max_power_shard_level
            THEN EXCLUDED.max_power_shard_level
            ELSE character_area_completed.max_power_shard_level
         END,
         quest_completed = CASE
            WHEN EXCLUDED.quest_completed THEN TRUE
            ELSE character_area_completed.quest_completed
         END,
         monsters_killed = character_area_completed.monsters_killed + EXCLUDED.monsters_killed,
         champion_monsters_killed = character_area_completed.champion_monsters_killed + EXCLUDED.champion_monsters_killed,
         bosses_killed = character_area_completed.bosses_killed + EXCLUDED.bosses_killed,
         areas_completed = character_area_completed.areas_completed + EXCLUDED.areas_completed,
         edicts_spent = character_area_completed.edicts_spent + EXCLUDED.edicts_spent,
         gems_obtained = character_area_completed.gems_obtained + EXCLUDED.gems_obtained,
         player_deaths = character_area_completed.player_deaths + EXCLUDED.player_deaths,
         elapsed_time_seconds = character_area_completed.elapsed_time_seconds + EXCLUDED.elapsed_time_seconds,
         updated_at = CURRENT_TIMESTAMP;",
        character_id,
        area_id,
        progress.max_area_level_ever,
        progress.max_power_shard_level_ever,
        progress.quest_completed,
        progress.monsters_killed,
        progress.champion_monsters_killed,
        progress.bosses_killed,
        progress.areas_completed,
        progress.edicts_spent,
        progress.gems_obtained,
        progress.player_deaths,
        progress.elapsed_time_seconds,
    )
    .execute(&mut **executor)
    .await?;

    Ok(())
}

pub async fn delete_character(
    db_pool: &DbPool,
    character_id: &UserCharacterId,
) -> Result<(), sqlx::Error> {
    db::game_instances::delete_game_instance_data(db_pool, character_id).await?;
    db::game_sessions::end_session(db_pool, character_id).await?;
    sqlx::query!(
        r#"
        UPDATE characters
        SET
            deleted_at = CURRENT_TIMESTAMP,
            updated_at = CURRENT_TIMESTAMP
        WHERE character_id = $1
        "#,
        character_id,
    )
    .execute(db_pool)
    .await?;

    Ok(())
}
