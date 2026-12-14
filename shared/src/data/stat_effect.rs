use std::{collections::hash_map, slice::Iter};

use fixed_map::Key;
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use strum::VariantArray as _;
use strum_macros::{EnumIter, VariantArray};

use crate::{
    data::{
        chance::ChanceRange,
        character_status::StatusId,
        conditional_modifier::Condition,
        item::{ItemSlot, SkillRange, SkillShape},
        modifier::{ModifiableValue, Modifier, compute_more_factor},
        passive::PassiveNodeId,
        skill::{RestoreModifier, RestoreType, SkillRepeatTarget},
        trigger::TriggerEffectModifierSource,
        values::Damage,
    },
    serde_utils::is_false,
};

use super::skill::SkillType;

#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Default,
    EnumIter,
    VariantArray,
    Key,
)]
pub enum DamageType {
    #[default]
    Physical,
    Fire,
    Storm,
    Poison,
}

impl Matchable for DamageType {
    fn is_match(&self, other: &Self) -> bool {
        *self == *other
    }
}

pub type DamageTypeMap<T> = fixed_map::Map<DamageType, T>;
pub type DamageMap = DamageTypeMap<ChanceRange<ModifiableValue<Damage>>>;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MinMax {
    Min,
    Max,
}

impl Matchable for MinMax {
    fn is_match(&self, other: &Self) -> bool {
        *self == *other
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StatSkillFilter {
    #[serde(default)]
    pub skill_type: Option<SkillType>,
    #[serde(default)]
    pub skill_id: Option<String>,
}

impl Matchable for StatSkillFilter {
    fn is_match(&self, second: &StatSkillFilter) -> bool {
        compare_options(&self.skill_type, &second.skill_type)
            && compare_options(&self.skill_id, &second.skill_id)
    }
}

impl StatSkillFilter {
    pub fn is_match_with_skill(&self, skill_type: SkillType, skill_id: &String) -> bool {
        compare_options(&self.skill_type, &Some(skill_type))
            && compare_options(&self.skill_id.as_ref(), &Some(skill_id))
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum StatusDamageType {
    Any,
    Physical,
    Fire,
    Storm,
    Poison,
    None,
}

impl Matchable for StatusDamageType {
    fn is_match(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::None, _) | (_, Self::None) => self == other,
            (Self::Any, _) | (_, Self::Any) => true,
            _ => self == other,
        }
    }
}

impl From<DamageType> for StatusDamageType {
    fn from(value: DamageType) -> Self {
        use StatusDamageType::*;
        match value {
            DamageType::Physical => Physical,
            DamageType::Fire => Fire,
            DamageType::Storm => Storm,
            DamageType::Poison => Poison,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StatStatusFilter {
    #[serde(default)]
    pub status_id: Option<StatusId>,
    #[serde(default)]
    pub damage_type: Option<StatusDamageType>,
    #[serde(default)]
    pub debuff: Option<bool>,
    #[serde(default)]
    pub is_permanent: Option<bool>,
}

impl Matchable for StatStatusFilter {
    fn is_match(&self, second: &StatStatusFilter) -> bool {
        compare_options(&self.status_id, &second.status_id)
            && compare_options(&self.debuff, &second.debuff)
            && compare_options(&self.damage_type, &second.damage_type)
            && compare_options(&self.is_permanent, &second.is_permanent)
    }
}

impl StatStatusFilter {
    pub fn is_match_with_status(
        &self,
        status_id: &StatusId,
        damage_type: Option<DamageType>,
        debuff: bool,
        is_permanent: bool,
    ) -> bool {
        self.status_id
            .as_ref()
            .map(|filter_status_id| filter_status_id == status_id.as_str())
            .unwrap_or(true)
            && self
                .damage_type
                .as_ref()
                .map(|filter_damage_type| {
                    filter_damage_type.is_match(
                        &damage_type
                            .map(StatusDamageType::from)
                            .unwrap_or(StatusDamageType::None),
                    )
                })
                .unwrap_or(true)
            && self
                .debuff
                .map(|filter_debuff| filter_debuff == debuff)
                .unwrap_or(true)
            && self
                .is_permanent
                .map(|filter_is_permanent| filter_is_permanent == is_permanent)
                .unwrap_or(true)
    }
}

// impl SkillFilterMatchable for Option<StatSkillFilter> {
//     fn is_match_with_skill(&self, skill_type: SkillType, skill_id: &String) -> bool {
//         self.as_ref()
//             .map(|filter| filter.is_match_with_skill(skill_type, skill_id))
//             .unwrap_or(true)
//     }
// }

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum StatType {
    Description(String),
    MaxPlayerLevel,
    AllocatePassive(PassiveNodeId),
    RemoveSlotUse(ItemSlot),
    GemsFind,
    ItemRarity,
    ItemAreaChance,
    ItemLevel,
    SkillLevel(#[serde(default)] StatSkillFilter),
    Armor(Option<DamageStatType>),
    DamageTaken {
        #[serde(default)]
        skill_type: Option<SkillType>,
        #[serde(default)]
        damage_type: Option<DamageType>,
    },
    CritDamageTaken {
        #[serde(default)]
        skill_type: Option<SkillType>,
    },
    Block(#[serde(default)] Option<SkillType>),
    BlockDamageTaken,
    BlockBypass {
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
        #[serde(default)]
        item_slot: Option<ItemSlot>,
    },
    Evade(#[serde(default)] Option<DamageType>),
    EvadeDamageTaken,
    EvadeBypass {
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
        #[serde(default)]
        damage_type: Option<DamageType>,
    },
    StatusResistance {
        #[serde(default)]
        status_id: Option<StatusId>,
        #[serde(default)]
        skill_type: Option<SkillType>,
    },
    Damage {
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
        #[serde(default)]
        damage_type: Option<DamageStatType>,
        #[serde(default)]
        min_max: Option<MinMax>,
        #[serde(default)]
        is_hit: Option<bool>,
    },
    CritChance(#[serde(default)] StatSkillFilter),
    CritDamage(#[serde(default)] StatSkillFilter),
    StatusPower {
        #[serde(flatten)]
        status_filter: StatStatusFilter,
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
        #[serde(default)]
        min_max: Option<MinMax>,
    },
    StatusDuration {
        #[serde(flatten)]
        status_filter: StatStatusFilter,
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
    },
    StatusStacks {
        #[serde(flatten)]
        status_filter: StatStatusFilter,
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
    },
    StatusApplyStacks {
        #[serde(flatten)]
        status_filter: StatStatusFilter,
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
    },
    StatusEscalation {
        #[serde(flatten)]
        status_filter: StatStatusFilter,
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
    },
    StatusFaster {
        #[serde(flatten)]
        status_filter: StatStatusFilter,
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
    },
    SuccessChance {
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
        #[serde(default)]
        effect_type: Option<StatSkillEffectType>,
    },
    Speed(#[serde(default)] StatSkillFilter),
    Restore {
        #[serde(default)]
        restore_type: Option<RestoreType>,
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
        #[serde(default)]
        modifier_description: RestoreModifier,
    },
    Life,
    LifeRegen,
    Mana,
    ManaRegen,
    ManaCost {
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
    },
    TakeFromManaBeforeLife,
    TakeFromLifeBeforeMana,
    MovementSpeed,
    ThreatGain,
    Lucky {
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
        roll_type: LuckyRollType,
    },
    RefreshedCooldown {
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
    },
    RestoreOnHit {
        restore_type: RestoreType,
        #[serde(default)]
        skill_type: Option<SkillType>,
        // TODO?
        // #[serde(default)]
        // item_slot: Option<ItemSlot>,
    },
    StatusOnHit {
        status_id: StatusId,
        #[serde(default)]
        value_type: StatusOnHitValueType,
        #[serde(default)]
        skill_type: Option<SkillType>,
        #[serde(default)]
        item_slot: Option<ItemSlot>,
    },
    KillOnHit {
        #[serde(default)]
        skill_type: Option<SkillType>,
        #[serde(default)]
        conditions: Vec<Condition>,
    },
    SkillConditionalModifier {
        stat: Box<StatType>,
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
        #[serde(default)]
        conditions: Vec<Condition>,
    },
    StatConditionalModifier {
        stat: Box<StatType>,
        conditions: Vec<Condition>,
        #[serde(default)]
        conditions_duration: u32,
    },
    StatConverter(StatConverterSpecs),
    SkillTargetModifier {
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
        // TODO: Move to filter?
        #[serde(default)]
        item_slot: Option<ItemSlot>,
        #[serde(default)]
        range: Option<SkillRange>,
        #[serde(default)]
        shape: Option<SkillShape>,
        #[serde(default)]
        repeat: Option<StatSkillRepeat>,
    },
    SkillRepeat {
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
        #[serde(default)]
        apply_triggers: bool,
    },
    SkillEffectModifier {
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
        #[serde(default)]
        unblockable: Option<bool>,
        #[serde(default)]
        avoidable: Option<bool>,
    },
    TriggerEffectModifier {
        stat: Box<StatType>,
        source: TriggerEffectModifierSource,
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
    },
    GoldFind,
    PowerLevel,
    Description2(String),
}

impl Matchable for StatType {
    fn is_match(&self, stat_type: &StatType) -> bool {
        use StatType::*;
        match (self, stat_type) {
            (
                Damage {
                    skill_filter,
                    damage_type,
                    min_max,
                    is_hit,
                },
                Damage {
                    skill_filter: skill_filter_2,
                    damage_type: damage_type_2,
                    min_max: min_max_2,
                    is_hit: is_hit_2,
                },
            ) => {
                skill_filter.is_match(skill_filter_2)
                    && compare_options(damage_type, damage_type_2)
                    && compare_options(min_max, min_max_2)
                    && compare_options(is_hit, is_hit_2)
            }
            (
                DamageTaken {
                    skill_type,
                    damage_type,
                },
                DamageTaken {
                    skill_type: skill_type_2,
                    damage_type: damage_type_2,
                },
            ) => {
                compare_options(skill_type, skill_type_2)
                    && compare_options(damage_type, damage_type_2)
            }
            (
                CritDamageTaken { skill_type },
                CritDamageTaken {
                    skill_type: skill_type_2,
                },
            ) => compare_options(skill_type, skill_type_2),
            (
                Lucky {
                    skill_filter,
                    roll_type,
                },
                Lucky {
                    skill_filter: skill_filter_2,
                    roll_type: roll_type_2,
                },
            ) => skill_filter.is_match(skill_filter_2) && roll_type.is_match(roll_type_2),
            (
                SuccessChance {
                    skill_filter,
                    effect_type,
                },
                SuccessChance {
                    skill_filter: skill_filter_2,
                    effect_type: effect_type_2,
                },
            ) => {
                skill_filter.is_match(skill_filter_2) && compare_options(effect_type, effect_type_2)
            }
            (
                RefreshedCooldown { skill_filter },
                RefreshedCooldown {
                    skill_filter: skill_filter_2,
                },
            ) => skill_filter.is_match(skill_filter_2),
            (
                ManaCost { skill_filter },
                ManaCost {
                    skill_filter: skill_filter_2,
                },
            ) => skill_filter.is_match(skill_filter_2),
            (
                Restore {
                    restore_type,
                    skill_filter,
                    modifier_description: _,
                },
                Restore {
                    restore_type: restore_type_2,
                    skill_filter: skill_filter_2,
                    modifier_description: _,
                },
            ) => {
                compare_options(restore_type, restore_type_2)
                    && skill_filter.is_match(skill_filter_2)
            }
            (CritChance(first), CritChance(second))
            | (CritDamage(first), CritDamage(second))
            | (Speed(first), Speed(second)) => first.is_match(second),
            (Block(first), Block(second)) => compare_options(first, second),
            (Evade(first), Evade(second)) => compare_options(first, second),
            (
                StatusPower {
                    status_filter,
                    skill_filter,
                    min_max,
                },
                StatusPower {
                    status_filter: status_filter_2,
                    skill_filter: skill_filter_2,
                    min_max: min_max_2,
                },
            ) => {
                status_filter.is_match(status_filter_2)
                    && skill_filter.is_match(skill_filter_2)
                    && compare_options(min_max, min_max_2)
            }
            (
                StatusDuration {
                    status_filter,
                    skill_filter,
                },
                StatusDuration {
                    status_filter: status_filter_2,
                    skill_filter: skill_filter_2,
                },
            )
            | (
                StatusEscalation {
                    status_filter,
                    skill_filter,
                },
                StatusEscalation {
                    status_filter: status_filter_2,
                    skill_filter: skill_filter_2,
                },
            )
            | (
                StatusApplyStacks {
                    status_filter,
                    skill_filter,
                },
                StatusApplyStacks {
                    status_filter: status_filter_2,
                    skill_filter: skill_filter_2,
                },
            ) => status_filter.is_match(status_filter_2) && skill_filter.is_match(skill_filter_2),
            (
                StatusFaster {
                    status_filter,
                    skill_filter,
                },
                StatusFaster {
                    status_filter: status_filter_2,
                    skill_filter: skill_filter_2,
                },
            ) => status_filter.is_match(status_filter_2) && skill_filter.is_match(skill_filter_2),
            (
                StatusStacks {
                    status_filter,
                    skill_filter,
                },
                StatusStacks {
                    status_filter: status_filter_2,
                    skill_filter: skill_filter_2,
                },
            ) => status_filter.is_match(status_filter_2) && skill_filter.is_match(skill_filter_2),
            (
                StatusResistance {
                    status_id,
                    skill_type,
                },
                StatusResistance {
                    status_id: status_id_2,
                    skill_type: skill_type_2,
                },
            ) => {
                compare_options(status_id, status_id_2) && compare_options(skill_type, skill_type_2)
            }
            (SkillLevel(first), SkillLevel(second)) => first.is_match(second),
            (
                SkillConditionalModifier { skill_filter, .. },
                SkillConditionalModifier {
                    skill_filter: skill_filter_2,
                    ..
                },
            ) => skill_filter.is_match(skill_filter_2),
            _ => self == stat_type,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StatSkillRepeat {
    pub min_value: u8,
    pub max_value: u8,
    pub target: SkillRepeatTarget,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DamageStatType {
    Physical,
    Elemental,
    Fire,
    Storm,
    Poison,
}

impl Matchable for DamageStatType {
    fn is_match(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (DamageStatType::Physical, DamageStatType::Physical)
                | (
                    DamageStatType::Fire | DamageStatType::Elemental,
                    DamageStatType::Fire | DamageStatType::Elemental
                )
                | (
                    DamageStatType::Poison | DamageStatType::Elemental,
                    DamageStatType::Poison | DamageStatType::Elemental
                )
                | (
                    DamageStatType::Storm | DamageStatType::Elemental,
                    DamageStatType::Storm | DamageStatType::Elemental
                )
        )
    }
}

pub trait ToDamageTypes {
    fn to_damage_types(&self) -> Iter<'_, DamageType>;
}

impl DamageStatType {
    pub fn is_match(&self, damage_type: DamageType) -> bool {
        matches!(
            (self, damage_type),
            (DamageStatType::Physical, DamageType::Physical)
                | (
                    DamageStatType::Fire | DamageStatType::Elemental,
                    DamageType::Fire
                )
                | (
                    DamageStatType::Poison | DamageStatType::Elemental,
                    DamageType::Poison
                )
                | (
                    DamageStatType::Storm | DamageStatType::Elemental,
                    DamageType::Storm
                )
        )
    }
}

impl ToDamageTypes for DamageStatType {
    fn to_damage_types(&self) -> Iter<'_, DamageType> {
        match self {
            DamageStatType::Physical => [DamageType::Physical].iter(),
            DamageStatType::Elemental => {
                [DamageType::Fire, DamageType::Storm, DamageType::Poison].iter()
            }
            DamageStatType::Fire => [DamageType::Fire].iter(),
            DamageStatType::Storm => [DamageType::Storm].iter(),
            DamageStatType::Poison => [DamageType::Poison].iter(),
        }
    }
}

impl ToDamageTypes for Option<DamageStatType> {
    fn to_damage_types(&self) -> Iter<'_, DamageType> {
        match self {
            Some(damage_type) => damage_type.to_damage_types(),
            None => DamageType::VARIANTS.iter(),
        }
    }
}

impl From<DamageType> for DamageStatType {
    fn from(val: DamageType) -> Self {
        match val {
            DamageType::Physical => DamageStatType::Physical,
            DamageType::Fire => DamageStatType::Fire,
            DamageType::Storm => DamageStatType::Storm,
            DamageType::Poison => DamageStatType::Poison,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum StatSkillEffectType {
    WeaponEffect,
    FlatDamage {
        // damage_type: Option<DamageType>,
    },
    ApplyStatus {
        // TODO: Reuse StatStatusFilter
        // Keep the original status_id and debuff fields first for existing saves.
        #[serde(default)]
        status_id: Option<StatusId>,
        #[serde(default)]
        debuff: Option<bool>,
        #[serde(default)]
        damage_type: Option<StatusDamageType>,
        #[serde(default)]
        is_permanent: Option<bool>,
    },
    RefreshStatus,
    Restore {
        #[serde(default)]
        restore_type: Option<RestoreType>,
    },
    Resurrect,
    Kill,
    RefreshCooldown,
}

impl Matchable for StatSkillEffectType {
    fn is_match(&self, skill_effect_type: &StatSkillEffectType) -> bool {
        use StatSkillEffectType::*;
        match (self, skill_effect_type) {
            (
                Restore { restore_type },
                Restore {
                    restore_type: restore_type_2,
                },
            ) => compare_options(restore_type, restore_type_2),
            (
                ApplyStatus {
                    status_id,
                    debuff,
                    damage_type,
                    is_permanent,
                },
                ApplyStatus {
                    status_id: status_id_2,
                    debuff: debuff_2,
                    damage_type: damage_type_2,
                    is_permanent: is_permanent_2,
                },
            ) => {
                compare_options(status_id, status_id_2)
                    && compare_options(debuff, debuff_2)
                    && compare_options(damage_type, damage_type_2)
                    && compare_options(is_permanent, is_permanent_2)
            }
            _ => self == skill_effect_type,
        }
    }
}

// impl From<&SkillEffectType> for Option<StatSkillEffectType> {
//     fn from(value: &SkillEffectType) -> Self {
//         match value {
//             SkillEffectType::WeaponEffect { .. } => Some(StatSkillEffectType::WeaponEffect),
//             SkillEffectType::FlatDamage { .. } => Some(StatSkillEffectType::FlatDamage {}),
//             SkillEffectType::ApplyStatus { status_id, .. } => {
//                 Some(StatSkillEffectType::ApplyStatus {
//                     status_id: Some(status_id.clone()),
//                     debuff:
//                 })
//             }
//             SkillEffectType::RefreshStatus { .. } => Some(StatSkillEffectType::RefreshStatus),
//             SkillEffectType::Restore { restore_type, .. } => Some(StatSkillEffectType::Restore {
//                 restore_type: Some(*restore_type),
//             }),
//             SkillEffectType::Resurrect => Some(StatSkillEffectType::Resurrect),
//             SkillEffectType::Kill => Some(StatSkillEffectType::Kill),
//             SkillEffectType::RefreshCooldown { .. } => Some(StatSkillEffectType::RefreshCooldown),
//         }
//     }
// }

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LuckyRollType {
    Damage {
        #[serde(default)]
        damage_type: Option<DamageType>,
    },
    Block,
    Evade(Option<DamageType>),
    CritChance,
    SuccessChance {
        #[serde(default)]
        effect_type: Option<StatSkillEffectType>,
    },
    // Restore,
    // StatusDuration,
    // StatusValue,
}

impl Matchable for LuckyRollType {
    fn is_match(&self, lucky_roll_type: &LuckyRollType) -> bool {
        if self == lucky_roll_type {
            return true;
        }

        use LuckyRollType::*;
        match (self, lucky_roll_type) {
            (
                Damage { damage_type },
                Damage {
                    damage_type: damage_type_2,
                },
            ) => compare_options(damage_type, damage_type_2),
            (
                SuccessChance { effect_type },
                SuccessChance {
                    effect_type: effect_type_2,
                },
            ) => compare_options(effect_type, effect_type_2),
            _ => false,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StatConverterSpecs {
    pub source: StatConverterSource,
    pub stat: Box<StatType>,

    #[serde(default)]
    pub is_extra: bool,
    #[serde(flatten)]
    pub skill_filter: StatSkillFilter,
    #[serde(default)]
    pub uncapped: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum StatConverterSource {
    CritDamage,
    Damage {
        #[serde(default)]
        damage_type: Option<DamageType>,
        #[serde(default)]
        min_max: Option<MinMax>,
    },
    StatusDuration {
        #[serde(flatten)]
        status_filter: StatStatusFilter,
        #[serde(default)]
        min_max: Option<MinMax>,
    },
    // DamageOverTime {
    //     #[serde(default)]
    //     damage_type: Option<DamageType>,
    //     #[serde(default)]
    //     min_max: Option<MinMax>,
    // },
    // ThreatLevel,
    MaxLife,
    MaxMana,
    ManaRegen,
    LifeRegen,
    Block(SkillType),
    Evade(Option<DamageType>),
    Armor {
        #[serde(default)]
        damage_type: Option<DamageType>,
    },
}
#[derive(
    Serialize, Deserialize, Default, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord,
)]
pub enum StatusOnHitValueType {
    #[default]
    Power,
    Chance,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct StatEffect {
    pub stat: StatType,
    pub modifier: Modifier,
    pub value: f64,

    #[serde(default, skip_serializing_if = "is_false")]
    pub bypass_ignore: bool,
}
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct EffectsMap(pub FxHashMap<(StatType, Modifier, bool), f64>);

impl From<&EffectsMap> for Vec<StatEffect> {
    fn from(val: &EffectsMap) -> Self {
        val.iter().collect()
    }
}
impl From<EffectsMap> for Vec<StatEffect> {
    fn from(val: EffectsMap) -> Self {
        val.into_iter().collect()
    }
}

impl From<Vec<StatEffect>> for EffectsMap {
    fn from(value: Vec<StatEffect>) -> Self {
        value
            .into_iter()
            .fold(EffectsMap::default(), |mut effects_map, stat_effect| {
                effects_map.add_effect(stat_effect);
                effects_map
            })
    }
}

impl From<Vec<&StatEffect>> for EffectsMap {
    fn from(value: Vec<&StatEffect>) -> Self {
        value
            .iter()
            .fold(EffectsMap::default(), |mut effects_map, stat_effect| {
                effects_map.add_effect((*stat_effect).clone());
                effects_map
            })
    }
}

impl IntoIterator for EffectsMap {
    type Item = StatEffect;
    type IntoIter = std::iter::Map<
        hash_map::IntoIter<(StatType, Modifier, bool), f64>,
        fn(((StatType, Modifier, bool), f64)) -> StatEffect,
    >;

    fn into_iter(self) -> Self::IntoIter {
        self.0
            .into_iter()
            .map(|((stat, modifier, bypass_ignore), value)| StatEffect {
                stat,
                modifier,
                value,
                bypass_ignore,
            })
    }
}

impl EffectsMap {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn add_effect(&mut self, stat_effect: StatEffect) {
        let StatEffect {
            stat,
            modifier,
            value,
            bypass_ignore,
        } = stat_effect;

        self.0
            .entry((stat, modifier, bypass_ignore))
            .and_modify(|entry| match modifier {
                Modifier::More => {
                    if *entry == 0.0 {
                        *entry = value;
                        return;
                    }

                    let sign = if *entry < 0.0 { -1.0 } else { 1.0 };

                    let factor = compute_more_factor(sign * value);
                    *entry = sign
                        * compute_more_factor(entry.abs() + factor + entry.abs() * factor * 0.01);
                }
                _ => *entry += value,
            })
            .or_insert(value);
    }

    pub fn combine_all(maps: impl Iterator<Item = EffectsMap>) -> Self {
        maps.flat_map(|m| m.0.into_iter()).fold(
            EffectsMap::default(),
            |mut result, ((stat, modifier, bypass_ignore), value)| {
                result.add_effect(StatEffect {
                    stat,
                    modifier,
                    value,
                    bypass_ignore,
                });
                result
            },
        )
    }

    pub fn iter(&self) -> impl Iterator<Item = StatEffect> + Clone {
        self.0
            .iter()
            .map(|((stat, modifier, bypass_ignore), value)| StatEffect {
                stat: stat.clone(),
                modifier: *modifier,
                value: *value,
                bypass_ignore: *bypass_ignore,
            })
    }

    // pub fn into_iter(self) -> impl IntoIterator<Item = StatEffect> + Clone {
    //     self.0
    //         .into_iter()
    //         .map(|((stat, modifier, bypass_ignore), value)| StatEffect {
    //             stat: stat.clone(),
    //             modifier,
    //             value,
    //             bypass_ignore,
    //         })
    // }
}

pub trait Matchable {
    fn is_match(&self, other: &Self) -> bool;
}

impl<T: Matchable> Matchable for &T {
    fn is_match(&self, other: &Self) -> bool {
        (*self).is_match(*other)
    }
}

impl Matchable for bool {
    fn is_match(&self, other: &Self) -> bool {
        *self == *other
    }
}

impl Matchable for String {
    fn is_match(&self, other: &Self) -> bool {
        *self == *other
    }
}

impl Matchable for StatusId {
    fn is_match(&self, other: &Self) -> bool {
        self == other
    }
}

pub fn compare_options<T: Matchable>(first: &Option<T>, second: &Option<T>) -> bool {
    match (first, second) {
        (None, _) | (_, None) => true,
        (Some(a), Some(b)) => a.is_match(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_damage_type_filters_distinguish_wildcard_from_non_damaging() {
        let filters = [
            r#"{"damage_type":null}"#,
            r#"{"damage_type":"Any"}"#,
            r#"{"damage_type":"Physical"}"#,
            r#"{"damage_type":"Fire"}"#,
            r#"{"damage_type":"None"}"#,
        ]
        .map(|json| serde_json::from_str::<StatStatusFilter>(json).unwrap());
        let expected = [
            [true, true, true, true, true],
            [true, true, true, true, false],
            [true, true, true, false, false],
            [true, true, false, true, false],
            [true, false, false, false, true],
        ];
        let actual_damage_types = [Some(DamageType::Physical), Some(DamageType::Fire), None];
        let status_id = "status".into();

        assert_eq!(
            serde_json::from_str::<StatStatusFilter>("{}").unwrap(),
            filters[0]
        );
        for (index, filter) in filters.iter().enumerate() {
            assert_eq!(
                filters.each_ref().map(|other| filter.is_match(other)),
                expected[index]
            );
            assert_eq!(
                actual_damage_types
                    .map(|kind| filter.is_match_with_status(&status_id, kind, true, false)),
                [expected[index][2], expected[index][3], expected[index][4]],
            );
        }
    }

    #[test]
    fn test_more_multipliers() {
        let stats_effects: Vec<_> = [
            StatEffect {
                stat: StatType::GoldFind,
                modifier: Modifier::More,
                value: 170.0,
                bypass_ignore: false,
            },
            StatEffect {
                stat: StatType::GoldFind,
                modifier: Modifier::More,
                value: 180.0,
                bypass_ignore: false,
            },
        ]
        .into();
        let effects_map: EffectsMap = stats_effects.into();
        assert_eq!(
            effects_map
                .0
                .get(&(StatType::GoldFind, Modifier::More, false))
                .copied()
                .map(f64::round),
            Some(((1.0f64 * (1.0 + 1.7) * (1.0 + 1.8) - 1.0) * 100.0).round())
        );
    }
}
