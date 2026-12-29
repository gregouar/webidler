use shared::{
    computations,
    constants::{ARMOR_FACTOR, PERMANENT_STATUS_DURATION},
    data::{
        character::{CharacterAttrs, CharacterId, CharacterSpecs, CharacterState},
        character_status::{StatusEffectType, StatusId, StatusState},
        item::ItemSlot,
        modifier::{BaseModifiableValue, ModifiableValue},
        rng::MarbleRollType,
        skill::{RestoreModifier, RestoreType, SkillRange, SkillType},
        stat_effect::{
            DamageType, DamageTypeMap, StatSkillFilter, StatStatusFilter, compare_options,
        },
        values::{Cooldown, Damage, Finite, NonNegative, Percent},
    },
};

use crate::game::{
    data::{
        event::{EventsQueue, GameEvent, HitEvent, RestoreEvent, StatusEvent},
        master_store::StatusesStore,
    },
    systems::statuses_controller,
    utils::rng::MarbleRollable,
};

pub type Target<'a> = (CharacterId, (&'a CharacterSpecs, &'a mut CharacterState));

/// Return whether the target was hurt
#[allow(clippy::too_many_arguments)]
pub fn attack_character(
    events_queue: &mut EventsQueue,
    target: &mut Target,
    attacker: CharacterId,
    mut damage: DamageTypeMap<ModifiableValue<Damage>>,
    skill_type: SkillType,
    range: SkillRange,
    crit_damage: Option<Damage>,
    unblockable: bool,
    block_bypass: Percent,
    armor_penetration: Percent,
    skill_id: &str,
    item_slot: &Option<ItemSlot>,
    trigger_depth: u8,
) -> bool {
    let (target_id, (target_specs, target_state)) = target;

    let is_blocked = if unblockable {
        false
    } else {
        target_specs
            .character_attrs
            .block
            .get(&skill_type)
            .map(|block| {
                block.roll_with_marble_bag(
                    target_state
                        .marble_bags_defensive
                        .entry(MarbleRollType::Block)
                        .or_default(),
                )
            })
            .unwrap_or_default()
    };

    if is_blocked {
        let block_factor = (target_specs.character_attrs.block_damage.get() as f64 * 0.01
            + block_bypass.get() as f64 * 0.01)
            .clamp(0.0, 1.0);
        for amount in damage.values_mut() {
            amount.base_mut(|base| base.multiply_value(block_factor));
        }
        target_state.just_blocked = true;
    }

    let is_hurt = damage_character(
        &target_specs.character_attrs,
        &mut target_state.life,
        &mut target_state.mana,
        &damage
            .iter()
            .map(|(damage_type, value)| (damage_type, **value))
            .collect(),
        skill_type,
        armor_penetration,
        crit_damage,
    );

    // Correct damage amount by crit factor for event registering
    if let Some(crit_damage) = crit_damage {
        let crit_factor = 1.0 + crit_damage.get() * 0.01;
        for amount in damage.values_mut() {
            amount.base_mut(|base| base.multiply_value(crit_factor));
        }
    }

    // Same for damage taken, to allow chaining damage taken
    // WARNING: Bleed double dip
    for (damage_type, amount) in damage.iter_mut() {
        let damage_taken = target_specs
            .character_attrs
            .damage_taken
            .get(&(skill_type, damage_type))
            .map(|x| **x)
            .unwrap_or(100.0.into())
            * 0.01;

        amount.base_mut(|base| base.multiply_value(damage_taken.get()));
    }

    if is_hurt {
        target_state.just_hurt = true;
        if crit_damage.is_some()
            && target_specs
                .character_attrs
                .crit_damage_taken
                .get(&skill_type)
                .map(|value| **value)
                .unwrap_or(100.0.into())
                .get()
                > 0.0
        {
            target_state.just_hurt_crit = true;
        }
    }

    // Couldn't find how to do this better

    events_queue.register_event(GameEvent::Hit(HitEvent {
        source: attacker,
        target: *target_id,
        skill_type,
        range,
        damage,
        crit_damage,
        is_blocked,
        is_hurt,
        skill_id: skill_id.into(),
        item_slot: *item_slot,
        trigger_depth,
    }));

    !is_blocked
}

