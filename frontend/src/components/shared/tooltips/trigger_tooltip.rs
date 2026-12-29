use itertools::Itertools;
use leptos::prelude::*;

use shared::data::{
    chance::ChanceRange,
    conditional_modifier::Condition,
    modifier::{ModifiableValue, Modifier},
    skill::{SkillEffect, SkillEffectType, SkillRange, SkillShape, SkillType, TargetType},
    stat_effect::{
        StatEffect, StatSkillEffectType, StatSkillFilter, StatStatusFilter, StatType,
        StatusDamageType, compare_options,
    },
    trigger::{
        DamageTrigger, EventTrigger, HitTrigger, KillTrigger, RestoreTrigger, StatusTrigger,
        TriggerEffectModifier, TriggerEffectModifierSource, TriggerSpecs, TriggerTarget,
    },
    values::Damage,
};

use crate::components::{
    data_context::DataContext,
    shared::tooltips::{
        conditions_tooltip,
        effects_tooltip::{
            self, damage_type_str, format_stat, skill_status_filter_str, status_type_value_str,
        },
        item_tooltip,
        skill_tooltip::{self, EffectLi, shape_str, skill_type_str},
    },
    ui::number::format_number,
};

pub fn format_trigger(
    trigger: TriggerSpecs,
    show_details: bool,
    // effects_map: Option<&EffectsMap>,
    trigger_status_name: Option<&str>,
    trigger_status_value: Option<&ChanceRange<ModifiableValue<Damage>>>,
) -> impl IntoView + use<> {
    format_triggers(
        vec![trigger],
        show_details,
        trigger_status_name,
        trigger_status_value,
    )
}

pub fn format_triggers(
    triggers: Vec<TriggerSpecs>,
    show_details: bool,
    trigger_status_name: Option<&str>,
    trigger_status_value: Option<&ChanceRange<ModifiableValue<Damage>>>,
) -> impl IntoView + use<> {
    let trigger_events = triggers
        .iter()
        .map(|trigger| format_trigger_event(&trigger.trigger))
        .unique()
        .join(" or ");
    let trigger = triggers
        .into_iter()
        .next()
        .expect("format_triggers requires at least one trigger");

    if trigger
        .description
        .as_ref()
        .map(|description| description.is_empty())
        .unwrap_or_default()
    {
        return view! { "" }.into_any();
    }

    let triggering_status = if let EventTrigger::OnApplyStatus(ref status_trigger) = trigger.trigger
    {
        Some(status_trigger)
    } else {
        None
    };

    let formatted_modifiers = format_extra_trigger_modifiers(
        &trigger.trigger_effect.modifiers,
        &trigger.trigger_effect.effects,
    );

    let effects = trigger
        .trigger_effect
        .effects
        .into_iter()
        .filter_map(|skill_effect| {
            skill_tooltip::format_skill_effect(
                skill_effect,
                trigger.trigger_effect.target == TriggerTarget::Me,
                Some(&trigger.trigger_effect.modifiers),
                trigger_status_name,
                trigger_status_value,
                triggering_status,
            )
        })
        .collect::<Vec<_>>();

    if effects.is_empty() {
        return view! {}.into_any();
    }

    let details_infos = show_details.then(|| {
        format!(
            "{}{}",
            if trigger.trigger_effect.skill_type != SkillType::Other {
                format!(
                    "  ·  {}",
                    skill_type_str(Some(trigger.trigger_effect.skill_type)).trim()
                )
            } else {
                "".to_string()
            },
            if trigger.trigger_effect.target != TriggerTarget::Enemy {
                format!("  ·  {}", trigger_target_str(trigger.trigger_effect.target),)
            } else {
                "".to_string()
            }
        )
    });

    let shape_infos = (trigger.trigger_effect.skill_shape != SkillShape::Single
        || trigger.trigger_effect.target == TriggerTarget::Enemy)
        .then(|| {
            format!(
                ", targeting {}{}",
                shape_str(trigger.trigger_effect.skill_shape),
                if trigger.trigger_effect.target == TriggerTarget::Enemy {
                    " Enemy"
                } else {
                    ""
                }
            )
        });

    let repeat_infos = (trigger.trigger_effect.skill_repeat.value.max > 1).then(|| {
        format!(
            ", {}",
            skill_tooltip::repeat_str(&trigger.trigger_effect.skill_repeat)
        )
    });

    view! {
        <EffectLi>
            <ul class="list-none">
                <EffectLi>
                    // {name_str}
                    {trigger_events} {shape_infos} {repeat_infos}
                    <span class="text-zinc-400">{details_infos}</span>":"
                </EffectLi>
                <EffectLi>
                    <ul class="list-none xl:space-y-1">
                        {trigger
                            .description
                            .map(|description| {
                                view! { <EffectLi>{description}</EffectLi> }.into_any()
                            })
                            .unwrap_or(
                                view! {
                                    {effects}
                                    {formatted_modifiers}
                                }
                                    .into_any(),
                            )}
                    </ul>
                </EffectLi>
            </ul>
        </EffectLi>
    }
    .into_any()
}

