use anyhow::{Result, anyhow};

use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    middleware,
    routing::{get, post},
};

use shared::{
    data::{
        item::ItemRarity,
        market::MarketItem,
        realms::Realm,
        stash::{StashId, StashType},
    },
    http::{
        client::{
            BrowseMarketItemsRequest, BuyMarketItemRequest, EditMarketItemRequest,
            RejectMarketItemRequest, SellMarketItemRequest,
        },
        server::{
            BrowseMarketItemsResponse, BuyMarketItemResponse, EditMarketItemResponse,
            GetMarketStashItemsResponse, RejectMarketItemResponse, SellMarketItemResponse,
        },
    },
};

use crate::{
    app_state::{AppState, MasterStore},
    auth::{self, User},
    db::{self, market::MarketEntry, stash_items::flatten_stats},
    game::{
        data::inventory_data::inventory_data_to_player_inventory,
        systems::{inventory_controller, items_controller, stashes_controller},
    },
    integration::chat::ChatIntegration,
    rest::utils::{
        MsgPack, buy_with_gems, verify_character_not_in_game, verify_character_user, verify_not_ssf,
    },
};

use super::AppError;

pub fn routes(app_state: AppState) -> Router<AppState> {
    Router::new()
        .route("/market", post(post_browse_market))
        .route("/market/buy", post(post_buy_market_item))
        .route("/market/reject", post(post_reject_market_item))
        .route("/market/sell", post(post_sell_market_item))
        .route("/market/edit", post(post_edit_market_item))
        .route("/market/listings/{stash_id}", get(get_market_stash_items))
        .layer(middleware::from_fn_with_state(
            app_state,
            auth::authorization_middleware,
        ))
}

pub async fn post_browse_market(
    State(db_pool): State<db::DbPool>,
    State(master_store): State<MasterStore>,
    Extension(user): Extension<User>,
    Json(payload): Json<BrowseMarketItemsRequest>,
) -> Result<Json<BrowseMarketItemsResponse>, AppError> {
    let (items, has_more) = db::market::read_market_items(
        &db_pool,
        &user.user_id,
        payload.realm,
        payload.filters,
        payload.skip as i64,
        payload.limit.into_inner(),
        payload.own_listings,
        payload.is_deleted,
    )
    .await?;

    Ok(Json(BrowseMarketItemsResponse {
        items: items
            .into_iter()
            .filter_map(|market_item_entry| into_market_item(&master_store, market_item_entry))
            .collect(),
        has_more,
    }))
}

pub async fn post_buy_market_item(
    State(db_pool): State<db::DbPool>,
    State(master_store): State<MasterStore>,
    State(chat_integration): State<ChatIntegration>,
    Extension(user): Extension<User>,
    Json(payload): Json<BuyMarketItemRequest>,
) -> Result<Json<BuyMarketItemResponse>, AppError> {
    let mut tx = db_pool.begin().await?;

    let character = db::characters::read_character(&mut *tx, &payload.character_id)
        .await?
        .ok_or(AppError::NotFound)?;

    verify_not_ssf(&character)?;
    verify_character_user(&character, &user)?;
    verify_character_not_in_game(&character)?;

    let market_buy_entry = db::market::buy_item(
        &mut tx,
        &character.realm_id,
        payload.item_index as i64,
        Some(user.user_id),
    )
    .await?
    .ok_or(AppError::NotFound)?;

    let item_bought = stashes_controller::take_stash_item(
        &mut tx,
        &master_store.items_store,
        None,
        market_buy_entry.stash_item_id,
    )
    .await?;

    // Allow seller to remove own listing
    let price = if character.user_id != item_bought.user_id {
        if let Some(recipient_id) = market_buy_entry.recipient_id
            && recipient_id != user.user_id
        {
            return Err(AppError::Forbidden);
        }

        market_buy_entry.price
    } else {
        Default::default()
    };

    let resource_gems = buy_with_gems(&mut tx, &payload.character_id, price).await?;

    db::stashes::update_stash_gems(&mut *tx, &item_bought.stash_id, price.get()).await?;

    let (inventory_data, _, _, _) =
        db::characters_data::load_character_data(&mut *tx, &payload.character_id)
            .await?
            .ok_or(anyhow!("inventory not found"))?;

    let mut inventory =
        inventory_data_to_player_inventory(&master_store.items_store, inventory_data);

    if character.user_id != item_bought.user_id
        && let Err(err) = chat_integration
            .send_private_message(
                item_bought.user_id,
                format!("Sold to {} for {:.0} Gems.", user.username, price.get()),
                Some(&item_bought.item_specs),
            )
            .await
    {
        tracing::warn!("failed to send chat message: {err}");
    }

    if character.user_id != item_bought.user_id
        && item_bought.item_specs.modifiers.rarity == ItemRarity::Unique
    {
        db::user_unlocks::unlock_user_unique_collection(
            &mut tx,
            &user.user_id,
            Realm::from(&character.realm_id),
            &item_bought.item_specs.modifiers.base_item_id,
        )
        .await?;
    }
    inventory_controller::store_item_to_bag(&mut inventory, item_bought.item_specs)?;

    db::characters_data::save_character_inventory(&mut *tx, &payload.character_id, &inventory)
        .await?;

    tx.commit().await?;

    Ok(Json(BuyMarketItemResponse {
        resource_gems,
        inventory,
    }))
}

pub async fn post_reject_market_item(
    State(db_pool): State<db::DbPool>,
    Extension(user): Extension<User>,
    Json(payload): Json<RejectMarketItemRequest>,
) -> Result<Json<RejectMarketItemResponse>, AppError> {
    if !db::market::reject_item(&db_pool, payload.item_index as i64, &user.user_id).await? {
        return Err(AppError::NotFound);
    }

    Ok(Json(RejectMarketItemResponse {}))
}

