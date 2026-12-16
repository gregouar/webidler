use enumset::EnumSetType;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::{
    constants::PERMANENT_STATUS_DURATION,
    data::{
        chance::ChanceRange,
        character::CharacterId,
        indexed_key::IndexedKey,
        modifier::Modifier,
        skill::SkillType,
        stat_effect::{DamageType, Matchable, StatType},
        trigger::TriggerSpecs,
        values::{Damage, NonNegative, Percent},
    },
};

pub type StatusId = IndexedKey<String>;

pub type StatusMap = HashMap<StatusId, Vec<StatusState>>;

#[derive(
    Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, EnumSetType,
)]
#[enumset(no_super_impls, repr = "u16", serialize_repr = "list")]
pub enum StatusTag {
    // Should only pick up to one of each
    Blessing,
    Curse,
    //
    Control,
    Damaging,
    Exposure,
    //
    Elemental,
    Physical,
    //
    Mind,
    Body,
}

pub type StatusTagSet = enumset::EnumSet<StatusTag>;

impl Matchable for StatusTag {
    fn is_match(&self, other: &Self) -> bool {
        *self == *other
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct StatusSpecs {
    pub name: String,
    #[serde(default)]
    pub adjective: Option<String>,
    pub icon: String,

    // TODO: remove default
    #[serde(default)]
    pub tags: StatusTagSet,
    pub debuff: bool,
    #[serde(default)]
    pub damage_type: Option<DamageType>,
    #[serde(default)]
    pub avoidable: bool,

    pub duration: ChanceRange<NonNegative>,
    pub max_stacks: u8,
    #[serde(default)]
    pub escalation: NonNegative,

    pub effects: Vec<StatusEffect>,
}

impl StatusSpecs {
    pub fn is_permanent(&self) -> bool {
        self.duration.min.get() >= PERMANENT_STATUS_DURATION
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct StatusEffect {
    #[serde(flatten)]
    pub status_effect_type: StatusEffectType,
    pub value: Damage,
    pub modifier: StatusModifier,
}

impl StatusEffect {
    pub fn computed_value(&self, status_value: Damage) -> Damage {
        match self.modifier {
            StatusModifier::Flat => self.value,
            StatusModifier::Percent => status_value * (self.value.get() * 0.01),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum StatusEffectType {
    DamageOverTime {
        damage_type: DamageType,
        #[serde(default)]
        armor_penetration: Percent,
    },
    StatModifier {
        stat: StatType,
        #[serde(default)]
        modifier: Modifier,
        #[serde(default)]
        debuff: bool,
    },
    Trigger {
        #[serde(flatten)]
        trigger_specs: Box<TriggerSpecs>,
        #[serde(default)]
        inherit_owner_effects: bool,
        #[serde(default)]
        inherit_player_effects: bool,
    },
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusModifier {
    Flat,
    Percent,
}

// impl StatusSpecs {
//     pub fn into_status_id(&self, skill_type: SkillType) -> StatusId {
//         match self {
//             StatusSpecs::Stun => StatusId::Stun,
//             StatusSpecs::DamageOverTime { damage_type, .. } => StatusId::DamageOverTime {
//                 damage_type: *damage_type,
//             },
//             StatusSpecs::StatModifier {
//                 stat,
//                 modifier,
//                 debuff,
//             } => StatusId::StatModifier {
//                 skill_type,
//                 stat: stat.clone(),
//                 modifier: *modifier,
//                 debuff: *debuff,
//             },
//             StatusSpecs::Trigger(trigger_specs) => {
//                 StatusId::Trigger(trigger_specs.triggered_effect.trigger_id.clone())
//             }
//         }
//     }

//     pub fn is_debuff(&self) -> bool {
//         match self {
//             StatusSpecs::Stun => true,
//             StatusSpecs::DamageOverTime { .. } => true,
//             StatusSpecs::StatModifier { debuff, .. } => *debuff,
//             StatusSpecs::Trigger(trigger_specs) => trigger_specs.is_debuff,
//         }
//     }
// }

// impl From<&StatusSpecs> for StatusId {
//     fn from(val: &StatusSpecs) -> Self {
//         match val {
//             StatusSpecs::Stun => StatusId::Stun,
//             StatusSpecs::DamageOverTime { damage_type, .. } => StatusId::DamageOverTime {
//                 damage_type: *damage_type,
//             },
//             StatusSpecs::StatModifier {
//                 stat,
//                 modifier,
//                 debuff,
//             } => StatusId::StatModifier {
//                 stat: stat.clone(),
//                 modifier: *modifier,
//                 debuff: *debuff,
//             },
//             StatusSpecs::Trigger(trigger_specs) => {
//                 StatusId::Trigger(trigger_specs.triggered_effect.trigger_id.clone())
//             }
//         }
//     }
// }

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct StatusState {
    pub owner: CharacterId,

    pub value: Damage,
    pub duration: NonNegative, // Remaining duration
    pub skill_type: SkillType, // TODO: Should move to status specs???

    pub base_value: Damage,
    pub elapsed_escalation: NonNegative,
    pub max_duration: NonNegative,
    pub escalation: NonNegative,
}