pub fn damage_character(
    character_attrs: &CharacterAttrs,
    life: &mut NonNegative,
    mana: &mut NonNegative,
    damage: &DamageTypeMap<Damage>,
    skill_type: SkillType,
    armor_penetration: Percent,
    crit_damage: Option<Damage>,
) -> bool {
    let amount: f64 = damage
        .iter()
        .map(|(damage_type, amount)| {
            compute_damage(
                character_attrs,
                *amount,
                damage_type,
                skill_type,
                armor_penetration,
                crit_damage,
            )
            .get()
        })
        .sum();

    if amount <= 0.0 {
        return false;
    }

    let take_from_mana = mana
        .get()
        .min(amount * (character_attrs.take_from_mana_before_life.get() as f64 * 0.01));
    let take_from_life: f64 = amount - take_from_mana;

    *mana -= take_from_mana.into();
    *life -= take_from_life.into();

    amount > 0.0
}

pub fn compute_damage(
    character_attrs: &CharacterAttrs,
    amount: Damage,
    damage_type: DamageType,
    skill_type: SkillType,
    armor_penetration: Percent,
    crit_damage: Option<Damage>,
) -> Damage {
    let damage_taken = character_attrs
        .damage_taken
        .get(&(skill_type, damage_type))
        .map(|x| **x)
        .unwrap_or(100.0.into())
        * 0.01;

    let armor_factor = (1.0
        - computations::diminishing(
            character_attrs
                .armor
                .get(damage_type)
                .cloned()
                .unwrap_or_default()
                .get(),
            ARMOR_FACTOR,
        ) * (1.0 - armor_penetration.get() as f64 * 0.01))
        .max(0.0);

    let crit_factor = crit_damage
        .map(|crit_damage| {
            let crit_damage_taken = character_attrs
                .crit_damage_taken
                .get(&skill_type)
                .map(|value| **value)
                .unwrap_or(100.0.into());

            1.0 + (crit_damage * crit_damage_taken.get() * 0.0001).get()
        })
        .unwrap_or(1.0);

    damage_taken * armor_factor * crit_factor * amount.get()
}

#[allow(clippy::too_many_arguments)]
pub fn restore_character(
    events_queue: &mut EventsQueue,
    target: &mut Target,
    attacker: CharacterId,
    restore_type: RestoreType,
    amount: ModifiableValue<NonNegative>,
    modifier: RestoreModifier,
    skill_type: SkillType,
    skill_id: &str,
    trigger_depth: u8,
) -> bool {
    let (applied, value) =
        regenerate_character(target, restore_type, amount.get().into(), modifier);

    if applied {
        events_queue.register_event(GameEvent::Restored(RestoreEvent {
            source: attacker,
            target: target.0,
            skill_type,
            skill_id: skill_id.into(),
            trigger_depth,
            restore_type,
            value: value.get().into(),
        }));
    }

    applied
}

pub fn regenerate_character(
    target: &mut Target,
    restore_type: RestoreType,
    amount: Finite,
    modifier: RestoreModifier,
) -> (bool, Finite) {
    let (_, (target_specs, target_state)) = target;

    if !target_state.is_alive {
        return Default::default();
    }

    let factor = match modifier {
        RestoreModifier::Percent => match restore_type {
            RestoreType::Life => target_specs.character_attrs.max_life.get() * 0.01,
            RestoreType::Mana => target_specs.character_attrs.max_mana.get() * 0.01,
        },
        RestoreModifier::Flat => 1.0,
    };

    let amount = amount * factor;
    match restore_type {
        RestoreType::Life => {
            let max_life = target_specs.character_attrs.max_life.get();
            let capped_amount = amount.get().min(max_life - target_state.life.get());
            if capped_amount != 0.0 {
                target_state.life = (target_state.life.get() + capped_amount).into();
                (true, capped_amount.into())
            } else {
                Default::default()
            }
        }
        RestoreType::Mana => {
            let max_mana = target_specs.character_attrs.max_mana.get();
            let capped_amount = amount.get().min(max_mana - target_state.mana.get());
            if capped_amount != 0.0 {
                target_state.mana = (target_state.mana.get() + capped_amount).into();
                (true, capped_amount.into())
            } else {
                Default::default()
            }
        }
    }
}

