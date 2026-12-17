use std::{collections::HashMap, time::Duration};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::data::{
    area::{AreaSpecs, AreaState, AreaThreat},
    cosmetics::CharacterCosmetics,
    game_stats::GameStats,
    grind::GrindRewards,
    item::ItemSpecs,
    loot::QueuedLoot,
    monster::{MonsterSpecs, MonsterSpecsPatch, MonsterState},
    passive::{PassivesTreeSpecs, PassivesTreeState, PurchasedNodes},
    pets::PlayerPets,
    player::{PlayerBaseSpecs, PlayerInventory, PlayerResources, PlayerSpecs, PlayerState},
    realms::Realm,
    skill::{SkillId, SkillSpecs},
    user::{UserCharacterId, UserUnlocks},
};

use super::macros::impl_into_message;

impl_into_message! {
    #[derive(Serialize, Deserialize, Debug, Clone,)]
    pub enum ServerMessage {
        Connect(ConnectMessage),
        ServerDown(ServerDownMessage),
        Error(ErrorMessage),
        InitGame(InitGameMessage),
        UpdateGame(SyncGameStateMessage),
        AchievementsUnlocked(AchievementsUnlockedMessage),
        Disconnect,
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ConnectMessage {}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ServerDownMessage {
    pub expected_launch_time: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ErrorMessage {
    pub error_type: ErrorType,
    pub message: String,
    pub must_disconnect: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AchievementsUnlockedMessage {
    pub achievement_ids: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
pub enum ErrorType {
    Server,
    Game,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct InitGameMessage {
    pub character_id: UserCharacterId,
    pub character_cosmetics: CharacterCosmetics,
    pub user_unlocks: UserUnlocks,
    pub achievements: HashMap<String, DateTime<Utc>>,
    pub has_ever_looted_gems: bool,
    pub realm: Realm,
    pub area_id: String,
    pub map_item: Option<ItemSpecs>,
    pub area_specs: AreaSpecs,
    pub area_state: AreaState,
    pub quest_completed: bool,
    pub passives_tree_specs: PassivesTreeSpecs,
    pub passives_tree_state: PassivesTreeState,
    pub passives_tree_build: PurchasedNodes,
    pub player_base_specs: PlayerBaseSpecs,
    pub skill_mastery_skill_specs: HashMap<SkillId, SkillSpecs>,
    pub player_specs: PlayerSpecs,
    pub player_state: PlayerState,
    pub player_pets: PlayerPets,
    pub auto_skills: Vec<bool>,
}

/// Message to be sent every tick to sync current state of the game with clients
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SyncGameStateMessage {
    pub area_state: Option<AreaState>,
    pub area_threat: AreaThreat,
    pub passives_tree_state: Option<PassivesTreeState>,
    pub player_base_specs: Option<PlayerBaseSpecs>,
    pub player_specs: Option<PlayerSpecs>,
    pub player_inventory: Option<PlayerInventory>,
    pub player_state: PlayerState,
    pub auto_skills: Option<Vec<bool>>,
    pub player_resources: Option<PlayerResources>,
    pub player_stamina: Duration,
    pub monster_specs: Option<Vec<MonsterSpecs>>,
    pub monster_specs_patch: Option<Vec<(u8, MonsterSpecsPatch)>>,
    pub monster_states: Vec<MonsterState>,
    pub queued_loot: Option<Vec<QueuedLoot>>,
    pub game_stats: GameStats,
    pub grind_rewards: Option<Option<GrindRewards>>,
}
