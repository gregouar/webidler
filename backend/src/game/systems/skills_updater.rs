use std::{collections::HashMap, time::Duration};
use strum::IntoEnumIterator;

use shared::data::{
    chance::{Chance, ChanceRange},
    character::CharacterAttrs,
    character_status::StatusEffectType,
    conditional_modifier::ConditionalModifier,
    item::{ItemSlot, WeaponSpecs},
    item_affix::AffixEffectScope,
    modifier::{BaseModifiableValue, ModifiableValue, Modifier},
    player::{EquippedSlot, PlayerInventory},
    skill::{
        BaseSkillSpecs, ItemStatsSource, ModifierEffect, ModifierEffectSource, RepeatedSkillEffect,
        SkillEffect, SkillEffectType, SkillId, SkillSpecs, SkillState, SkillTargetsGroup,
        SkillType,
    },
    skill_mastery::{
        PlayerSkillMasteries, SkillMasterySpecs, SkillMasteryState, SkillMasteryUpgradeEffectType,
    },
    stat_effect::{
        DamageMap, DamageType, EffectsMap, LuckyRollType, Matchable, MinMax, StatConverterSource,
        StatConverterSpecs, StatEffect, StatSkillEffectType, StatStatusFilter, StatType,
        StatusDamageType, compare_options,
    },
    trigger::TriggerEffect,
    values::{Damage, NonNegative},
};

use crate::game::{
    data::master_store::{SkillMasteriesStore, SkillsStore, StatusesStore},
    systems::{characters_updater, skill_masteries_controller, triggers_updater},
};

pub fn update_skills_states(
    elapsed_time: Duration,
    skills_specs: &[SkillSpecs],
    skills_states: &mut [SkillState],
    recovery_factor: f64,
) {
    for (skill_specs, skill_state) in skills_specs.iter().zip(skills_states.iter_mut()) {
        if skill_specs.cooldown.get() > 0.0 && skill_specs.usable {
            skill_state.elapsed_cooldown += (elapsed_time.as_secs_f64() * recovery_factor * 10.0
                / skill_specs.cooldown.get())
            .into();
            skill_state.is_ready = skill_state.elapsed_cooldown.get() >= 1.0;
        }
    }
}

pub fn update_repeated_skill_effects(
    elapsed_time: Duration,
    repeated_skill_effect: &mut [RepeatedSkillEffect],
) {
    for repeated_skill_effect in repeated_skill_effect.iter_mut() {
        if repeated_skill_effect
            .targets_group
            .repeat
            .repeat_cooldown
            .get()
            > 0.0
        {
            repeated_skill_effect.elapsed_cooldown += (elapsed_time.as_secs_f64()
                / repeated_skill_effect
                    .targets_group
                    .repeat
                    .repeat_cooldown
                    .get())
            .into();
        }
    }
}

pub fn reset_skills(skills_states: &mut [SkillState]) {
    for skill_state in skills_states.iter_mut() {
        skill_state.just_triggered = false;
    }
}

