use std::collections::HashMap;

use itertools::Itertools;
use leptos::{html::*, prelude::*};

use shared::data::{
    chance::ChanceRange,
    character_status::{
        StatusEffect, StatusEffectType, StatusId, StatusModifier, StatusSpecs, StatusTag,
    },
    modifier::{ModifiableValue, Modifier},
    skill::SkillId,
    stat_effect::StatEffect,
    trigger::{
        StatusTrigger, TriggerEffect, TriggerEffectModifier, TriggerEffectModifierSource,
        TriggerSpecs, TriggersMap,
    },
    values::Damage,
};

use crate::components::{
    shared::tooltips::{
        effects_tooltip,
        skill_tooltip::{
            EffectLi, damage_color, format_damage_trigger_modifier, format_min_max_f64,
        },
        trigger_tooltip::{format_trigger, format_triggers},
    },
    ui::number::format_number,
};

#[allow(clippy::too_many_arguments)]
pub fn format_status_effects(
    status_id: &StatusId,
    status_specs: StatusSpecs,
    value: &ChanceRange<ModifiableValue<Damage>>,
    value_factor: Option<f64>,
    stacks: usize,
    modifiers: Option<&[TriggerEffectModifier]>,
    // effects_map: Option<&EffectsMap>,
    preview_triggers: Option<&HashMap<SkillId, TriggerEffect>>,
    live_triggers: Option<&TriggersMap>,
    trigger_status_value: Option<&ChanceRange<ModifiableValue<Damage>>>,
    triggering_status: Option<&StatusTrigger>,
) -> Option<impl IntoView + use<>> {
    // let value_factor = effects_map.map(|effects_map| {
    //     stats_computations::compute_stats_effects_status_value(
    //         effects_map,
    //         ignore_stat_effects.unwrap_or(&Default::default()),
    //         skill_id,
    //         skill_type,
    //         status_id,
    //         status_specs.damage_type,
    //     )
    // });

    if status_id == "stun" {
        return Some("".into_any());
    }

    let trigger_display = StatusTriggerDisplay {
        preview: preview_triggers,
        live: live_triggers,
    };
    let effect_lines = group_status_triggers_by_id(status_specs.effects)
        .into_iter()
        .filter_map(|status_effects| {
            if status_effects.len() == 1 {
                format_status_effect_line(
                    &status_specs.name,
                    status_effects
                        .into_iter()
                        .next()
                        .expect("group is not empty"),
                    value,
                    value_factor,
                    modifiers,
                    // effects_map,
                    trigger_display,
                    stacks,
                    trigger_status_value,
                    triggering_status,
                )
                .map(|line| line.into_any())
            } else {
                format_status_trigger_group(
                    &status_specs.name,
                    status_effects,
                    value,
                    modifiers,
                    trigger_display,
                    stacks,
                )
                .map(|line| line.into_any())
            }
        })
        .collect::<Vec<_>>();

    let grant_str = if status_specs.debuff {
        "causes"
    } else {
        "grants"
    };

    let mut sorted_tags: Vec<_> = status_specs.tags.iter().collect();
    sorted_tags.sort();
    let details_str = format!(
        "{} {}  ·  ",
        sorted_tags
            .into_iter()
            .map(|tag| status_tag_str(tag))
            .join(" "),
        if status_specs.debuff {
            "Debuff"
        } else {
            "Buff"
        }
    );

    if effect_lines.is_empty() {
        None
    } else if effect_lines.len() == 1 && status_specs.damage_type.is_some() {
        let status_effect = effect_lines.into_iter().next();
        Some(view! { <EffectLi>{status_specs.name} " " {status_effect}</EffectLi> }.into_any())
    } else {
        Some(
            view! {
                <ul class="xl:space-y-0">
                    <EffectLi>
                        <span class="text-zinc-400">{details_str}</span>
                        " "
                        {status_specs.name}
                        " "
                        {grant_str}
                        ":"
                    </EffectLi>
                    {effect_lines
                        .into_iter()
                        .map(|line| view! { <EffectLi>{line}</EffectLi> })
                        .collect::<Vec<_>>()}
                </ul>
            }
            .into_any(),
        )
    }
}

