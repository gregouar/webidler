// use anyhow::{Context, ensure};
// use indexmap::IndexMap;
// use serde::{Deserialize, de::IgnoredAny};
// use std::{
//     collections::{BTreeSet, HashMap},
//     time::Duration,
// };

// use shared::data::{
//     area::AreaLevel,
//     character::{CharacterAttrs, CharacterStatic},
//     character_status::{StatusId, StatusTag},
//     conditional_modifier::Condition,
//     game_stats::GameStats,
//     grind::GrindRewards,
//     item::{
//         ArmorSpecs, BaseItemId, ItemCategory, ItemModifiers, ItemSlot, ItemSpecs, MapSpecs,
//         RuneSpecs, WeaponSpecs,
//     },
//     item_affix::{AffixEffect, AffixEffectScope, AffixType, ItemAffix},
//     loot::{LootState, QueuedLoot},
//     modifier::Modifier,
//     passive::{PassiveNodeId, PassivesTreeAscension, PassivesTreeState, PurchasedNodes},
//     player::{EquippedSlot, PlayerBaseSpecs, PlayerInventory, PlayerResources, PlayerSkillUpgrade},
//     realms::RealmId,
//     skill::{RestoreModifier, RestoreType, SkillRange, SkillShape, SkillType},
//     skill_mastery::PlayerSkillMasteries,
//     stat_effect::{
//         DamageStatType, DamageType, LuckyRollType, MinMax, StatConverterSource, StatConverterSpecs,
//         StatEffect, StatSkillEffectType, StatSkillFilter, StatSkillRepeat, StatStatusFilter,
//         StatType, StatusDamageType, StatusOnHitValueType,
//     },
//     trigger::TriggerEffectModifierSource,
//     user::UserCharacterId,
//     values::{MovementCooldown, NonNegative},
// };

// use crate::{
//     db::pool::DbPool,
//     game::{game_data::SavedGameData, systems::player_controller::PlayerController},
// };

// const SOURCE_DATA_VERSION: &str = "0.4.03";
// const TARGET_DATA_VERSION: &str = "0.4.04";

// pub async fn migrate(db_pool: &DbPool) -> anyhow::Result<()> {
//     let mut tx = db_pool.begin().await?;
//     let instances = sqlx::query_as::<_, (UserCharacterId, Vec<u8>)>(
//         "SELECT character_id, game_data FROM saved_game_instances WHERE data_version = $1",
//     )
//     .bind(SOURCE_DATA_VERSION)
//     .fetch_all(&mut *tx)
//     .await?;

//     for (character_id, old_game_data) in instances {
//         let game: SavedGameData = rmp_serde::from_slice::<OldSavedGameData>(&old_game_data)
//             .map(Into::into)
//             .with_context(|| format!("decode saved game for character '{character_id}'"))?;
//         let game_data = rmp_serde::to_vec(&game)
//             .with_context(|| format!("encode saved game for character '{character_id}'"))?;

//         let result = sqlx::query(
//             "UPDATE saved_game_instances
//              SET game_data = $2, data_version = $3
//              WHERE character_id = $1 AND data_version = $4 AND game_data = $5",
//         )
//         .bind(character_id)
//         .bind(game_data)
//         .bind(TARGET_DATA_VERSION)
//         .bind(SOURCE_DATA_VERSION)
//         .bind(old_game_data)
//         .execute(&mut *tx)
//         .await
//         .with_context(|| format!("update saved game for character '{character_id}'"))?;

//         ensure!(
//             result.rows_affected() == 1,
//             "saved game for character '{character_id}' changed during migration"
//         );
//     }

//     tx.commit().await?;
//     Ok(())
// }

// #[derive(Deserialize)]
// struct OldSavedGameData {
//     realm_id: RealmId,
//     area_id: String,
//     map_item: Option<OldItemSpecs>,
//     area_level: AreaLevel,
//     max_area_level_ever: AreaLevel,
//     max_power_shard_level_ever: AreaLevel,
//     passives_tree_id: String,
//     passives_tree_state: OldPassivesTreeState,
//     player_resources: PlayerResources,
//     player_base_specs: OldPlayerBaseSpecs,
//     player_inventory: OldPlayerInventory,
//     player_controller: PlayerController,
//     queued_loot: Vec<OldQueuedLoot>,
//     game_stats: GameStats,
//     last_incense_drop: AreaLevel,
//     auto_progress: bool,
//     max_area_level: AreaLevel,
//     player_stamina: Duration,

