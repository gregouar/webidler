use anyhow::Result;

use axum::{Extension, Json, Router, extract::State, middleware, routing::post};

use shared::{
    computations,
    data::{area::AreaLevel, values::NonNegative},
    http::{
        client::{
            InventoryDeleteRequest, InventoryEquipRequest, InventorySortRequest,
            InventoryUnequipRequest,
        },
        server::{
            InventoryDeleteResponse, InventoryEquipResponse, InventorySortResponse,
            InventoryUnequipResponse,
        },
    },
};

use crate::{
    app_state::{AppState, MasterStore},
    auth::{self, User},
    db,
    game::systems::inventory_controller,
    rest::utils::load_player_town_inventory,
};

use super::AppError;

pub fn routes(app_state: AppState) -> Router<AppState> {
    Router::new()
        .route("/inventory/equip", post(post_equip_item))
        .route("/inventory/unequip", post(post_unequip_item))
        .route("/inventory/delete", post(post_delete_items))
        .route("/inventory/sort", post(post_sort_inventory))
        .layer(middleware::from_fn_with_state(
            app_state,
            auth::authorization_middleware,
        ))
}

pub async fn post_sort_inventory(
    State(db_pool): State<db::DbPool>,
    State(master_store): State<MasterStore>,
    Extension(user): Extension<User>,
    Json(payload): Json<InventorySortRequest>,
) -> Result<Json<InventorySortResponse>, AppError> {
    let mut tx = db_pool.begin().await?;

    let (_, mut inventory) =
        load_player_town_inventory(&mut tx, &master_store, &user, &payload.character_id).await?;

    inventory_controller::sort_bag(&mut inventory, payload.sort_type);

    db::characters_data::save_character_inventory(&mut *tx, &payload.character_id, &inventory)
        .await?;

    tx.commit().await?;

    Ok(Json(InventorySortResponse { inventory }))
}

pub async fn post_equip_item(
    State(db_pool): State<db::DbPool>,
    State(master_store): State<MasterStore>,
    Extension(user): Extension<User>,
    Json(payload): Json<InventoryEquipRequest>,
) -> Result<Json<InventoryEquipResponse>, AppError> {
    let mut tx = db_pool.begin().await?;

    let (character, mut inventory) =
        load_player_town_inventory(&mut tx, &master_store, &user, &payload.character_id).await?;

    inventory_controller::equip_item_from_bag(
        character.max_area_level as AreaLevel,
        &mut inventory,
        payload.item_index,
    )?;

    db::characters_data::save_character_inventory(&mut *tx, &payload.character_id, &inventory)
        .await?;

    tx.commit().await?;

    Ok(Json(InventoryEquipResponse { inventory }))
}

pub async fn post_unequip_item(
    State(db_pool): State<db::DbPool>,
    State(master_store): State<MasterStore>,
    Extension(user): Extension<User>,
    Json(payload): Json<InventoryUnequipRequest>,
) -> Result<Json<InventoryUnequipResponse>, AppError> {
    let mut tx = db_pool.begin().await?;

    let (_, mut inventory) =
        load_player_town_inventory(&mut tx, &master_store, &user, &payload.character_id).await?;

    inventory_controller::unequip_item_to_bag(&mut inventory, payload.item_slot)?;

    db::characters_data::save_character_inventory(&mut *tx, &payload.character_id, &inventory)
        .await?;

    tx.commit().await?;

    Ok(Json(InventoryUnequipResponse { inventory }))
}

pub async fn post_delete_items(
    State(db_pool): State<db::DbPool>,
    State(master_store): State<MasterStore>,
    Extension(user): Extension<User>,
    Json(payload): Json<InventoryDeleteRequest>,
) -> Result<Json<InventoryDeleteResponse>, AppError> {
    let mut tx = db_pool.begin().await?;

    let (character, mut inventory) =
        load_player_town_inventory(&mut tx, &master_store, &user, &payload.character_id).await?;

    let mut item_indexes = payload.item_indexes;
    item_indexes.sort_by_key(|&i| i);

    let mut gold_reward: NonNegative = Default::default();
    let mut gems_reward: NonNegative = Default::default();
    for &item_index in item_indexes.iter().rev() {
        let item_specs = inventory_controller::remove_item_from_bag(&mut inventory, item_index)?;
        gold_reward += computations::item_gold_price(
            item_specs
                .modifiers
                .level
                .min(character.max_area_level as u16),
            item_specs.modifiers.rarity,
        );
        gems_reward += computations::item_gems_price(
            item_specs.modifiers.level,
            item_specs.modifiers.rarity,
            character.is_ssf,
        );
    }

    let character_resources = db::characters::update_character_resources(
        &mut *tx,
        &payload.character_id,
        gems_reward.get(),
        0.0,
        gold_reward.get(),
        0.0,
    )
    .await?;

    db::characters_data::save_character_inventory(&mut *tx, &payload.character_id, &inventory)
        .await?;

    tx.commit().await?;

    Ok(Json(InventoryDeleteResponse {
        inventory,
        resource_gold: character_resources.resource_gold,
        resource_gems: character_resources.resource_gems,
        gold_reward,
        gems_reward,
    }))
}
