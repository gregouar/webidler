use anyhow::Result;
use chrono::Utc;
use std::collections::HashMap;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use shared::{
    computations,
    constants::{self, RUSH_MODE_SPEED_MULTIPLIER},
    data::{
        item::{ItemCategory, ItemRarity, ItemSpecs},
        realms::Realm,
        user::{UserCharacterId, UserId, UserUnlocks},
    },
    messages::server::{AchievementsUnlockedMessage, ErrorMessage, ErrorType},
};

use crate::{
    app_state::{MasterStore, SessionsStore},
    db::{self, DbPool},
    game::{
        data::event::EventsQueue,
        game_data::GameInstanceData,
        game_inputs, game_orchestrator, game_sync,
        game_timer::GameTimer,
        systems::achievements_controller::{self, AchievementContext, AreaAchievementStatistics},
    },
    integration::chat::ChatIntegration,
    websocket::WebSocketConnection,
};

pub struct GameInstance<'a> {
    client_conn: &'a mut WebSocketConnection,
    db_pool: DbPool,
    chat_integration: ChatIntegration,
    master_store: MasterStore,
    sessions_store: SessionsStore,
    user_id: UserId,
    character_id: &'a UserCharacterId,
    game_data: &'a mut GameInstanceData,
    events_queue: EventsQueue,
    pending_autosave: Option<JoinHandle<()>>,
}

enum GameExit {
    Save,
    Replaced,
}