//     end_grind: bool,
//     grind_rewards: Option<OldGrindRewards>,
//     quest_completed: bool,
//     demonic_incense: u16,
//     incense_lit: bool,
// }

// impl From<OldSavedGameData> for SavedGameData {
//     fn from(value: OldSavedGameData) -> Self {
//         let OldSavedGameData {
//             realm_id,
//             area_id,
//             map_item,
//             area_level,
//             max_area_level_ever,
//             max_power_shard_level_ever,
//             passives_tree_id,
//             passives_tree_state,
//             player_resources,
//             player_base_specs,
//             player_inventory,
//             player_controller,
//             queued_loot,
//             game_stats,
//             last_incense_drop,
//             auto_progress,
//             max_area_level,
//             player_stamina,
//             end_grind,
//             grind_rewards,
//             quest_completed,
//             demonic_incense,
//             incense_lit,
//         } = value;
//         Self {
//             realm_id,
//             area_id,
//             map_item: map_item.map(Into::into),
//             area_level,
//             max_area_level_ever,
//             max_power_shard_level_ever,
//             passives_tree_id,
//             passives_tree_state: passives_tree_state.into(),
//             player_resources,
//             player_base_specs: player_base_specs.into(),
//             player_inventory: player_inventory.into(),
//             player_controller,
//             queued_loot: queued_loot.into_iter().map(Into::into).collect(),
//             game_stats,
//             last_incense_drop,
//             auto_progress,
//             max_area_level,
//             player_stamina,
//             end_grind,
//             grind_rewards: grind_rewards.map(Into::into),
//             quest_completed,
//             demonic_incense,
//             incense_lit,
//         }
//     }
// }

// #[derive(Deserialize)]
// struct OldPlayerBaseSpecs {
//     character_static: CharacterStatic,
//     character_attrs: CharacterAttrs,
//     effects: Vec<OldStatEffect>,

//     max_skills: u8,
//     skills: IndexMap<String, OldPlayerBaseSkill>,
//     skill_masteries: PlayerSkillMasteries,

//     level: u8,
//     experience_needed: NonNegative,
//     max_level: u8,

//     movement_cooldown: MovementCooldown,
//     gold_find: NonNegative,
//     threat_gain: NonNegative,

//     power_level: AreaLevel,
// }

// #[derive(Deserialize)]
// struct OldPlayerBaseSkill {
//     // The current runtime resolves the base definition by skill ID.
//     #[serde(rename = "base_skill_specs")]
//     _base_skill_specs: IgnoredAny,

//     upgrade_level: u16,
//     next_upgrade_cost: NonNegative,
// }

// impl From<OldPlayerBaseSpecs> for PlayerBaseSpecs {
//     fn from(value: OldPlayerBaseSpecs) -> Self {
//         let OldPlayerBaseSpecs {
//             character_static,
//             character_attrs,
//             effects,
//             max_skills,
//             skills,
//             skill_masteries,
//             level,
//             experience_needed,
//             max_level,
//             movement_cooldown,
//             gold_find,
//             threat_gain,
//             power_level,
//         } = value;
//         Self {
//             character_static,
//             character_attrs,
//             effects: effects.into_iter().map(Into::into).collect(),
//             max_skills,
//             skills: skills
//                 .into_iter()
//                 .map(|(id, skill)| {
//                     (
//                         id.into(),
//                         PlayerSkillUpgrade {
//                             upgrade_level: skill.upgrade_level,
//                             next_upgrade_cost: skill.next_upgrade_cost,
//                         },
//                     )
//                 })
//                 .collect(),
//             skill_masteries,
//             level,
//             experience_needed,
//             max_level,
//             movement_cooldown,
//             gold_find,
//             threat_gain,
//             power_level,
//         }
//     }
// }

// #[derive(Deserialize)]
// struct OldPassivesTreeState {
//     purchased_nodes: PurchasedNodes,
//     ascension: OldPassivesTreeAscension,
// }

// impl From<OldPassivesTreeState> for PassivesTreeState {
//     fn from(value: OldPassivesTreeState) -> Self {
//         Self {
//             purchased_nodes: value.purchased_nodes,
//             ascension: value.ascension.into(),
//         }
//     }
// }

