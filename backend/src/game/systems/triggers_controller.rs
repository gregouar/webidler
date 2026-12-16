use std::collections::HashSet;

use rand::{self, seq::IteratorRandom};

use shared::data::{
    character::CharacterId,
    modifier::{ModifiableValue, Modifier, invert_formatted_effect_value},
    skill::{RepeatedSkillEffect, SkillTargetsGroup, SkillType},
    stat_effect::{StatEffect, StatStatusFilter, compare_options},
    trigger::{OwnedTrigger, TriggerEffectModifierSource, TriggerTarget},
};

use crate::game::{
    data::{
        event::{EventsQueue, HitEvent, RestoreEvent, StatusEvent},
        master_store::StatusesStore,
    },
    game_data::GameInstanceData,
    utils::rng::Rollable,
};

use super::{skills_controller, skills_updater};

#[derive(Debug)]
pub struct TriggerContext<'a> {
    pub owned_trigger: OwnedTrigger, //TODO: Replace by lazy?
    pub trigger_depth: u8,

    pub source: CharacterId,
    pub target: CharacterId,

    pub hit_context: Option<&'a HitEvent>,
    pub status_context: Option<&'a StatusEvent>,
    pub restore_context: Option<&'a RestoreEvent>,
    pub level: usize,
}

pub fn apply_trigger_effects(
    statuses_store: &StatusesStore,
    events_queue: &mut EventsQueue,
    game_data: &mut GameInstanceData,
    trigger_contexts: Vec<TriggerContext>,
) {
    if trigger_contexts.len() > 100 {
        tracing::error!("Too many triggers: {}", trigger_contexts.len());
    }

    for trigger_context in trigger_contexts.into_iter().take(100) {
        // tracing::warn!("{:#?}", trigger_context);
        let trigger_effect = trigger_context.owned_trigger.trigger_effect;

        if trigger_context.trigger_depth > 4 {
            tracing::error!(
                "Trigger reached max depth: {:?}",
                &trigger_effect.trigger_id
            );
            continue;
        }

        // Prevent triggering effects when self-inflicting
        if trigger_context.target == trigger_context.source
            && matches!(
                trigger_effect.target,
                TriggerTarget::SameTarget | TriggerTarget::Source
            )
        {
            continue;
        }

        let owner_id = trigger_context
            .owned_trigger
            .owner
            .unwrap_or(CharacterId::Player);
        let (target_id, attacker) = match trigger_effect.target {
            TriggerTarget::SameTarget => (trigger_context.target, trigger_context.source),
            TriggerTarget::Source => (trigger_context.source, trigger_context.target),
            TriggerTarget::Me => (owner_id, trigger_context.source),
            TriggerTarget::Enemy => (
                match owner_id {
                    CharacterId::Player => CharacterId::Monster(
                        game_data
                            .monster_states
                            .iter()
                            .enumerate()
                            .filter(|(_, monster_state)| monster_state.character_state.is_alive)
                            .map(|(i, _)| i)
                            .choose(&mut rand::rng())
                            .unwrap_or_default(),
                    ),
                    CharacterId::Monster(_) => CharacterId::Player,
                },
                owner_id,
            ),
        };

        let mut trigger_effects = trigger_effect.effects;
        if !(
            trigger_effect.modifiers.is_empty()
            // && !trigger_effect.inherit_source_effects
        ) {
            let mut modifier_effects =
                Vec::with_capacity(trigger_effect.modifiers.len().saturating_mul(4));
            for modifier in &trigger_effect.modifiers {
                let modifiable_source = (modifier.modifier == Modifier::Flat)
                    .then(|| match &modifier.source {
                        TriggerEffectModifierSource::HitDamage(Some(damage_type)) => {
                            trigger_context
                                .hit_context
                                .as_ref()
                                .and_then(|hit| hit.damage.get(*damage_type).cloned())
                        }
                        TriggerEffectModifierSource::TriggeringStatusValue => trigger_context
                            .status_context
                            .as_ref()
                            .map(|status| status.value),
                        TriggerEffectModifierSource::TriggeringStatusDuration => {
                            trigger_context.status_context.as_ref().map(|status| {
                                ModifiableValue::new(
                                    status.duration.base().get().into(),
                                    status.duration.increased(),
                                    status.duration.decreased(),
                                    status.duration.more(),
                                    status.duration.converted(),
                                )
                            })
                        }
                        _ => None,
                    })
                    .flatten();

                if let Some(value) = modifiable_source {
                    let effect = |effect_modifier, value| StatEffect {
                        stat: modifier.stat.clone(),
                        modifier: effect_modifier,
                        value,
                        bypass_ignore: true,
                    };

                    modifier_effects
                        .push(effect(Modifier::Flat, modifier.factor * value.base().get()));

                    if value.increased() != 0.0 {
                        modifier_effects.push(effect(Modifier::Increased, value.increased()));
                    }
                    if value.decreased() != 0.0 {
                        modifier_effects.push(effect(Modifier::Increased, value.decreased()));
                    }
                    if value.more() != 0.0 {
                        modifier_effects.push(effect(
                            Modifier::More,
                            invert_formatted_effect_value(value.more(), Modifier::More),
                        ));
                    }

                    continue;
                }

                let value = match &modifier.source {
                    TriggerEffectModifierSource::HitDamage(Some(damage_type)) => trigger_context
                        .hit_context
                        .as_ref()
                        .and_then(|hit| hit.damage.get(*damage_type))
                        .map(|d| d.get())
                        .unwrap_or_default(),
                    // NB: The following doesn't play nicely with increased modifiers
                    TriggerEffectModifierSource::HitDamage(None) => trigger_context
                        .hit_context
                        .as_ref()
                        .map(|hit| hit.damage.values().map(|d| d.get()).sum())
                        .unwrap_or_default(),
                    TriggerEffectModifierSource::HitCrit => trigger_context
                        .hit_context
                        .as_ref()
                        .map(|hit| hit.crit_damage.is_some() as i64 as f64)
                        .unwrap_or_default(),
                    TriggerEffectModifierSource::HitCritDamage => trigger_context
                        .hit_context
                        .as_ref()
                        .and_then(|hit| hit.crit_damage.map(|x| x.get()))
                        .unwrap_or_default(),
                    TriggerEffectModifierSource::AreaLevel => {
                        trigger_context.level as f64 + *game_data.area_specs.power_level as f64
                    }
                    TriggerEffectModifierSource::TriggeringStatusValue => trigger_context
                        .status_context
                        .as_ref()
                        .map(|status| status.value.get())
                        .unwrap_or_default(),
                    TriggerEffectModifierSource::TriggeringStatusDuration => trigger_context
                        .status_context
                        .as_ref()
                        .map(|status| status.duration.get())
                        .unwrap_or_default(),
                    TriggerEffectModifierSource::TriggeringStatusStacks { ignore_initial } => {
                        trigger_context
                            .status_context
                            .as_ref()
                            .map(|status| {
                                status.stacks.saturating_sub(*ignore_initial as usize) as f64
                            })
                            .unwrap_or_default()
                    }
                    TriggerEffectModifierSource::TargetStatusValue {
                        status_filter,
                        skill_type,
                    } => aggregate_target_statuses(
                        statuses_store,
                        game_data,
                        trigger_context.target,
                        status_filter,
                        skill_type,
                        StatusAggregate::Value,
                    ),
                    TriggerEffectModifierSource::TargetStatusDuration {
                        status_filter,
                        skill_type,
                    } => aggregate_target_statuses(
                        statuses_store,
                        game_data,
                        trigger_context.target,
                        status_filter,
                        skill_type,
                        StatusAggregate::Duration,
                    ),
                    TriggerEffectModifierSource::TargetStatusStacks {
                        status_filter,
                        skill_type,
                        different,
                    } => aggregate_target_statuses(
                        statuses_store,
                        game_data,
                        trigger_context.target,
                        status_filter,
                        skill_type,
                        if *different {
                            StatusAggregate::Different
                        } else {
                            StatusAggregate::Stacks
                        },
                    ),
                    TriggerEffectModifierSource::RestoreValue => trigger_context
                        .restore_context
                        .as_ref()
                        .map(|restore| restore.value.get())
                        .unwrap_or_default(),
                    TriggerEffectModifierSource::TriggerStatusDuration => 0.0,
                    TriggerEffectModifierSource::TriggerStatusValue => 0.0,
                    TriggerEffectModifierSource::TriggerStatusStacks { .. } => 0.0,
                };

                modifier_effects.push(StatEffect {
                    stat: modifier.stat.clone(),
                    modifier: modifier.modifier,
                    value: modifier.factor * value,
                    bypass_ignore: true,
                });
            }

            // let source_effects: &[StatEffect] = if trigger_effect.inherit_source_effects {
            //     game_data
            //         .character_specs(trigger_context.source)
            //         .map(|character_specs| &character_specs.effects)
            //         .map(Vec::as_slice)
            //         .unwrap_or_default()
            // } else {
            //     &[]
            // };

            for effect in &mut trigger_effects {
                skills_updater::compute_skill_specs_effects(
                    statuses_store,
                    &trigger_effect.trigger_id,
                    trigger_effect.skill_type,
                    effect,
                    modifier_effects.iter(),
                    // modifier_effects.iter().chain(source_effects.iter()),
                );
            }
        }

        let max_repeat = trigger_effect.skill_repeat.value.roll();
        let mut attacker_marble_bags = match attacker {
            CharacterId::Player => {
                std::mem::take(&mut game_data.player_state.character_state.marble_bags_skills)
            }
            CharacterId::Monster(index) => game_data
                .monster_states
                .get_mut(index)
                .map(|state| std::mem::take(&mut state.character_state.marble_bags_skills))
                .unwrap_or_default(),
        };

        let trigger_depth = if trigger_effect.trigger_propagate {
            0
        } else {
            trigger_context.trigger_depth.saturating_add(1)
        };

        let applied = match target_id {
            CharacterId::Player => {
                let mut player_target = (
                    CharacterId::Player,
                    (
                        &game_data.player_specs.read().character_specs,
                        &mut game_data.player_state.character_state,
                    ),
                );
                skills_controller::apply_skill_effects(
                    statuses_store,
                    events_queue,
                    attacker,
                    &trigger_effect.trigger_id,
                    trigger_effect.skill_type,
                    trigger_effect.skill_range,
                    &trigger_effects,
                    &mut [&mut player_target],
                    trigger_depth,
                    &mut attacker_marble_bags,
                )
            }
            CharacterId::Monster(i) => {
                let mut monsters_still_alive: Vec<_> = game_data
                    .monster_specs
                    .iter()
                    .zip(game_data.monster_states.iter_mut())
                    .enumerate()
                    .filter(|(_, (_, m))| m.character_state.is_alive)
                    .map(|(i, (x, y))| {
                        (
                            CharacterId::Monster(i),
                            (&x.character_specs, &mut y.character_state),
                        )
                    })
                    .collect();

                let (target_position, target_size) = game_data
                    .monster_specs
                    .get(i)
                    .map(|m| {
                        (
                            (
                                m.character_specs.character_static.position_x,
                                m.character_specs.character_static.position_y,
                            ),
                            m.character_specs.character_static.size.get_xy_size(),
                        )
                    })
                    .unwrap_or_default();
                let mut targets = skills_controller::find_sub_targets(
                    trigger_effect.skill_range,
                    trigger_effect.skill_shape,
                    target_position,
                    target_size,
                    &mut monsters_still_alive,
                );
                skills_controller::apply_skill_effects(
                    statuses_store,
                    events_queue,
                    attacker,
                    &trigger_effect.trigger_id,
                    trigger_effect.skill_type,
                    trigger_effect.skill_range,
                    &trigger_effects,
                    &mut targets,
                    trigger_depth,
                    &mut attacker_marble_bags,
                )
            }
        };

        match attacker {
            CharacterId::Player => {
                game_data.player_state.character_state.marble_bags_skills = attacker_marble_bags
            }
            CharacterId::Monster(index) => {
                if let Some(state) = game_data.monster_states.get_mut(index) {
                    state.character_state.marble_bags_skills = attacker_marble_bags;
                }
            }
        }

        if applied && max_repeat > 1 {
            let owner = match owner_id {
                CharacterId::Player => &mut game_data.player_state.character_state,
                CharacterId::Monster(idx) => {
                    let Some(monster_state) = game_data.monster_states.get_mut(idx) else {
                        return;
                    };
                    &mut monster_state.character_state
                }
            };
            owner.repeated_skills.push(RepeatedSkillEffect {
                skill_id: trigger_effect.trigger_id.clone(),
                skill_type: trigger_effect.skill_type,
                targets_group: SkillTargetsGroup {
                    range: trigger_effect.skill_range,
                    target_type: Default::default(),
                    shape: trigger_effect.skill_shape,
                    target_dead: Default::default(),
                    repeat: trigger_effect.skill_repeat,
                    effects: trigger_effects,
                },
                max_repeat,
                amount_repeat: 1,
                elapsed_cooldown: Default::default(),
                already_hit: HashSet::from([target_id]),
            });
        }
    }
}