pub fn init_skill_specs(
    skill_id: SkillId,
    base_skill_specs: &BaseSkillSpecs,
    effects: &[StatEffect],
) -> SkillSpecs {
    let level_modifier = effects
        .iter()
        .map(|e| {
            if let StatType::SkillLevel(skill_filter) = &e.stat
                && skill_filter.is_match_with_skill(base_skill_specs.skill_type, &skill_id)
                && e.modifier == Modifier::Flat
            {
                e.value as u16
            } else {
                0
            }
        })
        .sum();

    SkillSpecs {
        skill_id,
        name: base_skill_specs.name.clone(),
        icon: base_skill_specs.icon.clone(),
        description: base_skill_specs.description.clone(),
        skill_type: base_skill_specs.skill_type,
        ignore_stat_effects: base_skill_specs.ignore_stat_effects.clone(),
        cooldown: base_skill_specs.cooldown.into(),
        mana_cost: base_skill_specs.mana_cost.into(),
        targets: base_skill_specs.targets.clone(),
        triggers: base_skill_specs.triggers.clone(),
        level_modifier,
        usable: true,
        extra_modifier_effects: Default::default(),
        auto_use_conditions: base_skill_specs.auto_use_conditions.clone(),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn update_skill_specs(
    statuses_store: &StatusesStore,
    mut skill_specs: SkillSpecs,
    base_skill_specs: &BaseSkillSpecs,
    upgrade_level: u16,
    effects: &[StatEffect],
    character_attrs: &CharacterAttrs,
    inventory: Option<&PlayerInventory>,
    skill_mastery: Option<(&SkillMasterySpecs, &SkillMasteryState)>,
) -> SkillSpecs {
    let mut local_effects = if let Some((skill_mastery_specs, skill_mastery_state)) = skill_mastery
    {
        skill_masteries_controller::apply_skill_mastery(
            statuses_store,
            &mut skill_specs,
            skill_mastery_specs,
            skill_mastery_state,
        )
    } else {
        Vec::new()
    };

    if let Some(inventory) = inventory {
        apply_weapon_effects(&mut skill_specs.targets, inventory);
    }

    local_effects.extend(EffectsMap::combine_all(
        std::iter::once(compute_skill_upgrade_effects(
            base_skill_specs,
            upgrade_level.saturating_add(skill_specs.level_modifier),
            AffixEffectScope::Local,
        ))
        .chain(std::iter::once(compute_skill_modifier_effects(
            &base_skill_specs.modifier_effects,
            character_attrs,
            inventory,
        )))
        .chain(std::iter::once(compute_skill_modifier_effects(
            &skill_specs.extra_modifier_effects,
            character_attrs,
            inventory,
        ))),
    ));

    apply_effects_to_skill_specs(
        statuses_store,
        &mut skill_specs,
        false,
        local_effects.iter().chain(effects),
    );

    if !base_skill_specs
        .required_item
        .map(|required_item| {
            inventory
                .map(|inventory| {
                    inventory.equipped_items().any(|(item_slot, item_specs)| {
                        required_item.is_match(item_slot, item_specs)
                    })
                })
                .unwrap_or_default()
        })
        .unwrap_or(true)
        || !base_skill_specs
            .required_weapon
            .map(|required_weapon| {
                inventory
                    .map(|inventory| {
                        inventory
                            .equipped
                            .get(&required_weapon)
                            .map(|item| {
                                if let EquippedSlot::MainSlot(item_specs) = item {
                                    item_specs.weapon_specs.is_some()
                                } else {
                                    false
                                }
                            })
                            .unwrap_or_default()
                    })
                    .unwrap_or_default()
            })
            .unwrap_or(true)
    {
        skill_specs.usable = false;
    }

    skill_specs
}

fn apply_weapon_effects(target_groups: &mut [SkillTargetsGroup], inventory: &PlayerInventory) {
    for target in target_groups {
        let weapon_effect_count = target
            .effects
            .iter()
            .filter(|effect| matches!(effect.effect_type, SkillEffectType::WeaponEffect { .. }))
            .count();

        if weapon_effect_count == 0 {
            continue;
        }

        let old_effects = std::mem::take(&mut target.effects);
        let mut new_effects = Vec::with_capacity(old_effects.len() + weapon_effect_count);

        for skill_effect in old_effects {
            match skill_effect.effect_type {
                SkillEffectType::WeaponEffect {
                    item_slot,
                    factor,
                    damage_type,
                } => {
                    let Some(equipped_weapon) = inventory.get_equipped_item(item_slot) else {
                        continue;
                    };
                    let Some(weapon_specs) = &equipped_weapon.weapon_specs else {
                        continue;
                    };

                    let base_item_slot = equipped_weapon.slot.unwrap_or(item_slot);
                    new_effects.extend(weapon_skill_effect(
                        base_item_slot,
                        weapon_specs,
                        *factor,
                        damage_type,
                    ));
                }
                _ => new_effects.push(skill_effect),
            }
        }

        target.effects = new_effects;
    }
}

fn weapon_skill_effect(
    item_slot: ItemSlot,
    weapon_specs: &WeaponSpecs,
    factor: NonNegative,
    damage_type: Option<DamageType>,
) -> [SkillEffect; 2] {
    let factor = factor.get() * 0.01;
    let converted_damage = damage_type.map(|damage_type| {
        let (min, max): (Damage, Damage) = weapon_specs
            .damage
            .values()
            .fold(Default::default(), |(min, max), value| {
                (min + *value.min, max + *value.max)
            });

        ChanceRange {
            min: (min * factor).into(),
            max: (max * factor).into(),
            lucky_chance: weapon_specs
                .damage
                .get(damage_type)
                .map(|value| value.lucky_chance.as_new_base())
                .unwrap_or_default(),
        }
    });

    [
        SkillEffect {
            effect_type: SkillEffectType::FlatDamage {
                damage: match (damage_type, converted_damage) {
                    (Some(DamageType::Poison), _) => Default::default(),
                    (Some(damage_type), Some(damage)) => {
                        let mut damage_map = DamageMap::default();
                        damage_map.insert(damage_type, damage);
                        damage_map
                    }
                    (None, _) => weapon_specs
                        .damage
                        .iter()
                        .filter(|(damage_type, _)| *damage_type != DamageType::Poison)
                        .map(|(damage_type, &damage)| {
                            (
                                damage_type,
                                ChanceRange {
                                    min: damage.min.multiply_value(factor).into(),
                                    max: damage.max.multiply_value(factor).into(),
                                    lucky_chance: damage.lucky_chance.as_new_base(),
                                },
                            )
                        })
                        .collect(),
                    (Some(_), None) => unreachable!(),
                },
                damage_factors: Default::default(),
                crit_chance: Chance {
                    value: weapon_specs.crit_chance.value.as_new_base(),
                    lucky_chance: weapon_specs.crit_chance.lucky_chance.as_new_base(),
                },
                crit_damage: weapon_specs.crit_damage.as_new_base(),
                unblockable: false,
                block_bypass: Default::default(),
                armor_penetration: Default::default(),
                item_slot: Some(item_slot),
            },
            success_chance: Chance::new_sure(),
            ignore_stat_effects: Default::default(),
            conditional_modifiers: Vec::new(),
            independent_application: false,
            optional_application: false,
            description: None,
            // as_skill_type: None,
        },
        SkillEffect {
            effect_type: SkillEffectType::ApplyStatus {
                status_id: "poison".into(),
                value: match (damage_type, converted_damage) {
                    (Some(DamageType::Poison), Some(damage)) => damage,
                    (None, _) => weapon_specs
                        .damage
                        .get(DamageType::Poison)
                        .map(|damage| ChanceRange {
                            min: damage.min.multiply_value(factor).into(),
                            max: damage.max.multiply_value(factor).into(),
                            lucky_chance: damage.lucky_chance.as_new_base(),
                        })
                        .unwrap_or_default(),
                    _ => Default::default(),
                },
                value_factor: 1.0,
                stacks: 1.into(),
                duration: None,
                escalation: None,
                max_stacks: None,
                // damage_type: None,
                avoidable: None,
                evade_bypass: Default::default(),
                replace_on_value_only: false,
                computed_status_triggers: None,
            },
            success_chance: Chance::new_sure(),
            ignore_stat_effects: Default::default(),
            conditional_modifiers: Vec::new(),
            independent_application: false,
            optional_application: true,
            description: None,
            // as_skill_type: None,
        },
    ]
}

/// Only for frontend displaying purposes, not used in game
pub fn compute_skill_mastery_skill_specs(
    statuses_store: &StatusesStore,
    skills_store: &SkillsStore,
    skill_masteries_store: &SkillMasteriesStore,
    player_skill_masteries: &PlayerSkillMasteries,
) -> HashMap<SkillId, SkillSpecs> {
    player_skill_masteries
        .masteries
        .iter()
        .filter(|(_, skill_mastery_state)| {
            skill_mastery_state
                .upgrades_bought
                .values()
                .any(|upgrade_level| *upgrade_level > 0)
        })
        .filter_map(|(skill_id, skill_mastery_state)| {
            compute_skill_mastery_skill_specs_for_skill(
                statuses_store,
                skills_store,
                skill_masteries_store,
                skill_id,
                skill_mastery_state,
            )
            .map(|skill_specs| (skill_id.clone(), skill_specs))
        })
        .collect()
}

/// Only for frontend displaying purposes, not used in game
pub fn compute_skill_mastery_skill_specs_for_skill(
    statuses_store: &StatusesStore,
    skills_store: &SkillsStore,
    skill_masteries_store: &SkillMasteriesStore,
    skill_id: &SkillId,
    skill_mastery_state: &SkillMasteryState,
) -> Option<SkillSpecs> {
    let base_skill_specs = skills_store.get(skill_id)?;
    let skill_mastery_specs = skill_masteries_store.get(skill_id)?;
    let global_stat_effects =
        compute_skill_mastery_stat_effects(skill_mastery_specs, skill_mastery_state);

    Some(update_skill_specs(
        statuses_store,
        init_skill_specs(skill_id.clone(), base_skill_specs, &global_stat_effects),
        base_skill_specs,
        1,
        &global_stat_effects,
        &CharacterAttrs::default(),
        None,
        Some((skill_mastery_specs, skill_mastery_state)),
    ))
}

fn compute_skill_mastery_stat_effects(
    skill_mastery_specs: &SkillMasterySpecs,
    skill_mastery_state: &SkillMasteryState,
) -> Vec<StatEffect> {
    skill_mastery_specs
        .upgrades
        .iter()
        .flat_map(|(upgrade_id, mastery_upgrade)| {
            let upgrade_level = skill_mastery_state
                .upgrades_bought
                .get(upgrade_id)
                .copied()
                .unwrap_or_default();

            mastery_upgrade
                .effects
                .iter()
                .filter(|effect| {
                    matches!(
                        effect.effect_type,
                        SkillMasteryUpgradeEffectType::StatEffect {
                            scope: AffixEffectScope::Global,
                            ..
                        }
                    )
                })
                .filter_map(move |effect| effect.compute_stat_effect(upgrade_level))
        })
        .collect()
}

pub fn apply_effects_to_skill_specs<'a>(
    statuses_store: &StatusesStore,
    skill_specs: &mut SkillSpecs,
    is_triggered: bool,
    effects: impl Iterator<Item = &'a StatEffect> + Clone,
) {
    let effects = effects.filter(|effect| {
        effect.bypass_ignore
            || skill_specs
                .ignore_stat_effects
                .iter()
                .all(|ignore| !effect.stat.is_match(ignore))
    });

    let mut repeat_modifier: ModifiableValue<f64> = 100.0.into();
    for effect in effects.clone() {
        if let StatType::Speed(skill_filter) = &effect.stat
            && skill_filter.is_match_with_skill(skill_specs.skill_type, &skill_specs.skill_id)
        {
            skill_specs.cooldown.apply_negative_effect(effect);
        }

        if let StatType::ManaCost { skill_filter } = &effect.stat
            && skill_filter.is_match_with_skill(skill_specs.skill_type, &skill_specs.skill_id)
        {
            skill_specs.mana_cost.apply_effect(effect);
        }

        if let StatType::SkillTargetModifier {
            skill_filter,
            item_slot,
            range,
            shape,
            repeat,
        } = &effect.stat
            && skill_filter.is_match_with_skill(skill_specs.skill_type, &skill_specs.skill_id)
        {
            for target in skill_specs.targets.iter_mut().filter(|target| {
                item_slot.is_none_or(|stat_item_slot| {
                    target.effects.iter().any(|effect| {
                        matches!(
                            effect.effect_type,
                            SkillEffectType::FlatDamage {
                                item_slot: Some(item_slot),
                                ..
                            } if item_slot == stat_item_slot
                        )
                    })
                })
            }) {
                if let Some(range) = range {
                    target.range = *range;
                }
                if let Some(shape) = shape {
                    target.shape = *shape;
                }
                if let Some(repeat) = repeat {
                    target.repeat.target = repeat.target;
                    target.repeat.value = ChanceRange {
                        min: repeat.min_value,
                        max: repeat.max_value,
                        lucky_chance: Default::default(),
                    };
                }
            }
        }

        if let StatType::SkillRepeat {
            skill_filter,
            apply_triggers,
        } = &effect.stat
            && skill_filter.is_match_with_skill(skill_specs.skill_type, &skill_specs.skill_id)
            && (*apply_triggers || !is_triggered)
        {
            repeat_modifier.apply_effect(effect);
        }
    }

    if *repeat_modifier != 100.0 {
        for repeat in skill_specs
            .targets
            .iter_mut()
            .map(|target| &mut target.repeat)
        {
            repeat.value.min += (*repeat_modifier.base() as u8).saturating_sub(100);
            repeat.value.max += (*repeat_modifier.base() as u8).saturating_sub(100);

            repeat.value.min = (repeat.value.min as f64 * repeat_modifier.factor()).max(1.0) as u8;
            repeat.value.max = (repeat.value.max as f64 * repeat_modifier.factor()).max(1.0) as u8;
        }
    }

    for trigger in skill_specs.triggers.iter_mut() {
        let trigger_effect = &mut trigger.trigger_effect;
        let mut repeat_modifier: ModifiableValue<f64> = 1.0.into();

        for effect in effects.clone() {
            if let StatType::SkillTargetModifier {
                skill_filter,
                item_slot: None,
                range,
                shape,
                repeat,
            } = &effect.stat
                && skill_filter
                    .is_match_with_skill(trigger_effect.skill_type, &trigger_effect.trigger_id)
            {
                if let Some(range) = range {
                    trigger_effect.skill_range = *range;
                }
                if let Some(shape) = shape {
                    trigger_effect.skill_shape = *shape;
                }
                if let Some(repeat) = repeat {
                    trigger_effect.skill_repeat.target = repeat.target;
                    trigger_effect.skill_repeat.value = ChanceRange {
                        min: repeat.min_value,
                        max: repeat.max_value,
                        lucky_chance: Default::default(),
                    };
                }
            }

            if let StatType::SkillRepeat {
                skill_filter,
                apply_triggers: true,
            } = &effect.stat
                && skill_filter
                    .is_match_with_skill(trigger_effect.skill_type, &trigger_effect.trigger_id)
            {
                repeat_modifier.apply_effect(effect);
            }
        }

        if *repeat_modifier != 1.0 {
            let repeat = &mut trigger_effect.skill_repeat;
            repeat.value.min += (*repeat_modifier.base() as u8).saturating_sub(1);
            repeat.value.max += (*repeat_modifier.base() as u8).saturating_sub(1);

            repeat.value.min =
                (repeat.value.min as f64 * *repeat_modifier / *repeat_modifier.base()) as u8;
            repeat.value.max =
                (repeat.value.max as f64 * *repeat_modifier / *repeat_modifier.base()) as u8;
        }
    }

    // let mut stats_converted = Vec::new();
    // for skill_effect in skill_specs
    //     .targets
    //     .iter_mut()
    //     .flat_map(|t| t.effects.iter_mut())
    // {
    //     stats_converted.extend(compute_skill_specs_effect_with_extra(
    //         statuses_store,
    //         &skill_specs.skill_id,
    //         skill_specs.skill_type,
    //         skill_effect,
    //         effects.clone(),
    //         stats_converted.iter(),
    //     ));
    // }

    for target in skill_specs.targets.iter_mut() {
        let mut stats_converted = Vec::new();
        for skill_effect in target.effects.iter_mut() {
            // if skill_effect.independent_application {
            //     stats_converted.clear();
            // }
            stats_converted.extend(compute_skill_specs_effect_with_extra(
                statuses_store,
                &skill_specs.skill_id,
                skill_specs.skill_type,
                skill_effect,
                effects.clone(),
                stats_converted.iter(),
            ));
        }
    }

    for trigger in skill_specs.triggers.iter_mut() {
        let mut stats_converted = Vec::new();
        for skill_effect in trigger.trigger_effect.effects.iter_mut() {
            stats_converted.extend(compute_skill_specs_effect_with_extra(
                statuses_store,
                &trigger.trigger_effect.trigger_id,
                trigger.trigger_effect.skill_type,
                skill_effect,
                effects.clone(),
                stats_converted.iter(),
            ));
        }
    }
}

pub fn compute_skill_upgrade_effects(
    base_skill_specs: &BaseSkillSpecs,
    level: u16,
    scope: AffixEffectScope,
) -> EffectsMap {
    let level = level as f64 - 1.0;

    base_skill_specs
        .upgrade_effects
        .iter()
        .filter(|effect| effect.scope == scope)
        .fold(EffectsMap::default(), |mut effects_map, effect| {
            *effects_map
                .0
                .entry((
                    effect.stat_effect.stat.clone(),
                    effect.stat_effect.modifier,
                    effect.stat_effect.bypass_ignore,
                ))
                .or_default() += match effect.stat_effect.modifier {
                Modifier::More => {
                    ((1.0 + effect.stat_effect.value * 0.01).powf(level) - 1.0) * 100.0
                }
                _ => effect.stat_effect.value * level,
            };
            effects_map
        })
}

#[derive(Clone, Copy)]
enum FactorType {
    Single(f64),
    MinMax(f64, f64),
}

impl Default for FactorType {
    fn default() -> Self {
        FactorType::Single(0.0)
    }
}

impl FactorType {
    fn is_non_zero(self) -> bool {
        match self {
            FactorType::Single(v) => v > 0.0,
            FactorType::MinMax(_, max) => max > 0.0,
        }
    }

    fn multiply(self, value: f64) -> Self {
        match self {
            FactorType::Single(v) => FactorType::Single(v * value),
            FactorType::MinMax(min, max) => FactorType::MinMax(min * value, max * value),
        }
    }

    fn average(self) -> f64 {
        match self {
            FactorType::Single(v) => v,
            FactorType::MinMax(min, max) => (min + max) * 0.5,
        }
    }
}

fn compute_skill_modifier_effects(
    modifier_effects: &[ModifierEffect],
    character_attrs: &CharacterAttrs,
    inventory: Option<&PlayerInventory>,
) -> EffectsMap {
    let item_sources: Vec<_> = modifier_effects
        .iter()
        .filter_map(|modifier_effect| match &modifier_effect.source {
            ModifierEffectSource::ItemStats {
                required_item,
                item_stats,
            } => Some((modifier_effect, *required_item, item_stats)),
            _ => None,
        })
        .flat_map(move |(modifier_effect, required_item, item_stats)| {
            inventory
                .into_iter()
                .flat_map(|inv| inv.equipped_items())
                .filter_map(move |(item_slot, item_specs)| {
                    let mut modifier_effect = modifier_effect.clone();
                    // if let ItemStatsSource::Damage {
                    //     damage_type,
                    //     min_max: None,
                    // } = item_stats
                    //     && let Some(weapon_specs) = &item_specs.weapon_specs
                    //     && let StatType::StatusPower { .. } = modifier_effect.effects
                    // {
                    //     return Some();
                    // }

                    let base_factor = if required_item.is_match(item_slot, item_specs) {
                        match (
                            item_stats,
                            &item_specs.weapon_specs,
                            &item_specs.armor_specs,
                        ) {
                            (ItemStatsSource::Equipped, _, _) => FactorType::Single(1.0),
                            (ItemStatsSource::Armor, _, Some(armor_specs)) => {
                                FactorType::Single(*armor_specs.armor)
                            }
                            (ItemStatsSource::Block, _, Some(armor_specs)) => {
                                FactorType::Single(armor_specs.block.get() as f64)
                            }
                            (ItemStatsSource::Cooldown, Some(weapon_specs), _) => {
                                FactorType::Single(weapon_specs.cooldown.get())
                            }
                            (ItemStatsSource::CritChance, Some(weapon_specs), _) => {
                                FactorType::Single(weapon_specs.crit_chance.value.get() as f64)
                            }
                            (ItemStatsSource::CritDamage, Some(weapon_specs), _) => {
                                FactorType::Single(weapon_specs.crit_damage.get())
                            }
                            (
                                ItemStatsSource::Damage {
                                    damage_type,
                                    min_max,
                                },
                                Some(weapon_specs),
                                _,
                            ) => {
                                if let Some(dmg_type) = damage_type {
                                    weapon_specs
                                        .damage
                                        .get(*dmg_type)
                                        .map(|d| match min_max {
                                            Some(MinMax::Min) => FactorType::Single(d.min.get()),
                                            Some(MinMax::Max) => FactorType::Single(d.max.get()),
                                            None => FactorType::MinMax(d.min.get(), d.max.get()),
                                            // None => (d.min.get() + d.max.get()) * 0.5,
                                        })
                                        .unwrap_or_default()
                                } else {
                                    match min_max {
                                        Some(MinMax::Min) => FactorType::Single(
                                            weapon_specs.damage.values().map(|d| d.min.get()).sum(),
                                        ),
                                        Some(MinMax::Max) => FactorType::Single(
                                            weapon_specs.damage.values().map(|d| d.max.get()).sum(),
                                        ),
                                        None => FactorType::MinMax(
                                            weapon_specs.damage.values().map(|d| d.min.get()).sum(),
                                            weapon_specs.damage.values().map(|d| d.max.get()).sum(),
                                        ),
                                    }
                                }
                            }
                            (ItemStatsSource::Target, Some(weapon_specs), _) => {
                                for effect in modifier_effect.effects.iter_mut() {
                                    if let StatType::SkillTargetModifier { range, shape, .. } =
                                        &mut effect.stat
                                    {
                                        *range = Some(weapon_specs.range);
                                        *shape = Some(weapon_specs.shape);
                                    }
                                }
                                FactorType::Single(1.0)
                            }
                            _ => Default::default(),
                        }
                    } else {
                        Default::default()
                    };

                    if base_factor.is_non_zero() {
                        let factor = base_factor.multiply(modifier_effect.factor.get());
                        Some((modifier_effect, factor))
                    } else {
                        None
                    }
                })
        })
        .collect();

    let non_item_sources: Vec<_> = modifier_effects
        .iter()
        .filter_map(|me| match &me.source {
            ModifierEffectSource::ItemStats { .. } => None,
            ModifierEffectSource::CharacterStats(stat_converter) => Some((
                me.clone(),
                FactorType::Single(
                    me.factor.get()
                        * characters_updater::compute_stat_converter(
                            character_attrs,
                            stat_converter,
                            false,
                        ),
                ),
            )),
        })
        .collect();

    // item_sources
    //     .iter()
    //     .chain(non_item_sources.iter())
    //     .flat_map(|(modifier_effect, factor)| {
    //         modifier_effect.effects.iter().map(move |effect| {
    //             (
    //                 (effect.stat.clone(), effect.modifier, effect.bypass_ignore),
    //                 effect.value * factor,
    //             )
    //         })
    //     })
    //     .fold(EffectsMap::default(), |mut map, (key, val)| {
    //         *map.0.entry(key).or_default() += val;
    //         map
    //     })

    item_sources
        .iter()
        .chain(non_item_sources.iter())
        .flat_map(|(modifier_effect, factor)| {
            modifier_effect.effects.iter().map(move |effect| {
                (
                    (effect.stat.clone(), effect.modifier, effect.bypass_ignore),
                    effect.value,
                    factor,
                )
            })
        })
        .fold(EffectsMap::default(), |mut map, (key, val, factor)| {
            match (&key.0, factor) {
                (
                    StatType::Damage {
                        min_max: None,
                        skill_filter,
                        damage_type,
                        is_hit,
                    },
                    FactorType::MinMax(min_factor, max_factor),
                ) => {
                    *map.0
                        .entry((
                            StatType::Damage {
                                min_max: Some(MinMax::Min),
                                skill_filter: skill_filter.clone(),
                                damage_type: *damage_type,
                                is_hit: *is_hit,
                            },
                            key.1,
                            key.2,
                        ))
                        .or_default() += val * min_factor;
                    *map.0
                        .entry((
                            StatType::Damage {
                                min_max: Some(MinMax::Max),
                                skill_filter: skill_filter.clone(),
                                damage_type: *damage_type,
                                is_hit: *is_hit,
                            },
                            key.1,
                            key.2,
                        ))
                        .or_default() += val * max_factor;
                }
                (
                    StatType::StatusPower {
                        min_max: None,
                        skill_filter,
                        status_filter,
                    },
                    FactorType::MinMax(min_factor, max_factor),
                ) => {
                    *map.0
                        .entry((
                            StatType::StatusPower {
                                min_max: Some(MinMax::Min),
                                skill_filter: skill_filter.clone(),
                                status_filter: status_filter.clone(),
                            },
                            key.1,
                            key.2,
                        ))
                        .or_default() += val * min_factor;
                    *map.0
                        .entry((
                            StatType::StatusPower {
                                min_max: Some(MinMax::Max),
                                skill_filter: skill_filter.clone(),
                                status_filter: status_filter.clone(),
                            },
                            key.1,
                            key.2,
                        ))
                        .or_default() += val * max_factor;
                }
                _ => {
                    *map.0.entry(key).or_default() += val * factor.average();
                }
            }
            map
        })
}

pub fn compute_skill_specs_effects<'a>(
    statuses_store: &StatusesStore,
    skill_id: &SkillId,
    skill_type: SkillType,
    skill_effect: &mut SkillEffect,
    effects: impl Iterator<Item = &'a StatEffect> + Clone,
) -> Vec<StatEffect> {
    compute_skill_specs_effect_with_extra(
        statuses_store,
        skill_id,
        skill_type,
        skill_effect,
        effects,
        std::iter::empty(),
    )
}

