use std::sync::Arc;

use itertools::Itertools;
use leptos::{html::*, prelude::*};

use shared::{
    constants::PERMANENT_STATUS_DURATION,
    data::{
        chance::{Chance, ChanceRange},
        character_status::StatusEffectType,
        conditional_modifier::ConditionalModifier,
        modifier::{BaseModifiableValue, ModifiableValue, Modifier},
        player::PlayerSkillUpgrade,
        skill::{
            ItemStatsSource, ModifierEffect, ModifierEffectSource, RestoreModifier, RestoreType,
            SkillEffect, SkillEffectType, SkillRange, SkillRepeat, SkillRepeatTarget, SkillShape,
            SkillSpecs, SkillTargetsGroup, SkillType, TargetType,
        },
        stat_effect::{
            DamageType, Matchable, MinMax, StatEffect, StatSkillFilter, StatStatusFilter, StatType,
        },
        trigger::{
            StatusTrigger, TriggerEffectModifier, TriggerEffectModifierSource, TriggerSpecs,
        },
        values::Damage,
    },
};
use strum::IntoEnumIterator;

use crate::components::{
    data_context::DataContext,
    shared::tooltips::{
        conditions_tooltip,
        effects_tooltip::{
            self, damage_stat_type_str, damage_type_str, format_multiplier_stat_name,
            formatted_effects_list, min_max_str,
        },
        frame::{TooltipFrame, TooltipFramePalette},
        item_tooltip, status_tooltip,
        trigger_tooltip::{
            format_trigger_modifier, format_trigger_modifier_per, format_triggers,
            get_trigger_modifier_value,
        },
    },
    ui::{
        Separator,
        number::{self, format_number},
    },
};

pub fn skill_type_str(skill_type: Option<SkillType>) -> &'static str {
    match skill_type {
        Some(SkillType::Attack) => "Attack ",
        Some(SkillType::Spell) => "Spell ",
        Some(SkillType::Curse) => "Curse ",
        Some(SkillType::Blessing) => "Blessing ",
        Some(SkillType::Other) => "",
        None => "",
    }
}

pub fn skills_type_str(skill_type: Option<SkillType>) -> &'static str {
    match skill_type {
        Some(SkillType::Attack) => "Attacks",
        Some(SkillType::Spell) => "Spells",
        Some(SkillType::Curse) => "Curses",
        Some(SkillType::Blessing) => "Blessings",
        Some(SkillType::Other) => "Others",
        None => "",
    }
}

pub fn skill_filter_str(skill_filter: &StatSkillFilter, prefix: &str, plural: bool) -> String {
    let skill_name = skill_filter
        .skill_id
        .as_ref()
        .map(|skill_id| {
            let data_context: DataContext = expect_context();
            format!("{} ", data_context.skill_name(skill_id))
        })
        .unwrap_or_default();

    let prefix = if skill_name.is_empty() && skill_filter.skill_type.is_none() {
        ""
    } else {
        prefix
    };

    format!(
        "{}{}{}",
        prefix,
        skill_name,
        if plural {
            skills_type_str(skill_filter.skill_type)
        } else {
            skill_type_str(skill_filter.skill_type)
        }
    )
}

pub fn restore_type_str(restore_type: Option<RestoreType>) -> &'static str {
    match restore_type {
        Some(RestoreType::Life) => " Life",
        Some(RestoreType::Mana) => " Mana",
        None => "",
    }
}