#[derive(Clone, Copy)]
enum StatusAggregate {
    Value,
    Duration,
    Stacks,
    Different,
}

fn aggregate_target_statuses(
    statuses_store: &StatusesStore,
    game_data: &GameInstanceData,
    target: CharacterId,
    status_filter: &StatStatusFilter,
    skill_type: &Option<SkillType>,
    aggregate: StatusAggregate,
) -> f64 {
    if let StatusAggregate::Different = aggregate {
        return game_data
            .character_state(target)
            .into_iter()
            .flat_map(|character_state| &character_state.statuses)
            .map(|(status_id, status_stacks)| {
                let (damage_type, debuff, tags, is_permanent) = statuses_store
                    .get(status_id)
                    .map(|status_specs| {
                        (
                            status_specs.damage_type,
                            status_specs.debuff,
                            status_specs.tags,
                            status_specs.is_permanent(),
                        )
                    })
                    .unwrap_or_default();

                status_stacks.iter().any(move |status_state| {
                    status_filter.is_match_with_status(
                        status_id,
                        damage_type,
                        debuff,
                        tags,
                        is_permanent,
                    ) && compare_options(&skill_type.as_ref(), &Some(&status_state.skill_type))
                }) as usize as f64
            })
            .sum();
    }

    game_data
        .character_state(target)
        .into_iter()
        .flat_map(|character_state| &character_state.statuses)
        .flat_map(|(status_id, status_stacks)| {
            let (damage_type, debuff, tags, is_permanent) = statuses_store
                .get(status_id)
                .map(|status_specs| {
                    (
                        status_specs.damage_type,
                        status_specs.debuff,
                        status_specs.tags,
                        status_specs.is_permanent(),
                    )
                })
                .unwrap_or_default();

            status_stacks
                .iter()
                .filter(move |status_state| {
                    status_filter.is_match_with_status(
                        status_id,
                        damage_type,
                        debuff,
                        tags,
                        is_permanent,
                    ) && compare_options(&skill_type.as_ref(), &Some(&status_state.skill_type))
                })
                .map(move |status_state| match aggregate {
                    StatusAggregate::Value => status_state.value.get(),
                    StatusAggregate::Duration => status_state.duration.get(),
                    StatusAggregate::Stacks => 1.0,
                    StatusAggregate::Different => 0.0,
                })
        })
        .sum()
}