pub fn resuscitate_character(target: &mut Target) -> bool {
    let (_, (target_specs, target_state)) = target;
    if target_state.is_alive {
        return false;
    }

    target_state.is_alive = true;
    target_state.life = target_specs.character_attrs.max_life.get().into();
    target_state.resurrected = true;
    target_state.statuses.clear();

    true
}

pub fn kill_character(target: &mut Target) -> bool {
    let (_, (_, target_state)) = target;
    target_state.life = 0.0.into();
    target_state.mana = 0.0.into();

    true
}

pub fn refresh_skills_cooldown(
    target: &mut Target,
    skill_filter: &StatSkillFilter,
    amount: Finite,
    modifier: &RestoreModifier,
) -> bool {
    let mut refreshed = false;
    for (skill_specs, skill_state) in target
        .1
        .0
        .skills_specs
        .iter()
        .zip(target.1.1.skills_states.iter_mut())
    {
        if skill_filter.is_match_with_skill(skill_specs.skill_type, &skill_specs.skill_id) {
            match modifier {
                RestoreModifier::Flat => {
                    skill_state.elapsed_cooldown +=
                        Cooldown(amount.get() / skill_specs.cooldown.get())
                }
                RestoreModifier::Percent => {
                    skill_state.elapsed_cooldown += Cooldown(amount.get() * 0.01)
                }
            }
            refreshed = true;
        }
    }

    refreshed
}

#[allow(clippy::too_many_arguments)]
pub fn should_apply_status(
    target: &Target,
    // status_specs: &StatusSpecs,
    status_id: &StatusId,
    // skill_type: SkillType,
    value: Damage,
    duration: NonNegative,
    escalation: NonNegative,
    max_stacks: u8,
    replace_on_value_only: bool,
) -> bool {
    let (_, (_, target_state)) = target;

    if duration.get() <= 1.0 || !target_state.is_alive {
        return false;
    }

    if value.get() <= 0.0 {
        return false;
    }

    // TODO: Smarter later?
    if max_stacks > 1 {
        return true;
    }

    // TODO: This is to still allow casting PC or whatever to register event
    // for triggers. Is there any better solution?
    if !replace_on_value_only {
        return true;
    }

    target_state
        .statuses
        .get(status_id)
        .map(|cur_status_states| {
            cur_status_states.iter().any(|cur_status_state| {
                compute_effect_weight(value, duration, duration, escalation, replace_on_value_only)
                    > compute_effect_weight(
                        cur_status_state.base_value,
                        cur_status_state.duration,
                        cur_status_state.max_duration,
                        cur_status_state.escalation,
                        replace_on_value_only,
                    )
            })
        })
        .unwrap_or(true)
}

