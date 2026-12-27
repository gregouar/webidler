use std::{f64::consts::LOG10_2, time::Duration};

use crate::data::{area::AreaLevel, item::ItemCategory, stash::StashPrice, values::NonNegative};

pub const DATA_VERSION: &str = "0.4.05";
pub const DATA_VERSION_HEADER: &str = "x-data-version";
pub const DATA_VERSION_MISMATCH_CLOSE_CODE: u16 = 4001;

// TODO: put in some game config file
pub const DEFAULT_MAX_CHARACTERS: u8 = 5;
pub const DEFAULT_PLAYER_MOVEMENT_COOLDOWN: f64 = 30.0;
pub const MOVEMENT_RECOVERY_FACTOR: f64 = 1.5;
pub const PLAYER_LIFE_PER_LEVEL: f64 = 2.0;
pub const DEFAULT_MAX_LEVEL: u8 = 70;
pub const DEFAULT_SKILL_SLOTS: u8 = 1;
pub const MAX_SKILL_SLOTS: u8 = 4;
pub const INCENSE_BASE_CHANCE: f64 = 0.005;
pub const INCENSE_INC_CHANCE: f64 = 0.00002;
pub const CHAMPION_LEVEL_INC: AreaLevel = 1;

pub const WAVES_PER_AREA_LEVEL: u8 = 5;
pub const RUSH_MODE_SPEED_MULTIPLIER: usize = 12;
pub const MAX_PLAYER_STAMINA: Duration = Duration::from_hours(24);
pub const STAMINA_SPILL_PERCENT: f64 = 0.5;

pub const MONSTERS_DEFAULT_DAMAGE_INCREASE: f64 = 4.0;
// pub const MONSTER_LIFE_INCREASE_FACTOR: f64 = 0.07765;
// pub const MONSTER_REWARD_INCREASE_FACTOR: f64 = 0.12;
// pub const SKILL_COST_INCREASE_FACTOR: f64 = 0.31;
// pub const XP_INCREASE_FACTOR: f64 = 0.39;
pub const MONSTER_LIFE_INCREASE_FACTOR: f64 = 0.07;
pub const MONSTER_REWARD_INCREASE_FACTOR: f64 = 0.10; // X10 every 10 levels
pub const SKILL_COST_INCREASE_FACTOR: f64 = LOG10_2; // X2 every level
pub const XP_INCREASE_FACTOR: f64 = 0.40;

pub const SKILL_REWARD_INCREASE_FACTOR: f64 = 0.003; // X10 every about 300 levels
pub const SKILL_MASTERY_BASE_COST: f64 = 10_000.0;
pub const SKILL_MASTERY_INCREASE_COST: f64 = 0.04;

pub const POWER_SHARD_LEVELS_NEEDED: AreaLevel = 10;
pub const MAX_POWER_SHARD_LEVEL_BASE: AreaLevel = 100;

pub const ARMOR_FACTOR: f64 = 100.0;
pub const MAX_BLOCK: f32 = 80.0;
pub const MAX_EVADE: f32 = 80.0;
// pub const MAX_DAMAGE_RESISTANCE: f64 = 90.0;
pub const MAX_SKILL_LEVEL: u16 = 500;
pub const MAX_AREA_LEVEL: u16 = 9999;

pub const PERMANENT_STATUS_DURATION: f64 = 9999.0f64;

pub const POWER_LEVEL_LEADERBOARD_AREA_ID: &str = "power_level";

pub const MAX_ITEM_QUALITY_PER_LEVEL: f32 = 0.5;
pub const MAX_ITEM_QUALITY: f32 = 25.0;

pub const THREAT_COOLDOWN: f64 = 20.0;
pub const THREAT_BOSS_COOLDOWN: f64 = 60.0;
pub const THREAT_EFFECT: f64 = 0.3;

pub const ITEM_REWARD_MIN_SLOTS: u8 = 2;
pub const ITEM_REWARD_MIN_PICKS: u8 = 1;
pub const ITEM_REWARDS_MIN_LEVEL: u16 = 50;
pub const ITEM_REWARDS_MAP_MIN_LEVEL: u16 = 100;
pub const ITEM_REWARDS_BOSS_FACTOR: f64 = 5.0;
pub const ITEM_REWARDS_RARE_FACTOR: f64 = 69.0;
pub const UNIQUE_ITEM_SELL_GEMS_LEVEL_DIVISOR: f64 = 20.0;

pub const STASH_CHARACTER_PRICE: StashPrice = StashPrice {
    start_price: NonNegative(1e5),
    start_size: 40,
    upgrade_price: NonNegative(1e5),
    upgrade_size: 10,
};

pub const STASH_USER_PRICE: StashPrice = StashPrice {
    start_price: NonNegative(1e9),
    start_size: 10,
    upgrade_price: NonNegative(1e5),
    upgrade_size: 5,
};

pub const STASH_MARKET_PRICE: StashPrice = StashPrice {
    start_price: NonNegative(1e7),
    start_size: 20,
    upgrade_price: NonNegative(1e5),
    upgrade_size: 10,
};

pub const GAMBLE_ITEM_CATEGORIES: [Option<ItemCategory>; 15] = [
    None,
    Some(ItemCategory::MeleeWeapon1H),
    Some(ItemCategory::MeleeWeapon2H),
    Some(ItemCategory::RangedWeapon),
    Some(ItemCategory::SpellWeapon),
    Some(ItemCategory::Shield),
    Some(ItemCategory::Focus),
    Some(ItemCategory::Helmet),
    Some(ItemCategory::Body),
    Some(ItemCategory::Gloves),
    Some(ItemCategory::Boots),
    Some(ItemCategory::Accessory),
    Some(ItemCategory::Amulet),
    Some(ItemCategory::Ring),
    Some(ItemCategory::Map),
];
