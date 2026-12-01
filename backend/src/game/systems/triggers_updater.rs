use shared::data::{
    character_status::StatusState,
    modifier::ModifiableValue,
    stat_effect::{StatEffect, StatType},
    trigger::{TriggerEffect, TriggerEffectModifier, TriggerEffectModifierSource},
};

use crate::game::{data::master_store::StatusesStore, systems::skills_updater};

pub fn compute_trigger_specs_effects<'a>(
    statuses_store: &StatusesStore,
    trigger_effect: &mut TriggerEffect,
    effects: impl Iterator<Item = &'a StatEffect> + Clone,
) {
    apply_trigger_skill_repeat(trigger_effect, effects.clone());
    compute_trigger_specs_effects_with_extra(
        statuses_store,
        trigger_effect,
        effects,
        std::iter::empty(),
    );
}

fn apply_trigger_skill_repeat<'a>(
    trigger_effect: &mut TriggerEffect,
    effects: impl Iterator<Item = &'a StatEffect>,
) {
    let mut repeat_modifier: ModifiableValue<f64> = 1.0.into();
    for effect in effects {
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
        trigger_effect.skill_repeat.value.min += (*repeat_modifier.base() as u8).saturating_sub(1);
        trigger_effect.skill_repeat.value.max += (*repeat_modifier.base() as u8).saturating_sub(1);

        trigger_effect.skill_repeat.value.min = (trigger_effect.skill_repeat.value.min as f64
            * *repeat_modifier
            / *repeat_modifier.base()) as u8;
        trigger_effect.skill_repeat.value.max = (trigger_effect.skill_repeat.value.max as f64
            * *repeat_modifier
            / *repeat_modifier.base()) as u8;
    }
}

pub fn compute_trigger_specs_effects_with_extra<'a, 'b>(
    statuses_store: &StatusesStore,
    trigger_effect: &mut TriggerEffect,
    effects: impl Iterator<Item = &'a StatEffect> + Clone,
    extra_effects: impl Iterator<Item = &'b StatEffect> + Clone,
) {
    apply_trigger_effect_modifiers(trigger_effect, effects.clone());
    apply_trigger_effect_modifiers(trigger_effect, extra_effects.clone());
    compute_trigger_skill_effects(statuses_store, trigger_effect, effects, extra_effects);
}

fn compute_trigger_skill_effects<'a, 'b>(
    statuses_store: &StatusesStore,
    trigger_effect: &mut TriggerEffect,
    effects: impl Iterator<Item = &'a StatEffect> + Clone,
    extra_effects: impl Iterator<Item = &'b StatEffect> + Clone,
) {
    for skill_effect in trigger_effect.effects.iter_mut() {
        skills_updater::compute_skill_specs_effect_with_extra(
            statuses_store,
            &trigger_effect.trigger_id,
            trigger_effect.skill_type,
            skill_effect,
            effects.clone(),
            extra_effects.clone(),
        );
    }
}

fn apply_trigger_effect_modifiers<'a>(
    trigger_effect: &mut TriggerEffect,
    effects: impl Iterator<Item = &'a StatEffect>,
) {
    for effect in effects {
        if let StatType::TriggerEffectModifier {
            stat,
            source,
            skill_filter,
        } = &effect.stat
            && skill_filter
                .is_match_with_skill(trigger_effect.skill_type, &trigger_effect.trigger_id)
        {
            trigger_effect.modifiers.push(TriggerEffectModifier {
                stat: *stat.clone(),
                modifier: effect.modifier,
                factor: effect.value,
                source: source.clone(),
                hidden: false,
            });
        }
    }
}

pub(super) fn compute_status_trigger_specs_effects<'a>(
    statuses_store: &StatusesStore,
    trigger_effect: &mut TriggerEffect,
    effects: impl Iterator<Item = &'a StatEffect> + Clone,
    status_stacks: &[StatusState],
) {
    // Apply first effects because they could add TriggerEffectModifiers
    apply_trigger_skill_repeat(trigger_effect, effects.clone());
    apply_trigger_effect_modifiers(trigger_effect, effects.clone());

    let stack_effects: Vec<_> = trigger_effect
        .modifiers
        .iter()
        .filter_map(|modifier| {
            let source_value = match &modifier.source {
                TriggerEffectModifierSource::TriggerStatusValue => {
                    status_stacks.iter().map(|stack| stack.value.get()).sum()
                }
                TriggerEffectModifierSource::TriggerStatusDuration => status_stacks
                    .iter()
                    .map(|stack| stack.duration.get() * 0.1)
                    .sum(),
                TriggerEffectModifierSource::TriggerStatusStacks { ignore_initial } => {
                    status_stacks.len().saturating_sub(*ignore_initial as usize) as f64
                }
                _ => return None,
            };

            (source_value > 0.0).then(|| StatEffect {
                stat: modifier.stat.clone(),
                modifier: modifier.modifier,
                value: source_value * modifier.factor,
                bypass_ignore: true,
            })
        })
        .collect();

    apply_trigger_skill_repeat(trigger_effect, stack_effects.iter());
    apply_trigger_effect_modifiers(trigger_effect, stack_effects.iter());

    compute_trigger_skill_effects(
        statuses_store,
        trigger_effect,
        effects,
        stack_effects.iter(),
    );
}