pub fn get_trigger_modifier_value(
    modifier: &TriggerEffectModifier,
    factor: Option<f64>,
    trigger_status_value: Option<&ChanceRange<ModifiableValue<Damage>>>,
) -> Option<ChanceRange<ModifiableValue<f64>>> {
    if let TriggerEffectModifierSource::TriggerStatusValue = modifier.source
        && let Some(trigger_status_value) = trigger_status_value
        && trigger_status_value.max.get() > 0.0
    {
        let factor = modifier.factor * factor.unwrap_or(1.0);
        return Some(ChanceRange {
            min: (trigger_status_value.min.get() * factor).into(),
            max: (trigger_status_value.max.get() * factor).into(),
            lucky_chance: trigger_status_value.lucky_chance,
        });
    }

    None
}

pub fn format_trigger_modifier(
    modifier: Option<&TriggerEffectModifier>,
    suffix: &'static str,
    factor: Option<f64>,
    value_color: Option<&str>,
    trigger_status_name: Option<&str>,
    trigger_status_value: Option<&ChanceRange<ModifiableValue<Damage>>>,
    triggering_status: Option<&StatusTrigger>,
) -> Option<impl IntoView + use<>> {
    modifier.and_then(|modifier| {
        if modifier.hidden {
            return None;
        }

        if let Some(trigger_modifier_value) =
            get_trigger_modifier_value(modifier, factor, trigger_status_value)
        {
            return Some(
                view! {
                    <span class=format!(
                        "font-semibold {}",
                        value_color.unwrap_or_default(),
                    )>{skill_tooltip::format_min_max(trigger_modifier_value)}</span>
                }
                .into_any(),
            );
        }

        let factor = modifier.factor * factor.unwrap_or(1.0);
        let factor_str = (factor != 1.0).then(|| {
            let factor_str = match modifier.modifier {
                Modifier::Increased | Modifier::More => format_number(factor),
                Modifier::Flat => format_number(100.0 * factor),
            };
            view! {
                <span class="font-semibold">{factor_str}"%"</span>
                " of "
            }
        });
        Some(view! {
            {factor_str}
            {trigger_modifier_source_str(&modifier.source, trigger_status_name, triggering_status)}
            {suffix}
        }
        .into_any())
    })
}

pub fn format_trigger_modifier_per(source: &TriggerEffectModifierSource) -> String {
    if let TriggerEffectModifierSource::HitCrit = source {
        " on Critical Hit".to_string()
    } else {
        format!(" per {}", trigger_modifier_source_str(source, None, None))
    }
}

