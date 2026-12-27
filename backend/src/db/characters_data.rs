use sqlx::{FromRow, Transaction};

use shared::{
    constants::DATA_VERSION,
    data::{
        passive::PassivesTreeAscension,
        pets::PlayerPets,
        player::PlayerInventory,
        skill_mastery::PlayerSkillMasteries,
        temple::PlayerBenedictions,
        user::{UserCharacterId, UserId},
    },
};

use crate::{
    db::pool::{Database, DbExecutor},
    game::data::{inventory_data::InventoryData, passives::PassivesTreeAscensionData},
};

use super::utc_datetime::UtcDateTime;

#[derive(Debug, FromRow)]
#[allow(dead_code)]
pub struct CharacterDataEntry {
    pub character_id: UserCharacterId,

    pub data_version: String,
    pub inventory_data: Vec<u8>,
    pub passives_data: Option<Vec<u8>>,
    pub benedictions_data: Option<Vec<u8>>,
    pub skill_masteries_data: Option<Vec<u8>>,
    pub pets_data: Option<Vec<u8>>,

    pub created_at: UtcDateTime,
    pub updated_at: UtcDateTime,
}

/// Run as the first statement in a transaction. Database locks the existing row.
pub async fn lock_character_data(
    tx: &mut Transaction<'_, Database>,
    character_id: &UserCharacterId,
    user_id: &UserId, // Needed to ensure locking only authorized character
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE characters_data SET updated_at = updated_at
         WHERE character_id = $1 AND EXISTS (
             SELECT 1 FROM characters WHERE character_id = $1 AND user_id = $2
         )",
        character_id,
        user_id,
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn save_character_pets<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
    pets: &PlayerPets,
) -> anyhow::Result<bool> {
    let pets_data = rmp_serde::to_vec(pets)?;
    let result = sqlx::query!(
        "UPDATE characters_data SET
            data_version = $2,
            pets_data = $3,
            updated_at = CURRENT_TIMESTAMP
         WHERE character_id = $1",
        character_id,
        DATA_VERSION,
        pets_data,
    )
    .execute(executor)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn load_character_pets<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
) -> anyhow::Result<PlayerPets> {
    let pets_data = sqlx::query_scalar!(
        "SELECT pets_data FROM characters_data WHERE character_id = $1",
        character_id,
    )
    .fetch_optional(executor)
    .await?
    .flatten();
    Ok(pets_data
        .and_then(|data| rmp_serde::from_slice(&data).ok())
        .unwrap_or_default())
}

pub async fn save_character_inventory<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
    inventory: &PlayerInventory,
) -> anyhow::Result<()> {
    let inventory_data = InventoryData {
        equipped: inventory
            .equipped_items()
            .map(|(item_slot, item_specs)| (item_slot, item_specs.modifiers.clone()))
            .collect(),
        bag: inventory
            .bag
            .iter()
            .map(|item_specs| item_specs.modifiers.clone())
            .collect(),
        max_bag_size: inventory.max_bag_size,
    };

    upsert_character_inventory_data(executor, character_id, rmp_serde::to_vec(&inventory_data)?)
        .await?;
    Ok(())
}

pub(in crate::db) async fn upsert_character_inventory_data<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
    inventory_data: Vec<u8>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO characters_data (character_id, data_version, inventory_data) VALUES ($1, $2, $3)
         ON CONFLICT(character_id) DO UPDATE SET
            data_version = $2,
            inventory_data = EXCLUDED.inventory_data,
            updated_at = CURRENT_TIMESTAMP",
        character_id,
        DATA_VERSION,
        inventory_data
    )
    .execute(executor)
    .await?;

    Ok(())
}

pub async fn save_character_skill_masteries<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
    skill_masteries: &PlayerSkillMasteries,
) -> anyhow::Result<()> {
    Ok(upsert_character_skill_masteries_data(
        executor,
        character_id,
        rmp_serde::to_vec(&skill_masteries)?,
    )
    .await?)
}

