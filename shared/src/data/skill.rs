use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use strum_macros::EnumIter;

use crate::{
    data::{
        chance::{Chance, ChanceRange},
        character::CharacterId,
        character_status::StatusId,
        conditional_modifier::{Condition, ConditionalModifier},
        indexed_key::IndexedKey,
        item::{ItemCategory, ItemSlot, ItemSpecs},
        item_affix::AffixEffectScope,
        modifier::ModifiableValue,
        stat_effect::{
            DamageMap, DamageType, DamageTypeMap, Matchable, MinMax, StatConverterSource,
            StatEffect, StatSkillFilter, StatStatusFilter, StatType,
        },
        trigger::{TriggerEffect, TriggerSpecs},
        values::{Cooldown, Damage, Finite, NonNegative, Percent},
    },
    serde_utils::{default_1f64, default_modifiable_one},
};

pub type SkillId = IndexedKey<String>;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct BaseSkillSpecs {
    pub name: String,
    pub icon: String,

    #[serde(default)]
    pub description: String,

    pub skill_type: SkillType,

    pub cooldown: NonNegative,
    #[serde(default)]
    pub mana_cost: NonNegative,
    #[serde(default)]
    pub required_item: Option<SkillRequiredItem>,

    #[serde(default)]
    pub upgrade_cost: NonNegative,
    #[serde(default)]
    pub upgrade_effects: Vec<SkillUpgradeEffect>,

    #[serde(default)]
    pub modifier_effects: Vec<ModifierEffect>,

    #[serde(default)]
    pub targets: Vec<SkillTargetsGroup>,
    #[serde(default)]
    pub triggers: Vec<TriggerSpecs>,

    #[serde(default)]
    pub auto_use_conditions: Vec<Condition>,

    #[serde(default)]
    pub ignore_stat_effects: HashSet<StatType>,

    #[serde(default)]
    pub hidden: bool,

    #[serde(default)]
    pub required_weapon: Option<ItemSlot>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct SkillUpgradeEffect {
    #[serde(flatten)]
    pub stat_effect: StatEffect,
    #[serde(default)]
    pub scope: AffixEffectScope,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct SkillSpecs {
    pub skill_id: SkillId,

    pub name: String,
    pub icon: String,
    pub description: String,
    pub skill_type: SkillType,

    // Should we split in two here?
    pub usable: bool,
    pub cooldown: ModifiableValue<NonNegative>,
    pub mana_cost: ModifiableValue<NonNegative>,

    pub targets: Vec<SkillTargetsGroup>,
    pub triggers: Vec<TriggerSpecs>,

    pub level_modifier: u16,

    pub ignore_stat_effects: HashSet<StatType>,
    pub extra_modifier_effects: Vec<ModifierEffect>,
    pub auto_use_conditions: Vec<Condition>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SkillState {
    pub elapsed_cooldown: Cooldown,

    pub is_ready: bool,
    pub just_triggered: bool,
}

#[derive(
    Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, EnumIter,
)]
pub enum SkillType {
    Attack,
    Spell,
    Curse,
    Blessing,
    Other,
}

impl Matchable for SkillType {
    fn is_match(&self, other: &Self) -> bool {
        *self == *other
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Default)]
pub struct SkillRequiredItem {
    #[serde(default)]
    pub slot: Option<ItemSlot>,
    #[serde(default)]
    pub category: Option<ItemCategory>,
}

impl SkillRequiredItem {
    pub fn is_match(&self, item_slot: ItemSlot, item_specs: &ItemSpecs) -> bool {
        self.slot
            .map(|slot| slot == item_slot || item_specs.extra_slots.contains(slot))
            .unwrap_or(true)
            && self
                .category
                .map(|category| item_specs.categories.contains(category))
                .unwrap_or(true)
    }
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ModifierEffect {
    pub effects: Vec<StatEffect>,
    pub source: ModifierEffectSource,
    pub factor: Finite,
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum ModifierEffectSource {
    ItemStats {
        item_stats: ItemStatsSource,
        #[serde(flatten)]
        required_item: SkillRequiredItem,
    },
    CharacterStats(StatConverterSource),
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
pub enum ItemStatsSource {
    Armor,
    Block,
    Cooldown,
    CritChance,
    CritDamage,
    Damage {
        #[serde(default)]
        damage_type: Option<DamageType>,
        #[serde(default)]
        min_max: Option<MinMax>,
    },
    Target,
    Equipped,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct SkillTargetsGroup {
    #[serde(default)]
    pub range: SkillRange,
    #[serde(default)]
    pub target_type: TargetType,
    #[serde(default)]
    pub shape: SkillShape,
    #[serde(default)]
    pub target_dead: bool,
    #[serde(default)]
    pub repeat: SkillRepeat,

    pub effects: Vec<SkillEffect>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct SkillRepeat {
    pub value: ChanceRange<u8>,
    pub target: SkillRepeatTarget,
    #[serde(default)]
    pub repeat_cooldown: NonNegative,
}

impl Default for SkillRepeat {
    fn default() -> Self {
        Self {
            value: ChanceRange {
                min: 1,
                max: 1,
                lucky_chance: Default::default(),
            },
            target: SkillRepeatTarget::Same,
            repeat_cooldown: NonNegative(0.3),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SkillRepeatTarget {
    Any,
    Same,
    Different,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct SkillEffect {
    #[serde(default = "Chance::new_sure")]
    pub success_chance: Chance,

    #[serde(flatten)]
    pub effect_type: SkillEffectType,

    #[serde(default)]
    pub ignore_stat_effects: HashSet<StatType>,

    #[serde(default)]
    pub conditional_modifiers: Vec<ConditionalModifier>,

    #[serde(default)]
    pub independent_application: bool,
    #[serde(default)]
    pub optional_application: bool,

    #[serde(default)]
    pub description: Option<String>,
    // #[serde(default)]
    // pub as_skill_type: Option<SkillType>,
}

#[allow(clippy::large_enum_variant)]
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum SkillEffectType {
    WeaponEffect {
        item_slot: ItemSlot,
        #[serde(default)]
        factor: ModifiableValue<NonNegative>,
        #[serde(default)]
        damage_type: Option<DamageType>,
    },
    FlatDamage {
        damage: DamageMap,
        #[serde(default)]
        damage_factors: DamageTypeMap<f64>, // For tooltip purposes
        #[serde(default)]
        crit_chance: Chance,
        #[serde(default)]
        crit_damage: ModifiableValue<Damage>,
        #[serde(default)]
        unblockable: bool, // TODO: Deprecate
        #[serde(default)]
        armor_penetration: Percent,
        #[serde(default)]
        // #[serde(default, skip_serializing_if = "Option::is_none")]
        item_slot: Option<ItemSlot>,
        #[serde(default)]
        block_bypass: ModifiableValue<Percent>,
    },
    ApplyStatus {
        status_id: StatusId,

        value: ChanceRange<ModifiableValue<Damage>>,
        #[serde(default = "default_1f64")]
        value_factor: f64, // For tooltip purposes

        #[serde(default = "default_modifiable_one")]
        stacks: ModifiableValue<u8>,

        // On skill definition, overwrite default status value when some
        // On skill computed specs, get derived values
        #[serde(default)]
        duration: Option<ChanceRange<ModifiableValue<NonNegative>>>,
        #[serde(default)]
        escalation: Option<ModifiableValue<NonNegative>>,
        #[serde(default)]
        max_stacks: Option<ModifiableValue<u8>>,
        // #[serde(default)]
        // damage_type: Option<DamageType>,
        #[serde(default)]
        avoidable: Option<bool>,
        // #[serde(default)]
        // armor_penetration: Option<Percent>,
        #[serde(default)]
        replace_on_value_only: bool,

        #[serde(default)]
        evade_bypass: ModifiableValue<Percent>,

        #[serde(default, skip_serializing_if = "Option::is_none")]
        computed_status_triggers: Option<HashMap<SkillId, TriggerEffect>>,
    },
    RefreshStatus {
        #[serde(flatten)]
        status_filter: StatStatusFilter,
        value: ChanceRange<ModifiableValue<Finite>>,
        modifier: RestoreModifier,
    },
    Restore {
        restore_type: RestoreType,
        value: ChanceRange<ModifiableValue<NonNegative>>,
        modifier: RestoreModifier,
    },
    Resurrect,
    Kill,
    RefreshCooldown {
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
        value: ChanceRange<ModifiableValue<Finite>>,
        modifier: RestoreModifier,
    },
}

#[derive(
    Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PartialOrd, Ord,
)]
pub enum RestoreModifier {
    #[default]
    Flat,
    Percent,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum TargetType {
    #[default]
    Enemy,
    Friend,
    Me,
}

#[derive(
    Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Default, Eq, Hash, PartialOrd, Ord,
)]
pub enum SkillRange {
    #[default]
    Melee,
    Distance,
    Any,
}

impl Matchable for SkillRange {
    fn is_match(&self, other: &Self) -> bool {
        *self == *other
    }
}

#[derive(
    Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Default, Eq, Hash, PartialOrd, Ord,
)]
pub enum SkillShape {
    #[default]
    Single,
    Vertical2,
    Horizontal2,
    Horizontal3,
    Square4,
    All,
    Contact,
    Cross,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RestoreType {
    Life,
    Mana,
}

impl Matchable for RestoreType {
    fn is_match(&self, other: &Self) -> bool {
        *self == *other
    }
}

#[derive(Debug, Clone)]
pub struct RepeatedSkillEffect {
    // Could we avoid to clone each time?
    pub skill_id: SkillId,
    pub skill_type: SkillType,
    pub targets_group: SkillTargetsGroup,

    pub max_repeat: u8,
    pub amount_repeat: u8,
    pub elapsed_cooldown: Cooldown,

    pub already_hit: HashSet<CharacterId>, // TODO: Add wave?
}