fn into_stat_skill_effect_type(value: &SkillEffectType) -> Option<StatSkillEffectType> {
    let data_context: DataContext = expect_context();
    let statuses_store = data_context.statuses_specs.read_untracked();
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
                    status_tag: None,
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

pub fn format_extra_trigger_modifiers(
    modifiers: &[TriggerEffectModifier],
    trigger_effects: &[SkillEffect],
) -> impl IntoView + use<> {
    let modifiers_str: Vec<_> = modifiers
        .iter()
        .filter(|modifier| !modifier.hidden)
        .filter(|modifier| match &modifier.stat {
            StatType::Damage { .. } => modifier.modifier == Modifier::Increased ||modifier.modifier ==  Modifier::More,
            StatType::StatusDuration { .. } => modifier.modifier == Modifier::Increased,
            StatType::StatusPower { .. } => modifier.modifier == Modifier::Increased,
            StatType::Restore { .. } => modifier.modifier == Modifier::Increased,
            StatType::SuccessChance { effect_type, .. } => {
                    trigger_effects.iter().any(|trigger_effect| {
                        compare_options(effect_type,&into_stat_skill_effect_type(&trigger_effect.effect_type))
                    })
            }
            _ => true,
        })
        .map(|modifier| {
            let stat_effect = StatEffect {
                stat: modifier.stat.clone(),
                modifier: modifier.modifier,
                value: modifier.factor,
                bypass_ignore: false,
            };
            view! { <li>{format_stat(&stat_effect)} {format_trigger_modifier_per(&modifier.source)}</li> }
                .into_any()
        })
        .collect();

    view! { <ul>{modifiers_str}</ul> }
}

pub fn trigger_modifier_source_str(
    modifier_source: &TriggerEffectModifierSource,
    trigger_status_name: Option<&str>,
    triggering_status: Option<&StatusTrigger>,
) -> String {
    let data_context: DataContext = expect_context();
    match modifier_source {
        TriggerEffectModifierSource::HitDamage(damage_type) => {
            format!("{}Hit Damage", damage_type_str(*damage_type))
        }
        TriggerEffectModifierSource::HitCrit => "Critical".to_string(),
        TriggerEffectModifierSource::HitCritDamage => "Critical Hit Damage Modifier".to_string(),
        TriggerEffectModifierSource::AreaLevel => "Area Power Level".to_string(),
        TriggerEffectModifierSource::TargetStatusValue { status_filter } => {
            status_type_value_str(status_filter)
        }
        TriggerEffectModifierSource::TargetStatusDuration { status_filter } => {
            format!(
                "{} Duration",
                effects_tooltip::status_filter_name(status_filter, false),
            )
        }
        TriggerEffectModifierSource::TargetStatusStacks {
            status_filter,
            different,
        } => {
            if *different {
                format!(
                    "Different {}",
                    effects_tooltip::status_filter_name(status_filter, false),
                )
            } else {
                format!(
                    "{} Stack",
                    effects_tooltip::status_filter_name(status_filter, false),
                )
            }
        }
        TriggerEffectModifierSource::RestoreValue => "Restored Amount".to_string(),
        TriggerEffectModifierSource::TriggeringStatusDuration => {
            format!(
                "{} Duration",
                format_triggering_status_str(triggering_status)
            )
        }
        TriggerEffectModifierSource::TriggeringStatusValue => {
            let value_str = if triggering_status
                .map(|status_trigger| {
                    status_trigger.status_filter.damage_type.is_some()
                        || status_trigger
                            .status_filter
                            .status_id
                            .as_ref()
                            .and_then(|status_id| {
                                data_context
                                    .statuses_specs
                                    .read_untracked()
                                    .get(status_id)
                                    .map(|status_specs| status_specs.damage_type.is_some())
                            })
                            .unwrap_or_default()
                })
                .unwrap_or_default()
            {
                "Damage"
            } else {
                "Value"
            };
            format!(
                "{} {}",
                format_triggering_status_str(triggering_status),
                value_str
            )
        }
        TriggerEffectModifierSource::TriggeringStatusStacks { ignore_initial: _ } => {
            format!("{} Stack", format_triggering_status_str(triggering_status))
        }
        TriggerEffectModifierSource::TriggerStatusDuration => match trigger_status_name {
            Some(trigger_status_name) => format!("{} Duration", trigger_status_name),
            None => "Status Duration".to_string(),
        },
        TriggerEffectModifierSource::TriggerStatusValue => match trigger_status_name {
            Some(trigger_status_name) => format!("{} Value", trigger_status_name),
            None => "Status Value".to_string(),
        },
        TriggerEffectModifierSource::TriggerStatusStacks { ignore_initial: _ } => {
            match trigger_status_name {
                Some(trigger_status_name) => format!("{} Stack", trigger_status_name),
                None => "Stack".to_string(),
            }
        }
    }
}

fn format_triggering_status_str(triggering_status: Option<&StatusTrigger>) -> String {
    match triggering_status {
        Some(status_trigger) => skill_status_filter_str(
            &StatSkillFilter {
                skill_type: status_trigger.skill_type,
                ..Default::default()
            },
            &status_trigger.status_filter,
            false,
        ),
        None => "Triggering Status".into(),
    }
}

fn format_trigger_event(event_trigger: &EventTrigger) -> String {
    match event_trigger {
        EventTrigger::OnHit(hit_trigger) => format!(
            "On {}{}",
            format_hit_trigger(hit_trigger),
            format_target_conditions(&hit_trigger.conditions, " against ", " Enemies")
        ),
        EventTrigger::OnTakeHit(hit_trigger) => match hit_trigger.is_blocked {
            Some(true) => format!("On {}Block", format_blocked_hit_trigger(hit_trigger)),
            _ => {
                format!(
                    "On {} Taken{}",
                    format_hit_trigger(hit_trigger),
                    format_target_conditions(&hit_trigger.conditions, " when ", "")
                )
            }
        },
        EventTrigger::OnTakeDamage(damage_trigger) => {
            format!("On {}", format_damage_trigger(damage_trigger))
        }
        EventTrigger::OnKill(kill_trigger) => format_kill_trigger(kill_trigger),
        EventTrigger::OnWaveCompleted => "At the end of each Wave completed".to_string(),
        EventTrigger::OnThreatIncreased => "On Threat increase".to_string(),
        EventTrigger::OnDeath(target_type) => {
            format!("On {}Death", format_target_type(target_type))
        }
        EventTrigger::OnApplyStatus(status_trigger) => {
            if status_trigger.is_max_stacks == Some(true) {
                format!(
                    "On Reaching maximum Stacks of {}",
                    format_status_trigger(status_trigger)
                )
            } else {
                format!(
                    "On Applying {}{}",
                    format_status_trigger(status_trigger),
                    format_target_conditions(&status_trigger.conditions, " against ", " Enemies")
                )
            }
        }
        EventTrigger::OnReceiveStatus(status_trigger) => {
            let event = match status_trigger.is_evaded {
                Some(true) => match (&status_trigger.skill_type, &status_trigger.status_filter) {
                    (None, status_filter)
                        if status_filter.status_id.is_none()
                            && status_filter.damage_type.is_none() =>
                    {
                        "On Evade".to_string()
                    }
                    _ => format!("On Evaded {}", format_status_trigger(status_trigger)),
                },
                _ if status_trigger
                    .conditions
                    .iter()
                    .any(|c| matches!(c, Condition::TriggerWouldKill { .. })) =>
                {
                    format!(
                        "If {} would Kill the target",
                        format_status_trigger(status_trigger)
                    )
                }
                _ if status_trigger.is_max_stacks == Some(true) => format!(
                    "On Reaching maximum Stacks of {}",
                    format_status_trigger(status_trigger)
                ),
                _ => match &status_trigger.skill_type {
                    Some(SkillType::Blessing) => "On Blessed".into(),
                    Some(SkillType::Curse) => "On Cursed".into(),
                    _ => format!("On Affected by {}", format_status_trigger(status_trigger)),
                },
            };
            event + &format_target_conditions(&status_trigger.conditions, "", "")
        }
        EventTrigger::OnRestored(restore_trigger) => format_restore_trigger(restore_trigger),
        EventTrigger::OnTick(tick_trigger) => {
            format!(
                "Every {:.1} seconds{}",
                0.1 * tick_trigger.tick_interval as f64,
                format_target_conditions(&tick_trigger.conditions, " when ", "")
            )
        }
    }
}

fn format_hit_trigger(hit_trigger: &HitTrigger) -> String {
    let data_context: DataContext = expect_context();

    let skills_str = hit_trigger
        .skill_filter
        .skill_id
        .as_ref()
        .map(|skill_id| format!(" with {}", data_context.skill_name(skill_id)));

    let item_slot_str = hit_trigger
        .item_slot
        .map(|item_slot| format!(" with {}", item_tooltip::item_slot_str(item_slot)));

    format!(
        "{}{}{}{}{}{}Hit{}{}",
        hurt_str(hit_trigger.is_hurt),
        blocked_str(hit_trigger.is_blocked),
        critical_str(hit_trigger.is_crit),
        range_str(hit_trigger.range),
        skill_type_str(hit_trigger.skill_filter.skill_type),
        damage_type_str(hit_trigger.damage_type),
        skills_str.unwrap_or_default(),
        item_slot_str.unwrap_or_default(),
    )
}

fn format_damage_trigger(damage_trigger: &DamageTrigger) -> String {
    let DamageTrigger {
        skill_type,
        damage_type,
    } = damage_trigger;
    format!(
        "Taking {}{}Damage",
        skill_type_str(*skill_type),
        damage_type_str(*damage_type)
    )
}

fn format_target_conditions(
    conditions: &[Condition],
    prefix: &'static str,
    middlefix: &'static str,
) -> String {
    if conditions.is_empty() {
        "".into()
    } else {
        format!(
            "{}{}{}{}",
            prefix,
            conditions_tooltip::format_skill_modifier_conditions_pre(conditions, "").trim(),
            middlefix,
            conditions_tooltip::format_skill_modifier_conditions_post(conditions, "", "")
        )
    }
}

fn format_blocked_hit_trigger(hit_trigger: &HitTrigger) -> String {
    format!(
        "{}{}{}{}",
        critical_str(hit_trigger.is_crit),
        range_str(hit_trigger.range),
        skill_type_str(hit_trigger.skill_filter.skill_type),
        damage_type_str(hit_trigger.damage_type),
    )
}

fn format_status_trigger(status_trigger: &StatusTrigger) -> String {
    format!(
        "{}{}",
        if status_trigger.is_triggered == Some(false)
            && matches!(
                status_trigger.skill_type,
                Some(SkillType::Blessing) | Some(SkillType::Curse)
            )
        {
            "self-cast "
        } else {
            ""
        },
        skill_status_filter_str(
            &StatSkillFilter {
                skill_type: status_trigger.skill_type,
                ..Default::default()
            },
            &status_trigger.status_filter,
            false,
        )
        .trim()
    )
}

fn trigger_target_str(trigger_target: TriggerTarget) -> &'static str {
    match trigger_target {
        TriggerTarget::SameTarget => "Same Target",
        TriggerTarget::Source => "Source",
        TriggerTarget::Me => "Self",
        TriggerTarget::Enemy => "Enemies",
    }
}