// #[derive(Deserialize)]
// struct OldPassivesTreeAscension {
//     ascended_nodes: HashMap<PassiveNodeId, u8>,
//     #[serde(default)]
//     socketed_nodes: HashMap<PassiveNodeId, OldItemSpecs>,
// }

// impl From<OldPassivesTreeAscension> for PassivesTreeAscension {
//     fn from(value: OldPassivesTreeAscension) -> Self {
//         Self {
//             ascended_nodes: value.ascended_nodes,
//             socketed_nodes: value
//                 .socketed_nodes
//                 .into_iter()
//                 .map(|(node_id, item)| (node_id, item.into()))
//                 .collect(),
//         }
//     }
// }

// #[derive(Deserialize)]
// struct OldPlayerInventory {
//     equipped: HashMap<ItemSlot, OldEquippedSlot>,
//     bag: Vec<OldItemSpecs>,
//     max_bag_size: u8,
// }

// impl From<OldPlayerInventory> for PlayerInventory {
//     fn from(value: OldPlayerInventory) -> Self {
//         Self {
//             equipped: value
//                 .equipped
//                 .into_iter()
//                 .map(|(slot, item)| (slot, item.into()))
//                 .collect(),
//             bag: value.bag.into_iter().map(Into::into).collect(),
//             max_bag_size: value.max_bag_size,
//         }
//     }
// }

// #[derive(Deserialize)]
// struct OldItemSpecs {
//     slot: Option<ItemSlot>,
//     extra_slots: BTreeSet<ItemSlot>,
//     categories: BTreeSet<ItemCategory>,
//     modifiers: ItemModifiers,
//     affixes: Vec<OldItemAffix>,
//     weapon_specs: Option<WeaponSpecs>,
//     armor_specs: Option<ArmorSpecs>,
//     map_specs: Option<MapSpecs>,
//     rune_specs: Option<RuneSpecs>,
//     required_level: AreaLevel,
//     gold_price: NonNegative,
// }

// impl From<OldItemSpecs> for ItemSpecs {
//     fn from(value: OldItemSpecs) -> Self {
//         Self {
//             slot: value.slot,
//             extra_slots: value.extra_slots.into_iter().collect(),
//             categories: value.categories.into_iter().collect(),
//             modifiers: value.modifiers,
//             affixes: value.affixes.into_iter().map(Into::into).collect(),
//             weapon_specs: value.weapon_specs,
//             armor_specs: value.armor_specs,
//             map_specs: value.map_specs,
//             rune_specs: value.rune_specs,
//             required_level: value.required_level,
//             gold_price: value.gold_price,
//         }
//     }
// }

// #[derive(Deserialize)]
// struct OldItemAffix {
//     base_item_id: Option<BaseItemId>,
//     affix_id: String,
//     item_level: AreaLevel,
//     affix_type: AffixType,
//     effects: Vec<OldAffixEffect>,
// }

// impl From<OldItemAffix> for ItemAffix {
//     fn from(value: OldItemAffix) -> Self {
//         Self {
//             base_item_id: value.base_item_id,
//             affix_id: value.affix_id,
//             item_level: value.item_level,
//             affix_type: value.affix_type,
//             effects: value.effects.into_iter().map(Into::into).collect(),
//         }
//     }
// }

// #[derive(Deserialize)]
// struct OldAffixEffect {
//     scope: AffixEffectScope,
//     stat_effect: OldStatEffect,
// }

// impl From<OldAffixEffect> for AffixEffect {
//     fn from(value: OldAffixEffect) -> Self {
//         Self {
//             scope: value.scope,
//             stat_effect: value.stat_effect.into(),
//         }
//     }
// }

// #[derive(Deserialize)]
// struct OldQueuedLoot {
//     identifier: u32,
//     item_specs: OldItemSpecs,
//     state: LootState,
// }

// impl From<OldQueuedLoot> for QueuedLoot {
//     fn from(value: OldQueuedLoot) -> Self {
//         Self {
//             identifier: value.identifier,
//             item_specs: value.item_specs.into(),
//             state: value.state,
//         }
//     }
// }

// #[derive(Deserialize)]
// struct OldGrindRewards {
//     item_rewards: Vec<OldItemSpecs>,
//     #[serde(default)]
//     quest_reward: Option<OldItemSpecs>,
// }