impl<'a> GameInstance<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        client_conn: &'a mut WebSocketConnection,
        user_id: UserId,
        character_id: &'a UserCharacterId,
        game_data: &'a mut GameInstanceData,
        db_pool: DbPool,
        chat_integration: ChatIntegration,
        master_store: MasterStore,
        sessions_store: SessionsStore,
    ) -> Self {
        GameInstance {
            client_conn,
            user_id,
            character_id,
            db_pool,
            chat_integration,
            master_store,
            sessions_store,
            game_data,

            events_queue: EventsQueue::new(),
            pending_autosave: None,
        }
    }

    pub async fn run(mut self, shutdown: &CancellationToken) -> Result<()> {
        match self.run_until_exit(shutdown).await {
            Ok(GameExit::Replaced) => return Ok(()),
            Ok(GameExit::Save) => {}
            Err(e) => return Err(e),
        }

        if let Some(pending_autosave) = self.pending_autosave.take()
            && let Err(e) = pending_autosave.await
        {
            tracing::warn!(character_id = %self.character_id, "previous autosave task failed: {e}");
        }

        if self.game_data.terminate_grind {
            self.terminate_grind().await?;
        } else {
            self.game_data
                .clone()
                .auto_save(self.db_pool.clone(), *self.character_id)
                .await?;
        }

        tracing::debug!("game session '{}' ended ", self.character_id);
        Ok(())
    }

    async fn run_until_exit(&mut self, shutdown: &CancellationToken) -> Result<GameExit> {
        let passives_tree_build =
            db::characters_builds::load_character_build(&self.db_pool, self.character_id)
                .await
                .ok()
                .flatten()
                .unwrap_or_default();
        let character_cosmetics =
            db::characters::read_character_cosmetics(&self.db_pool, self.character_id)
                .await
                .ok()
                .flatten()
                .unwrap_or_default();
        let player_pets =
            db::characters_data::load_character_pets(&self.db_pool, self.character_id)
                .await
                .unwrap_or_default();
        let mut user_unlocks = db::user_unlocks::load_user_unlocks(&self.db_pool, &self.user_id)
            .await
            .unwrap_or_default();

        let has_ever_looted_gems = self
            .game_data
            .old_areas_statistics
            .iter()
            .any(|area| area.gems_obtained > 0);

        game_sync::sync_init_game(
            self.client_conn,
            self.character_id,
            self.game_data,
            passives_tree_build,
            character_cosmetics,
            user_unlocks.clone(),
            player_pets,
            has_ever_looted_gems,
        )
        .await?;

        let mut game_timer = GameTimer::new();
        while !shutdown.is_cancelled() {
            if !self.game_data.end_grind {
                game_orchestrator::reset_entities(self.game_data).await;
            }

            if game_inputs::handle_client_inputs(
                self.client_conn,
                self.game_data,
                &self.master_store,
            )
            .await
            .is_break()
            {
                break;
            }

            if self.game_data.terminate_grind || self.game_data.pause_grind {
                break;
            }

            let elapsed_time = game_timer.delta();
            let tick_multiplier = if self.game_data.area_state.read().rush_mode {
                RUSH_MODE_SPEED_MULTIPLIER
            } else {
                1
            };
            for _ in 0..tick_multiplier {
                game_orchestrator::tick(
                    &mut self.events_queue,
                    self.game_data,
                    &self.master_store,
                    elapsed_time,
                )
                .await?;
            }

            match game_sync::sync_update_game(self.client_conn, self.game_data).await {
                Ok(true) => {}
                Ok(false) => tracing::debug!("skipping sync update while previous send is pending"),
                Err(e) => {
                    tracing::warn!("failed to sync client: {}", e);
                    break;
                }
            }

            if game_timer.should_autosave() {
                self.auto_save();
            }
            if game_timer.should_check_achievements() {
                self.check_achievements().await.unwrap_or_else(|error| {
                    tracing::error!(
                        "failed to update in-game achievements for user '{}': {error}",
                        self.user_id
                    )
                });
            }

            self.check_uniques_collection(&mut user_unlocks);

            if self
                .sessions_store
                .sessions_stealing
                .remove(self.character_id)
                .is_some()
            {
                if let Some(pending_autosave) = self.pending_autosave.take() {
                    pending_autosave.await?;
                }
                self.client_conn
                    .send(
                        &ErrorMessage {
                            error_type: ErrorType::Server,
                            message: "kicked out of game session".into(),
                            must_disconnect: true,
                        }
                        .into(),
                    )
                    .await
                    .unwrap_or_else(|_| tracing::warn!("failed to send disconnection message"));
                tracing::debug!("game session '{}' stolen ", self.character_id);
                return Ok(GameExit::Replaced);
            }

            game_timer.wait_tick().await;
        }

        Ok(GameExit::Save)
    }

    fn auto_save(&mut self) {
        let (db_pool, character_id, game_data) = (
            self.db_pool.clone(),
            *self.character_id,
            self.game_data.clone(), // TODO: Do something else, like only copy the necessary data
        );

        if self
            .pending_autosave
            .as_ref()
            .is_some_and(|pending_autosave| pending_autosave.is_finished())
        {
            self.pending_autosave = None;
        }

        if self.pending_autosave.is_none() {
            self.pending_autosave = Some(tokio::spawn(async move {
                game_data
                    .auto_save(db_pool.clone(), character_id)
                    .await
                    .unwrap_or_else(|e| {
                        tracing::error!(
                            "failed to save character progress '{}': {}",
                            character_id,
                            e
                        )
                    });
            }));
        }
    }

    async fn check_achievements(&mut self) -> Result<()> {
        if self.game_data.area_specs.training {
            return Ok(());
        }

        let area_levels = HashMap::from([(
            self.game_data.area_id.clone(),
            self.game_data.area_state.read().max_area_level_ever,
        )]);
        let context = AchievementContext {
            counters: &self.game_data.achievements_counters,
            area_levels: &area_levels,
            power_level: self.game_data.player_base_specs.read().power_level,
            player_level: self.game_data.player_base_specs.read().level,
            skill_masteries: &self.game_data.player_base_specs.read().skill_masteries,
            ascension: &self.game_data.passives_tree_state.read().ascension,
            purchased_nodes: Some(&self.game_data.player_specs.read().purchased_nodes),
            inventory: self.game_data.player_inventory.read(),
            area_statistics: AreaAchievementStatistics::with_current_grind(
                &self.game_data.old_areas_statistics,
                &self.game_data.area_id,
                &self.game_data.game_stats,
                self.game_data.player_resources.read().gems.get(),
                self.game_data.map_item.is_some(),
            ),
            player_state: Some(&self.game_data.player_state),
        };

        let new_achievements = achievements_controller::check_achievements(
            &self.master_store,
            &self.game_data.achievements,
            &context,
        );

        if new_achievements.is_empty() {
            return Ok(());
        }

        for achievement_id in new_achievements.iter() {
            self.game_data
                .achievements
                .insert(achievement_id.clone(), Utc::now());
        }

        self.client_conn
            .send(
                &AchievementsUnlockedMessage {
                    achievement_ids: new_achievements.clone(),
                }
                .into(),
            )
            .await?;

        let (db_pool, user_id, character_id) =
            (self.db_pool.clone(), self.user_id, *self.character_id);
        tokio::spawn(async move {
            update_achievements_impl(db_pool, user_id, character_id, new_achievements)
                .await
                .unwrap_or_else(|error| {
                    tracing::error!(
                        "failed to update achievements for character '{}': {}",
                        character_id,
                        error
                    )
                });
        });

        Ok(())
    }

    fn check_uniques_collection(&self, user_unlocks: &mut UserUnlocks) {
        if self.game_data.area_specs.training {
            return;
        }

        let realm = self.game_data.realm;
        let loot = self
            .game_data
            .queued_loot
            .read()
            .iter()
            .map(|loot| &loot.item_specs);
        let rewards = self
            .game_data
            .grind_rewards
            .read()
            .iter()
            .flat_map(|rewards| {
                rewards
                    .item_rewards
                    .iter()
                    .chain(rewards.quest_reward.iter())
            });

        let collection = user_unlocks.uniques_collection.entry(realm).or_default();
        let mut discoveries = Vec::new();
        let unlocked_at = Utc::now();
        for item_specs in loot
            .chain(rewards)
            .filter(|item_specs| item_specs.modifiers.rarity == ItemRarity::Unique)
        {
            let item_id = &item_specs.modifiers.base_item_id;
            if !collection.contains_key(item_id) {
                collection.entry(item_id.clone()).or_insert(unlocked_at);
                discoveries.push(item_specs.clone());
            }
        }
        if discoveries.is_empty() {
            return;
        }

        let (db_pool, chat, user_id, character_id, character_name) = (
            self.db_pool.clone(),
            self.chat_integration.clone(),
            self.user_id,
            *self.character_id,
            self.game_data
                .player_base_specs
                .read()
                .character_static
                .name
                .clone(),
        );
        tokio::spawn(async move {
            update_uniques_collection_impl(
                db_pool,
                chat,
                user_id,
                character_id,
                character_name,
                realm,
                discoveries,
            )
            .await
            .unwrap_or_else(|error| {
                tracing::error!(
                    "failed to save grind uniques collection discoveries '{}': {}",
                    character_id,
                    error
                )
            });
        });
    }

    async fn terminate_grind(&self) -> Result<()> {
        let mut tx = self.db_pool.begin().await?;

        if !self.game_data.area_specs.training {
            db::characters_data::save_character_inventory(
                &mut *tx,
                self.character_id,
                self.game_data.player_inventory.read(),
            )
            .await?;

            let mut player_skill_masteries = self
                .game_data
                .player_base_specs
                .read()
                .skill_masteries
                .clone();
            for (skill_id, experience) in self
                .game_data
                .player_resources
                .read()
                .skill_masteries_experience
                .iter()
            {
                player_skill_masteries
                    .masteries
                    .entry(skill_id.clone())
                    .or_default()
                    .experience += *experience;
            }
            db::characters_data::save_character_skill_masteries(
                &mut *tx,
                self.character_id,
                &player_skill_masteries,
            )
            .await?;

            let character_resources = db::characters::update_character_resources(
                &mut *tx,
                self.character_id,
                self.game_data.player_resources.read().gems.get(),
                self.game_data.player_resources.read().shards.get(),
                self.game_data.player_resources.read().gold_total.get()
                    * computations::exponential(
                        *self.game_data.area_specs.item_level_modifier
                            + *self.game_data.area_specs.power_level,
                        constants::MONSTER_REWARD_INCREASE_FACTOR,
                    ),
                self.game_data.game_stats.elapsed_time.as_secs_f64(),
            )
            .await?;

            db::characters::set_character_stamina(
                &mut *tx,
                self.character_id,
                computations::stamina_spill(self.game_data.player_stamina).as_secs_f64(),
            )
            .await?;

            db::characters::update_character_power_level(
                &mut tx,
                self.character_id,
                self.game_data.player_base_specs.read().power_level as i32,
            )
            .await?;

            let max_area_level_ever = self.game_data.area_state.read().max_area_level_ever as i32;
            let max_power_shard_level_ever =
                self.game_data.area_state.read().max_power_shard_level_ever as i32;
            let quest_completed = self.game_data.quest_completed
                || self
                    .game_data
                    .area_specs
                    .quest
                    .as_ref()
                    .map(|quest| {
                        self.game_data.area_state.read().max_area_level >= quest.area_level
                    })
                    .unwrap_or_default();
            db::characters::update_character_area_progress(
                &mut tx,
                self.character_id,
                &self.game_data.area_id,
                &db::characters::CharacterAreaProgressUpdate {
                    max_area_level_ever,
                    max_power_shard_level_ever,
                    quest_completed,
                    monsters_killed: self.game_data.game_stats.monsters_killed as i64,
                    champion_monsters_killed: self.game_data.game_stats.champion_monsters_killed
                        as i64,
                    bosses_killed: self.game_data.game_stats.bosses_killed as i64,
                    areas_completed: self.game_data.game_stats.areas_completed as i64,
                    edicts_spent: i64::from(self.game_data.map_item.is_some()),
                    gems_obtained: self.game_data.player_resources.read().gems.get() as i64,
                    player_deaths: self.game_data.game_stats.player_deaths as i64,
                    elapsed_time_seconds: self.game_data.game_stats.elapsed_time.as_secs() as i64,
                },
            )
            .await?;
            db::character_achievements::write_counters(
                &mut tx,
                self.character_id,
                &self.game_data.achievements_counters,
            )
            .await?;

            if self.game_data.area_state.read().max_area_level > 0 {
                let realm_id = self.game_data.realm.realm_id();
                if let Err(err) = db::game_stats::save_game_stats(
                    &mut *tx,
                    self.character_id,
                    &realm_id,
                    self.game_data,
                )
                .await
                {
                    tracing::error!("failed to save game stats '{}': {}", self.character_id, err);
                }

                match db::leaderboard::update_leaderboard(
                    &mut tx,
                    self.character_id,
                    &realm_id,
                    &self.game_data.area_id,
                    self.game_data.area_state.read().max_area_level as i32,
                    self.game_data
                        .game_stats
                        .elapsed_time_at_max_level
                        .as_secs_f64(),
                )
                .await
                {
                    Ok(true) => {
                        self.chat_integration
                            .broadcast_new_area_level(
                                &self
                                    .game_data
                                    .player_base_specs
                                    .read()
                                    .character_static
                                    .name,
                                self.game_data.realm,
                                self.game_data.area_state.read().max_area_level,
                                &self.game_data.area_specs.name,
                            )
                            .await;
                    }
                    Err(err) => {
                        tracing::error!(
                            "failed to update leaderboard '{}': {}",
                            self.character_id,
                            err
                        );
                    }
                    _ => {}
                }

                let power_level = self.game_data.player_base_specs.read().power_level;
                match db::leaderboard::update_leaderboard(
                    &mut tx,
                    self.character_id,
                    &realm_id,
                    constants::POWER_LEVEL_LEADERBOARD_AREA_ID,
                    power_level as i32,
                    character_resources.played_time_seconds,
                )
                .await
                {
                    Ok(true) => {
                        self.chat_integration
                            .broadcast_new_power_level(
                                &self
                                    .game_data
                                    .player_base_specs
                                    .read()
                                    .character_static
                                    .name,
                                self.game_data.realm,
                                power_level,
                            )
                            .await;
                    }
                    Err(err) => {
                        tracing::error!(
                            "failed to update power level leaderboard '{}': {}",
                            self.character_id,
                            err
                        );
                    }
                    _ => {}
                }
            }
        }

        db::game_instances::delete_game_instance_data(&mut *tx, self.character_id).await?;

        tx.commit().await?;

        Ok(())
    }
}