fn group_status_triggers_by_id(status_effects: Vec<StatusEffect>) -> Vec<Vec<StatusEffect>> {
    let mut groups: Vec<Vec<StatusEffect>> = Vec::new();

    for status_effect in status_effects {
        let StatusEffectType::Trigger { trigger_specs, .. } = &status_effect.status_effect_type
        else {
            groups.push(vec![status_effect]);
            continue;
        };

        let trigger_id = &trigger_specs.trigger_effect.trigger_id;
        if let Some(group) = groups.iter_mut().find(|group| {
            group.first().is_some_and(|grouped_effect| {
                matches!(
                    &grouped_effect.status_effect_type,
                    StatusEffectType::Trigger { trigger_specs, .. }
                        if trigger_specs.trigger_effect.trigger_id == *trigger_id
                )
            })
        }) {
            group.push(status_effect);
        } else {
            groups.push(vec![status_effect]);
        }
    }

    groups
}

#[derive(Clone, Copy)]
struct StatusTriggerDisplay<'a> {
    preview: Option<&'a HashMap<SkillId, TriggerEffect>>,
    live: Option<&'a TriggersMap>,
}

impl StatusTriggerDisplay<'_> {
    fn resolve(
        self,
        mut trigger: TriggerSpecs,
        inherits_effects: bool,
        show_base: bool,
    ) -> Option<TriggerSpecs> {
        let trigger_id = &trigger.trigger_effect.trigger_id;
        if let Some(computed) = self
            .live
            .and_then(|triggers| triggers.get(&trigger.trigger, trigger_id))
        {
            trigger.trigger_effect.clone_from(computed);
            trigger.trigger_effect.modifiers.retain(|modifier| {
                !matches!(
                    modifier.source,
                    TriggerEffectModifierSource::TriggerStatusValue
                        | TriggerEffectModifierSource::TriggerStatusDuration
                        | TriggerEffectModifierSource::TriggerStatusStacks { .. }
                )
            });
            return Some(trigger);
        }
        if inherits_effects
            && let Some(computed) = self.preview.and_then(|triggers| triggers.get(trigger_id))
        {
            trigger.trigger_effect = computed.clone();
            return Some(trigger);
        }
        show_base.then_some(trigger)
    }
}

fn format_status_trigger_group(
    status_name: &str,
    status_effects: Vec<StatusEffect>,
    skill_value: &ChanceRange<ModifiableValue<Damage>>,
    modifiers: Option<&[TriggerEffectModifier]>,
    trigger_display: StatusTriggerDisplay<'_>,
    stacks: usize,
) -> Option<impl IntoView + use<>> {
    let triggers = status_effects
        .into_iter()
        .filter_map(|status_effect| {
            let value = computed_status_effect_value(&status_effect, skill_value, stacks);
            let StatusEffectType::Trigger {
                trigger_specs,
                inherit_owner_effects,
                inherit_player_effects,
            } = status_effect.status_effect_type
            else {
                return None;
            };

            trigger_display.resolve(
                *trigger_specs,
                inherit_owner_effects || inherit_player_effects,
                value != (0.0, 0.0) || modifiers.is_some(),
            )
        })
        .collect::<Vec<_>>();

    (!triggers.is_empty())
        .then(|| format_triggers(triggers, false, Some(status_name), Some(skill_value)))
}