// impl From<OldGrindRewards> for GrindRewards {
//     fn from(value: OldGrindRewards) -> Self {
//         Self {
//             item_rewards: value.item_rewards.into_iter().map(Into::into).collect(),
//             quest_reward: value.quest_reward.map(Into::into),
//         }
//     }
// }

// #[derive(Deserialize)]
// enum OldEquippedSlot {
//     MainSlot(Box<OldItemSpecs>),
//     ExtraSlot(ItemSlot),
// }

// impl From<OldEquippedSlot> for EquippedSlot {
//     fn from(value: OldEquippedSlot) -> Self {
//         match value {
//             OldEquippedSlot::MainSlot(item) => Self::MainSlot(Box::new((*item).into())),
//             OldEquippedSlot::ExtraSlot(slot) => Self::ExtraSlot(slot),
//         }
//     }
// }

// #[derive(Deserialize)]
// struct OldStatEffect {
//     stat: OldStatType,
//     modifier: Modifier,
//     value: f64,
//     #[serde(default)]
//     bypass_ignore: bool,
// }

// impl From<OldStatEffect> for StatEffect {
//     fn from(value: OldStatEffect) -> Self {
//         Self {
//             stat: value.stat.into(),
//             modifier: value.modifier,
//             value: value.value,
//             bypass_ignore: value.bypass_ignore,
//         }
//     }
// }

// #[derive(Deserialize)]
// enum OldStatSkillEffectType {
//     WeaponEffect,
//     FlatDamage {},
//     ApplyStatus {
//         #[serde(default)]
//         status_id: Option<StatusId>,
//         #[serde(default)]
//         debuff: Option<bool>,
//         #[serde(default)]
//         damage_type: Option<StatusDamageType>,
//         #[serde(default)]
//         is_permanent: Option<bool>,
//     },
//     RefreshStatus,
//     Restore {
//         #[serde(default)]
//         restore_type: Option<RestoreType>,
//     },
//     Resurrect,
//     Kill,
//     RefreshCooldown,
// }

