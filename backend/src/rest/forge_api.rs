use anyhow::Result;

use axum::{Extension, Json, Router, extract::State, middleware, routing::post};

use shared::{
    constants,
    data::{
        achievements::AchievementCounter,
        forge::{self, affix_operation_price},
        item::{ItemCategory, ItemRarity},
        realms::Realm,
    },
    http::{
        client::{
            ForgeAffixOperation, ForgeAffixRequest, ForgeImbueRequest, ForgeRerollRequest,
            ForgeSacrificeRequest, ForgeTemperRequest, ForgeUpgradeRequest, GambleItemRequest,
        },
        server::{
            ForgeAffixResponse, ForgeImbueResponse, ForgeRerollResponse, ForgeSacrificeResponse,
            ForgeTemperResponse, ForgeUpgradeResponse, GambleItemResponse,
        },
    },
};

use crate::{
    app_state::{AppState, MasterStore},
    auth::{self, User},
    db::{self},
    game::systems::{
        forge_controller, inventory_controller, items_controller,
        loot_generator::{self, GenerateLootTemplate},
    },
    integration::chat::ChatIntegration,
    rest::utils::{buy_with_gems, load_player_town_inventory},
};

use super::AppError;

pub fn routes(app_state: AppState) -> Router<AppState> {
    Router::new()
        .route("/forge/affix", post(post_affix))
        .route("/forge/upgrade", post(post_upgrade))
        .route("/forge/temper", post(post_temper))
        .route("/forge/reroll", post(post_reroll))
        .route("/forge/sacrifice", post(post_sacrifice))
        .route("/forge/imbue", post(post_imbue))
        .route("/forge/gamble", post(post_gamble))
        .layer(middleware::from_fn_with_state(
            app_state,
            auth::authorization_middleware,
        ))
}

pub async fn post_temper(
    State(db_pool): State<db::DbPool>,
    State(master_store): State<MasterStore>,
    Extension(user): Extension<User>,
    Json(payload): Json<ForgeTemperRequest>,
) -> Result<Json<ForgeTemperResponse>, AppError> {
    let mut tx = db_pool.begin().await?;

    let (_, mut inventory) =
        load_player_town_inventory(&mut tx, &master_store, &user, &payload.character_id).await?;

    let item = inventory
        .bag
        .get_mut(payload.item_index as usize)
        .ok_or(AppError::NotFound)?;
    let item_base = master_store.items_store.get_item_base(item)?;

    let resource_gems = buy_with_gems(
        &mut tx,
        &payload.character_id,
        forge::temper_item_price(item_base, &item.modifiers).ok_or(AppError::UserError(
            "item cannot be tempered further".into(),
        ))?,
    )
    .await?;

    *item = forge_controller::temper_item(&master_store.items_store, item)?;

    db::characters_data::save_character_inventory(&mut *tx, &payload.character_id, &inventory)
        .await?;

    tx.commit().await?;

    Ok(Json(ForgeTemperResponse {
        resource_gems,
        inventory,
    }))
}

pub async fn post_reroll(
    State(db_pool): State<db::DbPool>,
    State(master_store): State<MasterStore>,
    Extension(user): Extension<User>,
    Json(payload): Json<ForgeRerollRequest>,
) -> Result<Json<ForgeRerollResponse>, AppError> {
    let mut tx = db_pool.begin().await?;

    let (_, mut inventory) =
        load_player_town_inventory(&mut tx, &master_store, &user, &payload.character_id).await?;

    let item = inventory
        .bag
        .get_mut(payload.item_index as usize)
        .ok_or(AppError::NotFound)?;

    let resource_gems = buy_with_gems(
        &mut tx,
        &payload.character_id,
        forge::reroll_price(&item.affixes, item.modifiers.rarity),
    )
    .await?;

    *item = forge_controller::reroll_item(&master_store.items_store, item)?;

    db::characters_data::save_character_inventory(&mut *tx, &payload.character_id, &inventory)
        .await?;
    tx.commit().await?;

    Ok(Json(ForgeRerollResponse {
        resource_gems,
        inventory,
    }))
}