#[allow(clippy::too_many_arguments)]
pub fn apply_status(
    statuses_store: &StatusesStore,
    events_queue: &mut EventsQueue,
    target: &mut Target,
    attacker: CharacterId,
    status_id: &StatusId,
    skill_type: SkillType,
    mut value: ModifiableValue<Damage>,
    mut duration: ModifiableValue<NonNegative>,
    escalation: NonNegative,
    max_stacks: u8,
    avoidable: bool,
    evade_bypass: Percent,
    skill_id: &str,
    trigger_depth: u8,
    replace_on_value_only: bool,
) -> bool {
    let (target_id, (target_specs, target_state)) = target;
    let status_id = statuses_store.id_with_key(status_id.clone());
    let Some(status_specs) = statuses_store.get(&status_id) else {
        return false;
    };

    let is_stun = status_id == "stun";

    let status_resistance: f64 = target_specs
        .character_attrs
        .status_resistances
        .iter()
        .filter_map(|((res_status_tag, res_status_id), resistance)| {
            (compare_options(&res_status_id.as_ref(), &Some(&status_id))
                && res_status_tag.is_none_or(|tag| status_specs.tags.contains(tag)))
            .then_some(resistance.get() as f64)
        })
        .sum();

    let factor = (1.0 - status_resistance * 0.01).clamp(0.0, 1.0);
    // let duration = duration * factor;
    // (*duration.base_mut()) = duration.base().multiply_value(factor);
    duration.base_mut(|base| base.multiply_value(factor));

    if duration.get() <= 1.0 || !target_state.is_alive {
        return false;
    }

    let is_evaded = if let Some(damage_type) = status_specs.damage_type
        && avoidable
    {
        target_specs
            .character_attrs
            .evade
            .get(damage_type)
            .map(|evade| {
                evade.roll_with_marble_bag(
                    target_state
                        .marble_bags_defensive
                        .entry(MarbleRollType::Evade)
                        .or_default(),
                )
            })
            .unwrap_or_default()
    } else {
        false
    };

    if is_evaded {
        target_state.just_evaded = true;
    }

    let evade_factor = if is_evaded {
        (target_specs.character_attrs.evade_damage.get() as f64 * 0.01
            + evade_bypass.get() as f64 * 0.01)
            .clamp(0.0, 1.0)
    } else {
        1.0
    };

    // let value = value * evade_factor;
    // *value.base_mut() = value.base() * evade_factor;
    value.base_mut(|base| base.multiply_value(evade_factor));

    let try_apply = value.get() > 0.0;
    let mut applied = try_apply;

    let status_stacks = target_state
        .statuses
        .entry(status_id.clone())
        .or_insert(Vec::with_capacity(max_stacks as usize));

    let was_max_stacks = status_stacks.len() >= max_stacks as usize;

    if try_apply {
        if status_stacks.len() < max_stacks as usize {
            status_stacks.push(statuses_controller::initialize_status_state(
                attacker, *value, *duration, escalation,
            ));
        } else if let Some((weakest_status_state, weakest_weight)) =
            weakest_status_stack(status_stacks, replace_on_value_only)
            && compute_effect_weight(
                *value,
                *duration,
                *duration,
                escalation,
                replace_on_value_only,
            ) > weakest_weight
        {
            weakest_status_state.owner = attacker;
            weakest_status_state.base_value = *value;
            weakest_status_state.value = *value;
            weakest_status_state.duration = *duration;
            weakest_status_state.escalation = escalation;
            weakest_status_state.max_duration = *duration;
        } else {
            applied = false;
        }
    }

    // Still register event to trigger on applied effects (even if not replacing old value)
    events_queue.register_event(GameEvent::StatusApplied(StatusEvent {
        source: attacker,
        target: *target_id,
        skill_type,
        status_id,
        damage_type: status_specs.damage_type,
        debuff: status_specs.debuff,
        tags: status_specs.tags,
        value,
        duration,
        stacks: status_stacks.len(),
        is_evaded,
        is_max_stacks: status_stacks.len() >= max_stacks as usize && !was_max_stacks,
        skill_id: skill_id.into(),
        trigger_depth,
    }));

    if !applied {
        return false;
    }

    if status_specs.effects.iter().any(|status_effect| {
        matches!(
            status_effect.status_effect_type,
            StatusEffectType::StatModifier { .. } | StatusEffectType::Trigger { .. }
        )
    }) {
        target_state.dirty_specs = true;
    }

    let stun_lockout = *target_specs.character_attrs.stun_lockout;
    if is_stun && stun_lockout.get() > 0.0 {
        apply_status(
            statuses_store,
            events_queue,
            target,
            attacker,
            &"stun_lockout".into(), //This feels moronic
            SkillType::Other,
            Damage(100.0).into(),
            (*duration + stun_lockout).into(),
            0.0.into(),
            1,
            false,
            Default::default(),
            "stun_lockout",
            0,
            false,
        );
    }

    applied
}

