use sqlx::FromRow;

use shared::data::{
    realms::RealmId,
    user::{UserCharacterId, UserId},
};

use super::{characters_data, pool::DbPool, utc_datetime::UtcDateTime};

pub type SessionId = i64;

#[derive(Debug, FromRow)]
pub struct SessionEntry {
    pub session_id: SessionId,

    pub character_id: UserCharacterId,

    pub created_at: UtcDateTime,
    pub ended_at: UtcDateTime,
}

#[derive(Debug, FromRow)]
pub struct SessionGlimpse {
    pub realm_id: RealmId,
    pub user_id: UserId,
    pub username: Option<String>,
    pub character_id: UserCharacterId,
    pub character_name: String,
    pub created_at: UtcDateTime,
    pub area_id: String,
    pub area_level: i32,
}

/// Return Ok(None) if an active session already exists for this character, or
/// for another character of the same user in the same realm when parallel
/// characters are not allowed.
pub async fn create_session(
    db_pool: &DbPool,
    character_id: &UserCharacterId,
    user_id: &UserId,
    allow_parallel_characters: bool,
) -> Result<Option<SessionId>, sqlx::Error> {
    let mut tx = db_pool.begin().await?;
    characters_data::lock_character_data(&mut tx, character_id, user_id).await?;

    let res = sqlx::query_scalar!(
        r#"
        WITH target_character AS (
            SELECT user_id, realm_id
            FROM characters
            WHERE character_id = $1
        )
        INSERT INTO game_sessions (character_id)
        SELECT $1
        WHERE $2 OR NOT EXISTS (
            SELECT 1
            FROM game_sessions gs
            INNER JOIN characters c ON c.character_id = gs.character_id
            INNER JOIN target_character tc
                ON tc.user_id = c.user_id
               AND tc.realm_id = c.realm_id
               AND c.deleted_at IS NULL
            WHERE gs.ended_at = '9999-01-01 23:59:59'
        )
        RETURNING session_id as "session_id!"
        "#,
        character_id,
        allow_parallel_characters,
    )
    .fetch_optional(&mut *tx)
    .await;

    match res {
        Ok(session_id) => {
            tx.commit().await?;
            Ok(session_id)
        }
        Err(sqlx::Error::Database(db_err)) if db_err.is_unique_violation() => {
            tx.rollback().await?;
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

pub async fn count_active_sessions(db_pool: &DbPool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) as "count!" 
        FROM game_sessions
        WHERE ended_at = '9999-01-01 23:59:59'
        "#,
    )
    .fetch_one(db_pool)
    .await
}

pub async fn glimpse_active_sessions(
    db_pool: &DbPool,
    limit: i64,
) -> Result<Vec<SessionGlimpse>, sqlx::Error> {
    sqlx::query_as!(
        SessionGlimpse,
        r#"
        SELECT
            characters.realm_id as "realm_id!",
            users.user_id as "user_id: UserId",
            users.username,
            characters.character_id as "character_id: UserCharacterId",
            characters.character_name,
            game_sessions.created_at,
            area_id,
            area_level as "area_level: i32"
        FROM game_sessions
        INNER JOIN characters ON characters.character_id = game_sessions.character_id
        INNER JOIN users ON characters.user_id = users.user_id
        INNER JOIN saved_game_instances ON saved_game_instances.character_id = game_sessions.character_id
        WHERE ended_at = '9999-01-01 23:59:59'
        ORDER BY RANDOM()
        LIMIT $1
        "#,
        limit
    )
    .fetch_all(db_pool)
    .await
}

pub async fn end_session(
    db_pool: &DbPool,
    character_id: &UserCharacterId,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"
        UPDATE game_sessions
        SET ended_at = CURRENT_TIMESTAMP
        WHERE character_id = $1 AND ended_at = '9999-01-01 23:59:59'
        "#,
        character_id,
    )
    .execute(db_pool)
    .await?;

    Ok(())
}

pub async fn clean_all_sessions(db_pool: &DbPool) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"
        UPDATE game_sessions
        SET ended_at = CURRENT_TIMESTAMP
        WHERE ended_at = '9999-01-01 23:59:59'
    "#,
    )
    .execute(db_pool)
    .await?;

    Ok(())
}
