use std::time::Duration;

use crate::{
    constants::{
        self, INCENSE_BASE_CHANCE, INCENSE_INC_CHANCE, SKILL_COST_INCREASE_FACTOR,
        SKILL_MASTERY_BASE_COST, SKILL_MASTERY_INCREASE_COST, UNIQUE_ITEM_SELL_GEMS_LEVEL_DIVISOR,
        XP_INCREASE_FACTOR,
    },
    data::{
        area::{AreaLevel, AreaState},
        item::ItemRarity,
        player::{PlayerBaseSpecs, PlayerSkillUpgrade},
        stash::{Stash, StashType},
        values::{MovementCooldown, NonNegative},
    },
};

pub fn movement_recovery_factor(movement_cooldown: MovementCooldown) -> f64 {
    constants::MOVEMENT_RECOVERY_FACTOR * constants::DEFAULT_PLAYER_MOVEMENT_COOLDOWN
        / movement_cooldown.get()
}

pub fn exponential(level: AreaLevel, factor: f64) -> f64 {
    10f64.powf(level.saturating_sub(1) as f64 * factor)
}

pub fn stamina_spill(stamina: Duration) -> Duration {
    let spill_seconds = stamina.as_secs_f64() * constants::STAMINA_SPILL_PERCENT;
    Duration::from_secs((spill_seconds / 60.0).floor() as u64 * 60)
}

// for armor physical damage decrease
pub fn diminishing(amount: f64, factor: f64) -> f64 {
    if amount < 0.0 {
        return 0.0;
    }
    amount / (amount + factor)
}

pub fn skill_cost_increase(player_base_skill: &PlayerSkillUpgrade) -> NonNegative {
    (player_base_skill.next_upgrade_cost.get()
        + (10.0 * exponential(player_base_skill.upgrade_level, SKILL_COST_INCREASE_FACTOR)).round())
    .into()
}

pub fn player_level_up_cost(player_specs: &PlayerBaseSpecs) -> NonNegative {
    (20.0 * exponential(player_specs.level as AreaLevel, XP_INCREASE_FACTOR))
        .round()
        .into()
}

pub fn skill_mastery_next_level_cost(level: u16) -> f64 {
    if level == u16::MAX {
        return f64::INFINITY;
    }

    skill_mastery_level_cost(level.saturating_add(1)) - skill_mastery_level_cost(level)
}

pub fn skill_mastery_level_cost(level: u16) -> f64 {
    if level == 0 {
        return 0.0;
    }

    let factor = 10f64.powf(SKILL_MASTERY_INCREASE_COST);
    let level_cost = SKILL_MASTERY_BASE_COST
        * (1.0 + (factor.powi(level.saturating_sub(1) as i32) - 1.0) / (factor - 1.0));

    level_cost.round()
}

pub fn skill_mastery_level(experience: f64) -> u16 {
    if experience < skill_mastery_next_level_cost(0) {
        return 0;
    }

    if !experience.is_finite() {
        return u16::MAX;
    }

    let factor = 10f64.powf(SKILL_MASTERY_INCREASE_COST);
    let inverse_series =
        1.0 + ((experience + 0.5) / SKILL_MASTERY_BASE_COST - 1.0) * (factor - 1.0);
    let estimated_level =
        (inverse_series.log(factor).floor() + 1.0).clamp(0.0, u16::MAX as f64) as u16;

    if skill_mastery_level_cost(estimated_level) > experience {
        estimated_level.saturating_sub(1)
    } else if estimated_level < u16::MAX
        && skill_mastery_level_cost(estimated_level.saturating_add(1)) <= experience
    {
        estimated_level.saturating_add(1)
    } else {
        estimated_level
    }
}

pub fn incense_chance(
    area_level: AreaLevel,
    last_incense_drop: AreaLevel,
    incense_find: f64,
) -> f64 {
    let levels_since_drop = area_level.saturating_sub(last_incense_drop);
    if levels_since_drop > 0 {
        (INCENSE_BASE_CHANCE + INCENSE_INC_CHANCE * f64::from(levels_since_drop))
            * incense_find
            * 0.01
    } else {
        0.0
    }
}

pub fn can_light_incense(area_state: &AreaState) -> bool {
    area_state.demonic_incense > 0
        && !area_state.is_boss
        && area_state.area_level >= area_state.max_area_level
}

pub fn stash_upgrade(stash: &Stash) -> (usize, NonNegative) {
    let stash_price = match stash.stash_type {
        StashType::User => constants::STASH_USER_PRICE,
        StashType::Market => constants::STASH_MARKET_PRICE,
        StashType::Character => constants::STASH_CHARACTER_PRICE,
    };

    if stash.max_items < stash_price.start_size {
        return (stash_price.start_size, stash_price.start_price);
    }

    let next_stash_level = stash
        .max_items
        .saturating_sub(stash_price.start_size)
        .div_euclid(stash_price.upgrade_size)
        .saturating_add(1);

    let next_stash_price = stash_price.start_price
        * stash_price
            .upgrade_price
            .get()
            .powi(next_stash_level as i32);

    (
        stash_price.start_size + stash_price.upgrade_size.saturating_mul(next_stash_level),
        next_stash_price,
    )
}

pub fn item_gems_price(
    item_level: AreaLevel,
    item_rarity: ItemRarity,
    is_ssf: bool,
) -> NonNegative {
    if is_ssf && item_rarity == ItemRarity::Unique {
        ((item_level as f64 / UNIQUE_ITEM_SELL_GEMS_LEVEL_DIVISOR).floor() + 1.0).into()
    } else {
        Default::default()
    }
}

pub fn item_gold_price(item_level: AreaLevel, item_rarity: ItemRarity) -> NonNegative {
    let rarity_multiplier = match item_rarity {
        ItemRarity::Normal => 1.0,
        ItemRarity::Magic => 2.0,
        ItemRarity::Rare => 4.0,
        ItemRarity::Masterwork | ItemRarity::Unique => 8.0,
    };

    (10.0 * rarity_multiplier * exponential(item_level, constants::MONSTER_REWARD_INCREASE_FACTOR))
        .into()
}