pub async fn post_affix(
    State(db_pool): State<db::DbPool>,
    State(master_store): State<MasterStore>,
    Extension(user): Extension<User>,
    Json(payload): Json<ForgeAffixRequest>,
) -> Result<Json<ForgeAffixResponse>, AppError> {
    let mut tx = db_pool.begin().await?;

    let (_, mut inventory) =
        load_player_town_inventory(&mut tx, &master_store, &user, &payload.character_id).await?;

    let item = inventory
        .bag
        .get_mut(payload.item_index as usize)
        .ok_or(AppError::NotFound)?;
    let item_base = master_store.items_store.get_item_base(item)?;

    let resource_gems = buy_with_gems(
        &mut tx,
        &payload.character_id,
        affix_operation_price(payload.operation, item.modifiers.count_presuffixes(), item)
            .ok_or(AppError::UserError("forge operation unavailable".into()))?,
    )
    .await?;

    if !match payload.operation {
        ForgeAffixOperation::Add(affix_type) => loot_generator::add_affix(
            &master_store.items_store,
            item_base,
            &mut item.modifiers,
            affix_type,
        ),
        ForgeAffixOperation::Remove => {
            loot_generator::remove_affix(&master_store.items_store, item_base, &mut item.modifiers)
        }
    } {
        return Err(AppError::UserError("forge operation failed".into()));
    }

    *item = items_controller::create_item_specs(
        &master_store.items_store,
        item_base,
        item.modifiers.clone(),
        Default::default(),
    );

    if let ForgeAffixOperation::Add(_) = payload.operation
        && let Some(last_affix) = item.affixes.last()
        && last_affix.item_level == 600
        && item.slot.is_some()
    {
        db::character_achievements::increase_counter(
            &mut tx,
            &payload.character_id,
            AchievementCounter::AddAffix600,
            1,
        )
        .await?;
    }

    db::characters_data::save_character_inventory(&mut *tx, &payload.character_id, &inventory)
        .await?;

    tx.commit().await?;

    Ok(Json(ForgeAffixResponse {
        resource_gems,
        inventory,
    }))
}

pub async fn post_upgrade(
    State(db_pool): State<db::DbPool>,
    State(master_store): State<MasterStore>,
    Extension(user): Extension<User>,
    Json(payload): Json<ForgeUpgradeRequest>,
) -> Result<Json<ForgeUpgradeResponse>, AppError> {
    let mut tx = db_pool.begin().await?;

    let (_, mut inventory) =
        load_player_town_inventory(&mut tx, &master_store, &user, &payload.character_id).await?;

    let item = inventory
        .bag
        .get_mut(payload.item_index as usize)
        .ok_or(AppError::NotFound)?;
    let item_base = master_store.items_store.get_item_base(item)?;

    let resource_gems = buy_with_gems(
        &mut tx,
        &payload.character_id,
        forge::upgrade_item_price(item_base, &item.modifiers).ok_or(AppError::UserError(
            "maximum upgrade level reached for that item".into(),
        ))?,
    )
    .await?;

    *item = forge_controller::upgrade_item(&master_store.items_store, item)?;

    db::characters_data::save_character_inventory(&mut *tx, &payload.character_id, &inventory)
        .await?;

    tx.commit().await?;

    Ok(Json(ForgeUpgradeResponse {
        resource_gems,
        inventory,
    }))
}

pub async fn post_sacrifice(
    State(db_pool): State<db::DbPool>,
    State(master_store): State<MasterStore>,
    Extension(user): Extension<User>,
    Json(payload): Json<ForgeSacrificeRequest>,
) -> Result<Json<ForgeSacrificeResponse>, AppError> {
    let mut tx = db_pool.begin().await?;

    let (_, mut inventory) =
        load_player_town_inventory(&mut tx, &master_store, &user, &payload.character_id).await?;

    let bag_index = payload.item_index as usize;
    let item = inventory.bag.get(bag_index).ok_or(AppError::NotFound)?;

    if item.slot.is_some() && item.required_level == 600 {
        db::character_achievements::increase_counter(
            &mut tx,
            &payload.character_id,
            AchievementCounter::SacrificeEquipment600,
            1,
        )
        .await?;
    }

    let resource_gems =
        buy_with_gems(&mut tx, &payload.character_id, forge::sacrifice_price(item)).await?;

    inventory.bag[bag_index] = forge_controller::sacrifice(&master_store.items_store, item)?;
    db::characters_data::save_character_inventory(&mut *tx, &payload.character_id, &inventory)
        .await?;
    tx.commit().await?;

    Ok(Json(ForgeSacrificeResponse {
        resource_gems,
        inventory,
    }))
}