pub fn compute_skill_specs_effect_with_extra<'a, 'b>(
    statuses_store: &StatusesStore,
    skill_id: &SkillId,
    skill_type: SkillType,
    skill_effect: &mut SkillEffect,
    effects: impl Iterator<Item = &'a StatEffect> + Clone,
    extra_effects: impl Iterator<Item = &'b StatEffect> + Clone,
) -> Vec<StatEffect> {
    // let skill_type = skill_effect.as_skill_type.unwrap_or(skill_type);

    if let SkillEffectType::FlatDamage {
        damage,
        damage_factors,
        ..
    } = &mut skill_effect.effect_type
    {
        *damage_factors = damage
            .iter()
            .map(|(damage_type, value)| (damage_type, value.max.factor()))
            .collect();
    }

    if let SkillEffectType::ApplyStatus {
        status_id,
        value,
        value_factor,
        stacks: _,
        duration,
        escalation,
        max_stacks,
        avoidable,
        evade_bypass: _,
        // damage_type,
        replace_on_value_only: _,
        computed_status_triggers: _,
    } = &mut skill_effect.effect_type
    {
        statuses_store.attach_key(status_id);
        let Some(status_specs) = statuses_store.get(status_id) else {
            tracing::error!("missing status: {}", skill_id);
            return Default::default();
        };

        if duration.is_none() {
            *duration = Some(ChanceRange {
                min: status_specs.duration.min.into(),
                max: status_specs.duration.max.into(),
                lucky_chance: status_specs.duration.lucky_chance,
            });
        }

        if escalation.is_none() {
            *escalation = Some(status_specs.escalation.into());
        }

        if max_stacks.is_none() {
            *max_stacks = Some(status_specs.max_stacks.into());
        }

        // if damage_type.is_none() {
        //     *damage_type = status_specs.damage_type;
        // }

        if avoidable.is_none() {
            *avoidable = Some(status_specs.avoidable);
        }

        *value_factor = value.max.factor();
    }

    let mut stats_converters: Vec<_> = effects
        .clone()
        .filter_map(|effect| {
            apply_stat_effect_on_skill_effect(
                statuses_store,
                skill_id,
                skill_type,
                skill_effect,
                effect,
            )
        })
        .collect();
    stats_converters.extend(extra_effects.clone().filter_map(|effect| {
        apply_stat_effect_on_skill_effect(
            statuses_store,
            skill_id,
            skill_type,
            skill_effect,
            effect,
        )
    }));

    let mut stats_converted = Vec::with_capacity(stats_converters.len());
    if !stats_converters.is_empty() {
        stats_converters.sort_by_key(|(stat_converter, modifier, _)| {
            (
                stat_converter.source.clone(),
                stat_converter.stat.clone(),
                *modifier,
            )
        });

        for (specs, modifier, factor) in stats_converters {
            if let Some(stat) = match (specs.source, &mut skill_effect.effect_type) {
                (
                    StatConverterSource::CritDamage,
                    SkillEffectType::FlatDamage { crit_damage, .. },
                ) => {
                    let amount = crit_damage
                        .convert_value(factor, specs.is_extra, false)
                        .get();

                    (amount > 0.0).then(|| StatEffect {
                        stat: (*specs.stat).clone(),
                        modifier,
                        value: amount,
                        bypass_ignore: true,
                    })
                }
                (
                    StatConverterSource::Damage {
                        damage_type,
                        min_max,
                    },
                    SkillEffectType::FlatDamage { damage, .. },
                ) => {
                    let min_factor = if let Some(MinMax::Min) | None = min_max {
                        factor
                    } else {
                        0.0
                    };
                    let max_factor = if let Some(MinMax::Max) | None = min_max {
                        factor
                    } else {
                        0.0
                    };
                    let amount = match damage_type {
                        Some(damage_type) => damage
                            .get_mut(damage_type)
                            .map(|d| {
                                (
                                    d.min.convert_value(min_factor, specs.is_extra, true).get(),
                                    d.max.convert_value(max_factor, specs.is_extra, true).get(),
                                )
                            })
                            .unwrap_or_default(),
                        None => damage
                            .values_mut()
                            .fold((0.0, 0.0), |(min_acc, max_acc), d| {
                                (
                                    min_acc
                                        + d.min
                                            .convert_value(min_factor, specs.is_extra, true)
                                            .get(),
                                    max_acc
                                        + d.max
                                            .convert_value(max_factor, specs.is_extra, true)
                                            .get(),
                                )
                            }),
                    };

                    // Special case, when converting damage we map on min and max respectively
                    if let None = min_max
                        && let StatType::Damage {
                            skill_filter,
                            damage_type,
                            min_max: None,
                            is_hit,
                        } = *specs.stat
                    {
                        stats_converted.push(StatEffect {
                            stat: StatType::Damage {
                                skill_filter: skill_filter.clone(),
                                damage_type,
                                min_max: Some(MinMax::Min),
                                is_hit,
                            },
                            modifier,
                            value: amount.0,
                            bypass_ignore: true,
                        });
                        Some(StatEffect {
                            stat: StatType::Damage {
                                skill_filter,
                                damage_type,
                                min_max: Some(MinMax::Max),
                                is_hit,
                            },
                            modifier,
                            value: amount.1,
                            bypass_ignore: true,
                        })
                    } else {
                        Some(StatEffect {
                            stat: (*specs.stat).clone(),
                            modifier,
                            value: (amount.0 + amount.1),
                            bypass_ignore: true,
                        })
                    }
                }
                (
                    StatConverterSource::StatusDuration {
                        status_filter,
                        min_max,
                    },
                    SkillEffectType::ApplyStatus {
                        status_id,
                        duration,
                        ..
                    },
                ) => {
                    if let Some(duration) = duration
                        && let Some(status_specs) = statuses_store.get(status_id)
                        && status_filter.is_match_with_status(
                            status_id,
                            status_specs.damage_type,
                            status_specs.debuff,
                            status_specs.tags,
                            status_specs.is_permanent(),
                        )
                    {
                        let min_value = if let Some(MinMax::Min) | None = min_max {
                            duration
                                .min
                                .convert_value(factor, specs.is_extra, false)
                                .get()
                        } else {
                            0.0
                        };
                        let max_value = if let Some(MinMax::Max) | None = min_max {
                            duration
                                .max
                                .convert_value(factor, specs.is_extra, false)
                                .get()
                        } else {
                            0.0
                        };

                        Some(StatEffect {
                            stat: (*specs.stat).clone(),
                            modifier,
                            value: (min_value + max_value)
                                * if min_max.is_none() { 50.0 } else { 100.0 }
                                * 0.1,
                            bypass_ignore: true,
                        })
                    } else {
                        None
                    }
                }
                // (
                //     StatConverterSource::DamageOverTime {
                //         damage_type,
                //         min_max,
                //     },
                //     SkillEffectType::ApplyStatus { statuses, .. },
                // ) => {
                //     let min_factor = if let Some(MinMax::Min) | None = min_max {
                //         factor
                //     } else {
                //         0.0
                //     };
                //     let max_factor = if let Some(MinMax::Max) | None = min_max {
                //         factor
                //     } else {
                //         0.0
                //     };
                //     let amount: (f64, f64) = statuses
                //         .iter_mut()
                //         .flat_map(|status| match status.status_type {
                //             StatusSpecs::DamageOverTime {
                //                 damage_type: status_damage_type,
                //             } if status_damage_type
                //                 == damage_type.unwrap_or(status_damage_type) =>
                //             {
                //                 Some((
                //                     status
                //                         .value
                //                         .min
                //                         .convert_value(min_factor, specs.is_extra, true)
                //                         .get(),
                //                     status
                //                         .value
                //                         .max
                //                         .convert_value(max_factor, specs.is_extra, true)
                //                         .get(),
                //                 ))
                //             }
                //             _ => None,
                //         })
                //         .fold((0.0, 0.0), |(a, b), (c, d)| (a + c, b + d));

                //     Some(StatEffect {
                //         stat: (*specs.stat).clone(),
                //         modifier,
                //         value: (amount.0 + amount.1),
                //         bypass_ignore: true,
                //     })
                // }
                _ => None,
            } {
                stats_converted.push(stat);
            }
        }

        compute_skill_specs_effects(
            statuses_store,
            skill_id,
            skill_type,
            skill_effect,
            stats_converted.iter(),
        );
    }

    compute_status_triggers_for_skill_effect(
        statuses_store,
        skill_effect,
        effects.clone(),
        std::iter::empty(),
        // extra_effects.clone(),
    );

    stats_converted
}