fn compute_effect_weight(
    value: Damage,
    duration: NonNegative,
    max_duration: NonNegative,
    escalation: NonNegative,
    value_only: bool,
) -> f64 {
    let value = value.get() * (1.0 + escalation.get() * 0.01 * max_duration.get() * 0.1) + 1.0;
    if value_only {
        if duration.get() < 2.0 {
            value * 0.1
        } else {
            value
        }
    } else {
        value * duration.get().min(9999.0)
    }
}

fn weakest_status_stack(
    status_stacks: &mut [StatusState],
    value_only: bool,
) -> Option<(&mut StatusState, f64)> {
    status_stacks
        .iter_mut()
        .map(|status_state| {
            let weight = compute_effect_weight(
                status_state.base_value,
                status_state.duration,
                status_state.max_duration,
                status_state.escalation,
                value_only,
            );
            (status_state, weight)
        })
        .min_by(|(_, left_weight), (_, right_weight)| left_weight.total_cmp(right_weight))
}

pub fn refresh_status_cooldown(
    statuses_store: &StatusesStore,
    target: &mut Target,
    status_filter: &StatStatusFilter,
    amount: Finite,
    modifier: &RestoreModifier,
) -> bool {
    let mut refreshed = false;

    for (status_id, status_stacks) in target.1.1.statuses.iter_mut() {
        let Some(status_specs) = statuses_store.get(status_id) else {
            continue;
        };

        if !status_filter.is_match_with_status(
            status_id,
            status_specs.damage_type,
            status_specs.debuff,
            status_specs.tags,
            status_specs.is_permanent(),
        ) {
            continue;
        }

        for status_state in status_stacks.iter_mut() {
            if status_state.duration.get() >= PERMANENT_STATUS_DURATION {
                continue;
            }

            status_state.duration = (status_state.duration.get()
                + match modifier {
                    RestoreModifier::Flat => amount.get(),
                    RestoreModifier::Percent => {
                        status_state.max_duration.get() * amount.get() * 0.01
                    }
                })
            .into();
            if status_state.duration.get() > status_state.max_duration.get() {
                status_state.duration = status_state.max_duration;
            }
            refreshed = true;
        }
    }

    refreshed
}

pub fn mana_available(
    character_attrs: &CharacterAttrs,
    character_state: &CharacterState,
) -> NonNegative {
    if character_attrs.take_from_life_before_mana.get() > 0.0 {
        character_state.mana + (character_state.life.get() - 1.0).max(0.0).into()
    } else {
        character_state.mana
    }
}

pub fn spend_mana(
    character_attrs: &CharacterAttrs,
    character_state: &mut CharacterState,
    amount: NonNegative,
) {
    let take_from_life = (character_state.life.get() - 1.0)
        .max(0.0)
        .min(amount.get() * (character_attrs.take_from_life_before_mana.get() as f64 * 0.01));
    let take_from_mana = amount.get() - take_from_life;

    character_state.life -= take_from_life.into();
    character_state.mana -= take_from_mana.into();
}

pub fn reset_statuses(
    statuses_store: &StatusesStore,
    character_state: &mut CharacterState,
    debuff: bool,
) {
    character_state.statuses.retain(|status_id, _| {
        statuses_store
            .get(status_id)
            .map(|status_specs| status_specs.debuff != debuff)
            .unwrap_or_default()
    });
}