// #[derive(Deserialize)]
// enum OldStatType {
//     Description(String),
//     MaxPlayerLevel,
//     AllocatePassive(PassiveNodeId),
//     RemoveSlotUse(ItemSlot),
//     GemsFind,
//     ItemRarity,
//     ItemAreaChance,
//     ItemLevel,
//     SkillLevel(#[serde(default)] StatSkillFilter),
//     Armor(Option<DamageStatType>),
//     DamageTaken {
//         #[serde(default)]
//         skill_type: Option<SkillType>,
//         #[serde(default)]
//         damage_type: Option<DamageType>,
//     },
//     CritDamageTaken {
//         #[serde(default)]
//         skill_type: Option<SkillType>,
//     },
//     Block(#[serde(default)] Option<SkillType>),
//     BlockDamageTaken,
//     BlockBypass {
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//         #[serde(default)]
//         item_slot: Option<ItemSlot>,
//     },
//     Evade(#[serde(default)] Option<DamageType>),
//     EvadeDamageTaken,
//     EvadeBypass {
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//         #[serde(default)]
//         damage_type: Option<DamageType>,
//     },
//     StatusResistance {
//         #[serde(default)]
//         status_id: Option<StatusId>,
//         #[serde(default)]
//         skill_type: Option<SkillType>,
//     },
//     Damage {
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//         #[serde(default)]
//         damage_type: Option<DamageStatType>,
//         #[serde(default)]
//         min_max: Option<MinMax>,
//         #[serde(default)]
//         is_hit: Option<bool>,
//     },
//     CritChance(#[serde(default)] StatSkillFilter),
//     CritDamage(#[serde(default)] StatSkillFilter),
//     StatusPower {
//         #[serde(flatten)]
//         status_filter: StatStatusFilter,
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//         #[serde(default)]
//         min_max: Option<MinMax>,
//     },
//     StatusDuration {
//         #[serde(flatten)]
//         status_filter: StatStatusFilter,
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//     },
//     StatusStacks {
//         #[serde(flatten)]
//         status_filter: StatStatusFilter,
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//     },
//     StatusApplyStacks {
//         #[serde(flatten)]
//         status_filter: StatStatusFilter,
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//     },
//     StatusEscalation {
//         #[serde(flatten)]
//         status_filter: StatStatusFilter,
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//     },
//     StatusFaster {
//         #[serde(flatten)]
//         status_filter: StatStatusFilter,
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//     },
//     SuccessChance {
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//         #[serde(default)]
//         effect_type: Option<OldStatSkillEffectType>,
//     },
//     Speed(#[serde(default)] StatSkillFilter),
//     Restore {
//         #[serde(default)]
//         restore_type: Option<RestoreType>,
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//         #[serde(default)]
//         modifier_description: RestoreModifier,
//     },
//     Life,
//     LifeRegen,
//     Mana,
//     ManaRegen,
//     ManaCost {
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//     },
//     TakeFromManaBeforeLife,
//     TakeFromLifeBeforeMana,
//     MovementSpeed,
//     ThreatGain,
//     Lucky {
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//         roll_type: OldLuckyRollType,
//     },
//     RefreshedCooldown {
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//     },
//     RestoreOnHit {
//         restore_type: RestoreType,
//         #[serde(default)]
//         skill_type: Option<SkillType>,
//     },
//     StatusOnHit {
//         status_id: StatusId,
//         #[serde(default)]
//         value_type: StatusOnHitValueType,
//         #[serde(default)]
//         skill_type: Option<SkillType>,
//         #[serde(default)]
//         item_slot: Option<ItemSlot>,
//     },
//     KillOnHit {
//         #[serde(default)]
//         skill_type: Option<SkillType>,
//         #[serde(default)]
//         conditions: Vec<Condition>,
//     },
//     SkillConditionalModifier {
//         stat: Box<OldStatType>,
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//         #[serde(default)]
//         conditions: Vec<Condition>,
//     },
//     StatConditionalModifier {
//         stat: Box<OldStatType>,
//         conditions: Vec<Condition>,
//         #[serde(default)]
//         conditions_duration: u32,
//     },
//     StatConverter(OldStatConverterSpecs),
//     SkillTargetModifier {
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//         #[serde(default)]
//         item_slot: Option<ItemSlot>,
//         #[serde(default)]
//         range: Option<SkillRange>,
//         #[serde(default)]
//         shape: Option<SkillShape>,
//         #[serde(default)]
//         repeat: Option<StatSkillRepeat>,
//     },
//     SkillRepeat {
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//         #[serde(default)]
//         apply_triggers: bool,
//     },
//     SkillEffectModifier {
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//         #[serde(default)]
//         unblockable: Option<bool>,
//         #[serde(default)]
//         avoidable: Option<bool>,
//     },
//     TriggerEffectModifier {
//         stat: Box<OldStatType>,
//         source: TriggerEffectModifierSource,
//         #[serde(flatten)]
//         skill_filter: StatSkillFilter,
//     },
//     GoldFind,
//     PowerLevel,
//     Description2(String),
// }

// #[derive(Deserialize)]
// enum OldLuckyRollType {
//     Damage {
//         #[serde(default)]
//         damage_type: Option<DamageType>,
//     },
//     Block,
//     Evade(Option<DamageType>),
//     CritChance,
//     SuccessChance {
//         #[serde(default)]
//         effect_type: Option<OldStatSkillEffectType>,
//     },
// }

// #[derive(Deserialize)]
// struct OldStatConverterSpecs {
//     source: StatConverterSource,
//     stat: Box<OldStatType>,

//     #[serde(default)]
//     is_extra: bool,
//     #[serde(flatten)]
//     skill_filter: StatSkillFilter,
//     #[serde(default)]
//     uncapped: bool,
// }