pub async fn post_imbue(
    State(db_pool): State<db::DbPool>,
    State(master_store): State<MasterStore>,
    Extension(user): Extension<User>,
    Json(payload): Json<ForgeImbueRequest>,
) -> Result<Json<ForgeImbueResponse>, AppError> {
    let mut tx = db_pool.begin().await?;

    let (_, mut inventory) =
        load_player_town_inventory(&mut tx, &master_store, &user, &payload.character_id).await?;

    let item_index = payload.item_index as usize;
    let soul_index = payload.soul_index as usize;

    let soul = inventory
        .bag
        .get(soul_index)
        .cloned()
        .ok_or(AppError::NotFound)?;
    let item = inventory
        .bag
        .get_mut(item_index)
        .ok_or(AppError::NotFound)?;

    if soul.modifiers.rarity == ItemRarity::Unique {
        db::character_achievements::increase_counter(
            &mut tx,
            &payload.character_id,
            AchievementCounter::ImbueUniqueSoul,
            1,
        )
        .await?;
    }

    *item = forge_controller::imbue(&master_store.items_store, item, &soul)?;

    inventory.bag.remove(soul_index);

    db::characters_data::save_character_inventory(&mut *tx, &payload.character_id, &inventory)
        .await?;
    tx.commit().await?;

    Ok(Json(ForgeImbueResponse { inventory }))
}

pub async fn post_gamble(
    State(db_pool): State<db::DbPool>,
    State(master_store): State<MasterStore>,
    State(chat_integration): State<ChatIntegration>,
    Extension(user): Extension<User>,
    Json(payload): Json<GambleItemRequest>,
) -> Result<Json<GambleItemResponse>, AppError> {
    if !constants::GAMBLE_ITEM_CATEGORIES.contains(&payload.item_category) {
        return Err(AppError::UserError("forbidden item category".into()));
    }
    let mut tx = db_pool.begin().await?;

    let (character, mut inventory) =
        load_player_town_inventory(&mut tx, &master_store, &user, &payload.character_id).await?;

    if character.max_area_level < 100 {
        return Err(AppError::UserError("too low level".into()));
    }

    let resource_gems = buy_with_gems(
        &mut tx,
        &payload.character_id,
        forge::gamble_price(character.max_area_level as u16, payload.item_category),
    )
    .await?;

    let item_specs = loot_generator::generate_loot(
        &master_store.gamble_table.loot_table,
        &master_store.items_store,
        &GenerateLootTemplate {
            allow_unique: true,
            max_base: payload.item_category.is_some()
                && !payload
                    .item_category
                    .is_some_and(|item_category| item_category == ItemCategory::Map),
            max_affixes: true,
            filter_category: payload.item_category,
            prevent_categories: Default::default(),
        },
        character.max_area_level as u16,
        0,
        false,
        master_store.gamble_table.item_rarity,
        0.0,
        None,
    )
    .ok_or(AppError::NotFound)?;

    let realm = Realm::from(&character.realm_id);
    let new_unique = if item_specs.modifiers.rarity == ItemRarity::Unique {
        db::character_achievements::increase_counter(
            &mut tx,
            &payload.character_id,
            AchievementCounter::GambleUnique,
            1,
        )
        .await?;
        db::user_unlocks::unlock_realm_unique_item(
            &mut tx,
            &user.user_id,
            &character.character_id,
            realm,
            &item_specs.modifiers.base_item_id,
        )
        .await?
    } else {
        false
    };
    inventory_controller::store_item_to_bag(&mut inventory, item_specs)?;

    db::characters_data::save_character_inventory(&mut *tx, &payload.character_id, &inventory)
        .await?;

    tx.commit().await?;

    if new_unique && let Some(item_specs) = inventory.bag.last() {
        chat_integration
            .broadcast_new_unique(&character.character_name, realm, item_specs)
            .await;
    }

    Ok(Json(GambleItemResponse {
        resource_gems,
        inventory,
    }))
}