#[component]
pub fn SkillTooltip(
    skill_specs: Arc<SkillSpecs>,
    #[prop(default = None)] player_skill_upgrade: Option<PlayerSkillUpgrade>,
    // #[prop(default= None)] effects_map: Option<EffectsMap>,
    #[prop(default = false)] display_skill_upgrades: bool,
) -> impl IntoView {
    let data_context: DataContext = expect_context();

    let palette = TooltipFramePalette {
        border_class: "border-[#70508a]/92",
        inner_border_class: "border-fuchsia-200/10",
        shine_color: "rgba(228,183,255,0.42)",
    };
    let targets_lines = skill_specs
        .targets
        .clone()
        .into_iter()
        .map(|target| {
            view! {
                <Separator />
                {format_target(target)}
            }
        })
        .collect::<Vec<_>>();

    let trigger_lines = group_triggers_by_id(skill_specs.triggers.clone())
        .into_iter()
        .map(|triggers| format_triggers(triggers, false, None, None))
        .collect::<Vec<_>>();

    let base_skill_specs = data_context
        .skill_specs
        .read_untracked()
        .get(&skill_specs.skill_id)
        .cloned();

    let weapon_cooldown_percent = base_skill_specs.as_ref().and_then(|base_skill_specs| {
        base_skill_specs
            .modifier_effects
            .iter()
            .find_map(|modifier_effect| {
                matches!(
                    &modifier_effect.source,
                    ModifierEffectSource::ItemStats {
                        item_stats: ItemStatsSource::Cooldown,
                        ..
                    }
                )
                .then_some(modifier_effect.factor.get().abs() * 100.0)
            })
    });

    // let auto_use_conditions = player_base_skill
    //     .as_ref()
    //     .map(|player_base_skill| {
    //         player_base_skill
    //             .base_skill_specs
    //             .auto_use_conditions
    //             .clone()
    //     })
    //     .unwrap_or_default();

    let mut modifier_lines: Vec<_> = base_skill_specs
        .as_ref()
        .map(|base_skill_specs| {
            base_skill_specs
                .modifier_effects
                .iter()
                .filter(|skill_modifier| !skill_modifier.hidden)
                .cloned()
                .map(format_skill_modifier)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    modifier_lines.extend(
        skill_specs
            .extra_modifier_effects
            .iter()
            .filter(|skill_modifier| !skill_modifier.hidden)
            .cloned()
            .map(format_skill_modifier),
    );

    let required_item = base_skill_specs.as_ref().and_then(|base_skill_specs| {
        base_skill_specs.required_item.map(|required_item| {
            let item_category_str = required_item
                .category
                .map(item_tooltip::item_category_str)
                .unwrap_or("Item");
            let item_slot_str = required_item
                .slot
                .map(|item_slot| format!(" in {} slot", item_tooltip::item_slot_str(item_slot)));
            view! {
                <EffectLi class="italic">
                    "Require "{item_category_str}" equipped"{item_slot_str}
                </EffectLi>
            }
        })
    });

    let ignore_stat_effects: Vec<_> = skill_specs
        .ignore_stat_effects
        .clone()
        .into_iter()
        .map(format_ignored_stat)
        .collect();

    view! {
        <TooltipFrame palette class="max-w-sm">
            <strong class="text-sm xl:text-base font-bold text-violet-300 font-display text-shadow-md/80">
                <ul class="list-none xl:space-y-1 mb-2">
                    <li class=" whitespace-pre-line">{skill_specs.name.clone()}</li>
                </ul>
            </strong>

            <Separator />

            <p class="text-xs xl:text-sm text-stone-400 ">
                {skill_type_str(Some(skill_specs.skill_type))} "| "
                {if skill_specs.cooldown.get() > 0.0 {
                    view! {
                        "Cooldown: "
                        <span class="text-stone-100">
                            {format!("{:.1}s", skill_specs.cooldown.get() * 0.1)}
                        </span>
                    }
                        .into_any()
                } else if let Some(weapon_cooldown_percent) = weapon_cooldown_percent {
                    view! {
                        "Cooldown: "
                        <span class="text-stone-100">
                            {format!("{}%", format_number(weapon_cooldown_percent))}
                        </span>
                    }
                        .into_any()
                } else {
                    view! { "Cooldown: -" }.into_any()
                }}
                {(skill_specs.mana_cost.get() > 0.0)
                    .then(|| {
                        view! {
                            " | Mana Cost: "
                            <span class="text-stone-100">
                                {skill_specs.mana_cost.get().round()}
                            </span>
                        }
                    })}
            </p>

            {(!skill_specs.auto_use_conditions.is_empty())
                .then(|| {
                    view! {
                        <Separator />
                        <ul class="text-xs xl:text-sm ">
                            <li>
                                <span class="text-stone-400 ">
                                    "Auto-use only when "
                                    {conditions_tooltip::format_skill_modifier_conditions_pre(
                                        &skill_specs.auto_use_conditions,
                                        "",
                                    )}
                                    {conditions_tooltip::format_skill_modifier_conditions_post(
                                        &skill_specs.auto_use_conditions,
                                        "",
                                        "",
                                    )}
                                </span>
                            </li>
                        </ul>
                    }
                })}

            <ul class="list-none xl:space-y-1 text-xs xl:text-sm">
                {targets_lines}{trigger_lines}
                {(!modifier_lines.is_empty()).then(|| view! { <Separator /> })} {modifier_lines}
            </ul>

            <ul class="list-none xl:space-y-1 text-xs xl:text-sm">
                {ignore_stat_effects} {required_item}
            </ul>

            {player_skill_upgrade
                .as_ref()
                .filter(|player_skill_upgrade| {
                    player_skill_upgrade.next_upgrade_cost.get() > 0.0 && display_skill_upgrades
                })
                .zip(base_skill_specs)
                .map(|(player_skill_upgrade, base_skill_specs)| {
                    let upgrade_level = player_skill_upgrade.upgrade_level;
                    let next_upgrade_cost = player_skill_upgrade.next_upgrade_cost;
                    let description_effects: Vec<_> = base_skill_specs
                        .upgrade_effects
                        .iter()
                        .filter_map(|upgrade_effect| upgrade_effect.description.clone())
                        .map(effects_tooltip::effect_li)
                        .collect();
                    let auto_effects: Vec<_> = base_skill_specs
                        .upgrade_effects
                        .iter()
                        .filter(|&upgrade_effect| {
                            upgrade_effect.description.is_none() && !upgrade_effect.hidden
                        })
                        .map(|upgrade_effect| upgrade_effect.stat_effect.clone())
                        .collect();

                    view! {
                        <Separator />
                        <ul class="text-xs xl:text-sm ">
                            <li>
                                <span class="text-stone-400 ">"Next upgrade:"</span>
                            </li>
                            {description_effects}
                            {effects_tooltip::formatted_effects_list(auto_effects)}
                        </ul>
                        <Separator />
                        <p class="text-xs xl:text-sm text-stone-400 ">
                            "Level: "
                            {if skill_specs.level_modifier > 0 {
                                view! {
                                    <span class="text-blue-300">
                                        {upgrade_level.saturating_add(skill_specs.level_modifier)}
                                    </span>
                                }
                            } else {
                                view! { <span class="text-stone-100">{upgrade_level}</span> }
                            }} " | Upgrade Cost: "
                            <span class="text-stone-100">
                                {format_number(next_upgrade_cost.get())}" Gold"
                            </span>
                        </p>
                    }
                })}

            {(!skill_specs.description.is_empty())
                .then(|| {
                    view! {
                        <Separator />
                        <p class="text-xs xl:text-sm italic text-stone-400 ">
                            {skill_specs.description.clone()}
                        </p>
                    }
                })}
        </TooltipFrame>
    }
}

fn group_triggers_by_id(triggers: Vec<TriggerSpecs>) -> Vec<Vec<TriggerSpecs>> {
    let mut groups: Vec<Vec<TriggerSpecs>> = Vec::new();

    for trigger in triggers {
        if let Some(group) = groups.iter_mut().find(|group| {
            group.first().is_some_and(|grouped_trigger| {
                grouped_trigger.trigger_effect.trigger_id == trigger.trigger_effect.trigger_id
            })
        }) {
            group.push(trigger);
        } else {
            groups.push(vec![trigger]);
        }
    }

    groups
}

pub fn format_target(
    targets_group: SkillTargetsGroup,
    // effects_map: Option<&EffectsMap>,
) -> impl IntoView + use<> {
    let shape = shape_str(targets_group.shape);

    let range = match targets_group.range {
        SkillRange::Melee => {
            if targets_group.target_type == TargetType::Me {
                "Self"
            } else {
                "Melee"
            }
        }
        SkillRange::Distance => "Distance",
        SkillRange::Any => "Any Target",
    };

    let repeat = if targets_group.repeat.value.max > 1 {
        format!(", {}", repeat_str(&targets_group.repeat))
    } else {
        "".into()
    };

    let effects = targets_group
        .effects
        .into_iter()
        .map(|skill_effect| {
            view! {
                <div class="xl:space-y-0">
                    {format_skill_effect(
                        skill_effect,
                        targets_group.target_type == TargetType::Me,
                        None,
                        None,
                        None,
                        None,
                    )}
                </div>
            }
        })
        .collect::<Vec<_>>();

    view! {
        <EffectLi>{range}", "{shape}{repeat}</EffectLi>
        {effects}
    }
}

pub fn repeat_str(skill_repeat: &SkillRepeat) -> String {
    format!(
        "{} {}",
        match skill_repeat.target {
            SkillRepeatTarget::Any => "Multi",
            SkillRepeatTarget::Same => "Repeat",
            SkillRepeatTarget::Different => "Chain",
        },
        format_min_max_f64(skill_repeat.value.min, skill_repeat.value.max),
    )
}

pub fn shape_str(shape: SkillShape) -> &'static str {
    match shape {
        SkillShape::Single => "Single",
        SkillShape::Vertical2 => "Column 2",
        SkillShape::Horizontal2 => "Row 2",
        SkillShape::Horizontal3 => "Row 3",
        SkillShape::Square4 => "Square",
        SkillShape::All => "All",
        SkillShape::Contact => "Adjacent",
        SkillShape::Cross => "Cross Area",
    }
}

pub fn find_trigger_modifier(
    stat: StatType,
    modifiers: Option<&[TriggerEffectModifier]>,
) -> Option<&TriggerEffectModifier> {
    modifiers
        .unwrap_or_default()
        .iter()
        .find(|modifier| modifier.stat.is_match(&stat) && modifier.modifier == Modifier::Flat)
}

pub(super) fn format_damage_trigger_modifier(
    damage_type: DamageType,
    modifiers: Option<&[TriggerEffectModifier]>,
    factor: Option<f64>,
    damage_color: &'static str,
    trigger_status_name: Option<&str>,
    trigger_status_value: Option<&ChanceRange<ModifiableValue<Damage>>>,
    triggering_status: Option<&StatusTrigger>,
) -> Option<impl IntoView + use<>> {
    let modifier_for_bound = |bound| {
        modifiers.unwrap_or_default().iter().find(|modifier| {
            modifier.modifier == Modifier::Flat
                && modifier.stat.is_match(&StatType::Damage {
                    damage_type: Some(damage_type.into()),
                    skill_filter: Default::default(),
                    min_max: Some(bound),
                    is_hit: None,
                })
                && matches!(
                    modifier.stat,
                    StatType::Damage {
                        min_max: Some(modifier_bound),
                        ..
                    } if modifier_bound == bound
                )
        })
    };

    if let (Some(min_modifier), Some(max_modifier)) = (
        modifier_for_bound(MinMax::Min),
        modifier_for_bound(MinMax::Max),
    ) && let (Some(min_value), Some(max_value)) = (
        get_trigger_modifier_value(min_modifier, factor, trigger_status_value),
        get_trigger_modifier_value(max_modifier, factor, trigger_status_value),
    ) {
        return Some(
            view! {
                <span class=format!(
                    "font-semibold {damage_color}",
                )>{format_min_max_f64(*min_value.min, *max_value.max)}</span>
            }
            .into_any(),
        );
    }

    format_trigger_modifier(
        find_trigger_modifier(
            StatType::Damage {
                damage_type: Some(damage_type.into()),
                skill_filter: Default::default(),
                min_max: None,
                is_hit: None,
            },
            modifiers,
        ),
        " as",
        factor,
        Some(damage_color),
        trigger_status_name,
        trigger_status_value,
        triggering_status,
    )
    .map(|view| view.into_any())
}

fn format_status_trigger_value(
    modifiers: Option<&[TriggerEffectModifier]>,
    prefix: &'static str,
    factor: Option<f64>,
    trigger_status_name: Option<&str>,
) -> Option<impl IntoView + use<>> {
    format_trigger_modifier(
        find_trigger_modifier(
            StatType::StatusPower {
                status_filter: Default::default(),
                skill_filter: Default::default(),
                min_max: None,
            },
            modifiers,
        ),
        "",
        factor,
        None,
        trigger_status_name,
        None,
        None,
    )
    .map(|modifier_str| {
        view! {
            {prefix}
            {modifier_str}
        }
    })
}

fn format_escalation(escalation: f64) -> Option<impl IntoView + use<>> {
    (escalation > 0.0).then(|| {
        view! {
            ", Escalating by "
            {format_number(escalation)}
            "% More Damage per second"
        }
    })
}

pub fn format_chance(chance: &Chance, precise: bool) -> String {
    if precise {
        let luck_chance = chance
            .luck_estimate()
            .map(|luck_estimate| format!(" ({:.1}%)", luck_estimate))
            .unwrap_or_default();

        format!("{:.1}%{luck_chance}", chance.value.get())
    } else {
        let luck_chance = chance
            .luck_estimate()
            .map(|luck_estimate| format!(" ({:.0}%)", luck_estimate))
            .unwrap_or_default();

        format!("{:.0}%{luck_chance}", chance.value.get())
    }
}

pub fn format_skill_effect(
    skill_effect: SkillEffect,
    self_target: bool,
    modifiers: Option<&[TriggerEffectModifier]>,
    // effects_map: Option<&EffectsMap>,
    trigger_status_name: Option<&str>,
    trigger_status_value: Option<&ChanceRange<ModifiableValue<Damage>>>,
    triggering_status: Option<&StatusTrigger>,
) -> Option<impl IntoView + use<>> {
    if skill_effect.success_chance.value.get() <= 0.0 {
        return None;
    }

    let success_chance = if skill_effect.success_chance.value.get() < 100.0 {
        Some(view! {
            <span class="font-semibold">{format_chance(&skill_effect.success_chance, false)}</span>
            " chance to "
        })
    } else {
        None
    };

    let mut skip = false;

    let base_effects = if let Some(description) = skill_effect.description {
        view! { <EffectLi>{success_chance}{description}</EffectLi> }.into_any()
    } else {
        match skill_effect.effect_type {
        SkillEffectType::WeaponEffect {
            item_slot,
            factor,
            damage_type,
        } => {
            let item_slot_str = item_tooltip::item_slot_str(item_slot);
            let converted_damage = damage_type.map(|damage_type| {
                view! {
                    " as "
                    {damage_type_str(Some(damage_type))}
                    "Damage"
                }
            });

            view! {
                <EffectLi>
                    "Deal "
                    <span class="font-semibold">{number::format_number(factor.get())}%</span> " of "
                    {item_slot_str}" Damage" {converted_damage}
                </EffectLi>
            }
            .into_any()
        }
        SkillEffectType::FlatDamage {
            damage,
            damage_factors,
            crit_chance,
            crit_damage,
            unblockable,
            armor_penetration,
            block_bypass,
            item_slot:_,
        } => view! {
            {
                let mut damage_lines = Vec::new();
                for damage_type in DamageType::iter() {
                    let value = damage.get(damage_type).copied().unwrap_or_default();
                    let success_chance = success_chance.clone();
                    let damage_color = damage_color(damage_type);
                    let trigger_modifier_str = format_damage_trigger_modifier(
                        damage_type,
                        modifiers,
                        damage_factors.get(damage_type).copied(),
                        damage_color,
                        trigger_status_name,
                        trigger_status_value,
                        triggering_status,
                    );
                    let value_str = trigger_modifier_str.is_none().then(|| format_min_max(value));
                    let unblockable_str = unblockable.then_some("Unblockable ");
                    if value.max.get() > 0.0 || trigger_modifier_str.is_some() {
                        damage_lines
                            .push(
                                // let unblockable_str = (block_bypass.get() == 100.0).then_some("Unblockable ");
                                // let block_bypass_str = (0.0 < block_bypass.get() && block_bypass.get() < 100.0).then_some(format!(""))
                                view! {
                                    <EffectLi>
                                        {success_chance}"Hit for "
                                        <span class=format!(
                                            "font-semibold {damage_color}",
                                        )>{value_str}</span> {trigger_modifier_str}" "
                                        {unblockable_str} {damage_type_str(Some(damage_type))}
                                        "Damage"
                                    </EffectLi>
                                },
                            );
                    }
                }
                damage_lines
            }
            {(armor_penetration.get() > 0.0)
                .then(|| {
                    view! {
                        <EffectLi>
                            "Penetrate "
                            <span class="font-semibold">
                                {format_number(armor_penetration.get() as f64)}
                            </span> "% of Defenses"
                        </EffectLi>
                    }
                })}
            {(block_bypass.get() > 0.0)
                .then(|| {
                    view! {
                        <EffectLi>
                            "Blocked Hits deal "
                            <span class="font-semibold">
                                {format_number(block_bypass.get() as f64)}
                            </span> "% of Damage"
                        </EffectLi>
                    }
                })}
            {(crit_chance.value.get() > 0.0)
                .then(|| {
                    view! {
                        <EffectLi>
                            "Critical Hit Chance: "
                            <span class="font-semibold">{format_chance(&crit_chance, false)}</span>
                        </EffectLi>
                        <EffectLi>
                            "Critical Hit Damage: "
                            <span class="font-semibold">
                                {format!("+{}%", number::format_number(crit_damage.get()))}
                            </span>
                        </EffectLi>
                    }
                })}
        }
        .into_any(),
        SkillEffectType::ApplyStatus {
            status_id,
            value,
            value_factor,
            stacks,
            duration,
            escalation,
            // damage_type: _,
            max_stacks,
            avoidable: _,
            evade_bypass,
            replace_on_value_only: _,
            computed_status_triggers,
        } => {
            let data_context: DataContext = expect_context();
            let status_specs = data_context
                .statuses_specs
                .read_untracked()
                .get(&status_id)
                .cloned();
            let status_name = data_context.status_name(&status_id);

            match status_specs {
                Some(status_specs) => {
                    let duration = duration
                        .map(|duration| (duration.min.get()*0.1, duration.max.get()*0.1))
                        .unwrap_or_else(|| {
                            (status_specs.duration.min.get()*0.1, status_specs.duration.max.get()*0.1)
                        });
                    let escalation = escalation
                        .map(|escalation| escalation.get())
                        .unwrap_or(status_specs.escalation.get());
                    let max_stacks = max_stacks.map(|max_stacks| *max_stacks).unwrap_or(status_specs.max_stacks);
                    let status_filter = StatStatusFilter {
                        status_id: Some(status_id.clone()),
                        ..Default::default()
                    };
                    let trigger_modifier_duration_str = format_trigger_modifier(
                        find_trigger_modifier(
                            StatType::StatusDuration {
                                status_filter: status_filter.clone(),
                                skill_filter: Default::default(),
                            },
                            modifiers,
                        ),
                        "",
                        None,
                        None,
                        trigger_status_name,
                        trigger_status_value,
                        triggering_status,
                    );
                    let apply_str = if self_target {
                        "Gain"
                    } else if status_specs.debuff {
                        "Inflict"
                    } else {
                        "Apply"
                    };

                    let stacks_str = (*stacks > 1).then(|| view! {
                        <span class="font-semibold">{*stacks}</span>
                        " Stacks of "
                    });

                    let max_stacks_str = (max_stacks > 1).then(|| view! {
                        ", up to "
                        <span class="font-semibold">{max_stacks}</span>
                        " Stacks"
                    });

                    // let value_factor = effects_map.map(|effects_map| {
                    //     stats_computations::compute_stats_effects_status_value(
                    //         effects_map,
                    //         &skill_effect.ignore_stat_effects,
                    //         Some(skill_id),
                    //         Some(skill_type),
                    //         &status_id,
                    //         status_specs.damage_type,
                    //     )
                    // });
                    let modified_value_str =
                        format_status_trigger_value(modifiers, " based on ", Some(value_factor), trigger_status_name);

                    let status_effects_str =
                    status_tooltip::format_status_effects(
                                &status_id,
                                status_specs,
                                &value,
                                Some(value_factor),
                                1,
                                modifiers,
                                // effects_map,
                                computed_status_triggers.as_ref(),
                                None,
                                trigger_status_value,
                                triggering_status,
                    );

                    if status_effects_str.is_none() {
                        skip = true;
                    }

                    view! {
                        <EffectLi>
                            {success_chance}{apply_str}" "{stacks_str}{status_name}
                            {modified_value_str}" " {format_duration_values(duration.0, duration.1)}
                            {trigger_modifier_duration_str}{format_escalation(escalation)}
                            {max_stacks_str}
                        </EffectLi>
                        {status_effects_str
                            .map(|status_effects| view! { <EffectLi>{status_effects}</EffectLi> })}
                        {(evade_bypass.get() > 0.0)
                            .then(|| {
                                view! {
                                    <EffectLi>
                                        "Evaded Applications deal "
                                        <span class="font-semibold">
                                            {format_number(evade_bypass.get() as f64)}
                                        </span> "% of Damage"
                                    </EffectLi>
                                }
                            })}
                    }
                        .into_any()

                    // status_effects_str.map(|status_effects| {
                    //     view! {
                    //         <EffectLi>
                    //             {success_chance}{apply_str}" "{status_name} {modified_value_str}" "
                    //             {format_duration_values(duration.0, duration.1)}
                    //             {trigger_modifier_duration_str}{format_escalation(escalation)}
                    //             {stacks_str}
                    //         </EffectLi>
                    //         <EffectLi>{status_effects}</EffectLi>
                    //     }
                    // })
                    //     .into_any()
                }
                None => view! { <EffectLi>{success_chance}"Apply "{status_name}" " {format_min_max(value)}</EffectLi> }
                .into_any(),
            }
        }
        SkillEffectType::RefreshStatus {
            status_filter,
            value,
            modifier,
        } => {
            let status_filter_str = effects_tooltip::status_filter_str(&status_filter);
            let min = *value.min;
            let max = *value.max;

            match modifier {
                RestoreModifier::Percent if min.get() == 100.0 && max.get() == 100.0 => view! { <EffectLi>{success_chance}"Refresh "{status_filter_str}" Duration"</EffectLi> }
                .into_any(),
                RestoreModifier::Percent if min.get() == -100.0 && max.get() == -100.0 => view! { <EffectLi>{success_chance}"Remove "{status_filter_str}</EffectLi> }
                .into_any(),
                RestoreModifier::Percent if max.get() < 0.0 => view! {
                    <EffectLi>
                        {success_chance}"Reduce "{status_filter_str}" Duration by "
                        {format_min_max_f64(-max.get(), -min.get())}"%"
                    </EffectLi>
                }
                .into_any(),
                RestoreModifier::Percent => view! {
                    <EffectLi>
                        {success_chance}"Refresh "{format_min_max(value)}"% of " {status_filter_str}
                        " Duration"
                    </EffectLi>
                }
                .into_any(),
                RestoreModifier::Flat if max.get() < 0.0 => view! {
                    <EffectLi>
                        {success_chance}"Reduce "{status_filter_str}" Duration by "
                        {format_min_max_f64(-max.get() * 0.1, -min.get() * 0.1)}" seconds"
                    </EffectLi>
                }
                .into_any(),
                RestoreModifier::Flat => view! {
                    <EffectLi>
                        {success_chance}"Extend "{status_filter_str}" Duration by "
                        {format_min_max_f64(min.get() * 0.1, max.get() * 0.1)}" seconds"
                    </EffectLi>
                }
                .into_any(),
            }
        }
        SkillEffectType::Restore {
            restore_type,
            value,
            modifier,
        } => {
            let trigger_modifier = find_trigger_modifier(
                StatType::Restore {
                    restore_type: Some(restore_type),
                    skill_filter: Default::default(),
                    modifier_description: Default::default(),
                },
                modifiers,
            );

            let (trigger_modifier_str, trigger_modifier_factor_str) = trigger_modifier
                .map(|trigger_modifier| {
                    if let Some(trigger_modifier_value) =
                        get_trigger_modifier_value(trigger_modifier, None, trigger_status_value)
                    {
                        return (None, Some(format_min_max(trigger_modifier_value)));
                    }
                    (
                        Some(format_trigger_modifier_per(&trigger_modifier.source)),
                        Some(format!("{:.0}", trigger_modifier.factor)),
                    )
                })
                .unwrap_or((None, None));
            // let trigger_modifier_factor_str =
            //     trigger_modifier.map(|trigger_modifier| format!("{:.0}", trigger_modifier.factor));
            view! {
                <EffectLi>
                    {success_chance}"Restore "
                    <span class="font-semibold">
                        {format_min_max(value)} {trigger_modifier_factor_str}
                        {match modifier {
                            RestoreModifier::Percent => "%",
                            RestoreModifier::Flat => "",
                        }}
                    </span> {restore_type_str(Some(restore_type))}{trigger_modifier_str}
                </EffectLi>
            }
            .into_any()
        }
        SkillEffectType::Resurrect => {
            view! { <EffectLi>{success_chance}"Resurrect"</EffectLi> }.into_any()
        }
        SkillEffectType::Kill => view! { <EffectLi>{success_chance}"Kill"</EffectLi> }.into_any(),
        SkillEffectType::RefreshCooldown {
            skill_filter,
            value,
            modifier,
        } => {
            let value_str = (!(matches!(modifier, RestoreModifier::Percent)
                && value.min.get() == 100.0))
                .then(|| match modifier {
                    RestoreModifier::Percent => view! {
                        {format_min_max(value)}
                        "% of "
                    }
                    .into_any(),
                    RestoreModifier::Flat => view! {
                        {format_min_max_f64(value.min.get() * 0.1, value.max.get() * 0.1)}
                        " seconds from "
                    }
                    .into_any(),
                });

            let skill_filter_str = skill_filter_str(&skill_filter, " ", true);
            let skill_filter_str = if skill_filter_str.is_empty() {
                "All Skills".to_string()
            } else {
                skill_filter_str
            };
            view! { <EffectLi>{success_chance}"Refresh " {value_str} {skill_filter_str} " Cooldown"</EffectLi> }
            .into_any()
        }}
    };

    // let formatted_modifiers = modifiers.map(format_extra_trigger_modifiers);

    let mut conditional_modifiers = skill_effect.conditional_modifiers.clone();
    conditional_modifiers.sort_by_key(|conditional_modifier| {
        (
            conditional_modifier.conditions.first().cloned(),
            conditional_modifier
                .effects
                .first()
                .map(|effect| effect.stat.clone()),
        )
    });
    let has_flat_conditional_modifiers = conditional_modifiers
        .iter()
        .any(|c| c.effects.iter().any(|e| e.modifier == Modifier::Flat));
    let conditional_modifiers_str = conditional_modifiers
        .into_iter()
        .map(format_conditional_modifier)
        .collect::<Vec<_>>();

    // let ignore_stat_effects: Vec<_> = effect
    //     .ignore_stat_effects
    //     .clone()
    //     .into_iter()
    //     .map(format_ignored_stat)
    //     .collect();

    if skip && !has_flat_conditional_modifiers {
        None
    } else {
        Some(view! {
            {base_effects}
            {conditional_modifiers_str}
        })
    }
}

pub fn damage_color(damage_type: DamageType) -> &'static str {
    match damage_type {
        DamageType::Physical => "text-white",
        DamageType::Fire => "text-red-400",
        DamageType::Poison => "text-lime-400",
        DamageType::Storm => "text-amber-400",
    }
}

