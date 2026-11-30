use std::collections::HashMap;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::{
    data::{
        modifier::Modifier,
        stat_effect::{StatEffect, StatType},
        values::NonNegative,
    },
    types::UpgradeLevel,
};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BenedictionsCategory {
    pub title: String,

    pub price: NonNegative,
    pub price_increase_factor: f64,
    pub max_upgrade_level: u64,

    pub benedictions: IndexMap<String, BenedictionSpecs>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BenedictionSpecs {
    pub value: f64,
    pub effect: BenedictionEffect,

    pub upgrade_modifier: Modifier,
    pub upgrade_value: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, PartialOrd, Eq, Ord)]
pub enum BenedictionEffect {
    // StartingGold, // TODO: Remove?
    StartingLevel,
    SkillSlots,
    StatEffect { stat: StatType, modifier: Modifier },
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct PlayerBenedictions {
    pub categories: IndexMap<String, PlayerBenedictionsCategory>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct PlayerBenedictionsCategory {
    pub upgrade_level: UpgradeLevel,
    pub purchased_benedictions: HashMap<String, UpgradeLevel>,
}

impl BenedictionsCategory {
    pub fn compute_price(&self, upgrade_level: u64) -> Option<NonNegative> {
        if upgrade_level >= self.max_upgrade_level {
            return None;
        }

        let price = self.price.get() * self.price_increase_factor.powi(upgrade_level as i32);
        price.is_finite().then(|| price.into())
    }

    pub fn compute_price_range(&self, start_level: u64, end_level: u64) -> Option<f64> {
        if start_level > end_level || end_level > self.max_upgrade_level {
            return None;
        }

        (start_level..end_level).try_fold(0.0, |total, level| {
            let total = total + self.compute_price(level)?.get();
            total.is_finite().then_some(total)
        })
    }
}

impl BenedictionSpecs {
    pub fn compute_value(&self, upgrade_level: u64) -> Option<f64> {
        let mut value = self.value;

        if upgrade_level == 0 {
            return None;
        }

        match self.upgrade_modifier {
            Modifier::Increased | Modifier::More => {
                let exponent = upgrade_level.saturating_sub(1) as i32;
                value *= (1.0 + self.upgrade_value * 0.01).powi(exponent);
            }
            Modifier::Flat => value += upgrade_level.saturating_sub(1) as f64 * self.upgrade_value,
        }

        Some(value)
    }

    pub fn compute_stat_effect(&self, upgrade_level: u64) -> Option<StatEffect> {
        if let BenedictionEffect::StatEffect { stat, modifier } = self.effect.clone() {
            self.compute_value(upgrade_level).map(|value| StatEffect {
                stat,
                modifier,
                value,
                bypass_ignore: false,
            })
        } else {
            None
        }
    }
}
