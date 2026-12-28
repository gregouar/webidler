use anyhow::Result;

use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Query, State},
    http::{HeaderName, header::CACHE_CONTROL},
    middleware,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;

use shared::{
    constants::DATA_VERSION,
    data::area::AreaLevel,
    http::{
        client::{
            AscendPassivesRequest, BuyBenedictionsRequest, SaveFavoriteSkillsRequest,
            SavePassivesRequest, SaveSkillMasteryUpgradesRequest, SocketPassiveRequest,
        },
        server::{
            AscendPassivesResponse, BuyBenedictionsResponse, GetMasterDataResponse,
            RealmUniquesCollection, SaveFavoriteSkillsResponse, SavePassivesResponse,
            SaveSkillMasteryUpgradesResponse, SocketPassiveResponse,
        },
    },
};

use crate::{
    app_state::{AppSettings, AppState, MasterStore},
    auth::{self, User},
    db,
    game::{
        data::passives::ascension_data_to_passives_tree_ascension,
        systems::{
            benedictions_controller, inventory_controller, items_controller, passives_controller,
            skill_masteries_controller, skills_updater,
        },
    },
    rest::utils::{
        MsgPack, load_player_town_inventory, verify_character_not_in_area, verify_character_user,
    },
};

use super::AppError;

pub fn routes(app_state: AppState) -> Router<AppState> {
    let auth_routes = Router::new()
        .route(
            "/game/realm-uniques-collection",
            get(get_realm_uniques_collection),
        )
        .route("/game/passives", post(post_ascend_passives))
        .route("/game/passives/socket", post(post_socket_passive))
        .route("/game/passives/build", post(post_save_passives_build))
        .route("/game/benedictions", post(post_buy_benedictions))
        .route(
            "/game/skill-masteries/favorites",
            post(post_save_favorite_skills),
        )
        .route(
            "/game/skill-masteries/upgrades",
            post(post_save_skill_mastery_upgrades),
        )
        .layer(middleware::from_fn_with_state(
            app_state,
            auth::authorization_middleware,
        ))
        .layer(DefaultBodyLimit::max(64 * 1024));

    Router::new()
        .route("/game/master-data", get(get_master_data))
        .merge(auth_routes)
}

#[derive(Deserialize)]
struct MasterDataQuery {
    data_version: Option<String>,
}

async fn get_master_data(
    State(master_store): State<MasterStore>,
    State(app_settings): State<AppSettings>,
    Query(query): Query<MasterDataQuery>,
) -> Response {
    if matches!(query.data_version.as_deref(), Some(version) if version != DATA_VERSION) {
        return (
            [(CACHE_CONTROL, "no-store")],
            AppError::UserError("The requested data version is unavailable".into()),
        )
            .into_response();
    }

    let is_versioned = query.data_version.as_deref() == Some(DATA_VERSION);
    let (cache_control, accel_expires) = if !app_settings.master_data_cache_enabled {
        ("no-store", "0")
    } else if is_versioned {
        ("public, max-age=31536000, immutable", "31536000")
    } else {
        ("no-cache", "0")
    };

    let master_data = GetMasterDataResponse {
        areas: master_store
            .area_blueprints_store
            .iter()
            .map(|(k, v)| (k.clone(), v.specs.clone()))
            .collect(),
        skills: (*master_store.skills_store).clone().into_iter().collect(),
        skill_masteries: master_store
            .skill_masteries_store
            .as_ref()
            .clone()
            .into_iter()
            .collect(),
        statuses: (*master_store.statuses_store).clone().into_iter().collect(),
        cosmetics: (*master_store.cosmetics_store).clone(),
        pets: (*master_store.pets_store).clone(),
        achievements: (*master_store.achievements_store).clone(),
        passives_tree_specs: master_store
            .passives_store
            .get("default")
            .cloned()
            .unwrap_or_default(),
        benedictions_specs: master_store.benedictions_store.as_ref().clone(),
        item_bases: master_store.items_store.items.clone().into_iter().collect(),
        item_affixes: master_store.items_store.affixes_table.clone(),
        item_uniques_collection: items_controller::generate_uniques_collection(
            &master_store.loot_tables_store,
            &master_store.items_store,
            &master_store.area_blueprints_store,
        ),
    };

    (
        [
            (CACHE_CONTROL, cache_control),
            (HeaderName::from_static("x-accel-expires"), accel_expires),
        ],
        MsgPack(master_data),
    )
        .into_response()
}