fn range_str(value: Option<SkillRange>) -> &'static str {
    match value {
        Some(value) => match value {
            SkillRange::Melee => "Melee ",
            SkillRange::Distance => "Ranged ",
            SkillRange::Any => "",
        },
        None => "",
    }
}

fn blocked_str(value: Option<bool>) -> &'static str {
    match value {
        Some(value) => match value {
            true => "Blocked ",
            false => "Non-Blocked ",
        },
        None => "",
    }
}

fn hurt_str(value: Option<bool>) -> &'static str {
    match value {
        Some(value) => match value {
            true => "Damaging ",
            false => "Non-Damaging ",
        },
        None => "",
    }
}

fn critical_str(value: Option<bool>) -> &'static str {
    match value {
        Some(value) => match value {
            true => "Critical ",
            false => "Non-Critical ",
        },
        None => "",
    }
}

fn format_restore_trigger(restore_trigger: &RestoreTrigger) -> String {
    format!(
        "On{} Restored",
        skill_tooltip::restore_type_str(restore_trigger.restore_type)
    )
}

fn format_kill_trigger(kill_trigger: &KillTrigger) -> String {
    format!(
        "On Kill of {}Enemy{}",
        conditions_tooltip::format_skill_modifier_conditions_pre(&kill_trigger.conditions, ""),
        conditions_tooltip::format_skill_modifier_conditions_post(&kill_trigger.conditions, "", ""),
    )
}

fn format_target_type(target_type: &TargetType) -> &'static str {
    match target_type {
        TargetType::Enemy => "Enemy ",
        TargetType::Friend => "Ally ",
        TargetType::Me => "",
    }
}

pub fn trigger_text(trigger: TriggerSpecs) -> String {
    format!(
        "{} {} {}",
        format_trigger_event(&trigger.trigger),
        trigger.description.unwrap_or_default(),
        trigger
            .trigger_effect
            .effects
            .into_iter()
            .map(|x| skill_tooltip::skill_effect_text(x, Some(&trigger.trigger_effect.modifiers)))
            .join(" ")
    )
}