// async fn auto_save_impl(
//     db_pool: DbPool,
//     character_id: UserCharacterId,
//     game_data: GameInstanceData,
// ) -> Result<()> {
//     let mut tx = db_pool.begin().await?;

//     if !game_data.area_specs.training {
//         db::characters_data::save_character_inventory(
//             &mut *tx,
//             &character_id,
//             game_data.player_inventory.read(),
//         )
//         .await?;
//     }

//     db::game_instances::save_game_instance_data(&mut *tx, &character_id, game_data).await?;

//     tx.commit().await?;

//     Ok(())
// }

async fn update_achievements_impl(
    db_pool: DbPool,
    user_id: UserId,
    character_id: UserCharacterId,
    new_achievements: Vec<String>,
) -> Result<()> {
    let mut tx = db_pool.begin().await?;
    achievements_controller::unlock_achievements(&mut tx, user_id, character_id, &new_achievements)
        .await?;
    tx.commit().await?;

    Ok(())
}

async fn update_uniques_collection_impl(
    db_pool: DbPool,
    chat: ChatIntegration,
    user_id: UserId,
    character_id: UserCharacterId,
    character_name: String,
    realm: Realm,
    discoveries: Vec<ItemSpecs>,
) -> Result<()> {
    let mut tx = db_pool.begin().await?;
    for item_specs in discoveries {
        if db::user_unlocks::unlock_realm_unique_item(
            &mut tx,
            &user_id,
            &character_id,
            realm,
            &item_specs.modifiers.base_item_id,
        )
        .await?
            && !item_specs.categories.contains(ItemCategory::Eldritch)
        {
            chat.broadcast_new_unique(&character_name, realm, &item_specs)
                .await;
        }
    }
    tx.commit().await?;

    Ok(())
}