pub fn format_min_max_f64<T>(min: T, max: T) -> String
where
    T: Into<f64> + PartialEq + Copy,
{
    let min = min.into();
    let max = max.into();
    if min != max {
        format!("{} - {}", format_number(min), format_number(max))
    } else if min != 0.0 {
        format_number(min).to_string()
    } else {
        "".to_string()
    }
}

pub fn format_min_max<T>(value: ChanceRange<ModifiableValue<T>>) -> String
where
    T: std::ops::Add<Output = T> + BaseModifiableValue + Default + Copy,
    T: Into<f64> + PartialEq,
{
    format_min_max_f64(*value.min, *value.max)
}

// fn format_duration<T>(value: ChanceRange<ModifiableValue<T>>) -> impl IntoView
// where
//     T: std::ops::Add<Output = T> + BaseModifiableValue + Default + Copy,
//     T: Into<f64> + PartialEq,
// {
//     let min = (*value.min).into();
//     let max = (*value.max).into();

//     format_duration_values(min, max)
// }

fn format_duration_values(min: f64, max: f64) -> impl IntoView {
    let format_min_max = |min, max| {
        if min != max {
            format!("{:.1} - {:.1}", min, max,)
        } else {
            format!("{:.1}", min)
        }
    };

    if min >= PERMANENT_STATUS_DURATION {
        view! { "permanently" }.into_any()
    } else if min >= 60.0f64 {
        view! {
            "for "
            <span class="font-semibold">{format_min_max(min / 60.0, max / 60.0)}</span>
            " minutes"
        }
        .into_any()
    } else if min > 0.0 {
        view! {
            "for "
            <span class="font-semibold">{format_min_max(min, max)}</span>
            " seconds"
        }
        .into_any()
    } else {
        view! { "for " }.into_any()
    }
}

