use shared::data::{
    area::AreaThreat,
    character::{CharacterSpecs, CharacterState},
    character_status::StatusEffectType,
    conditional_modifier::{Condition, ConditionalModifier},
    player::PlayerInventory,
    skill::SkillEffectType,
    stat_effect::{StatEffect, StatType},
};

use crate::game::{data::master_store::StatusesStore, systems::characters_controller};

// pub fn stats_map_to_vec(effects: &EffectsMap) -> Vec<StatEffect> {
//     combine_effects(effects.into())
// }

// pub fn combine_effects(mut effects: Vec<StatEffect>) -> Vec<StatEffect> {
//     sort_stat_effects(&mut effects);
//     effects
// }

// pub fn sort_stat_effects(effects: &mut [StatEffect]) {
//     effects.sort_by_key(|e| {
//         (
//             match e.stat {
//                 StatType::StatConverter(ref specs) => match specs.target_modifier {
//                     Modifier::Flat => 1,
//                     Modifier::Multiplier | Modifier::More => 3,
//                 },
//                 _ => match e.modifier {
//                     Modifier::Flat => 0,
//                     Modifier::Multiplier | Modifier::More => 2,
//                 },
//             },
//             e.stat.clone(),
//         )
//     });
// }

pub fn compute_conditional_modifiers(
    statuses_store: &StatusesStore,
    area_threat: &AreaThreat,
    character_specs: &CharacterSpecs,
    character_state: &CharacterState,
    character_inventory: Option<&PlayerInventory>,
    conditional_modifiers: &[ConditionalModifier],
) -> Vec<StatEffect> {
    conditional_modifiers
        .iter()
        .filter_map(|conditional_modifier| {
            let factor: f64 = conditional_modifier
                .conditions
                .iter()
                .map(|condition| {
                    if let Some(monitored_condition) =
                        character_state.monitored_conditions.get(condition)
                        && monitored_condition.duration
                            >= conditional_modifier.conditions_duration as f64 * 0.1
                    {
                        monitored_condition.value
                    } else if conditional_modifier.conditions_duration == 0 {
                        // Last minute check, useful for skill modifiers that are not tracked
                        check_condition(
                            statuses_store,
                            area_threat,
                            character_specs,
                            character_state,
                            character_inventory,
                            condition,
                        )
                    } else {
                        0.0
                    }
                })
                .product();

            if factor == 0.0 {
                None
            } else {
                Some((conditional_modifier, factor))
            }
        })
        .flat_map(|(conditional_modifier, factor)| {
            conditional_modifier
                .effects
                .iter()
                .cloned()
                .map(move |effect| StatEffect {
                    value: effect.value * factor,
                    ..effect
                })
        })
        .collect()
}

