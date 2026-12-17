use std::collections::HashSet;

use rand::{self, seq::IteratorRandom};

use shared::{
    computations::skill_cost_increase,
    constants::MAX_SKILL_LEVEL,
    data::{
        character::{CharacterId, MarbleBags},
        player::{PlayerResources, PlayerSkillUpgrade},
        rng::MarbleRollType,
        skill::{
            RepeatedSkillEffect, RestoreType, SkillEffect, SkillEffectType, SkillId, SkillRange,
            SkillRepeatTarget, SkillShape, SkillTargetsGroup, SkillType, TargetType,
        },
        stat_effect::DamageTypeMap,
        values::NonNegative,
    },
};

use crate::game::{
    data::{event::EventsQueue, master_store::StatusesStore},
    systems::{skills_updater, stats_updater},
    utils::{
        AnyAll,
        rng::{self, MarbleRollable, RngSeed, Rollable, flip_coin},
    },
};

use super::{characters_controller, characters_controller::Target};

/// Return remaining mana available
pub fn use_skill<'a>(
    statuses_store: &StatusesStore,
    events_queue: &mut EventsQueue,
    skill_index: usize,
    me: &mut Target<'a>,
    friends: &mut [Target<'a>],
    enemies: &mut [Target<'a>],
) -> NonNegative {
    let mana_available = characters_controller::mana_available(&me.1.0.character_attrs, me.1.1);
    if skill_index >= me.1.0.skills_specs.len() || skill_index >= me.1.1.skills_states.len() {
        return mana_available;
    }

    let skill_specs = me.1.0.skills_specs.get(skill_index).unwrap();
    {
        let skill_state = me.1.1.skills_states.get(skill_index).unwrap();
        if !skill_state.is_ready || mana_available.get() < skill_specs.mana_cost.get() {
            return mana_available;
        }
    }

    let mut applied = false;

    // Same seed for same amount of repeats
    let seed = rng::roll_seed();
    for targets_group in skill_specs.targets.iter() {
        let mut seed = seed.clone();
        applied |= apply_skill_on_targets(
            statuses_store,
            events_queue,
            &skill_specs.skill_id,
            skill_specs.skill_type,
            targets_group,
            me,
            friends,
            enemies,
            &mut seed,
        );
    }

    if applied {
        characters_controller::spend_mana(&me.1.0.character_attrs, me.1.1, *skill_specs.mana_cost);

        let skill_state = me.1.1.skills_states.get_mut(skill_index).unwrap();
        skill_state.just_triggered = true;
        skill_state.is_ready = false;
        skill_state.elapsed_cooldown = Default::default();
    }

    characters_controller::mana_available(&me.1.0.character_attrs, me.1.1)
}

#[allow(clippy::too_many_arguments)]
fn apply_skill_on_targets<'a>(
    statuses_store: &StatusesStore,
    events_queue: &mut EventsQueue,
    skill_id: &SkillId,
    skill_type: SkillType,
    targets_group: &SkillTargetsGroup,
    me: &mut Target<'a>,
    friends: &mut [Target<'a>],
    enemies: &mut [Target<'a>],
    seed: &mut RngSeed,
) -> bool {
    let max_repeat = targets_group.repeat.value.roll_with_seed(seed);

    if max_repeat == 0 {
        return false;
    }

    let character_hit = apply_repeated_skill_on_targets(
        statuses_store,
        events_queue,
        skill_id,
        skill_type,
        targets_group,
        me,
        friends,
        enemies,
        None,
    );

    match character_hit {
        Some(character_hit) => {
            if max_repeat > 1 {
                me.1.1.repeated_skills.push(RepeatedSkillEffect {
                    skill_id: skill_id.clone(),
                    skill_type,
                    targets_group: targets_group.clone(),
                    max_repeat,
                    amount_repeat: 1,
                    elapsed_cooldown: Default::default(),
                    already_hit: HashSet::from([character_hit]),
                });
            }
            true
        }
        None => false,
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_repeated_skill_on_targets<'a>(
    statuses_store: &StatusesStore,
    events_queue: &mut EventsQueue,
    skill_id: &SkillId,
    skill_type: SkillType,
    targets_group: &SkillTargetsGroup,
    me: &mut Target<'a>,
    friends: &mut [Target<'a>],
    enemies: &mut [Target<'a>],
    already_hit: Option<&HashSet<CharacterId>>,
) -> Option<CharacterId> {
    let attacker = me.0;
    let mut attacker_marble_bags = std::mem::take(&mut me.1.1.marble_bags_skills);

    let target_id = match targets_group.target_type {
        TargetType::Enemy => find_targets(
            targets_group,
            (
                me.1.0.character_static.position_x,
                me.1.0.character_static.position_y,
            ),
            enemies,
            already_hit,
        ),
        TargetType::Friend => find_targets(
            targets_group,
            (
                me.1.0.character_static.position_x,
                me.1.0.character_static.position_y,
            ),
            friends,
            already_hit,
        ),
        TargetType::Me => Some((me.0, vec![&mut *me])),
    }
    .and_then(|(main_target_id, mut targets)| {
        let applied = apply_skill_effects(
            statuses_store,
            events_queue,
            attacker,
            skill_id,
            skill_type,
            targets_group.range,
            &targets_group.effects,
            &mut targets,
            0,
            &mut attacker_marble_bags,
        );
        applied.then_some(main_target_id)
    });

    me.1.1.marble_bags_skills = attacker_marble_bags;
    target_id
}

fn find_targets<'a, 'b>(
    targets_group: &SkillTargetsGroup,
    me_position: (u8, u8),
    pre_targets: &'b mut [Target<'a>],
    already_hit: Option<&HashSet<CharacterId>>,
) -> Option<(CharacterId, Vec<&'b mut Target<'a>>)> {
    let (main_target_id, main_target_pos) =
        find_main_target(targets_group, me_position, pre_targets, already_hit)?;

    Some((
        main_target_id,
        find_sub_targets(
            targets_group.range,
            targets_group.shape,
            main_target_pos,
            (1, 1),
            pre_targets,
        ),
    ))
}

fn find_main_target<'a, 'b>(
    targets_group: &SkillTargetsGroup,
    me_position: (u8, u8),
    pre_targets: &'b mut [Target<'a>],
    already_hit: Option<&HashSet<CharacterId>>,
) -> Option<(CharacterId, (u8, u8))> {
    // Filter by alive status & already hit targets depending on repeat type
    let target_specs = pre_targets
        .iter()
        .filter(|(_, (_, state))| {
            targets_group.target_dead != (state.is_alive & (state.life.get() > 0.0))
        })
        .filter(|(id, _)| {
            already_hit
                .map(|already_hit| match targets_group.repeat.target {
                    SkillRepeatTarget::Any => true,
                    SkillRepeatTarget::Same => already_hit.is_empty() || already_hit.contains(id),
                    SkillRepeatTarget::Different => !already_hit.contains(id),
                })
                .unwrap_or(true)
        })
        .map(|(id, (specs, _))| (id, specs));

    // Pick closest/furthest target
    let available_positions = target_specs
        .clone()
        .map(|(_, specs)| specs.character_static.position_x.abs_diff(me_position.0));

    let main_target_distance = match targets_group.range {
        SkillRange::Melee => available_positions.min(),
        SkillRange::Distance => available_positions.max(),
        SkillRange::Any => available_positions.choose(&mut rand::rng()),
    };

    main_target_distance.and_then(|distance| {
        target_specs
            .clone()
            .filter(|(_, specs)| {
                specs.character_static.position_x.abs_diff(me_position.0) == distance
            })
            .choose(&mut rand::rng())
            .map(|(id, specs)| {
                let (x_size, y_size) = specs.character_static.size.get_xy_size();
                let dx = match targets_group.range {
                    SkillRange::Melee => 0,
                    SkillRange::Distance => x_size.saturating_sub(1) as u8,
                    SkillRange::Any => rng::random_range(1..=x_size)
                        .and_then(|v| v.checked_sub(1))
                        .unwrap_or(0) as u8,
                };
                let dy = rng::random_range(1..=y_size)
                    .and_then(|v| v.checked_sub(1))
                    .unwrap_or(0) as u8;
                (
                    *id,
                    (
                        specs.character_static.position_x + dx,
                        specs.character_static.position_y + dy,
                    ),
                )
            })
    })
}

pub fn find_sub_targets<'a, 'b>(
    skill_range: SkillRange,
    skill_shape: SkillShape,
    skill_position: (u8, u8),
    skill_size: (usize, usize),
    pre_targets: &'b mut [Target<'a>],
) -> Vec<&'b mut Target<'a>> {
    let skill_position = (skill_position.0 as i32, skill_position.1 as i32);
    let dx = match skill_range {
        SkillRange::Melee => 1,
        SkillRange::Distance => -1,
        SkillRange::Any => {
            if skill_position.0 <= 1 || (skill_position.0 == 2 && flip_coin()) {
                1
            } else {
                -1
            }
        }
    };

    // Check if the position is in AoE of skill
    let is_target_in_range = |pos: (i32, i32)| -> bool {
        match skill_shape {
            SkillShape::Single => pos == skill_position,
            SkillShape::Vertical2 => pos.0 == skill_position.0 && (pos.1 == 1 || pos.1 == 2),
            SkillShape::Horizontal2 => {
                (pos.0 == skill_position.0 || pos.0 == skill_position.0 + dx)
                    && pos.1 == skill_position.1
            }
            SkillShape::Horizontal3 => {
                (pos.0 == skill_position.0
                    || pos.0 == skill_position.0 + dx
                    || pos.0 == skill_position.0 + 2 * dx)
                    && pos.1 == skill_position.1
            }
            SkillShape::Square4 => {
                (pos.0 == skill_position.0 || pos.0 == skill_position.0 + dx)
                    && (pos.1 == 1 || pos.1 == 2)
            }
            SkillShape::All => true,
            SkillShape::Contact => {
                let x_dis = (pos.0 - skill_position.0)
                    .abs()
                    .min((pos.0 - skill_position.0 - skill_size.0 as i32 + 1).abs());
                let y_dis = (pos.1 - skill_position.1)
                    .abs()
                    .min((pos.1 - skill_position.1 - skill_size.1 as i32 + 1).abs());

                x_dis + y_dis == 1
            }
            SkillShape::Cross => {
                let x_dis = (pos.0 - skill_position.0).abs();
                let y_dis = (pos.1 - skill_position.1).abs();

                x_dis + y_dis == 1 || x_dis + y_dis == 0
            }
        }
    };

    pre_targets
        .iter_mut()
        .filter(|(_, (specs, _))| {
            let (x_size, y_size) = specs.character_static.size.get_xy_size();
            (0..x_size as i32)
                .flat_map(|x| (0..y_size as i32).map(move |y| (x, y)))
                .any(|(x, y)| {
                    is_target_in_range((
                        specs.character_static.position_x as i32 + x,
                        specs.character_static.position_y as i32 + y,
                    ))
                })
        })
        .collect()
}

/// Return whether the skill was applicable
#[allow(clippy::too_many_arguments)]
pub fn apply_skill_effects(
    statuses_store: &StatusesStore,
    events_queue: &mut EventsQueue,
    attacker: CharacterId,
    skill_id: &SkillId,
    skill_type: SkillType,
    range: SkillRange,
    skill_effects: &[SkillEffect],
    targets: &mut [&mut Target],
    trigger_depth: u8,
    attacker_marble_bags: &mut MarbleBags,
) -> bool {
    let seed = rng::roll_seed();

    if targets.is_empty() {
        return false;
    }

    if !targets.iter().any(|target| {
        skill_effects
            .iter()
            .any(|skill_effect| is_skill_effect_applicable_on_target(skill_effect, target))
    }) {
        return false;
    }

    for (target_index, target) in targets.iter_mut().enumerate().rev() {
        let mut seed = seed.clone();
        let mut succeed = true;

        // Only clone if more than one target
        let mut cloned_marble_bags = (target_index > 0).then(|| attacker_marble_bags.clone());
        let per_target_marble_bags = match cloned_marble_bags.as_mut() {
            Some(cloned_marble_bags) => cloned_marble_bags,
            None => &mut *attacker_marble_bags,
        };

        for skill_effect in skill_effects.iter() {
            if !succeed && !skill_effect.independent_application {
                continue;
            }

            let skill_effect = if skill_effect.conditional_modifiers.is_empty() {
                skill_effect
            } else {
                &apply_conditional_modifiers(
                    statuses_store,
                    target,
                    skill_effect,
                    skill_id,
                    skill_type,
                )
            };

            succeed = apply_skill_effect_on_target(
                statuses_store,
                events_queue,
                attacker,
                skill_type,
                range,
                skill_effect,
                target,
                skill_id,
                trigger_depth,
                &mut seed,
                per_target_marble_bags,
            ) || skill_effect.optional_application
        }
    }

    true
}

fn apply_conditional_modifiers(
    statuses_store: &StatusesStore,
    target: &mut Target,
    skill_effect: &SkillEffect,
    skill_id: &SkillId,
    skill_type: SkillType,
) -> SkillEffect {
    let mut new_skill_effect = skill_effect.clone();

    skills_updater::compute_skill_specs_effects(
        statuses_store,
        skill_id,
        skill_type,
        &mut new_skill_effect,
        stats_updater::compute_conditional_modifiers(
            statuses_store,
            &Default::default(),
            target.1.0,
            target.1.1,
            None,
            &skill_effect.conditional_modifiers,
        )
        .iter(),
    );

    new_skill_effect
}

fn is_skill_effect_applicable_on_target(skill_effect: &SkillEffect, target: &Target) -> bool {
    match &skill_effect.effect_type {
        SkillEffectType::WeaponEffect { .. } => {
            // Should already have been converted
            false
        }
        SkillEffectType::FlatDamage { .. } => target.1.1.is_alive,
        SkillEffectType::ApplyStatus {
            status_id,
            value,
            value_factor: _,
            stacks: _,
            duration,
            escalation,
            max_stacks,
            avoidable: _,
            evade_bypass: _,
            // damage_type: _,
            replace_on_value_only,
            computed_status_triggers: _,
        } => {
            let value = *value.max;
            let duration = *duration.unwrap_or_default().max;

            characters_controller::should_apply_status(
                target,
                status_id,
                value,
                duration,
                *escalation.unwrap_or_default(),
                max_stacks.map(|x| *x).unwrap_or_default(),
                *replace_on_value_only,
            )
        }
        SkillEffectType::RefreshStatus { .. } => {
            target.1.1.is_alive // TODO: Actually verify skills
        }
        SkillEffectType::Restore { restore_type, .. } => {
            target.1.1.is_alive
                && match restore_type {
                    RestoreType::Life => {
                        target.1.1.life.get() < target.1.0.character_attrs.max_life.get()
                    }
                    RestoreType::Mana => {
                        target.1.1.mana.get() < target.1.0.character_attrs.max_mana.get()
                    }
                }
        }
        SkillEffectType::Resurrect => !target.1.1.is_alive,
        SkillEffectType::Kill => target.1.1.is_alive,
        SkillEffectType::RefreshCooldown { .. } => {
            target.1.1.is_alive // TODO: Actually verify skills
        }
    }
}

/// Return if it did apply (like not blocked)
#[allow(clippy::too_many_arguments)]
fn apply_skill_effect_on_target(
    statuses_store: &StatusesStore,
    events_queue: &mut EventsQueue,
    attacker: CharacterId,
    skill_type: SkillType,
    range: SkillRange,
    skill_effect: &SkillEffect,
    target: &mut Target,
    skill_id: &str,
    trigger_depth: u8,
    seed: &mut RngSeed,
    attacker_marble_bags: &mut MarbleBags,
) -> bool {
    let Some(effect_type) =
        skills_updater::into_stat_skill_effect_type(statuses_store, &skill_effect.effect_type)
    else {
        return false;
    };
    if !(&skill_effect.success_chance).roll_with_marble_rolls(
        seed,
        attacker_marble_bags
            .entry(MarbleRollType::SuccessChance { effect_type })
            .or_default(),
    ) {
        return false;
    }

    // let skill_type = skill_effect.as_skill_type.unwrap_or(skill_type);

    match &skill_effect.effect_type {
        SkillEffectType::WeaponEffect { .. } => {
            // Should already have been converted
            false
        }
        SkillEffectType::FlatDamage {
            damage,
            crit_chance,
            crit_damage,
            unblockable,
            armor_penetration,
            block_bypass,
            damage_factors: _,
            item_slot,
        } => {
            let crit_marble_bag = attacker_marble_bags
                .entry(MarbleRollType::CritChance)
                .or_default();
            let is_crit = crit_chance.roll_with_marble_rolls(seed, crit_marble_bag);

            let damage: DamageTypeMap<_> = damage
                .iter()
                .map(|(damage_type, value)| {
                    let damage_marble_bag = attacker_marble_bags
                        .entry(MarbleRollType::Damage { damage_type })
                        .or_default();
                    (
                        damage_type,
                        (*value).roll_with_marble_rolls(seed, damage_marble_bag),
                    )
                })
                .collect();

            characters_controller::attack_character(
                events_queue,
                target,
                attacker,
                damage,
                skill_type,
                range,
                is_crit.then(|| **crit_damage),
                *unblockable,
                **block_bypass,
                *armor_penetration,
                skill_id,
                item_slot,
                trigger_depth,
            )
        }
        SkillEffectType::ApplyStatus {
            status_id,
            value,
            value_factor: _,
            stacks,
            duration,
            escalation,
            max_stacks,
            avoidable,
            evade_bypass,
            // damage_type,
            replace_on_value_only,
            computed_status_triggers: _,
        } => (0..**stacks).any_all(|_| {
            let value = value.roll_with_seed(seed);
            let duration = duration.unwrap_or_default().roll_with_seed(seed);

            if value.get() <= 0.0 {
                return false;
            }

            characters_controller::apply_status(
                statuses_store,
                events_queue,
                target,
                attacker,
                status_id,
                skill_type,
                value,
                duration,
                *escalation.unwrap_or_default(),
                max_stacks.map(|x| *x).unwrap_or_default(),
                avoidable.unwrap_or_default(),
                **evade_bypass,
                skill_id,
                trigger_depth,
                *replace_on_value_only,
            )
        }),
        SkillEffectType::RefreshStatus {
            status_filter,
            value,
            modifier,
        } => characters_controller::refresh_status_cooldown(
            statuses_store,
            target,
            status_filter,
            *value.roll_with_seed(seed),
            modifier,
        ),
        SkillEffectType::Restore {
            restore_type,
            value,
            modifier,
        } => characters_controller::restore_character(
            events_queue,
            target,
            attacker,
            *restore_type,
            value.roll_with_seed(seed),
            *modifier,
            skill_type,
            skill_id,
            trigger_depth,
        ),
        SkillEffectType::Resurrect => characters_controller::resuscitate_character(target),
        SkillEffectType::Kill => characters_controller::kill_character(target),
        SkillEffectType::RefreshCooldown {
            skill_filter,
            value,
            modifier,
        } => characters_controller::refresh_skills_cooldown(
            target,
            skill_filter,
            *value.roll_with_seed(seed),
            modifier,
        ),
    }
}

pub fn repeat_skills<'a>(
    statuses_store: &StatusesStore,
    events_queue: &mut EventsQueue,
    me: &mut Target<'a>,
    friends: &mut [Target<'a>],
    enemies: &mut [Target<'a>],
) {
    let mut repeated_skills = std::mem::take(&mut me.1.1.repeated_skills);
    repeated_skills.retain_mut(|repeated_skill| {
        repeat_skill(
            statuses_store,
            events_queue,
            repeated_skill,
            me,
            friends,
            enemies,
        )
    });
    me.1.1.repeated_skills = repeated_skills;
}

// Return whether the repeat effect is ended
fn repeat_skill<'a>(
    statuses_store: &StatusesStore,
    events_queue: &mut EventsQueue,
    repeated_skill_effect: &mut RepeatedSkillEffect,
    me: &mut Target<'a>,
    friends: &mut [Target<'a>],
    enemies: &mut [Target<'a>],
) -> bool {
    if repeated_skill_effect
        .targets_group
        .repeat
        .repeat_cooldown
        .get()
        > 0.0
        && repeated_skill_effect.elapsed_cooldown.get() < 1.0
    {
        return true;
    }

    let character_hit = apply_repeated_skill_on_targets(
        statuses_store,
        events_queue,
        &repeated_skill_effect.skill_id,
        repeated_skill_effect.skill_type,
        &repeated_skill_effect.targets_group,
        me,
        friends,
        enemies,
        Some(&repeated_skill_effect.already_hit),
    );

    if let Some(charater_hit) = character_hit {
        repeated_skill_effect.already_hit.insert(charater_hit);
    }

    repeated_skill_effect.elapsed_cooldown =
        (repeated_skill_effect.elapsed_cooldown.get() - 1.0).into();
    repeated_skill_effect.amount_repeat += 1;

    repeated_skill_effect.amount_repeat < repeated_skill_effect.max_repeat
}

pub fn level_up_skill(
    player_base_skill: &mut PlayerSkillUpgrade,
    player_resources: &mut PlayerResources,
) {
    if player_resources.gold.get() < player_base_skill.next_upgrade_cost.get()
        || player_base_skill.upgrade_level >= MAX_SKILL_LEVEL
    {
        return;
    }

    player_resources.gold -= player_base_skill.next_upgrade_cost;

    player_base_skill.upgrade_level += 1;
    player_base_skill.next_upgrade_cost = skill_cost_increase(player_base_skill);
}