#[component]
pub fn EffectLi(
    #[prop(optional)] class: Option<&'static str>,
    children: Children,
) -> impl IntoView {
    view! {
        <li class=format!(
            "text-xs xl:text-sm text-violet-200 whitespace-pre-line {}",
            class.unwrap_or(""),
        )>{children()}</li>
    }
}

pub fn format_skill_modifier(skill_modifier: ModifierEffect) -> impl IntoView {
    if let Some(description) = format_status_damage_modifier(&skill_modifier) {
        return view! { <EffectLi>{description}</EffectLi> }.into_any();
    }

    let source_description = match skill_modifier.source {
        ModifierEffectSource::ItemStats {
            required_item,
            item_stats,
        } => {
            format!(
                "Per {}{} on equipped {}:",
                format_number(1.0 / skill_modifier.factor.get()),
                match item_stats {
                    ItemStatsSource::Armor => " Physical Defense".to_string(),
                    ItemStatsSource::Block => "% Block".to_string(),
                    ItemStatsSource::Cooldown => "s Cooldown".to_string(),
                    ItemStatsSource::CritChance => "% Critical Hit Chance".to_string(),
                    ItemStatsSource::CritDamage => "% Critical Hit Damage".to_string(),
                    ItemStatsSource::Damage {
                        damage_type,
                        min_max,
                    } => format!(
                        " {}{}Damage",
                        min_max_str(min_max),
                        damage_type_str(damage_type)
                    ),
                    ItemStatsSource::Target => " Target".into(),
                    ItemStatsSource::Equipped => " Equipped".into(),
                },
                match (required_item.category, required_item.slot) {
                    (Some(category), Some(slot)) => format!(
                        "{} in {}",
                        item_tooltip::item_category_str(category),
                        item_tooltip::item_slot_str(slot)
                    ),
                    (Some(category), None) => item_tooltip::item_category_str(category).into(),
                    (None, Some(slot)) => item_tooltip::item_slot_str(slot).into(),
                    (None, None) => "Item".into(),
                }
            )
        }
        ModifierEffectSource::CharacterStats(stat_converter) => format!(
            "Per {} {}:",
            format_number(1.0 / skill_modifier.factor.get()),
            effects_tooltip::stat_converter_source_str(&stat_converter, false),
        ),
    };
    let effects = formatted_effects_list(skill_modifier.effects);

    view! {
        <EffectLi>{source_description}</EffectLi>
        {effects}
    }
    .into_any()
}