pub fn check_condition(
    statuses_store: &StatusesStore,
    area_threat: &AreaThreat,
    character_specs: &CharacterSpecs,
    character_state: &CharacterState,
    character_inventory: Option<&PlayerInventory>,
    condition: &Condition,
) -> f64 {
    match condition {
        Condition::TriggerWouldKill { trigger_id } => {
            if character_specs
                .triggers
                .iter()
                .flat_map(|(_, triggers)| triggers.iter())
                .filter(|trigger| trigger.trigger_effect.trigger_id == *trigger_id)
                .any(|trigger| {
                    let mut total_damage = 0.0;
                    for effect in trigger.trigger_effect.effects.iter() {
                        if let SkillEffectType::FlatDamage {
                            damage,
                            armor_penetration,
                            crit_chance,
                            crit_damage,
                            ..
                        } = &effect.effect_type
                        {
                            let crit_damage =
                                (crit_chance.value.get() > 90.0).then(|| **crit_damage);
                            for (damage_type, range) in damage {
                                total_damage += characters_controller::compute_damage(
                                    &character_specs.character_attrs,
                                    *range.min,
                                    damage_type,
                                    trigger.trigger_effect.skill_type,
                                    *armor_penetration,
                                    crit_damage,
                                )
                                .get();
                            }
                        }
                    }
                    total_damage >= character_state.life.get()
                })
            {
                1.0
            } else {
                0.0
            }
        }
        Condition::HasStatus {
            status_filter,
            skill_type,
            not,
            counting,
            min_stacks,
        } => {
            let statuses_count = character_state
                .statuses
                .iter()
                .filter(|(status_id, status_states)| {
                    let Some(status_specs) = statuses_store.get(status_id) else {
                        return false;
                    };
                    status_filter.is_match_with_status(
                        status_id,
                        status_specs.damage_type,
                        status_specs.debuff,
                        status_specs.tags,
                        status_specs.is_permanent(),
                    ) && skill_type
                        .map(|skill_type| {
                            status_states
                                .iter()
                                .any(|status_state| status_state.skill_type == skill_type)
                        })
                        .unwrap_or(true)
                        && status_states.len() >= *min_stacks as usize
                })
                .count();

            (if *counting {
                statuses_count
            } else if *not {
                (statuses_count == 0) as usize
            } else {
                (statuses_count > 0) as usize
            }) as f64
        }
        Condition::StatusStacks {
            status_filter,
            skill_type,
            min_stacks,
        } => {
            let stacks = character_state
                .statuses
                .iter()
                .map(|(status_id, status_states)| {
                    let Some(status_specs) = statuses_store.get(status_id) else {
                        return 0;
                    };
                    if status_filter.is_match_with_status(
                        status_id,
                        status_specs.damage_type,
                        status_specs.debuff,
                        status_specs.tags,
                        status_specs.is_permanent(),
                    ) {
                        skill_type
                            .map(|skill_type| {
                                status_states
                                    .iter()
                                    .map(|status_state| {
                                        (status_state.skill_type == skill_type) as usize
                                    })
                                    .sum()
                            })
                            .unwrap_or(status_states.len())
                    } else {
                        0
                    }
                })
                .sum::<usize>();
            if stacks >= *min_stacks as usize {
                stacks as f64
            } else {
                0.0
            }
        }
        Condition::StatusDuration {
            status_filter,
            skill_type,
            use_max_duration,
        } => character_state
            .statuses
            .iter()
            .filter_map(|(status_id, status_states)| {
                let status_specs = statuses_store.get(status_id)?;
                status_filter
                    .is_match_with_status(
                        status_id,
                        status_specs.damage_type,
                        status_specs.debuff,
                        status_specs.tags,
                        status_specs.is_permanent(),
                    )
                    .then_some(status_states)
            })
            .flatten()
            .filter(|status_state| {
                skill_type.is_none_or(|skill_type| status_state.skill_type == skill_type)
            })
            .map(|status_state| {
                if *use_max_duration {
                    status_state.max_duration.get() * 0.1
                } else {
                    status_state.duration.get() * 0.1
                }
            })
            .fold(0.0_f64, f64::max),
        Condition::Slowed => character_state.statuses.iter().any(|(status_id, _)| {
            if status_id == "stun" {
                return false;
            }
            let Some(status_specs) = statuses_store.get(status_id) else {
                return false;
            };
            status_specs.effects.iter().any(|effect| {
                matches!(
                    effect.status_effect_type,
                    StatusEffectType::StatModifier {
                        stat: StatType::Speed(_),
                        modifier: _,
                        debuff: true
                    }
                )
            })
        }) as usize as f64,

        Condition::MaximumLife => {
            (character_state.life.get() >= character_specs.character_attrs.max_life.get() * 0.9999)
                as usize as f64
        }
        Condition::MaximumMana => {
            (character_state.mana.get() >= character_specs.character_attrs.max_mana.get() * 0.9999)
                as usize as f64
        }
        Condition::LowLife => {
            (character_state.life.get() <= character_specs.character_attrs.max_life.get() * 0.5)
                as usize as f64
        }
        Condition::NotLowLife => {
            (character_state.life.get() > character_specs.character_attrs.max_life.get() * 0.5)
                as usize as f64
        }
        Condition::LowMana => {
            (character_state.mana.get() <= character_specs.character_attrs.max_mana.get() * 0.5)
                as usize as f64
        }
        Condition::NotLowMana => {
            (character_state.mana.get() > character_specs.character_attrs.max_mana.get() * 0.5)
                as usize as f64
        }
        Condition::ThreatLevel => area_threat.threat_level as f64,
        Condition::HasItem {
            item_slot,
            item_category,
            not,
        } => {
            (character_inventory
                .map(|character_inventory| {
                    character_inventory
                        .equipped_items()
                        .any(|(equipped_slot, item_specs)| {
                            item_slot
                                .map(|item_slot| {
                                    equipped_slot == item_slot
                                        || item_specs.extra_slots.contains(item_slot)
                                })
                                .unwrap_or(true)
                                && item_category
                                    .map(|item_category| {
                                        item_specs.categories.contains(item_category)
                                    })
                                    .unwrap_or(true)
                        })
                })
                .unwrap_or_default()
                != *not) as usize as f64
        }
    }
}
