use serde::{Deserialize, Serialize};

use crate::data::{
    item::{ItemCategory, ItemSlot},
    skill::SkillId,
    stat_effect::{StatEffect, StatStatusFilter},
};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ConditionalModifier {
    pub conditions: Vec<Condition>,
    pub effects: Vec<StatEffect>,

    #[serde(default)]
    pub conditions_duration: u32, // In tenth of second
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Condition {
    // HitCrit,
    TriggerWouldKill {
        trigger_id: SkillId,
    },
    HasStatus {
        #[serde(flatten)]
        status_filter: StatStatusFilter,
        // #[serde(default)]
        // skill_type: Option<SkillType>,
        #[serde(default)]
        min_stacks: u8,
        #[serde(default)]
        not: bool,
        #[serde(default)]
        counting: bool,
    },
    StatusStacks {
        #[serde(flatten)]
        status_filter: StatStatusFilter,
        // #[serde(default)]
        // skill_type: Option<SkillType>,
        #[serde(default)]
        min_stacks: u8,
    },
    StatusDuration {
        #[serde(flatten)]
        status_filter: StatStatusFilter,
        // #[serde(default)]
        // skill_type: Option<SkillType>,
        #[serde(default)]
        use_max_duration: bool,
    },
    Slowed,
    // StatusValue(Option<StatStatusType>),
    // StatusDuration(Option<StatStatusType>),
    MaximumLife,
    MaximumMana,
    LowLife,
    NotLowLife,
    LowMana,
    NotLowMana,
    ThreatLevel,
    HasItem {
        #[serde(default)]
        item_slot: Option<ItemSlot>,
        #[serde(default)]
        item_category: Option<ItemCategory>,
        #[serde(default)]
        not: bool,
    },
}
