use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, time::Duration};

use shared::data::{
    achievements::AchievementCounter,
    area::{AreaLevel, AreaSpecs, AreaState, AreaThreat},
    character::{CharacterId, CharacterSpecs, CharacterState},
    game_stats::GameStats,
    grind::GrindRewards,
    item::ItemSpecs,
    loot::QueuedLoot,
    monster::{MonsterSpecs, MonsterState},
    passive::{PassivesTreeSpecs, PassivesTreeState},
    player::{PlayerBaseSpecs, PlayerInventory, PlayerResources, PlayerSpecs, PlayerState},
    realms::{Realm, RealmId},
    skill::{SkillId, SkillSpecs},
    user::UserCharacterId,
};

use crate::{
    db::{self, DbPool, characters::CharacterAreaEntry},
    game::{
        data::{DataInit, area::AreaBlueprint, master_store},
        game_sync::MonsterSpecsPatchMasks,
        systems::{
            area_controller, passives_controller, player_controller::PlayerController,
            player_updater, skills_updater,
        },
        utils::LazySyncer,
    },
};

#[derive(Debug, Clone)]
pub struct GameInstanceData {
    pub realm: Realm,
    pub area_id: String,
    pub map_item: Option<ItemSpecs>,

    pub area_blueprint: AreaBlueprint,
    pub area_specs: AreaSpecs,
    pub area_state: LazySyncer<AreaState>,
    pub area_threat: AreaThreat,

    pub passives_tree_id: String,
    pub passives_tree_specs: PassivesTreeSpecs,
    pub passives_tree_state: LazySyncer<PassivesTreeState>,

    pub player_base_specs: LazySyncer<PlayerBaseSpecs>,
    pub skill_mastery_skill_specs: HashMap<SkillId, SkillSpecs>,
    pub player_specs: LazySyncer<PlayerSpecs>,
    pub player_inventory: LazySyncer<PlayerInventory>,
    pub player_state: PlayerState,
    pub player_resources: LazySyncer<PlayerResources>,
    pub player_stamina: Duration,

    pub player_controller: PlayerController,
    pub player_respawn_delay: Duration,

    // TODO: Need to find better more granular way to handle these things...
    // Probably need to split more between static and computed specs
    pub monster_base_specs: LazySyncer<Vec<MonsterSpecs>>,
    pub monster_specs: Vec<MonsterSpecs>, // Only use internally, except for MonsterSpecsPatch
    pub monster_specs_to_patch: MonsterSpecsPatchMasks,
    pub monster_states: Vec<MonsterState>,
    pub monster_wave_delay: Duration,

    pub wave_completed: bool,
    pub new_wave: bool,
    pub queued_loot: LazySyncer<Vec<QueuedLoot>>,

    pub game_stats: GameStats,
    pub old_areas_statistics: Vec<CharacterAreaEntry>,
    pub achievements_counters: HashMap<AchievementCounter, u64>,
    pub achievements: HashMap<String, DateTime<Utc>>,

    pub pause_grind: bool,
    pub end_grind: bool, // Initiate end, generate rewards
    pub grind_rewards: LazySyncer<Option<GrindRewards>>,
    pub terminate_grind: bool, // Actually close the grind
    pub quest_completed: bool, // Was the quest already completed in a PREVIOUS grind

    pub tick_number: usize,
}

// #[derive(Debug, Clone, Serialize, Deserialize)]
// pub struct SavedPlayerData {
//     pub effects: Vec<StatEffect>,
//     pub skills: IndexSet<String>,
//     pub skill_masteries: PlayerSkillMasteries,

//     pub level: u8,
//     pub experience_needed: NonNegative,

//     pub power_level: AreaLevel,
// }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedGameData {
    pub realm_id: RealmId,
    pub area_id: String,
    pub map_item: Option<ItemSpecs>,
    pub area_level: AreaLevel,
    pub max_area_level_ever: AreaLevel,
    pub max_power_shard_level_ever: AreaLevel,
    pub passives_tree_id: String,
    pub passives_tree_state: PassivesTreeState,
    pub player_resources: PlayerResources,
    pub player_base_specs: PlayerBaseSpecs,
    pub player_controller: PlayerController,
    pub queued_loot: Vec<QueuedLoot>,
    pub game_stats: GameStats,
    pub last_incense_drop: AreaLevel,
    pub auto_progress: bool,
    pub max_area_level: AreaLevel,
    pub player_stamina: Duration,

    pub end_grind: bool,
    pub grind_rewards: Option<GrindRewards>,
    pub quest_completed: bool,
    pub demonic_incense: u16,
    pub incense_lit: bool,
}

impl std::ops::Deref for SavedGameData {
    type Target = GameStats;

    fn deref(&self) -> &Self::Target {
        &self.game_stats
    }
}