// impl From<OldStatType> for StatType {
//     fn from(value: OldStatType) -> Self {
//         match value {
//             OldStatType::Description(value) => Self::Description(value),
//             OldStatType::MaxPlayerLevel => Self::MaxPlayerLevel,
//             OldStatType::AllocatePassive(value) => Self::AllocatePassive(value),
//             OldStatType::RemoveSlotUse(value) => Self::RemoveSlotUse(value),
//             OldStatType::GemsFind => Self::GemsFind,
//             OldStatType::ItemRarity => Self::ItemRarity,
//             OldStatType::ItemAreaChance => Self::ItemAreaChance,
//             OldStatType::ItemLevel => Self::ItemLevel,
//             OldStatType::SkillLevel(value) => Self::SkillLevel(value),
//             OldStatType::Armor(value) => Self::Armor(value),
//             OldStatType::DamageTaken {
//                 skill_type,
//                 damage_type,
//             } => Self::DamageTaken {
//                 skill_type,
//                 damage_type,
//             },
//             OldStatType::CritDamageTaken { skill_type } => Self::CritDamageTaken { skill_type },
//             OldStatType::Block(value) => Self::Block(value),
//             OldStatType::BlockDamageTaken => Self::BlockDamageTaken,
//             OldStatType::BlockBypass {
//                 skill_filter,
//                 item_slot,
//             } => Self::BlockBypass {
//                 skill_filter,
//                 item_slot,
//             },
//             OldStatType::Evade(value) => Self::Evade(value),
//             OldStatType::EvadeDamageTaken => Self::EvadeDamageTaken,
//             OldStatType::EvadeBypass {
//                 skill_filter,
//                 damage_type,
//             } => Self::EvadeBypass {
//                 skill_filter,
//                 damage_type,
//             },
//             OldStatType::StatusResistance {
//                 status_id,
//                 skill_type,
//             } => Self::StatusResistance {
//                 status_id,
//                 status_tag: match skill_type {
//                     Some(SkillType::Blessing) => Some(StatusTag::Blessing),
//                     Some(SkillType::Curse) => Some(StatusTag::Curse),
//                     _ => None,
//                 },
//             },
//             OldStatType::Damage {
//                 skill_filter,
//                 damage_type,
//                 min_max,
//                 is_hit,
//             } => Self::Damage {
//                 skill_filter,
//                 damage_type,
//                 min_max,
//                 is_hit,
//             },
//             OldStatType::CritChance(value) => Self::CritChance(value),
//             OldStatType::CritDamage(value) => Self::CritDamage(value),
//             OldStatType::StatusPower {
//                 status_filter,
//                 skill_filter,
//                 min_max,
//             } => Self::StatusPower {
//                 status_filter,
//                 skill_filter,
//                 min_max,
//             },
//             OldStatType::StatusDuration {
//                 status_filter,
//                 skill_filter,
//             } => Self::StatusDuration {
//                 status_filter,
//                 skill_filter,
//             },
//             OldStatType::StatusStacks {
//                 status_filter,
//                 skill_filter,
//             } => Self::StatusStacks {
//                 status_filter,
//                 skill_filter,
//             },
//             OldStatType::StatusApplyStacks {
//                 status_filter,
//                 skill_filter,
//             } => Self::StatusApplyStacks {
//                 status_filter,
//                 skill_filter,
//             },
//             OldStatType::StatusEscalation {
//                 status_filter,
//                 skill_filter,
//             } => Self::StatusEscalation {
//                 status_filter,
//                 skill_filter,
//             },
//             OldStatType::StatusFaster {
//                 status_filter,
//                 skill_filter,
//             } => Self::StatusFaster {
//                 status_filter,
//                 skill_filter,
//             },
//             OldStatType::SuccessChance {
//                 skill_filter,
//                 effect_type,
//             } => Self::SuccessChance {
//                 skill_filter,
//                 effect_type: effect_type.map(Into::into),
//             },
//             OldStatType::Speed(value) => Self::Speed(value),
//             OldStatType::Restore {
//                 restore_type,
//                 skill_filter,
//                 modifier_description,
//             } => Self::Restore {
//                 restore_type,
//                 skill_filter,
//                 modifier_description,
//             },
//             OldStatType::Life => Self::Life,
//             OldStatType::LifeRegen => Self::LifeRegen,
//             OldStatType::Mana => Self::Mana,
//             OldStatType::ManaRegen => Self::ManaRegen,
//             OldStatType::ManaCost { skill_filter } => Self::ManaCost { skill_filter },
//             OldStatType::TakeFromManaBeforeLife => Self::TakeFromManaBeforeLife,
//             OldStatType::TakeFromLifeBeforeMana => Self::TakeFromLifeBeforeMana,
//             OldStatType::MovementSpeed => Self::MovementSpeed,
//             OldStatType::ThreatGain => Self::ThreatGain,
//             OldStatType::Lucky {
//                 skill_filter,
//                 roll_type,
//             } => Self::Lucky {
//                 skill_filter,
//                 roll_type: roll_type.into(),
//             },
//             OldStatType::RefreshedCooldown { skill_filter } => {
//                 Self::RefreshedCooldown { skill_filter }
//             }
//             OldStatType::RestoreOnHit {
//                 restore_type,
//                 skill_type,
//             } => Self::RestoreOnHit {
//                 restore_type,
//                 skill_type,
//             },
//             OldStatType::StatusOnHit {
//                 status_id,
//                 value_type,
//                 skill_type,
//                 item_slot,
//             } => Self::StatusOnHit {
//                 status_id,
//                 value_type,
//                 skill_type,
//                 item_slot,
//             },
//             OldStatType::KillOnHit {
//                 skill_type,
//                 conditions,
//             } => Self::KillOnHit {
//                 skill_type,
//                 conditions,
//             },
//             OldStatType::SkillConditionalModifier {
//                 stat,
//                 skill_filter,
//                 conditions,
//             } => Self::SkillConditionalModifier {
//                 stat: Box::new((*stat).into()),
//                 skill_filter,
//                 conditions,
//             },
//             OldStatType::StatConditionalModifier {
//                 stat,
//                 conditions,
//                 conditions_duration,
//             } => Self::StatConditionalModifier {
//                 stat: Box::new((*stat).into()),
//                 conditions,
//                 conditions_duration,
//             },
//             OldStatType::StatConverter(value) => Self::StatConverter(value.into()),
//             OldStatType::SkillTargetModifier {
//                 skill_filter,
//                 item_slot,
//                 range,
//                 shape,
//                 repeat,
//             } => Self::SkillTargetModifier {
//                 skill_filter,
//                 item_slot,
//                 range,
//                 shape,
//                 repeat,
//             },
//             OldStatType::SkillRepeat {
//                 skill_filter,
//                 apply_triggers,
//             } => Self::SkillRepeat {
//                 skill_filter,
//                 apply_triggers,
//             },
//             OldStatType::SkillEffectModifier {
//                 skill_filter,
//                 unblockable,
//                 avoidable,
//             } => Self::SkillEffectModifier {
//                 skill_filter,
//                 unblockable,
//                 avoidable,
//             },
//             OldStatType::TriggerEffectModifier {
//                 stat,
//                 source,
//                 skill_filter,
//             } => Self::TriggerEffectModifier {
//                 stat: Box::new((*stat).into()),
//                 source,
//                 skill_filter,
//             },
//             OldStatType::GoldFind => Self::GoldFind,
//             OldStatType::PowerLevel => Self::PowerLevel,
//             OldStatType::Description2(value) => Self::Description2(value),
//         }
//     }
// }