async fn get_realm_uniques_collection(
    State(db_pool): State<db::DbPool>,
) -> Result<Json<RealmUniquesCollection>, AppError> {
    Ok(Json(
        db::user_unlocks::read_realm_uniques_collection(&db_pool).await?,
    ))
}

pub async fn post_ascend_passives(
    State(master_store): State<MasterStore>,
    State(db_pool): State<db::DbPool>,
    Extension(user): Extension<User>,
    Json(payload): Json<AscendPassivesRequest>,
) -> Result<Json<AscendPassivesResponse>, AppError> {
    let mut tx = db_pool.begin().await?;
    db::characters_data::lock_character_data(&mut tx, &payload.character_id, &user.user_id).await?;

    let character = db::characters::read_character(&mut *tx, &payload.character_id)
        .await?
        .ok_or(AppError::NotFound)?;

    verify_character_user(&character, &user)?;
    verify_character_not_in_area(&character)?;

    let (_, ascension_data, _, _) =
        db::characters_data::load_character_data(&mut *tx, &payload.character_id)
            .await?
            .ok_or(AppError::NotFound)?;

    let mut ascension =
        ascension_data_to_passives_tree_ascension(&master_store.items_store, ascension_data);

    ascension.ascended_nodes = payload.ascended_nodes;

    passives_controller::update_ascension(
        &mut tx,
        &master_store,
        &payload.character_id,
        character.resource_shards,
        &ascension,
    )
    .await?;

    tx.commit().await?;

    let (character, character_data) = tokio::join!(
        db::characters::read_character(&db_pool, &payload.character_id),
        db::characters_data::load_character_data(&db_pool, &payload.character_id)
    );

    let character = character?.ok_or(AppError::NotFound)?.into();
    let (_, ascension_data, _, _) = character_data?.unwrap_or_default();

    let ascension =
        ascension_data_to_passives_tree_ascension(&master_store.items_store, ascension_data);

    Ok(Json(AscendPassivesResponse {
        character,
        ascension,
    }))
}

pub async fn post_socket_passive(
    State(master_store): State<MasterStore>,
    State(db_pool): State<db::DbPool>,
    Extension(user): Extension<User>,
    Json(payload): Json<SocketPassiveRequest>,
) -> Result<Json<SocketPassiveResponse>, AppError> {
    let mut tx = db_pool.begin().await?;

    let (character, mut inventory) =
        load_player_town_inventory(&mut tx, &master_store, &user, &payload.character_id).await?;
    verify_character_not_in_area(&character)?;

    let (_, ascension_data, _, _) =
        db::characters_data::load_character_data(&mut *tx, &payload.character_id)
            .await?
            .ok_or(AppError::NotFound)?;

    let mut ascension =
        ascension_data_to_passives_tree_ascension(&master_store.items_store, ascension_data);

    let item_specs = payload.item_index.and_then(|item_index| {
        inventory_controller::remove_item_from_bag(&mut inventory, item_index).ok()
    });

    let removed_item = passives_controller::socket_node(
        &master_store,
        character.max_area_level as AreaLevel,
        &mut ascension,
        payload.passive_node_id,
        item_specs,
    )?;

    if let Some(item_specs) = removed_item {
        inventory_controller::store_item_to_bag(&mut inventory, item_specs)?;
    }

    db::characters_data::save_character_inventory(&mut *tx, &payload.character_id, &inventory)
        .await?;
    db::characters_data::save_character_passives(&mut *tx, &payload.character_id, &ascension)
        .await?;

    tx.commit().await?;

    Ok(Json(SocketPassiveResponse {
        ascension,
        inventory,
    }))
}