fn compute_status_triggers_for_skill_effect<'a, 'b>(
    statuses_store: &StatusesStore,
    skill_effect: &mut SkillEffect,
    effects: impl Iterator<Item = &'a StatEffect> + Clone,
    extra_effects: impl Iterator<Item = &'b StatEffect> + Clone,
) {
    let SkillEffectType::ApplyStatus {
        status_id,
        value,
        computed_status_triggers,
        ..
    } = &mut skill_effect.effect_type
    else {
        return;
    };

    let Some(status_specs) = statuses_store.get(status_id) else {
        return;
    };

    let mut result: HashMap<_, TriggerEffect> = Default::default();

    for status_effect in status_specs.effects.iter() {
        if let StatusEffectType::Trigger {
            trigger_specs,
            inherit_owner_effects,
            inherit_player_effects,
        } = &status_effect.status_effect_type
            && (*inherit_owner_effects || *inherit_player_effects)
        {
            let mut trigger_effect = trigger_specs.trigger_effect.clone();
            triggers_updater::compute_trigger_specs_effects_with_extra(
                statuses_store,
                &mut trigger_effect,
                effects.clone(),
                extra_effects.clone(),
                Some((value.min.get(), value.max.get())),
            );
            result.insert(trigger_effect.trigger_id.clone(), trigger_effect);
        }
    }

    *computed_status_triggers = (!result.is_empty()).then_some(result);
}