// impl From<OldStatConverterSpecs> for StatConverterSpecs {
//     fn from(value: OldStatConverterSpecs) -> Self {
//         Self {
//             source: value.source,
//             stat: Box::new((*value.stat).into()),
//             is_extra: value.is_extra,
//             skill_filter: value.skill_filter,
//             uncapped: value.uncapped,
//         }
//     }
// }

// impl From<OldLuckyRollType> for LuckyRollType {
//     fn from(value: OldLuckyRollType) -> Self {
//         match value {
//             OldLuckyRollType::Damage { damage_type } => Self::Damage { damage_type },
//             OldLuckyRollType::Block => Self::Block,
//             OldLuckyRollType::Evade(damage_type) => Self::Evade(damage_type),
//             OldLuckyRollType::CritChance => Self::CritChance,
//             OldLuckyRollType::SuccessChance { effect_type } => Self::SuccessChance {
//                 effect_type: effect_type.map(Into::into),
//             },
//         }
//     }
// }

// impl From<OldStatSkillEffectType> for StatSkillEffectType {
//     fn from(value: OldStatSkillEffectType) -> Self {
//         match value {
//             OldStatSkillEffectType::WeaponEffect => Self::WeaponEffect,
//             OldStatSkillEffectType::FlatDamage {} => Self::FlatDamage {},
//             OldStatSkillEffectType::ApplyStatus {
//                 status_id,
//                 debuff,
//                 damage_type,
//                 is_permanent,
//             } => Self::ApplyStatus {
//                 status_filter: StatStatusFilter {
//                     status_id,
//                     damage_type,
//                     debuff,
//                     status_tag: None,
//                     is_permanent,
//                 },
//             },
//             OldStatSkillEffectType::RefreshStatus => Self::RefreshStatus,
//             OldStatSkillEffectType::Restore { restore_type } => Self::Restore { restore_type },
//             OldStatSkillEffectType::Resurrect => Self::Resurrect,
//             OldStatSkillEffectType::Kill => Self::Kill,
//             OldStatSkillEffectType::RefreshCooldown => Self::RefreshCooldown,
//         }
//     }
// }
