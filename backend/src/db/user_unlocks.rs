use chrono::{DateTime, Utc};
use sqlx::Transaction;
use std::collections::{HashMap, HashSet};

use shared::{
    data::{
        item::BaseItemId,
        realms::Realm,
        user::{UniquesCollection, UserCharacterId, UserId, UserUnlocks},
    },
    http::server::{RealmUniqueDiscovery, RealmUniquesCollection},
};

use crate::{
    constants::DATA_VERSION,
    db::{
        pool::{Database, DbExecutor, DbPool},
        utc_datetime::UtcDateTime,
    },
};

pub async fn load_user_unlocks(
    db_pool: &DbPool,
    user_id: &UserId,
) -> Result<UserUnlocks, anyhow::Error> {
    let (achievements, cosmetics, pets, uniques_collection) = tokio::try_join!(
        read_achievements(db_pool, user_id),
        read_cosmetics(db_pool, user_id),
        read_pets(db_pool, user_id),
        read_uniques_collection(db_pool, user_id)
    )?;

    Ok(UserUnlocks {
        achievements,
        cosmetics,
        pets,
        uniques_collection,
    })
}

pub async fn read_achievements<'c>(
    executor: impl DbExecutor<'c>,
    user_id: &UserId,
) -> Result<HashMap<String, DateTime<Utc>>, sqlx::Error> {
    Ok(sqlx::query!(
        r#"
        SELECT
            achievement_id,
            unlocked_at as "unlocked_at: UtcDateTime"
        FROM user_achievements
        WHERE user_id = $1
        "#,
        user_id
    )
    .fetch_all(executor)
    .await?
    .into_iter()
    .map(|row| (row.achievement_id, row.unlocked_at.into()))
    .collect())
}

pub async fn unlock_achievement(
    tx: &mut Transaction<'_, Database>,
    user_id: &UserId,
    achievement_id: &str,
) -> Result<bool, sqlx::Error> {
    Ok(sqlx::query!(
            "INSERT INTO user_achievements (user_id, achievement_id, data_version) VALUES ($1, $2, $3) ON CONFLICT(user_id, achievement_id) DO NOTHING",
            user_id,
            achievement_id,
            DATA_VERSION,
        )
        .execute(&mut **tx)
        .await?
        .rows_affected()
            > 0)
}

pub async fn read_cosmetics<'c>(
    executor: impl DbExecutor<'c>,
    user_id: &UserId,
) -> Result<HashSet<String>, sqlx::Error> {
    Ok(sqlx::query_scalar!(
        "SELECT cosmetic_id FROM user_cosmetics WHERE user_id = $1",
        user_id
    )
    .fetch_all(executor)
    .await?
    .into_iter()
    .collect())
}

pub async fn unlock_cosmetic(
    tx: &mut Transaction<'_, Database>,
    user_id: &UserId,
    cosmetic_id: &str,
) -> Result<bool, sqlx::Error> {
    Ok(sqlx::query!(
            "INSERT INTO user_cosmetics (user_id, cosmetic_id) VALUES ($1, $2) ON CONFLICT(user_id, cosmetic_id) DO NOTHING",
            user_id,
            cosmetic_id,
        )
        .execute(&mut **tx)
        .await?
        .rows_affected()
            > 0)
}

pub async fn read_pets<'c>(
    executor: impl DbExecutor<'c>,
    user_id: &UserId,
) -> Result<HashSet<String>, sqlx::Error> {
    Ok(
        sqlx::query_scalar::<_, String>("SELECT pet_id FROM user_pets WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(executor)
            .await?
            .into_iter()
            .collect(),
    )
}

pub async fn unlock_pet(
    tx: &mut Transaction<'_, Database>,
    user_id: &UserId,
    pet_id: &str,
) -> Result<bool, sqlx::Error> {
    Ok(sqlx::query!(
            "INSERT INTO user_pets (user_id, pet_id) VALUES ($1, $2) ON CONFLICT(user_id, pet_id) DO NOTHING",
            user_id,
            pet_id,
        )
        .execute(&mut **tx)
        .await?
        .rows_affected()
            > 0)
}

pub async fn unlock_user_unique_collection(
    tx: &mut Transaction<'_, Database>,
    user_id: &UserId,
    realm: Realm,
    item_id: &BaseItemId,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO user_uniques_collection (user_id, realm_id, item_id, data_version)
         VALUES ($1, $2, $3, $4) ON CONFLICT(user_id, realm_id, item_id) DO NOTHING",
        user_id,
        realm.realm_id(),
        item_id.as_str(),
        DATA_VERSION,
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn unlock_realm_unique_item(
    tx: &mut Transaction<'_, Database>,
    user_id: &UserId,
    character_id: &UserCharacterId,
    realm: Realm,
    item_id: &BaseItemId,
) -> Result<bool, sqlx::Error> {
    unlock_user_unique_collection(tx, user_id, realm, item_id).await?;
    let realm_unlock = sqlx::query!(
        "INSERT INTO realm_uniques_collection (realm_id, item_id, character_id, data_version)
         VALUES ($1, $2, $3, $4) ON CONFLICT(realm_id, item_id) DO NOTHING",
        realm.realm_id(),
        item_id.as_str(),
        character_id,
        DATA_VERSION,
    )
    .execute(&mut **tx)
    .await?;
    Ok(realm_unlock.rows_affected() > 0)
}

pub async fn read_uniques_collection<'c>(
    executor: impl DbExecutor<'c>,
    user_id: &UserId,
) -> Result<UniquesCollection, sqlx::Error> {
    Ok(sqlx::query!(
        r#"SELECT realm_id, item_id, unlocked_at AS "unlocked_at: UtcDateTime"
           FROM user_uniques_collection WHERE user_id = $1"#,
        user_id,
    )
    .fetch_all(executor)
    .await?
    .into_iter()
    .fold(Default::default(), |mut acc, row| {
        acc.entry(Realm::from(&row.realm_id))
            .or_default()
            .insert(row.item_id.into(), row.unlocked_at.into());
        acc
    }))
}

pub async fn read_realm_uniques_collection(
    db_pool: &DbPool,
) -> Result<RealmUniquesCollection, sqlx::Error> {
    Ok(sqlx::query!(
        r#"SELECT r.realm_id, r.item_id, c.character_name, r.unlocked_at AS "unlocked_at: UtcDateTime"
         FROM realm_uniques_collection r
         JOIN characters c ON c.character_id = r.character_id"#,
    )
    .fetch_all(db_pool)
    .await?
    .into_iter()
    .fold(RealmUniquesCollection::new(), |mut collection, row| {
        collection.entry(Realm::from(&row.realm_id)).or_default().insert(
            row.item_id.into(),
            RealmUniqueDiscovery {
                character_name: row.character_name,
                unlocked_at: row.unlocked_at.into(),
            },
        );
        collection
    }))
}