pub fn apply_stat_effect_on_skill_effect(
    statuses_store: &StatusesStore,
    skill_id: &SkillId,
    skill_type: SkillType,
    skill_effect: &mut SkillEffect,
    effect: &StatEffect,
) -> Option<(StatConverterSpecs, Modifier, f64)> {
    if !effect.bypass_ignore
        && skill_effect
            .ignore_stat_effects
            .iter()
            .any(|ignore| effect.stat.is_match(ignore))
    {
        return None;
    }

    let stat_skill_effect_type =
        into_stat_skill_effect_type(statuses_store, &skill_effect.effect_type);

    if let StatType::Lucky {
        skill_filter,
        roll_type: LuckyRollType::SuccessChance { effect_type },
    } = &effect.stat
        && skill_filter.is_match_with_skill(skill_type, skill_id)
        && compare_options(effect_type, &stat_skill_effect_type)
    {
        skill_effect
            .success_chance
            .lucky_chance
            .apply_effect(effect);
        return None;
    }

    if let StatType::SuccessChance {
        skill_filter,
        effect_type,
    } = &effect.stat
        && skill_filter.is_match_with_skill(skill_type, skill_id)
        && compare_options(effect_type, &stat_skill_effect_type)
    {
        skill_effect.success_chance.value.apply_effect(effect);
        return None;
    }

    if let StatType::StatConverter(specs) = &effect.stat
        && specs.skill_filter.is_match_with_skill(skill_type, skill_id)
    {
        return Some((specs.clone(), effect.modifier, effect.value));
    }

    if let StatType::SkillConditionalModifier {
        skill_filter,
        conditions,
        stat,
    } = &effect.stat
        && skill_filter.is_match_with_skill(skill_type, skill_id)
    // && could_apply(&stat, skill_effect)
    {
        let stat_effect = StatEffect {
            stat: *(stat.clone()),
            modifier: effect.modifier,
            value: effect.value,
            bypass_ignore: effect.bypass_ignore,
        };

        let mut skill_effect_cloned = skill_effect.clone();
        let _ = apply_stat_effect_on_skill_effect(
            statuses_store,
            skill_id,
            skill_type,
            &mut skill_effect_cloned,
            &stat_effect,
        );
        if skill_filter.skill_id.is_none() && skill_effect_cloned == *skill_effect {
            return None;
        }

        skill_effect
            .conditional_modifiers
            .push(ConditionalModifier {
                conditions: conditions.clone(),
                conditions_duration: 0,
                effects: [stat_effect].into(),
            });
        return None;
    }

    match &mut skill_effect.effect_type {
        SkillEffectType::WeaponEffect { factor, .. } => {
            if let StatType::Damage {
                skill_filter,
                damage_type: stat_damage_type,
                min_max,
                is_hit,
            } = &effect.stat
                && skill_filter.is_match_with_skill(skill_type, skill_id)
                && min_max.is_none()
                && stat_damage_type.is_none()
                && compare_options(is_hit, &Some(true))
            {
                factor.apply_effect(effect);
            }
        }
        SkillEffectType::FlatDamage {
            damage,
            damage_factors,
            crit_chance,
            crit_damage,
            unblockable,
            block_bypass,
            armor_penetration: _,
            item_slot,
        } => {
            for damage_type in DamageType::iter().filter(|d| *d != DamageType::Poison) {
                let value = damage.entry(damage_type).or_default();

                if let StatType::Damage {
                    skill_filter,
                    damage_type: stat_damage_type,
                    min_max,
                    is_hit,
                } = &effect.stat
                    && skill_filter.is_match_with_skill(skill_type, skill_id)
                    && compare_options(stat_damage_type, &Some(damage_type.into()))
                    && compare_options(is_hit, &Some(true))
                {
                    if compare_options(min_max, &Some(MinMax::Min)) {
                        value.min.apply_effect(effect);
                    }

                    if compare_options(min_max, &Some(MinMax::Max)) {
                        value.max.apply_effect(effect);
                    }
                }

                if let StatType::Lucky {
                    skill_filter,
                    roll_type:
                        LuckyRollType::Damage {
                            damage_type: stat_damage_type,
                        },
                } = &effect.stat
                    && skill_filter.is_match_with_skill(skill_type, skill_id)
                    && compare_options(stat_damage_type, &Some(damage_type))
                {
                    value.lucky_chance.apply_effect(effect);
                }
            }

            if let StatType::CritChance(skill_filter) = &effect.stat
                && skill_filter.is_match_with_skill(skill_type, skill_id)
            {
                crit_chance.value.apply_effect(effect);
            }

            if let StatType::Lucky {
                skill_filter,
                roll_type: LuckyRollType::CritChance,
            } = &effect.stat
                && skill_filter.is_match_with_skill(skill_type, skill_id)
            {
                crit_chance.lucky_chance.apply_effect(effect);
            }

            if let StatType::CritDamage(skill_filter) = &effect.stat
                && skill_filter.is_match_with_skill(skill_type, skill_id)
            {
                crit_damage.apply_effect(effect);
            }

            if let StatType::SkillEffectModifier {
                skill_filter,
                unblockable: stat_unblockable,
                ..
            } = &effect.stat
                && skill_filter.is_match_with_skill(skill_type, skill_id)
                && let Some(stat_unblockable) = stat_unblockable
            {
                *unblockable = *stat_unblockable;
            }

            if let StatType::BlockBypass {
                skill_filter,
                item_slot: stat_item_slot,
            } = &effect.stat
                && skill_filter.is_match_with_skill(skill_type, skill_id)
                && compare_options(stat_item_slot, item_slot)
            {
                block_bypass.apply_effect(effect);
            }

            for (damage_type, value) in damage.iter() {
                damage_factors.insert(damage_type, value.max.factor());
            }
        }
        SkillEffectType::ApplyStatus {
            status_id: skill_status_id,
            value,
            value_factor,
            stacks,
            duration,
            escalation,
            max_stacks,
            // damage_type: skill_damage_type,
            avoidable,
            evade_bypass,
            replace_on_value_only: _,
            computed_status_triggers: _,
        } => {
            let status_specs = statuses_store.get(skill_status_id)?;
            if let (
                Some(duration),
                StatType::StatusDuration {
                    status_filter,
                    skill_filter,
                },
            ) = (duration.as_mut(), &effect.stat)
                && status_filter.is_match_with_status(
                    skill_status_id,
                    status_specs.damage_type,
                    status_specs.debuff,
                    status_specs.tags,
                    status_specs.is_permanent(),
                )
                && skill_filter.is_match_with_skill(skill_type, skill_id)
            {
                duration.min.apply_effect(effect);
                duration.max.apply_effect(effect);
            }

            if let StatType::StatusPower {
                status_filter,
                skill_filter,
                min_max,
            } = &effect.stat
                && status_filter.is_match_with_status(
                    skill_status_id,
                    status_specs.damage_type,
                    status_specs.debuff,
                    status_specs.tags,
                    status_specs.is_permanent(),
                )
                && skill_filter.is_match_with_skill(skill_type, skill_id)
            {
                if compare_options(min_max, &Some(MinMax::Min)) {
                    value.min.apply_effect(effect);
                }
                if compare_options(min_max, &Some(MinMax::Max)) {
                    value.max.apply_effect(effect);
                }
            }

            if let (
                Some(escalation),
                StatType::StatusEscalation {
                    status_filter,
                    skill_filter,
                },
            ) = (escalation.as_mut(), &effect.stat)
                && status_filter.is_match_with_status(
                    skill_status_id,
                    status_specs.damage_type,
                    status_specs.debuff,
                    status_specs.tags,
                    status_specs.is_permanent(),
                )
                && skill_filter.is_match_with_skill(skill_type, skill_id)
            {
                escalation.apply_effect(effect);
            }

            if let (
                Some(duration),
                Some(escalation),
                StatType::StatusFaster {
                    status_filter,
                    skill_filter,
                },
            ) = (duration.as_mut(), escalation.as_mut(), &effect.stat)
                && status_filter.is_match_with_status(
                    skill_status_id,
                    status_specs.damage_type,
                    status_specs.debuff,
                    status_specs.tags,
                    status_specs.is_permanent(),
                )
                && skill_filter.is_match_with_skill(skill_type, skill_id)
            {
                value.min.apply_effect(effect);
                value.max.apply_effect(effect);
                duration.min.apply_negative_effect(effect);
                duration.max.apply_negative_effect(effect);
                escalation.apply_negative_effect(effect);
            }

            if let (
                Some(max_stacks),
                StatType::StatusStacks {
                    status_filter,
                    skill_filter,
                },
            ) = (max_stacks.as_mut(), &effect.stat)
                && status_filter.is_match_with_status(
                    skill_status_id,
                    status_specs.damage_type,
                    status_specs.debuff,
                    status_specs.tags,
                    status_specs.is_permanent(),
                )
                && skill_filter.is_match_with_skill(skill_type, skill_id)
            {
                max_stacks.apply_effect(effect);
            }

            if let StatType::StatusApplyStacks {
                status_filter,
                skill_filter,
            } = &effect.stat
                && status_filter.is_match_with_status(
                    skill_status_id,
                    status_specs.damage_type,
                    status_specs.debuff,
                    status_specs.tags,
                    status_specs.is_permanent(),
                )
                && skill_filter.is_match_with_skill(skill_type, skill_id)
            {
                stacks.apply_effect(effect);
            }

            if status_specs.damage_type.is_some() {
                if let StatType::Damage {
                    skill_filter,
                    damage_type,
                    min_max,
                    is_hit,
                } = &effect.stat
                    && skill_filter.is_match_with_skill(skill_type, skill_id)
                    && compare_options(damage_type, &status_specs.damage_type.map(Into::into))
                    && compare_options(is_hit, &Some(false))
                {
                    if compare_options(min_max, &Some(MinMax::Min)) {
                        value.min.apply_effect(effect);
                    }
                    if compare_options(min_max, &Some(MinMax::Max)) {
                        value.max.apply_effect(effect);
                    }
                }

                if let StatType::Lucky {
                    skill_filter,
                    roll_type: LuckyRollType::Damage { damage_type },
                } = &effect.stat
                    && skill_filter.is_match_with_skill(skill_type, skill_id)
                    && compare_options(damage_type, &status_specs.damage_type)
                {
                    value.lucky_chance.apply_effect(effect);
                }
            }

            if let StatType::SkillEffectModifier {
                skill_filter,
                avoidable: stat_avoidable,
                ..
            } = &effect.stat
                && skill_filter.is_match_with_skill(skill_type, skill_id)
                && let Some(stat_avoidable) = stat_avoidable
            {
                *avoidable = Some(*stat_avoidable);
            }

            if let StatType::EvadeBypass {
                skill_filter,
                damage_type,
            } = &effect.stat
                && skill_filter.is_match_with_skill(skill_type, skill_id)
                && compare_options(damage_type, &status_specs.damage_type)
            {
                evade_bypass.apply_effect(effect);
            }

            *value_factor = value.max.factor();
        }
        SkillEffectType::RefreshStatus { .. } => {}
        SkillEffectType::Restore {
            restore_type,
            value,
            ..
        } => {
            if let StatType::Restore {
                restore_type: stat_restore_type,
                skill_filter,
                modifier_description: _,
            } = &effect.stat
                && compare_options(stat_restore_type, &Some(*restore_type))
                && skill_filter.is_match_with_skill(skill_type, skill_id)
            {
                value.min.apply_effect(effect);
                value.max.apply_effect(effect);
            };
        }
        SkillEffectType::Resurrect => {}
        SkillEffectType::Kill => {}
        SkillEffectType::RefreshCooldown {
            skill_filter: _,
            value,
            modifier: _,
        } => {
            if let StatType::RefreshedCooldown { skill_filter } = &effect.stat
                && skill_filter.is_match_with_skill(skill_type, skill_id)
            {
                value.min.apply_effect(effect);
                value.max.apply_effect(effect);
            }
        }
    }

    None
}