#[allow(clippy::too_many_arguments)]
fn format_status_effect_line(
    status_name: &str,
    status_effect: StatusEffect,
    skill_value: &ChanceRange<ModifiableValue<Damage>>,
    value_factor: Option<f64>,
    modifiers: Option<&[TriggerEffectModifier]>,
    // effects_map: Option<&EffectsMap>,
    trigger_display: StatusTriggerDisplay<'_>,
    stacks: usize,
    trigger_status_value: Option<&ChanceRange<ModifiableValue<Damage>>>,
    triggering_status: Option<&StatusTrigger>,
) -> Option<impl IntoView + use<>> {
    let value = computed_status_effect_value(&status_effect, skill_value, stacks);
    match status_effect.status_effect_type {
        StatusEffectType::DamageOverTime {
            damage_type,
            armor_penetration,
        } => {
            let damage_color = damage_color(damage_type);
            let trigger_modifier_damage_str = format_damage_trigger_modifier(
                damage_type,
                modifiers,
                value_factor,
                damage_color,
                Some(status_name),
                trigger_status_value.or(Some(skill_value)),
                triggering_status,
            );

            if value == (0.0, 0.0) && trigger_modifier_damage_str.is_none() {
                return None;
            }

            let penetration_str = (armor_penetration.get() > 0.0).then(|| {
                view! {
                    ", Penetrating "
                    {(armor_penetration.get() < 100.0)
                        .then(|| {
                            view! {
                                <span class="font-semibold">
                                    {format_number(armor_penetration.get() as f64)}
                                </span>
                                "% of "
                            }
                        })}
                    "Defenses"
                }
            });

            Some(view! {
                <span>
                    "Deal "
                    <span class=format!(
                        "font-semibold {damage_color}",
                    )>{format_min_max_f64(value.0, value.1)}</span> {trigger_modifier_damage_str}
                    " " {effects_tooltip::damage_type_str(Some(damage_type))} " Damage per second"
                    {penetration_str}
                </span>
            }
            .into_any())
        }
        StatusEffectType::StatModifier {
            stat,
            modifier,
            debuff,
        } => {
            if value == (0.0, 0.0) && modifiers.is_none() {
                return None;
            }

            // let trigger_modifier_value_str = format_trigger_modifier(
            //     find_trigger_modifier(
            //         StatType::StatusPower {
            //             skill_filter: Default::default(),
            //             status_filter: Default::default(),
            //             min_max: None,
            //         },
            //         modifiers,
            //     ),
            //     " as",
            //     value_factor,
            //     None,
            //     Some(status_name),
            //     Some(skill_value),
            // );

            // let effect = if modifiers.is_some() || value == (0.0, 0.0) {
            //     StatEffect {
            //         stat,
            //         modifier,
            //         value: if debuff {
            //             -status_effect.value.get()
            //         } else {
            //             status_effect.value.get()
            //         },
            //         bypass_ignore: false,
            //     }
            // } else {
            //     StatEffect {
            //         stat,
            //         modifier,
            //         value: if debuff { -value.0 } else { value.0 },
            //         bypass_ignore: false,
            //     }
            // };

            Some(if modifiers.is_some() && value == (0.0, 0.0) {
                let modifier_str = match (modifier, debuff) {
                    (Modifier::Increased, true) => "Reduced",
                    (Modifier::Increased, false) => "Increased",
                    (Modifier::Flat, true) => "Removed",
                    (Modifier::Flat, false) => "Added",
                    (Modifier::More, true) => "Less",
                    (Modifier::More, false) => "More",
                };
                let (value, percent_str) =
                    if matches!(modifier, Modifier::Increased | Modifier::More) {
                        (status_effect.value.get() * 0.01, "%")
                    } else {
                        (status_effect.value.get(), "")
                    };
                view! {
                    <span class="text-blue-400 whitespace-pre-line">
                        {format_number(value)}{percent_str}" "{modifier_str}" "
                        {effects_tooltip::format_multiplier_stat_name(&stat)}
                    </span>
                }
                .into_any()
            } else {
                let effect = StatEffect {
                    stat,
                    modifier,
                    value: if debuff { -value.0 } else { value.0 },
                    bypass_ignore: false,
                };
                if value.0 != value.1 {
                    let max_effect = StatEffect {
                        value: if debuff { -value.1 } else { value.1 },
                        ..effect.clone()
                    };
                    view! {
                        <span class="text-blue-400 whitespace-pre-line">
                            {effects_tooltip::format_stat(&effect)} " to "
                            {effects_tooltip::format_stat(&max_effect)}
                        </span>
                    }
                    .into_any()
                } else {
                    view! {
                        <span class="text-blue-400 whitespace-pre-line">
                            {effects_tooltip::format_stat(&effect)}
                        </span>
                    }
                    .into_any()
                }
            })
        }
        StatusEffectType::Trigger {
            trigger_specs,
            inherit_owner_effects,
            inherit_player_effects,
        } => {
            let trigger = trigger_display.resolve(
                *trigger_specs,
                inherit_owner_effects || inherit_player_effects,
                value != (0.0, 0.0) || modifiers.is_some(),
            )?;
            Some(format_trigger(trigger, false, Some(status_name), Some(skill_value)).into_any())
        }
    }
}

fn computed_status_effect_value(
    status_effect: &StatusEffect,
    skill_value: &ChanceRange<ModifiableValue<Damage>>,
    stacks: usize,
) -> (f64, f64) {
    match status_effect.modifier {
        StatusModifier::Flat => (
            status_effect.value.get() * stacks as f64,
            status_effect.value.get() * stacks as f64,
        ),
        StatusModifier::Percent => {
            let factor = status_effect.value.get() * 0.01;
            (
                skill_value.min.get() * factor,
                skill_value.max.get() * factor,
            )
        }
    }
}

pub fn status_tag_str(affix_tag: StatusTag) -> &'static str {
    use StatusTag::*;
    match affix_tag {
        Blessing => "Blessed",
        Curse => "Cursed",
        Damaging => "Damaging",
        Elemental => "Elemental",
        Physical => "Physical",
        // Control => "Control",
        // Exposure => "Exposure",
        Mind => "Mind",
        Body => "Body",
    }
}