pub async fn post_save_passives_build(
    State(db_pool): State<db::DbPool>,
    Extension(user): Extension<User>,
    Json(payload): Json<SavePassivesRequest>,
) -> Result<Json<SavePassivesResponse>, AppError> {
    if payload.purchased_nodes.len() > 100 {
        return Err(AppError::UserError("invalid: too many nodes".into()));
    }

    let mut tx = db_pool.begin().await?;

    let character = db::characters::read_character(&mut *tx, &payload.character_id)
        .await?
        .ok_or(AppError::NotFound)?;

    verify_character_user(&character, &user)?;

    db::characters_builds::save_character_passives_build(
        &mut *tx,
        &payload.character_id,
        &payload.purchased_nodes,
    )
    .await?;

    tx.commit().await?;

    Ok(Json(SavePassivesResponse {}))
}

pub async fn post_buy_benedictions(
    State(master_store): State<MasterStore>,
    State(db_pool): State<db::DbPool>,
    Extension(user): Extension<User>,
    Json(payload): Json<BuyBenedictionsRequest>,
) -> Result<Json<BuyBenedictionsResponse>, AppError> {
    let mut tx = db_pool.begin().await?;
    db::characters_data::lock_character_data(&mut tx, &payload.character_id, &user.user_id).await?;

    let character = db::characters::read_character(&mut *tx, &payload.character_id)
        .await?
        .ok_or(AppError::NotFound)?;

    verify_character_user(&character, &user)?;
    verify_character_not_in_area(&character)?;

    benedictions_controller::update_benedictions(
        &mut tx,
        &master_store,
        &payload.character_id,
        &payload.player_benedictions,
    )
    .await?;

    tx.commit().await?;

    let (character, character_data) = tokio::join!(
        db::characters::read_character(&db_pool, &payload.character_id),
        db::characters_data::load_character_data(&db_pool, &payload.character_id)
    );

    let character = character?.ok_or(AppError::NotFound)?.into();
    let (_, _, player_benedictions, _) = character_data?.unwrap_or_default();

    Ok(Json(BuyBenedictionsResponse {
        character,
        player_benedictions,
    }))
}

pub async fn post_save_favorite_skills(
    State(db_pool): State<db::DbPool>,
    Extension(user): Extension<User>,
    Json(payload): Json<SaveFavoriteSkillsRequest>,
) -> Result<Json<SaveFavoriteSkillsResponse>, AppError> {
    let mut tx = db_pool.begin().await?;

    let character = db::characters::read_character(&mut *tx, &payload.character_id)
        .await?
        .ok_or(AppError::NotFound)?;

    verify_character_user(&character, &user)?;
    verify_character_not_in_area(&character)?;

    skill_masteries_controller::update_favorite_skills(
        &mut tx,
        &payload.character_id,
        &payload.favorite_skills,
    )
    .await?;

    tx.commit().await?;

    Ok(Json(SaveFavoriteSkillsResponse {
        favorite_skills: payload.favorite_skills,
    }))
}

pub async fn post_save_skill_mastery_upgrades(
    State(master_store): State<MasterStore>,
    State(db_pool): State<db::DbPool>,
    Extension(user): Extension<User>,
    Json(payload): Json<SaveSkillMasteryUpgradesRequest>,
) -> Result<Json<SaveSkillMasteryUpgradesResponse>, AppError> {
    let mut tx = db_pool.begin().await?;

    let character = db::characters::read_character(&mut *tx, &payload.character_id)
        .await?
        .ok_or(AppError::NotFound)?;

    verify_character_user(&character, &user)?;
    verify_character_not_in_area(&character)?;

    skill_masteries_controller::update_skill_mastery_upgrades(
        &mut tx,
        &master_store,
        &payload.character_id,
        &payload.skill_id,
        payload.upgrades_bought,
    )
    .await?;

    tx.commit().await?;

    let (_, _, _, skill_masteries) =
        db::characters_data::load_character_data(&db_pool, &payload.character_id)
            .await?
            .unwrap_or_default();

    let skill_mastery = skill_masteries
        .masteries
        .get(&payload.skill_id)
        .cloned()
        .unwrap_or_default();

    let skill_specs = skills_updater::compute_skill_mastery_skill_specs_for_skill(
        &master_store.statuses_store,
        &master_store.skills_store,
        &master_store.skill_masteries_store,
        &payload.skill_id,
        &skill_mastery,
    )
    .ok_or(AppError::NotFound)?;

    Ok(Json(SaveSkillMasteryUpgradesResponse {
        skill_specs,
        skill_mastery,
    }))
}