impl GameInstanceData {
    #[allow(clippy::too_many_arguments)]
    pub fn init_from_store(
        master_store: &master_store::MasterStore,
        realm: Realm,
        area_id: String,
        map_item: Option<ItemSpecs>,
        max_area_level_ever: AreaLevel,
        max_power_shard_level_ever: AreaLevel,
        quest_completed: bool,
        passives_tree_id: &str,
        mut passives_tree_state: PassivesTreeState,
        mut player_resources: PlayerResources,
        player_base_specs: PlayerBaseSpecs,
        player_inventory: PlayerInventory,
        mut player_stamina: Duration,
        player_controller: PlayerController,
        old_areas_statistics: Vec<CharacterAreaEntry>,
        achievements_counters: HashMap<AchievementCounter, u64>,
        achievements: HashMap<String, DateTime<Utc>>,
    ) -> Result<Self> {
        let mut area_blueprint = master_store
            .area_blueprints_store
            .get(&area_id)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("couldn't load area: {}", area_id))?;

        let area_specs = area_controller::init_area_specs(
            &master_store.items_store,
            &master_store.loot_tables_store,
            &master_store.statuses_store,
            &mut area_blueprint,
            &map_item,
        );

        if area_specs.hidden
            && !map_item
                .as_ref()
                .and_then(|map_item| map_item.map_specs.as_ref())
                .and_then(|map_specs| map_specs.replace_area_id.as_ref())
                .map(|replace_area_id| replace_area_id == &area_id)
                .unwrap_or_default()
        {
            return Err(anyhow::anyhow!("area is hidden"));
        }

        if area_specs.training {
            player_resources.experience = 1e70.into();
            player_resources.gold = 1e160.into();
            player_stamina = Duration::from_hours(24);
        }

        let mut area_state = AreaState::init(&area_specs);
        area_state.max_area_level_ever = max_area_level_ever;
        area_state.max_power_shard_level_ever = max_power_shard_level_ever;

