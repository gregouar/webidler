use std::collections::{HashMap, hash_map};

use serde::{Deserialize, Serialize};

use crate::data::{
    character::CharacterId,
    conditional_modifier::Condition,
    item::{ItemSlot, SkillShape},
    modifier::Modifier,
    skill::{RestoreType, SkillRepeat, TargetType},
    stat_effect::StatStatusFilter,
};

use super::{
    skill::{DamageType, SkillEffect, SkillRange, SkillType},
    stat_effect::StatType,
};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct TriggersMap(HashMap<EventTrigger, Vec<OwnedTrigger>>);

impl TriggersMap {
    pub fn new() -> Self {
        Self(Default::default())
    }

    pub fn push(
        &mut self,
        trigger: EventTrigger,
        trigger_effect: TriggerEffect,
        owner: Option<CharacterId>,
    ) {
        self.0.entry(trigger).or_default().push(OwnedTrigger {
            trigger_effect,
            owner,
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = (&EventTrigger, &Vec<OwnedTrigger>)> {
        self.0.iter()
    }

    pub fn get(&self, event: &EventTrigger, trigger_id: &str) -> Option<&TriggerEffect> {
        self.0
            .get(event)?
            .iter()
            .map(|trigger| &trigger.trigger_effect)
            .find(|effect| effect.trigger_id == trigger_id)
    }

    pub fn effects_iter_mut(&mut self) -> impl Iterator<Item = &mut TriggerEffect> {
        self.0.values_mut().flat_map(|owned_effects| {
            owned_effects
                .iter_mut()
                .map(|owned_effect| &mut owned_effect.trigger_effect)
        })
    }
}

impl IntoIterator for TriggersMap {
    type Item = (EventTrigger, Vec<OwnedTrigger>);
    type IntoIter = hash_map::IntoIter<EventTrigger, Vec<OwnedTrigger>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a TriggersMap {
    type Item = (&'a EventTrigger, &'a Vec<OwnedTrigger>);
    type IntoIter = hash_map::Iter<'a, EventTrigger, Vec<OwnedTrigger>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a mut TriggersMap {
    type Item = (&'a EventTrigger, &'a mut Vec<OwnedTrigger>);
    type IntoIter = hash_map::IterMut<'a, EventTrigger, Vec<OwnedTrigger>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter_mut()
    }
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct TriggerSpecs {
    #[serde(flatten)]
    pub trigger: EventTrigger,
    #[serde(default)]
    pub description: Option<String>, // TODO: Do something else?

    #[serde(flatten)]
    pub trigger_effect: TriggerEffect,
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash)]
pub enum EventTrigger {
    OnHit(HitTrigger),
    OnTakeHit(HitTrigger),
    OnKill(KillTrigger),
    OnWaveCompleted,
    OnThreatIncreased,
    OnDeath(TargetType),
    OnApplyStatus(StatusTrigger),
    OnReceiveStatus(StatusTrigger),
    OnTakeDamage(DamageTrigger),
    OnRestored(RestoreTrigger),
    OnTick(TickTrigger),
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub struct DamageTrigger {
    #[serde(default)]
    pub skill_type: Option<SkillType>,
    #[serde(default)]
    pub damage_type: Option<DamageType>,
}

// TODO: replace by simple tag system?
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub struct HitTrigger {
    #[serde(default)]
    pub skill_type: Option<SkillType>,
    #[serde(default)]
    pub range: Option<SkillRange>,
    #[serde(default)]
    pub is_crit: Option<bool>,
    #[serde(default)]
    pub is_blocked: Option<bool>,
    #[serde(default)]
    pub is_hurt: Option<bool>,
    #[serde(default)]
    pub is_triggered: Option<bool>,
    #[serde(default)]
    pub damage_type: Option<DamageType>,
    #[serde(default)]
    pub skill_id: Option<String>,
    #[serde(default)]
    pub item_slot: Option<ItemSlot>,
    #[serde(default)]
    pub conditions: Vec<Condition>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub struct StatusTrigger {
    #[serde(default)]
    pub skill_type: Option<SkillType>,
    #[serde(flatten)]
    pub status_filter: StatStatusFilter,
    #[serde(default)]
    pub is_triggered: Option<bool>,
    #[serde(default)]
    pub is_evaded: Option<bool>,
    #[serde(default)]
    pub is_max_stacks: Option<bool>,
    #[serde(default)]
    pub conditions: Vec<Condition>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub struct KillTrigger {
    #[serde(default)]
    pub conditions: Vec<Condition>,
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub struct RestoreTrigger {
    #[serde(default)]
    pub skill_type: Option<SkillType>,
    #[serde(default)]
    pub restore_type: Option<RestoreType>,
    #[serde(default)]
    pub is_triggered: Option<bool>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub struct TickTrigger {
    pub tick_interval: usize,

    #[serde(default)]
    pub conditions: Vec<Condition>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct TriggerEffect {
    pub trigger_id: String,
    pub target: TriggerTarget,
    #[serde(default)]
    pub modifiers: Vec<TriggerEffectModifier>,
    // #[serde(default)]
    // pub inherit_source_effects: bool,
    #[serde(default)]
    pub trigger_propagate: bool, // If true, will reset trigger depth

    pub skill_type: SkillType,
    #[serde(default)]
    pub skill_range: SkillRange,
    #[serde(default)]
    pub skill_shape: SkillShape,
    #[serde(default)]
    pub skill_repeat: SkillRepeat,

    pub effects: Vec<SkillEffect>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct TriggerEffectModifier {
    pub stat: StatType,
    pub modifier: Modifier,
    pub factor: f64,
    pub source: TriggerEffectModifierSource,
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TriggerEffectModifierSource {
    HitDamage(Option<DamageType>),
    TriggeringStatusValue,
    TriggeringStatusDuration,
    TriggeringStatusStacks {
        #[serde(default)]
        ignore_initial: bool,
    },
    AreaLevel,
    TargetStatusValue {
        #[serde(flatten)]
        status_filter: StatStatusFilter,
        #[serde(default)]
        skill_type: Option<SkillType>,
    },
    TargetStatusDuration {
        #[serde(flatten)]
        status_filter: StatStatusFilter,
        #[serde(default)]
        skill_type: Option<SkillType>,
    },
    TargetStatusStacks {
        #[serde(flatten)]
        status_filter: StatStatusFilter,
        #[serde(default)]
        skill_type: Option<SkillType>,
        #[serde(default)]
        different: bool,
    },
    TriggerStatusDuration,
    TriggerStatusValue,
    TriggerStatusStacks {
        #[serde(default)]
        ignore_initial: bool,
    },
    HitCrit,
    HitCritDamage,
    RestoreValue,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Default)]
pub enum TriggerTarget {
    #[default]
    SameTarget,
    Source,
    Me,
    Enemy,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct OwnedTrigger {
    pub trigger_effect: TriggerEffect,
    pub owner: Option<CharacterId>,
}
