use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::time::Duration;

use shared::data::{
    area::AreaLevel,
    character::{CharacterAttrs, CharacterStatic},
    character_status::StatusId,
    conditional_modifier::Condition,
    game_stats::GameStats,
    grind::GrindRewards,
    item::{ItemSlot, ItemSpecs},
    loot::QueuedLoot,
    passive::{PassiveNodeId, PassivesTreeState},
    player::{PlayerInventory, PlayerResources},
    realms::RealmId,
    skill::{BaseSkillSpecs, RestoreModifier, RestoreType, SkillRange, SkillShape, SkillType},
    skill_mastery::PlayerSkillMasteries,
    stat_effect::{
        DamageStatType, DamageType, MinMax, StatConverterSource, StatEffect, StatSkillFilter,
        StatSkillRepeat, StatStatusFilter, StatusDamageType, StatusOnHitValueType,
    },
    trigger::TriggerEffectModifierSource,
    values::{MovementCooldown, NonNegative},
};

use crate::game::systems::player_controller::PlayerController;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OldSavedGameData {
    pub realm_id: RealmId,
    pub area_id: String,
    pub map_item: Option<ItemSpecs>,
    pub area_level: AreaLevel,
    pub max_area_level_ever: AreaLevel,
    pub max_power_shard_level_ever: AreaLevel,
    pub passives_tree_id: String,
    pub passives_tree_state: PassivesTreeState,
    pub player_resources: PlayerResources,
    pub player_base_specs: OldPlayerBaseSpecs,
    pub player_inventory: PlayerInventory,
    pub player_controller: PlayerController,
    pub queued_loot: Vec<QueuedLoot>,
    pub game_stats: GameStats,
    pub last_incense_drop: AreaLevel,
    pub auto_progress: bool,
    pub max_area_level: AreaLevel,
    pub player_stamina: Duration,

    pub end_grind: bool,
    pub grind_rewards: Option<GrindRewards>,
    pub quest_completed: bool,
    pub demonic_incense: u16,
    pub incense_lit: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum OldStatSkillEffectType {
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

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum OldStatType {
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
        effect_type: Option<OldStatSkillEffectType>,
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
        roll_type: OldLuckyRollType,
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
        stat: Box<OldStatType>,
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
        #[serde(default)]
        conditions: Vec<Condition>,
    },
    StatConditionalModifier {
        stat: Box<OldStatType>,
        conditions: Vec<Condition>,
        #[serde(default)]
        conditions_duration: u32,
    },
    StatConverter(OldStatConverterSpecs),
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
        stat: Box<OldStatType>,
        source: TriggerEffectModifierSource,
        #[serde(flatten)]
        skill_filter: StatSkillFilter,
    },
    GoldFind,
    PowerLevel,
    Description2(String),
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum OldLuckyRollType {
    Damage {
        #[serde(default)]
        damage_type: Option<DamageType>,
    },
    Block,
    Evade(Option<DamageType>),
    CritChance,
    SuccessChance {
        #[serde(default)]
        effect_type: Option<OldStatSkillEffectType>,
    },
    // Restore,
    // StatusDuration,
    // StatusValue,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OldStatConverterSpecs {
    pub source: StatConverterSource,
    pub stat: Box<OldStatType>,

    #[serde(default)]
    pub is_extra: bool,
    #[serde(flatten)]
    pub skill_filter: StatSkillFilter,
    #[serde(default)]
    pub uncapped: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct OldPlayerBaseSpecs {
    pub character_static: CharacterStatic,
    pub character_attrs: CharacterAttrs,
    pub effects: Vec<StatEffect>,

    pub max_skills: u8,
    pub skills: IndexMap<String, OldPlayerBaseSkill>,
    pub skill_masteries: PlayerSkillMasteries,

    pub level: u8,
    pub experience_needed: NonNegative,
    pub max_level: u8,

    pub movement_cooldown: MovementCooldown,
    pub gold_find: NonNegative,
    pub threat_gain: NonNegative,

    pub power_level: AreaLevel,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct OldPlayerBaseSkill {
    pub base_skill_specs: BaseSkillSpecs,

    pub upgrade_level: u16,
    pub next_upgrade_cost: NonNegative,
}