        let mut passives_tree_specs = master_store
            .passives_store
            .get(passives_tree_id)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("couldn't load passives tree: {}", passives_tree_id))?;
        passives_controller::compute_passives_tree_specs(
            &master_store.items_store,
            &mut passives_tree_specs,
            &passives_tree_state.ascension,
        );

        passives_controller::refund_missing(
            &passives_tree_specs,
            &mut passives_tree_state,
            &mut player_resources,
        );

        let area_threat = AreaThreat::default();
        let player_specs = PlayerSpecs::init(&player_base_specs);
        let skill_mastery_skill_specs = skills_updater::compute_skill_mastery_skill_specs(
            &master_store.statuses_store,
            &master_store.skills_store,
            &master_store.skill_masteries_store,
            &player_base_specs.skill_masteries,
        );
        let player_state = PlayerState::init(&player_specs);
        // Two step init to have max life etc
        let player_specs = player_updater::update_player_specs(
            master_store,
            &player_base_specs,
            &player_state,
            &player_inventory,
            &passives_tree_specs,
            &passives_tree_state,
            &area_specs,
            &area_threat,
        );

        let mut player_state = PlayerState::init(&player_specs);
        for skill_state in player_state.character_state.skills_states.iter_mut() {
            skill_state.elapsed_cooldown = 1.0.into();
        }

        Ok(Self {
            realm,
            area_id,
            map_item,
            area_specs,
            area_state: LazySyncer::new(area_state),
            area_blueprint,
            area_threat: AreaThreat::default(),

            passives_tree_id: passives_tree_id.to_string(),
            passives_tree_specs,
            passives_tree_state: LazySyncer::new(passives_tree_state),

            player_resources: LazySyncer::new(player_resources),
            player_state,
            player_controller,
            player_specs: LazySyncer::new(player_specs),
            player_base_specs: LazySyncer::new(player_base_specs),
            skill_mastery_skill_specs,
            player_inventory: LazySyncer::new(player_inventory),
            player_respawn_delay: Default::default(),
            player_stamina,

            monster_base_specs: LazySyncer::new(Vec::with_capacity(6)),
            monster_specs: Vec::with_capacity(6),
            monster_specs_to_patch: Default::default(),
            monster_states: Vec::with_capacity(6),
            monster_wave_delay: Default::default(),

            wave_completed: false,
            new_wave: false,
            queued_loot: LazySyncer::new(Default::default()),

            game_stats: Default::default(),
            old_areas_statistics,
            achievements_counters,
            achievements,

            pause_grind: false,
            end_grind: false,
            grind_rewards: LazySyncer::new(None),
            terminate_grind: false,
            quest_completed,

            tick_number: 0,
        })
    }

    pub fn to_bytes(self) -> Result<Vec<u8>> {
        Ok(rmp_serde::to_vec(&SavedGameData {
            realm_id: self.realm.realm_id(),
            area_id: self.area_id,
            map_item: self.map_item,
            area_level: self.area_state.read().area_level,
            max_area_level: self.area_state.read().max_area_level,
            max_area_level_ever: self.area_state.read().max_area_level_ever,
            max_power_shard_level_ever: self.area_state.read().max_power_shard_level_ever,
            passives_tree_id: self.passives_tree_id,
            passives_tree_state: self.passives_tree_state.unwrap(),
            player_resources: self.player_resources.unwrap(),
            player_base_specs: self.player_base_specs.unwrap(),
            player_stamina: self.player_stamina,
            player_controller: self.player_controller,
            queued_loot: self
                .queued_loot
                .unwrap()
                .into_iter()
                .filter(|loot| !loot.state.has_disappeared())
                .collect(),
            game_stats: self.game_stats,
            last_incense_drop: self.area_state.read().last_incense_drop,
            demonic_incense: self.area_state.read().demonic_incense,
            incense_lit: self.area_state.read().incense_lit,
            auto_progress: self.area_state.read().auto_progress,
            end_grind: self.end_grind,
            grind_rewards: self.grind_rewards.read().clone(),
            quest_completed: self.quest_completed,
        })?)
    }

    pub fn from_bytes(
        master_store: &master_store::MasterStore,
        bytes: &[u8],
        old_areas_statistics: Vec<CharacterAreaEntry>,
        player_inventory: PlayerInventory,
        achievements_counters: HashMap<AchievementCounter, u64>,
        achievements: HashMap<String, DateTime<Utc>>,
    ) -> Result<Self> {
        let SavedGameData {
            realm_id,
            area_id,
            map_item,
            area_level,
            max_area_level,
            max_area_level_ever,
            max_power_shard_level_ever,
            passives_tree_id,
            passives_tree_state,
            player_resources,
            mut player_base_specs,
            player_stamina,
            player_controller,
            queued_loot,
            game_stats,
            last_incense_drop,
            demonic_incense,
            incense_lit,
            auto_progress,
            end_grind: end_quest,
            grind_rewards: quest_rewards,
            quest_completed,
        } = rmp_serde::from_slice::<SavedGameData>(bytes)?;

        player_base_specs.skills = player_base_specs
            .skills
            .into_iter()
            .map(|(k, v)| (master_store.skills_store.id_with_key(k), v))
            .collect();

        let mut s = Self::init_from_store(
            master_store,
            Realm::from(&realm_id),
            area_id,
            map_item,
            max_area_level_ever,
            max_power_shard_level_ever,
            quest_completed,
            &passives_tree_id,
            passives_tree_state,
            player_resources,
            player_base_specs,
            player_inventory,
            player_stamina,
            player_controller,
            old_areas_statistics,
            achievements_counters,
            achievements,
        )?;

        s.area_state.mutate().area_level = area_level;
        s.area_state.mutate().max_area_level = max_area_level;
        s.area_state.mutate().last_incense_drop = last_incense_drop;
        s.area_state.mutate().demonic_incense = demonic_incense;
        s.area_state.mutate().incense_lit = incense_lit;
        s.area_state.mutate().auto_progress = auto_progress;
        s.queued_loot.mutate().extend(queued_loot);
        s.game_stats = game_stats;
        s.end_grind = end_quest;
        *s.grind_rewards.mutate() = quest_rewards;

        Ok(s)
    }

    pub fn reset_syncers(&mut self) {
        self.area_state.mutate();
        self.passives_tree_state.mutate();
        self.player_resources.mutate();
        self.player_specs.mutate();
        self.player_inventory.mutate();
        self.monster_base_specs.mutate();
        self.queued_loot.mutate();
        self.grind_rewards.mutate();
    }

    pub fn character_state(&self, character_id: CharacterId) -> Option<&CharacterState> {
        match character_id {
            CharacterId::Player => Some(&self.player_state.character_state),
            CharacterId::Monster(index) => self
                .monster_states
                .get(index)
                .map(|monster_state| &monster_state.character_state),
        }
    }

    pub fn character_specs(&self, character_id: CharacterId) -> Option<&CharacterSpecs> {
        match character_id {
            CharacterId::Player => Some(&self.player_specs.read().character_specs),
            CharacterId::Monster(index) => self
                .monster_specs
                .get(index)
                .map(|monster_specs| &monster_specs.character_specs),
        }
    }

    pub async fn auto_save(self, db_pool: DbPool, character_id: UserCharacterId) -> Result<()> {
        let mut tx = db_pool.begin().await?;

        if !self.area_specs.training {
            db::characters_data::save_character_inventory(
                &mut *tx,
                &character_id,
                self.player_inventory.read(),
            )
            .await?;
        }

        db::game_instances::save_game_instance_data(&mut *tx, &character_id, self).await?;

        tx.commit().await?;

        Ok(())
    }
}