pub(super) fn into_stat_skill_effect_type(
    statuses_store: &StatusesStore,
    value: &SkillEffectType,
) -> Option<StatSkillEffectType> {
    match value {
        SkillEffectType::WeaponEffect { .. } => Some(StatSkillEffectType::WeaponEffect),
        SkillEffectType::FlatDamage { .. } => Some(StatSkillEffectType::FlatDamage {}),
        SkillEffectType::ApplyStatus { status_id, .. } => {
            let status_specs = statuses_store.get(status_id)?;
            let damage_type = match status_specs.damage_type {
                Some(damage_type) => damage_type.into(),
                None => StatusDamageType::None,
            };
            Some(StatSkillEffectType::ApplyStatus {
                status_filter: StatStatusFilter {
                    status_id: Some(status_id.clone()),
                    debuff: Some(status_specs.debuff),
                    damage_type: Some(damage_type),
                    status_tag: None, // TODO: Could we do better? This could bring unintended consequences
                    is_permanent: Some(status_specs.is_permanent()),
                },
            })
        }
        SkillEffectType::RefreshStatus { .. } => Some(StatSkillEffectType::RefreshStatus),
        SkillEffectType::Restore { restore_type, .. } => Some(StatSkillEffectType::Restore {
            restore_type: Some(*restore_type),
        }),
        SkillEffectType::Resurrect => Some(StatSkillEffectType::Resurrect),
        SkillEffectType::Kill => Some(StatSkillEffectType::Kill),
        SkillEffectType::RefreshCooldown { .. } => Some(StatSkillEffectType::RefreshCooldown),
    }
}