pub async fn post_sell_market_item(
    State(db_pool): State<db::DbPool>,
    State(master_store): State<MasterStore>,
    Extension(user): Extension<User>,
    Json(payload): Json<SellMarketItemRequest>,
) -> Result<Json<SellMarketItemResponse>, AppError> {
    let mut tx = db_pool.begin().await?;

    let character = db::characters::read_character(&mut *tx, &payload.character_id)
        .await?
        .ok_or(AppError::NotFound)?;

    verify_not_ssf(&character)?;
    verify_character_user(&character, &user)?;
    verify_character_not_in_game(&character)?;

    let mut stash =
        db::stashes::get_character_stash_by_type(&mut *tx, &character, StashType::Market)
            .await?
            .ok_or(AppError::NotFound)?;

    let (inventory_data, _, _, _) =
        db::characters_data::load_character_data(&mut *tx, &payload.character_id)
            .await?
            .ok_or(anyhow!("inventory not found"))?;

    let mut inventory =
        inventory_data_to_player_inventory(&master_store.items_store, inventory_data);

    let item_specs = (payload.item_index < inventory.bag.len())
        .then(|| inventory.bag.remove(payload.item_index))
        .ok_or(AppError::NotFound)?;

    let recipient_id = if let Some(username) = payload.recipient_name {
        let username = username.into_inner();
        Some(
            db::users::get_user_by_name(&mut *tx, &username)
                .await?
                .ok_or(AppError::UserError(format!(
                    "user '{}' not found",
                    username
                )))?,
        )
    } else {
        None
    };

    if recipient_id.unwrap_or_default() == user.user_id {
        return Err(AppError::UserError("cannot offer to yourself".into()));
    }

    let stash_item_id = stashes_controller::store_stash_item(
        &mut tx,
        &master_store.items_store,
        &payload.character_id,
        &mut stash,
        &item_specs,
    )
    .await?;

    let item_base = master_store.items_store.get_item_base(&item_specs)?;
    db::market::sell_item(
        &mut tx,
        &character.realm_id,
        &stash_item_id,
        recipient_id,
        payload.price,
        flatten_stats(item_base, &item_specs),
    )
    .await?;

    db::characters_data::save_character_inventory(&mut *tx, &payload.character_id, &inventory)
        .await?;

    tx.commit().await?;

    Ok(Json(SellMarketItemResponse {
        inventory,
        stash: stash.into(),
    }))
}

pub async fn post_edit_market_item(
    State(db_pool): State<db::DbPool>,
    State(master_store): State<MasterStore>,
    Extension(user): Extension<User>,
    Json(payload): Json<EditMarketItemRequest>,
) -> Result<Json<EditMarketItemResponse>, AppError> {
    let mut tx = db_pool.begin().await?;

    let character = db::characters::read_character(&mut *tx, &payload.character_id)
        .await?
        .ok_or(AppError::NotFound)?;

    verify_not_ssf(&character)?;
    verify_character_user(&character, &user)?;
    verify_character_not_in_game(&character)?;

    let market_item = db::market::buy_item(
        &mut tx,
        &character.realm_id,
        payload.item_index as i64,
        Some(user.user_id),
    )
    .await?
    .ok_or(AppError::NotFound)?;

    let item = stashes_controller::read_stash_item(
        &mut tx,
        &master_store.items_store,
        market_item.stash_item_id,
    )
    .await?;

    if item.user_id != character.user_id {
        return Err(AppError::Forbidden);
    }

    let item_base = master_store.items_store.get_item_base(&item.item_specs)?;
    db::market::sell_item(
        &mut tx,
        &character.realm_id,
        &market_item.stash_item_id,
        market_item.recipient_id,
        payload.price,
        flatten_stats(item_base, &item.item_specs),
    )
    .await?;

    tx.commit().await?;

    Ok(Json(EditMarketItemResponse {}))
}

pub async fn get_market_stash_items(
    State(db_pool): State<db::DbPool>,
    State(master_store): State<MasterStore>,
    Extension(user): Extension<User>,
    Path(stash_id): Path<StashId>,
) -> Result<MsgPack<GetMarketStashItemsResponse>, AppError> {
    let stash = db::stashes::get_stash(&db_pool, &stash_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if stash.user_id != user.user_id || stash.stash_type.0 != StashType::Market {
        return Err(AppError::Forbidden);
    }

    let items: Vec<_> = db::market::read_full_market_stash_items(&db_pool, stash_id)
        .await?
        .into_iter()
        .filter_map(|entry| into_market_item(&master_store, entry))
        .collect();

    Ok(MsgPack(GetMarketStashItemsResponse { items }))
}

fn into_market_item(master_store: &MasterStore, market_entry: MarketEntry) -> Option<MarketItem> {
    Some(MarketItem {
        item_id: market_entry.market_id as usize,
        owner_id: market_entry.owner_id,
        owner_name: market_entry.owner_name,
        recipient: market_entry.recipient_id.map(|recipient_id| {
            (
                recipient_id,
                market_entry.recipient_name.unwrap_or_default(),
            )
        }),
        rejected: market_entry.rejected,
        price: market_entry.price,

        item_specs: items_controller::init_item_specs_from_store(
            &master_store.items_store,
            serde_json::from_value(market_entry.item_data).ok()?,
        )?,

        created_at: market_entry.created_at.into(),

        deleted_at: market_entry.deleted_at.map(Into::into),
        deleted_by: market_entry.deleted_by_id.map(|deleted_by_id| {
            (
                deleted_by_id,
                market_entry.deleted_by_name.unwrap_or_default(),
            )
        }),
    })
}