fn format_status_damage_modifier(skill_modifier: &ModifierEffect) -> Option<String> {
    let ModifierEffectSource::ItemStats {
        required_item,
        item_stats:
            ItemStatsSource::Damage {
                damage_type: source_damage_type,
                ..
            },
    } = &skill_modifier.source
    else {
        return None;
    };

    let [effect] = skill_modifier.effects.as_slice() else {
        return None;
    };
    let StatType::StatusPower { status_filter, .. } = &effect.stat else {
        return None;
    };
    if effect.modifier != Modifier::Flat {
        return None;
    }

    let data_context: DataContext = expect_context();

    let status_id = status_filter.status_id.as_ref()?;
    let statuses_specs = data_context.statuses_specs.read_untracked();
    let status_specs = statuses_specs.get(status_id)?;
    let damage_modifier = status_specs
        .effects
        .iter()
        .filter_map(|status_effect| match &status_effect.status_effect_type {
            StatusEffectType::Trigger { trigger_specs, .. } => Some(&trigger_specs.trigger_effect),
            _ => None,
        })
        .flat_map(|trigger_effect| trigger_effect.modifiers.iter())
        .find(|modifier| {
            !modifier.hidden
                && modifier.modifier == Modifier::Flat
                && matches!(
                    &modifier.source,
                    TriggerEffectModifierSource::TriggerStatusValue
                )
                && matches!(&modifier.stat, StatType::Damage { .. })
        })?;
    let StatType::Damage {
        damage_type: result_damage_type,
        ..
    } = &damage_modifier.stat
    else {
        return None;
    };

    let item_name = required_item
        .category
        .map(item_tooltip::item_category_str)
        .or_else(|| required_item.slot.map(item_tooltip::item_slot_str))
        .unwrap_or("Item");
    let scaling = skill_modifier.factor * effect.value * damage_modifier.factor * 100.0;
    let conversion = (*result_damage_type != source_damage_type.map(Into::into))
        .then(|| format!(" as {}Damage", damage_stat_type_str(result_damage_type)));

    Some(format!(
        "{} Damage gains {}% of the equipped {}'s {}Damage{}",
        status_specs.name,
        format_number(scaling.get()),
        item_name,
        damage_type_str(*source_damage_type),
        conversion.unwrap_or_default(),
    ))
}