pub(in crate::db) async fn upsert_character_skill_masteries_data<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
    skill_masteries_data: Vec<u8>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE characters_data SET
            data_version = $2,
            skill_masteries_data = $3,
            updated_at = CURRENT_TIMESTAMP
        WHERE character_id = $1",
        character_id,
        DATA_VERSION,
        skill_masteries_data
    )
    .execute(executor)
    .await?;

    Ok(())
}

pub async fn save_character_passives<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
    passives: &PassivesTreeAscension,
) -> anyhow::Result<()> {
    Ok(upsert_character_passives_data(
        executor,
        character_id,
        rmp_serde::to_vec(&PassivesTreeAscensionData::from(passives))?,
    )
    .await?)
}

pub(in crate::db) async fn upsert_character_passives_data<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
    passives_data: Vec<u8>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE characters_data SET
            data_version = $2,
            passives_data = $3,
            updated_at = CURRENT_TIMESTAMP
        WHERE character_id = $1",
        character_id,
        DATA_VERSION,
        passives_data,
    )
    .execute(executor)
    .await?;

    Ok(())
}

pub async fn save_character_benedictions<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
    player_benedictions: &PlayerBenedictions,
) -> anyhow::Result<()> {
    Ok(upsert_character_benedictions_data(
        executor,
        character_id,
        rmp_serde::to_vec(player_benedictions)?,
    )
    .await?)
}

async fn upsert_character_benedictions_data<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
    benedictions_data: Vec<u8>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE characters_data SET
            data_version = $2,
            benedictions_data = $3,
            updated_at = CURRENT_TIMESTAMP
        WHERE character_id = $1",
        character_id,
        DATA_VERSION,
        benedictions_data
    )
    .execute(executor)
    .await?;

    Ok(())
}

pub async fn load_inventory_data<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
) -> anyhow::Result<Option<InventoryData>> {
    let character_data = read_character_data(executor, character_id).await?;
    if let Some(character_data) = character_data {
        Ok(Some(rmp_serde::from_slice(&character_data.inventory_data)?))
    } else {
        Ok(None)
    }
}

pub async fn load_character_data<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
) -> anyhow::Result<
    Option<(
        InventoryData,
        PassivesTreeAscensionData,
        PlayerBenedictions,
        PlayerSkillMasteries,
    )>,
> {
    let character_data = read_character_data(executor, character_id).await?;
    if let Some(character_data) = character_data {
        Ok(Some((
            rmp_serde::from_slice(&character_data.inventory_data)?,
            character_data
                .passives_data
                .and_then(|passives_data| {
                    rmp_serde::from_slice::<PassivesTreeAscensionData>(&passives_data).ok()
                })
                .unwrap_or_default(),
            character_data
                .benedictions_data
                .and_then(|benedictions_data| {
                    rmp_serde::from_slice::<PlayerBenedictions>(&benedictions_data).ok()
                })
                .unwrap_or_default(),
            character_data
                .skill_masteries_data
                .and_then(|skill_masteries_data| {
                    rmp_serde::from_slice::<PlayerSkillMasteries>(&skill_masteries_data).ok()
                })
                .unwrap_or_default(),
        )))
    } else {
        Ok(None)
    }
}

async fn read_character_data<'c>(
    executor: impl DbExecutor<'c>,
    character_id: &UserCharacterId,
) -> Result<Option<CharacterDataEntry>, sqlx::Error> {
    sqlx::query_as!(
        CharacterDataEntry,
        r#"
        SELECT
            character_id as "character_id: UserCharacterId",
            data_version,
            inventory_data,
            passives_data,
            benedictions_data,
            skill_masteries_data,
            pets_data,
            created_at,
            updated_at
         FROM characters_data WHERE character_id = $1
         "#,
        character_id
    )
    .fetch_optional(executor)
    .await
}
