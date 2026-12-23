use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};

use chrono::Utc;
use shared::{
    constants::{DEFAULT_SKILL_SLOTS, MAX_PLAYER_STAMINA, MAX_SKILL_SLOTS},
    data::{
        area::{AreaLevel, StartAreaConfig},
        item::ItemRarity,
        passive::PassivesTreeState,
        player::{PlayerInventory, PlayerResources},
        realms::Realm,
        skill_mastery::PlayerSkillMasteries,
        temple::{BenedictionEffect, PlayerBenedictions},
        user::UserCharacterId,
    },
};

use crate::{
    db::{self, characters::CharacterEntry, characters_data},
    game::{
        data::{
            DataInit,
            inventory_data::{self, inventory_data_to_player_inventory},
            master_store::MasterStore,
            passives::ascension_data_to_passives_tree_ascension,
        },
        game_data::GameInstanceData,
        sessions::{Session, SessionsStore},
        systems::{
            benedictions_controller, inventory_controller, passives_controller,
            player_controller::PlayerController, player_updater, skill_masteries_controller,
        },
    },
    rest::AppError,
};

use super::{loot_generator, player_controller};

pub async fn create_session(
    db_pool: &db::DbPool,
    sessions_store: &SessionsStore,
    master_store: &MasterStore,
    character: CharacterEntry,
    allow_parallel_characters: bool,
    area_config: Option<StartAreaConfig>,
) -> Result<Session> {
    let character_id = character.character_id;
    let user_id = character.user_id;
    tracing::debug!("create new session for player '{character_id}'...");

    let mut first_try = true;
    let mut session_id = None;
    for _ in 0..50 {
        session_id = db::game_sessions::create_session(
            db_pool,
            &character_id,
            &user_id,
            allow_parallel_characters,
        )
        .await?;
        match session_id {
            Some(_) => break,
            None => {
                if first_try {
                    sessions_store.sessions_stealing.insert(character_id);
                }
                first_try = false;
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        }
    }
    if session_id.is_none() {
        return Err(AppError::UserError("character already in session".to_string()).into());
    }

    // First try to get session from memory
    if let Some((_, mut session)) = sessions_store.sessions.remove(&character_id) {
        // In case inventory was altered in Town while disconnected
        if let Ok(Some(player_inventory_data)) =
            characters_data::load_inventory_data(db_pool, &session.character_id).await
        {
            *(session.game_data.player_inventory.mutate()) =
                inventory_data::inventory_data_to_player_inventory(
                    &master_store.items_store,
                    player_inventory_data,
                );
        };

        return Ok(session);
    }

    // If not available, try from saved games, otherwise start new game
    let game_instance_data = if let Some(saved_instance) =
        load_game_instance(db_pool, master_store, &character_id).await
    {
        saved_instance
    } else {
        match new_game_instance(db_pool, master_store, character, area_config).await {
            Ok(instance) => instance,
            Err(err) => {
                db::game_sessions::end_session(db_pool, &character_id).await?;
                return Err(err);
            }
        }
    };

    Ok(Session {
        character_id,
        user_id,
        last_active: Instant::now(),
        game_data: Box::new(game_instance_data),
    })
}

async fn load_game_instance(
    db_pool: &db::DbPool,
    master_store: &MasterStore,
    character_id: &UserCharacterId,
) -> Option<GameInstanceData> {
    match db::game_instances::load_game_instance_data(db_pool, master_store, character_id).await {
        Ok(Some((mut game_instance, saved_at))) => {
            // Maybe move this somewhere else
            game_instance.player_stamina += Duration::from_secs(
                Utc::now().signed_duration_since(saved_at).num_seconds() as u64,
            );
            if game_instance.player_stamina > MAX_PLAYER_STAMINA {
                game_instance.player_stamina = MAX_PLAYER_STAMINA;
            }

            Some(game_instance)
        }
        Ok(None) => None,
        Err(e) => {
            tracing::error!(
                "failed to load game instance for character '{}': {}",
                character_id,
                e
            );
            None
        }
    }
}

async fn new_game_instance(
    db_pool: &db::DbPool,
    master_store: &MasterStore,
    character: CharacterEntry,
    area_config: Option<StartAreaConfig>,
) -> Result<GameInstanceData> {
    let area_config = area_config.ok_or(anyhow::anyhow!("missing area id"))?;

    let character_data =
        db::characters_data::load_character_data(db_pool, &character.character_id).await?;

    let new_character = character_data.is_none();

    let (
        mut player_inventory,
        passives_tree_state,
        mut player_benedictions,
        mut player_skill_masteries,
    ) = match character_data {
        Some((inventory_data, ascension_data, player_benedictions, player_skill_masteries)) => (
            inventory_data_to_player_inventory(&master_store.items_store, inventory_data),
            PassivesTreeState::init(ascension_data_to_passives_tree_ascension(
                &master_store.items_store,
                ascension_data,
            )),
            player_benedictions,
            player_skill_masteries,
        ),
        None => (
            new_player_inventory(master_store),
            PassivesTreeState::default(),
            PlayerBenedictions::default(),
            PlayerSkillMasteries::default(),
        ),
    };

    benedictions_controller::sanitize_benedictions(
        &master_store.benedictions_store,
        &mut player_benedictions,
    );

    skill_masteries_controller::sanitize_skill_masteries(
        &master_store.skill_masteries_store,
        &mut player_skill_masteries,
    );

    let mut player_resources = PlayerResources::default();
    // player_resources.gold += benedictions_controller::find_benediction_value(
    //     &master_store.benedictions_store,
    //     &player_benedictions,
    //     &BenedictionEffect::StartingGold,
    // );
    let extra_level = benedictions_controller::find_benediction_value(
        &master_store.benedictions_store,
        &player_benedictions,
        &BenedictionEffect::StartingLevel,
    ) as usize;
    let extra_skill_slots = benedictions_controller::find_benediction_value(
        &master_store.benedictions_store,
        &player_benedictions,
        &BenedictionEffect::SkillSlots,
    )
    .clamp(0.0, (MAX_SKILL_SLOTS - DEFAULT_SKILL_SLOTS) as f64) as u8;
    let max_skills = DEFAULT_SKILL_SLOTS + extra_skill_slots;

    let mut effects: Vec<_> = benedictions_controller::generate_effects_map_from_benedictions(
        &master_store.benedictions_store,
        &player_benedictions,
    )
    .into();
    effects.extend(passives_controller::generate_allocated_sockets_effects(
        &passives_tree_state.ascension,
    ));

    let mut player_base_specs = player_updater::init_player_base_specs(
        character.character_name,
        character.portrait,
        character.max_area_level as AreaLevel,
        effects,
        player_skill_masteries,
        max_skills,
    );

    for _ in 0..extra_level {
        player_controller::level_up_no_cost(&mut player_base_specs, None, &mut player_resources);
    }

    let map_item = match area_config.map_item_index {
        Some(map_item_index) => {
            if (map_item_index as usize) < player_inventory.bag.len() {
                let map_item = player_inventory.bag.remove(map_item_index as usize);

                if let Some(map_specs) = &map_item.map_specs {
                    if let Some(map_area_id) = &map_specs.area_id
                        && *map_area_id != area_config.area_id
                    {
                        return Err(anyhow::anyhow!("incorrect area"));
                    }
                } else {
                    return Err(anyhow::anyhow!("missing map item"));
                }

                if map_item.required_level > player_base_specs.power_level {
                    return Err(anyhow::anyhow!("power level too low"));
                }

                Some(map_item)
            } else {
                return Err(anyhow::anyhow!("missing map item"));
            }
        }
        None => None,
    };

    let area_id = map_item
        .as_ref()
        .and_then(|item_specs| item_specs.map_specs.as_ref())
        .and_then(|map_specs| map_specs.replace_area_id.clone())
        .unwrap_or(area_config.area_id);

    let old_areas_statistics =
        db::characters::read_character_areas_completed(db_pool, &character.character_id).await?;
    let (max_area_level_ever, max_power_shard_level_ever, quest_completed) = old_areas_statistics
        .iter()
        .find(|area_completed| area_completed.area_id == area_id)
        .map(|area_completed| {
            (
                area_completed.max_area_level,
                area_completed.max_power_shard_level,
                area_completed.quest_completed,
            )
        })
        .unwrap_or_default();

    let achievements_counters =
        db::character_achievements::read_counters(db_pool, &character.character_id).await?;

    let achievements =
        db::character_achievements::read_achievements(db_pool, &character.character_id).await?;

    let player_controller = PlayerController::init(&player_base_specs);

    let mut game_data = GameInstanceData::init_from_store(
        master_store,
        Realm::from(&character.realm_id),
        area_id,
        map_item,
        max_area_level_ever as AreaLevel,
        max_power_shard_level_ever as AreaLevel,
        quest_completed,
        "default",
        passives_tree_state,
        player_resources,
        player_base_specs,
        player_inventory,
        Duration::from_secs_f64(character.resource_stamina),
        player_controller,
        old_areas_statistics,
        achievements_counters,
        achievements,
    )?;

    if game_data.area_specs.coming_soon {
        return Err(anyhow!("forbidden area"));
    }

    if new_character {
        player_controller::add_skill(
            &master_store.skills_store,
            game_data.player_base_specs.mutate(),
            &mut game_data.player_state,
            &mut game_data.player_controller,
            "weapon_skill",
        );
    }

    db::game_instances::save_game_instance_data(
        db_pool,
        &character.character_id,
        game_data.clone(),
    )
    .await?;

    Ok(game_data)
}

pub fn new_player_inventory(master_store: &MasterStore) -> PlayerInventory {
    let mut player_inventory = PlayerInventory {
        max_bag_size: 40,
        ..Default::default()
    };
    let base_weapon_id = "dagger".into();
    if let Some(base_weapon) = master_store.items_store.items.get(&base_weapon_id) {
        let _ = inventory_controller::equip_item(
            &mut player_inventory,
            loot_generator::roll_item_stats(
                &master_store.items_store,
                base_weapon_id,
                base_weapon,
                ItemRarity::Normal,
                0,
                0,
                false,
                0.0,
            ),
        );
    }
    player_inventory
}

pub async fn save_all_sessions(db_pool: &db::DbPool, sessions_store: &SessionsStore) -> Result<()> {
    let sessions = sessions_store
        .sessions
        .iter()
        .map(|entry| entry.value().clone())
        .collect::<Vec<_>>();

    // TODO: Trace errors
    let futures = sessions.into_iter().map(|session| {
        let db_pool = db_pool.clone();
        tokio::spawn(async move {
            session
                .game_data
                .auto_save(db_pool, session.character_id)
                .await
        })
    });

    for result in futures::future::join_all(futures).await {
        match result {
            Ok(result) => {
                if let Err(err) = result {
                    tracing::warn!("failed to save session: {}", err);
                }
            }
            Err(err) => {
                tracing::warn!("failed to save session: {}", err);
            }
        }
    }

    // futures::future::join_all(sessions.into_iter().map(|session| {
    //     let db_pool = db_pool.clone();
    //     tokio::spawn(async move {
    //         db::game_instances::save_game_instance_data(
    //             &db_pool,
    //             &session.character_id,
    //             *session.game_data,
    //         )
    //         .await
    //     })
    // }))
    // .await;

    Ok(())
}