fn format_conditional_modifier(conditional_modifier: ConditionalModifier) -> impl IntoView {
    conditional_modifier
        .effects
        .into_iter()
        .map(move |effect| {
            let conditions = conditional_modifier.conditions.clone();
            view! {
                <EffectLi>
                    {effects_tooltip::format_stat(
                        &StatEffect {
                            stat: StatType::SkillConditionalModifier {
                                stat: Box::new(effect.stat),
                                skill_filter: Default::default(),
                                conditions,
                            },
                            modifier: effect.modifier,
                            value: effect.value,
                            bypass_ignore: effect.bypass_ignore,
                        },
                    )}
                </EffectLi>
            }

            // if
            // effects_tooltip::effect_li(format!(
            //     "{} against {}Enemies{}",
            //     effects_tooltip::format_flat_stat(&effect.stat, Some(effect.value)),
            //     // skill_filter_str(skill_filter, " with ", true),
            //     conditions_tooltip::format_skill_modifier_conditions_pre(
            //         &conditional_modifier.conditions,
            //         ""
            //     ),
            //     conditions_tooltip::format_skill_modifier_conditions_post(
            //         &conditional_modifier.conditions
            //     )
            // ))
        })
        .collect::<Vec<_>>()
}

pub fn skill_effect_text(
    effect: SkillEffect,
    modifiers: Option<&[TriggerEffectModifier]>,
) -> String {
    let _ = modifiers;
    match effect.effect_type {
        SkillEffectType::WeaponEffect {
            item_slot,
            damage_type,
            ..
        } => {
            let converted_damage = damage_type
                .map(|damage_type| format!(" as {}Damage", damage_type_str(Some(damage_type))))
                .unwrap_or_default();
            format!(
                "Deal {} Damage{converted_damage}",
                item_tooltip::item_slot_str(item_slot)
            )
        }
        SkillEffectType::FlatDamage { damage, .. } => {
            format!(
                "Hit {}Damage",
                damage
                    .keys()
                    .map(|damage_type| damage_type_str(Some(damage_type)))
                    .join(" ")
            )
        }
        SkillEffectType::ApplyStatus { status_id, .. } => {
            let data_context: DataContext = expect_context();
            let status_name = data_context.status_name(&status_id);
            // let status_specs = data_context
            //     .statuses_specs
            //     .read_untracked()
            //     .get(&status_id)
            //     .cloned();

            // TODO: status_str

            format!("Apply {status_name}")
        }
        SkillEffectType::RefreshStatus {
            status_filter,
            value,
            ..
        } => format!(
            "{} {}",
            if value.max.get() < 0.0 {
                "Expire"
            } else {
                "Refresh"
            },
            effects_tooltip::status_filter_str(&status_filter),
        ),
        SkillEffectType::Resurrect => "Resurrect".into(),
        SkillEffectType::Kill => "Kill".into(),
        SkillEffectType::Restore { restore_type, .. } => {
            format!("Restore {}", restore_type_str(Some(restore_type)))
        }

        SkillEffectType::RefreshCooldown { skill_filter, .. } => {
            format!(
                "Refresh {} Cooldown",
                skill_filter_str(&skill_filter, " ", true)
            )
        }
    }
}

fn format_ignored_stat(stat_type: StatType) -> impl IntoView {
    view! {
        <EffectLi class="italic">
            "Unaffected by "{format_multiplier_stat_name(&stat_type)}" Modifiers"
        </EffectLi>
    }
}
