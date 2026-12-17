use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::data::player::PlayerSkillUpgrade;

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct GameStats {
    pub elapsed_time: Duration,
    pub areas_completed: u64,
    pub monsters_killed: u64,
    pub champion_monsters_killed: u64,
    pub bosses_killed: u64,
    pub player_deaths: u64,
    pub elapsed_time_at_max_level: Duration,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct GrindStats {
    pub skills: IndexMap<String, PlayerSkillUpgrade>,
}
