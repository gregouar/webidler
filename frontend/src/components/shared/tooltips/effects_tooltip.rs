use indexmap::IndexMap;

use leptos::{html::*, prelude::*};

use shared::data::{
    chance::ChanceRange,
    character_status::{StatusEffectType, StatusModifier},
    item::ItemSlot,
    item_affix::AffixEffectScope,
    modifier::Modifier,
    passive::PassiveNodeId,
    skill::{SkillRange, SkillRepeat, SkillType},
    stat_effect::{
        DamageStatType, DamageType, LuckyRollType, MinMax, StatConverterSource, StatDamageChaining,
        StatEffect, StatSkillEffectType, StatSkillFilter, StatStatusFilter, StatType,
        StatusDamageType, StatusOnHitValueType, ToDamageTypes,
    },
};

use crate::components::{
    data_context::DataContext,
    shared::tooltips::{
        conditions_tooltip,
        item_tooltip::{self},
        skill_tooltip::{
            self, restore_type_str, skill_filter_str, skill_type_str, skills_type_str,
        },
        status_tooltip::status_tag_str,
        trigger_tooltip,
    },
    ui::number::format_number,
};

pub fn format_effect_value(effect: &StatEffect) -> String {
    match effect.modifier {
        Modifier::Flat => format_number(effect.value),
        Modifier::Increased => {
            let (number_value, word) = if effect.value >= 0.0 {
                (effect.value, "Increased")
            } else {
                let div = (1.0 - effect.value * 0.01).max(0.0);
                (
                    -(if div != 0.0 { effect.value / div } else { 0.0 }),
                    "Reduced",
                )
            };
            if effect.value < 0.0 && number_value.round() >= 100.0 {
                "Remove All".into()
            } else {
                format!("{}% {word}", format_number(number_value))
            }
        }
        Modifier::More => {
            let (number_value, word) = if effect.value >= 0.0 {
                (effect.value, "More")
            } else {
                let div = (1.0 - effect.value * 0.01).max(0.0);
                (-(if div != 0.0 { effect.value / div } else { 0.0 }), "Less")
            };
            if effect.value < 0.0 && number_value.round() >= 100.0 {
                "Remove All".into()
            } else {
                format!("{}% {word}", format_number(number_value))
            }
        }
    }
}

pub fn min_max_str(min_max: Option<MinMax>) -> &'static str {
    match min_max {
        Some(MinMax::Min) => "Minimum ",
        Some(MinMax::Max) => "Maximum ",
        None => "",
    }
}

pub fn armor_stat_type_str(armor_type: &Option<DamageStatType>) -> &'static str {
    match armor_type {
        Some(armor_type) => match armor_type {
            DamageStatType::Physical => "Physical Defense",
            DamageStatType::Fire => "Fire Defense",
            DamageStatType::Poison => "Toxic Defense",
            DamageStatType::Storm => "Storm Defense",
            DamageStatType::Elemental => "Elemental Defenses",
        },
        None => "All Defenses",
    }
}

pub fn damage_stat_type_str(damage_type: &Option<DamageStatType>) -> &'static str {
    match damage_type {
        Some(damage_type) => match damage_type {
            DamageStatType::Physical => "Physical ",
            DamageStatType::Fire => "Fire ",
            DamageStatType::Poison => "Toxic ",
            DamageStatType::Storm => "Storm ",
            DamageStatType::Elemental => "Elemental ",
        },
        None => "",
    }
}

pub fn damage_type_str(damage_type: Option<DamageType>) -> &'static str {
    match damage_type {
        Some(damage_type) => match damage_type {
            DamageType::Physical => "Physical ",
            DamageType::Fire => "Fire ",
            DamageType::Poison => "Toxic ",
            DamageType::Storm => "Storm ",
        },
        None => "",
    }
}

pub fn damage_over_time_type_str(damage_type: Option<DamageType>) -> &'static str {
    match damage_type {
        Some(damage_type) => match damage_type {
            DamageType::Physical => "Physical Damage over Time",
            DamageType::Fire => "Fire Damage over Time",
            DamageType::Poison => "Toxic Damage over Time",
            DamageType::Storm => "Storm Damage over Time",
        },
        None => "Damage over Time",
    }
}

pub fn is_hit_str(is_hit: &Option<bool>) -> &'static str {
    match is_hit {
        Some(true) => "Hit ",
        Some(false) => "Non-hit ",
        None => "",
    }
}

pub fn lucky_roll_str(roll_type: &LuckyRollType) -> String {
    match roll_type {
        LuckyRollType::Damage { damage_type } => {
            format!("{}Damage", damage_type_str(*damage_type))
        }
        LuckyRollType::Block => "Chance to Block".into(),
        LuckyRollType::Evade(damage_type) => format!(
            "Chance to Evade {}",
            damage_over_time_type_str(*damage_type)
        ),
        LuckyRollType::CritChance => "Chance to Critical Hit".into(),
        LuckyRollType::SuccessChance { effect_type } => {
            format!(
                "Success Chance to {}",
                stat_skill_effect_type_str(effect_type.as_ref())
            )
        }
    }
}

pub fn stat_converter_source_str(
    stat_converter_source: &StatConverterSource,
    uncapped: bool,
) -> String {
    let uncapped_str = if uncapped { "Uncapped " } else { "" };
    match stat_converter_source {
        StatConverterSource::CritDamage => "Critical Hit Damage".into(),
        StatConverterSource::Damage {
            damage_type,
            min_max,
        } => {
            format!(
                "{}Base {}Hit Damage",
                min_max_str(*min_max),
                damage_type_str(*damage_type)
            )
        }
        StatConverterSource::StatusDuration {
            status_filter,
            min_max,
        } => {
            format!(
                "{} {}Duration",
                status_filter_str(status_filter),
                min_max_str(*min_max),
            )
        }
        // StatConverterSource::DamageOverTime {
        //     damage_type,
        //     min_max,
        // } => {
        //     format!(
        //         "{}Base {}",
        //         min_max_str(min_max),
        //         damage_over_time_type_str(damage_type)
        //     )
        // }
        StatConverterSource::MaxLife => "Maximum Life".into(),
        StatConverterSource::MaxMana => "Maximum Mana".into(),
        StatConverterSource::ManaRegen => "Mana Regeneration".into(),
        StatConverterSource::LifeRegen => "Life Regeneration".into(),
        StatConverterSource::Block(skill_type) => {
            format!(
                "{}{}Block Chance",
                uncapped_str,
                skill_type_str(Some(*skill_type))
            )
        }
        StatConverterSource::Evade(damage_type) => {
            format!(
                "{}{} Evade Chance",
                uncapped_str,
                damage_over_time_type_str(*damage_type)
            )
        }
        StatConverterSource::Armor { damage_type } => {
            format!("Global {}Defense", damage_type_str(*damage_type))
        }
    }
}

// fn to_skill_type_str(skill_type: Option<SkillType>) -> &'static str {
//     match skill_type {
//         Some(SkillType::Attack) => " to Attacks",
//         Some(SkillType::Spell) => " to Spells",
//         Some(SkillType::Curse) => " to Curses",
//         Some(SkillType::Blessing) => " to Blessings",
//         Some(SkillType::Other) => " to ???",
//         None => "",
//     }
// }

// fn with_skill_type_str(skill_type: Option<SkillType>) -> &'static str {
//     match skill_type {
//         Some(SkillType::Attack) => " with Attacks",
//         Some(SkillType::Spell) => " with Spells",
//         Some(SkillType::Curse) => " with Curses",
//         Some(SkillType::Blessing) => " with Blessings",
//         Some(SkillType::Other) => " with ???",
//         None => "",
//     }
// }

pub fn skill_status_filter_str(
    skill_filter: &StatSkillFilter,
    status_filter: &StatStatusFilter,
    plural: bool,
) -> String {
    match (
        skill_filter.skill_id.as_ref(),
        skill_filter.skill_type,
        status_filter,
    ) {
        (None, None, _) if is_empty_status_filter(status_filter) => "Effects over Time".to_string(),
        (None, Some(SkillType::Blessing | SkillType::Curse), _)
            if is_empty_status_filter(status_filter) =>
        {
            skill_filter_str(skill_filter, "", plural)
        }
        (_, _, status_filter) => {
            if plural {
                format!(
                    "{}{}",
                    status_filter_str(status_filter),
                    skill_filter_str(skill_filter, " with ", true),
                )
            } else {
                format!(
                    "{}{}",
                    skill_filter_str(skill_filter, "", false),
                    status_filter_name(status_filter, false)
                )
            }
        }
    }
}

pub fn status_filter_str(status_filter: &StatStatusFilter) -> String {
    status_filter_name(status_filter, true)
}

pub fn status_filter_name(status_filter: &StatStatusFilter, plural: bool) -> String {
    if let Some(status_id) = &status_filter.status_id {
        let data_context: DataContext = expect_context();
        data_context.status_name(status_id)
    } else if let Some(tag) = status_filter.status_tag {
        let buff_str = match status_filter.debuff {
            Some(true) => "Debuff",
            Some(false) => "Buff",
            None => "Effect",
        };
        format!(
            "{} {buff_str}{}",
            status_tag_str(tag),
            if plural { "s" } else { "" }
        )
    } else if let Some(damage_type) = status_filter.damage_type {
        status_damage_type_str(damage_type).into()
    } else {
        match status_filter.debuff {
            Some(true) => "Debuffs".to_string(),
            Some(false) => "Buffs".to_string(),
            None => "Effects over Time".to_string(),
        }
    }
}

pub fn status_type_value_str(status_filter: &StatStatusFilter) -> String {
    if let Some(status_id) = &status_filter.status_id {
        let data_context: DataContext = expect_context();
        format!(
            "{} {}",
            data_context.status_name(status_id),
            if data_context
                .statuses_specs
                .read_untracked()
                .get(status_id)
                .map(|status_specs| status_specs.damage_type.is_some())
                .unwrap_or_default()
            {
                "Damage"
            } else {
                "Effects"
            }
        )
    } else if let Some(tag) = status_filter.status_tag {
        let buff_str = match status_filter.debuff {
            Some(true) => "Debuffs",
            Some(false) => "Buffs",
            None => "Effects",
        };
        format!("{} {buff_str}", status_tag_str(tag))
    } else if let Some(damage_type) = status_filter.damage_type {
        status_damage_type_str(damage_type).into()
    } else {
        "Effects over Time".to_string()
    }
}

fn is_empty_status_filter(status_filter: &StatStatusFilter) -> bool {
    *status_filter == Default::default()
}

pub(super) fn status_damage_type_str(damage_type: StatusDamageType) -> &'static str {
    match damage_type {
        StatusDamageType::None => "Non-damaging Effects over Time",
        StatusDamageType::Any => damage_over_time_type_str(None),
        StatusDamageType::Physical => damage_over_time_type_str(Some(DamageType::Physical)),
        StatusDamageType::Fire => damage_over_time_type_str(Some(DamageType::Fire)),
        StatusDamageType::Poison => damage_over_time_type_str(Some(DamageType::Poison)),
        StatusDamageType::Storm => damage_over_time_type_str(Some(DamageType::Storm)),
    }
}

pub fn stat_skill_effect_type_str(effect_type: Option<&StatSkillEffectType>) -> String {
    match effect_type {
        Some(skill_effect_type) => match skill_effect_type {
            StatSkillEffectType::WeaponEffect => "Weapon Effect".into(),
            StatSkillEffectType::FlatDamage {} => "Hit".into(),
            StatSkillEffectType::ApplyStatus { status_filter } => {
                format!("Apply {}", status_filter_str(status_filter))
            }
            StatSkillEffectType::RefreshStatus => "Refresh Statuses".into(),
            StatSkillEffectType::Restore { restore_type } => {
                format!("Restore{}", restore_type_str(*restore_type))
            }
            StatSkillEffectType::Resurrect => "Resurrect".into(),
            StatSkillEffectType::Kill => "Kill".into(),
            StatSkillEffectType::RefreshCooldown => "Refresh Skills".into(),
        },
        None => "All Skill Effects".into(),
    }
}

pub fn scope_str(scope: AffixEffectScope) -> &'static str {
    match scope {
        AffixEffectScope::Local => "Local",
        AffixEffectScope::Global => "Global",
    }
}

pub fn effect_li(text: String) -> impl IntoView {
    view! { <li class="text-blue-400 whitespace-pre-line">{text}</li> }
}

pub fn formatted_effects_list(
    mut affix_effects: Vec<StatEffect>,
    // scope: AffixEffectScope,
) -> Vec<impl IntoView> {
    use StatType::*;

    // let _ = scope; // TODO: maybe later display scope for some effects like armor

    affix_effects.sort_by_key(|effect| (effect.stat.clone(), effect.modifier));

    let mut merged: Vec<String> = Vec::with_capacity(affix_effects.len());

    // This will be used to merge added min and added max damage together
    let mut min_damage: IndexMap<(StatSkillFilter, DamageType, bool), f64> = IndexMap::new();
    let mut max_damage: IndexMap<(StatSkillFilter, DamageType, bool), f64> = IndexMap::new();

    for effect in affix_effects.iter().rev() {
        match (effect.modifier, &effect.stat) {
            (
                Modifier::Flat,
                Damage {
                    skill_filter,
                    damage_type,
                    min_max: Some(MinMax::Min),
                    is_hit: None,
                },
            ) => {
                for damage_type in damage_type.to_damage_types() {
                    min_damage.insert(
                        (skill_filter.clone(), *damage_type, effect.value >= 0.0),
                        effect.value,
                    );
                }
            }
            (
                Modifier::Flat,
                Damage {
                    skill_filter,
                    damage_type,
                    min_max: Some(MinMax::Max),
                    is_hit: None,
                },
            ) => {
                for damage_type in damage_type.to_damage_types() {
                    max_damage.insert(
                        (skill_filter.clone(), *damage_type, effect.value >= 0.0),
                        effect.value,
                    );
                }
            }
            _ => {
                let formatted_stat = format_stat(effect);
                if !formatted_stat.is_empty() {
                    merged.push(format_stat(effect))
                }
            }
        }
    }

    for (k, min_flat) in min_damage.iter() {
        let damage_type_name = match k.1 {
            DamageType::Poison => "Poison ",
            damage_type => damage_type_str(Some(damage_type)),
        };
        if let Some(max_flat) = max_damage.get(k) {
            let (skill_filter, _, positive) = k;
            merged.push(format!(
                "{} {} - {} {}Damage{}",
                positive_str(*positive),
                format_number(*min_flat),
                format_number(*max_flat),
                damage_type_name,
                skill_filter_str(skill_filter, " to ", true)
            ));
        } else {
            let (skill_filter, _, positive) = k;
            merged.push(format!(
                "{} {} Minimum {}Damage{}",
                positive_str(*positive),
                format_number(*min_flat),
                damage_type_name,
                skill_filter_str(skill_filter, " to ", true)
            ));
        }
    }

    for (k, max_flat) in max_damage.iter() {
        let damage_type_name = match k.1 {
            DamageType::Poison => "Poison ",
            damage_type => damage_type_str(Some(damage_type)),
        };
        if !min_damage.contains_key(k) {
            let (skill_filter, _, positive) = k;
            merged.push(format!(
                "{} {} Maximum {}Damage{}",
                positive_str(*positive),
                format_number(*max_flat),
                damage_type_name,
                skill_filter_str(skill_filter, " to ", true)
            ));
        }
    }

    merged.into_iter().rev().map(effect_li).collect()
}

fn positive_str(positive: bool) -> &'static str {
    if positive { "Adds" } else { "Removes" }
}

pub fn format_stat(effect: &StatEffect) -> String {
    if effect.value == 0.0 {
        "".to_string()
        // "No Effect".to_string()
    } else if let StatType::StatConverter(stat_converter_specs) = &effect.stat {
        if let StatConverterSource::StatusDuration { .. } = &stat_converter_specs.source
            && stat_converter_specs.is_extra
        {
            format!(
                "{} per second of {}",
                format_stat(&StatEffect {
                    stat: (*stat_converter_specs.stat).clone(),
                    modifier: effect.modifier,
                    value: effect.value,
                    bypass_ignore: effect.bypass_ignore
                }),
                stat_converter_source_str(
                    &stat_converter_specs.source,
                    stat_converter_specs.uncapped
                )
            )
        } else {
            let extra_str = match stat_converter_specs.is_extra {
                true => "gained as",
                false => "converted to",
            };
            let value = if let StatConverterSource::LifeRegen | StatConverterSource::ManaRegen =
                stat_converter_specs.source
                && effect.modifier != Modifier::Flat
            {
                effect.value * 10.0
            } else {
                effect.value
            };
            format!(
                "{}% of {} {extra_str} {}{}{}",
                format_flat_number(Some(value), false),
                stat_converter_source_str(
                    &stat_converter_specs.source,
                    stat_converter_specs.uncapped
                ),
                modifier_str(effect.modifier),
                format_multiplier_stat_name(&stat_converter_specs.stat),
                skill_filter_str(&stat_converter_specs.skill_filter, " with ", true),
            )
        }
    } else if let StatType::StatConditionalModifier {
        stat,
        conditions,
        conditions_duration,
    } = &effect.stat
    {
        format!(
            "{} {}{}{}",
            format_stat(&StatEffect {
                stat: *stat.clone(),
                modifier: effect.modifier,
                value: effect.value,
                bypass_ignore: effect.bypass_ignore
            }),
            conditions_tooltip::format_skill_modifier_conditions_pre(conditions, "when "),
            conditions_tooltip::format_skill_modifier_conditions_post(
                conditions,
                "while",
                " on yourself"
            ),
            conditions_tooltip::format_conditions_duration(*conditions_duration),
        )
    } else {
        match effect.modifier {
            Modifier::Increased | Modifier::More => format_multiplier_stat(effect),
            Modifier::Flat => format_flat_stat(&effect.stat, Some(effect.value)),
        }
    }
}

pub fn modifier_str(modifier: Modifier) -> &'static str {
    match modifier {
        Modifier::Increased => "Increased ",
        Modifier::More => "More ",
        Modifier::Flat => "",
    }
}

pub fn format_multiplier_stat(effect: &StatEffect) -> String {
    if let StatType::CritDamageTaken { skill_type } = effect.stat
        && effect.modifier == Modifier::More
        && effect.value <= -1e300
    {
        return format!("Immune to {}Critical Hits", skill_type_str(skill_type));
    }

    if let StatType::Damage { .. }
    | StatType::StatusPower {
        status_filter: StatStatusFilter {
            damage_type: Some(_),
            ..
        },
        ..
    } = &effect.stat
        && effect.modifier == Modifier::More
        && effect.value <= -1e300
    {
        return format!("Cannot deal {}", format_multiplier_stat_name(&effect.stat));
    }

    format!(
        "{} {}",
        format_effect_value(effect),
        // scope_str(scope),
        format_multiplier_stat_name(&effect.stat),
    )
}

pub fn format_multiplier_stat_name(stat: &StatType) -> String {
    let data_context: DataContext = expect_context();
    match stat {
        StatType::MaxPlayerLevel => "Maximum Player Level".to_string(),
        StatType::Life => "Maximum Life".to_string(),
        StatType::LifeRegen => "Life Regeneration".to_string(),
        StatType::Mana => "Maximum Mana".to_string(),
        StatType::ManaRegen => "Mana Regeneration".to_string(),
        StatType::ManaCost { skill_filter } => {
            format!("{}Mana Cost", skill_filter_str(skill_filter, "", false))
        }
        StatType::Armor(armor_type) => armor_stat_type_str(armor_type).to_string(),
        StatType::TakeFromManaBeforeLife => "Damage taken from Mana before Life".to_string(),
        StatType::TakeFromLifeBeforeMana => "Life spent instead of Mana".to_string(),
        StatType::Block(skill_type) => format!("{}Block Chance", skill_type_str(*skill_type)),
        StatType::BlockDamageTaken => "Blocked Damage Taken".to_string(),
        StatType::BlockBypass {
            skill_filter,
            item_slot,
        } => format!(
            "Bypass Blocked {}Hits{}",
            skill_filter_str(skill_filter, "", false),
            with_item_slot_str(item_slot),
        ),
        StatType::EvadeDamageTaken => "Evaded Damage over Time Taken".to_string(),
        StatType::Evade(damage_type) => {
            format!(
                "Chance to Evade {}",
                damage_over_time_type_str(*damage_type)
            )
        }
        StatType::EvadeBypass {
            skill_filter,
            damage_type,
        } => {
            format!(
                "Bypass {} Evade{}",
                damage_over_time_type_str(*damage_type),
                skill_filter_str(skill_filter, " with ", true),
            )
        }
        StatType::Damage {
            skill_filter,
            damage_type,
            min_max,
            is_hit,
        } => format!(
            "{}{}{}Damage{}",
            min_max_str(*min_max),
            damage_stat_type_str(damage_type),
            is_hit_str(is_hit),
            skill_filter_str(skill_filter, " with ", true),
        ),
        StatType::Restore {
            restore_type,
            skill_filter,
            modifier_description: _,
        } => {
            format!(
                "Restore{} Effects{}",
                restore_type_str(*restore_type),
                skill_filter_str(skill_filter, " with ", true)
            )
        }
        StatType::CritChance(skill_filter) => {
            format!(
                "{}Critical Hit Chance",
                skill_filter_str(skill_filter, "", false)
            )
        }
        StatType::CritDamage(skill_filter) => {
            format!(
                "{}Critical Hit Damage",
                skill_filter_str(skill_filter, "", false)
            )
        }
        StatType::StatusPower {
            status_filter,
            skill_filter,
            min_max,
        } => {
            format!(
                "{}{}{}",
                min_max_str(*min_max),
                skill_filter_str(skill_filter, "", false),
                status_type_value_str(status_filter)
            )
        }
        StatType::StatusDuration {
            status_filter,
            skill_filter,
        } => {
            format!(
                "{} Duration",
                skill_status_filter_str(skill_filter, status_filter, true)
            )
        }
        StatType::StatusEscalation {
            status_filter,
            skill_filter,
        } => {
            format!(
                "{} Escalation{}",
                status_filter_str(status_filter),
                skill_filter_str(skill_filter, " with ", true),
            )
        }
        StatType::StatusStacks {
            status_filter,
            skill_filter,
        } => {
            format!(
                "Maximum {} Stacks{}",
                status_filter_str(status_filter),
                skill_filter_str(skill_filter, " with ", true),
            )
        }
        StatType::StatusApplyStacks {
            status_filter,
            skill_filter,
        } => {
            format!(
                "{} Stacks{} applied",
                status_filter_str(status_filter),
                skill_filter_str(skill_filter, " with ", true),
            )
        }
        StatType::StatusFaster {
            status_filter,
            skill_filter,
        } => {
            format!(
                "{} Compression{}",
                status_filter_str(status_filter),
                skill_filter_str(skill_filter, " with ", true),
            )
        }
        StatType::StatusResistance {
            status_id,
            status_tag,
        } => {
            let status_filter = StatStatusFilter {
                status_id: status_id.clone(),
                status_tag: *status_tag,
                ..Default::default()
            };
            format!("{} Resilience", status_filter_str(&status_filter))
        }
        StatType::Speed(skill_filter) => {
            let skill_str = skill_filter_str(skill_filter, "", false);
            format!(
                "{}Speed",
                if skill_str.is_empty() {
                    "Action "
                } else {
                    &skill_str
                }
            )
        }
        StatType::MovementSpeed => "Movement Speed".to_string(),
        StatType::GoldFind => "Gold Find".to_string(),
        StatType::ItemRarity => "Items Rarity".to_string(),
        StatType::ItemAreaChance => "Chance to Find Area Items".to_string(),
        StatType::ItemLevel => "Items Power Level".to_string(),
        StatType::GemsFind => "Demonic Incense Find".to_string(),
        StatType::PowerLevel => "Power Level".to_string(),
        StatType::DamageTaken {
            skill_type,
            damage_type,
        } => format!(
            "{}{}Damage Taken",
            damage_type_str(*damage_type),
            skill_type_str(*skill_type)
        ),
        StatType::CritDamageTaken { skill_type } => {
            format!("{}Critical Hit Damage Taken", skill_type_str(*skill_type))
        }
        StatType::ThreatGain => "Threat Gain".into(),
        StatType::Lucky {
            skill_filter,
            roll_type,
        } => format!(
            "Luck {}{}",
            lucky_roll_str(roll_type),
            skill_filter_str(skill_filter, " to ", true)
        ),
        StatType::SuccessChance {
            skill_filter,
            effect_type,
        } => format!(
            "Chance to {}{}",
            stat_skill_effect_type_str(effect_type.as_ref()),
            skill_filter_str(skill_filter, " with ", true),
        ),
        StatType::RefreshedCooldown { skill_filter } => format!(
            "Refreshed Cooldown{}",
            skill_filter_str(skill_filter, " with ", true)
        ),
        StatType::DamageChaining(StatDamageChaining {
            source_damage_type,
            target_damage_type,
            skill_filter,
            item_slot,
            conditions,
        }) => {
            format!(
                "{}Damage dealt as {}Damage{}{}{}",
                damage_type_str(Some(*source_damage_type)),
                damage_type_str(Some(*target_damage_type)),
                with_item_slot_str(item_slot),
                skill_filter_str(skill_filter, " with ", true),
                if !conditions.is_empty() {
                    format!(
                        " against {}Enemies{}",
                        conditions_tooltip::format_skill_modifier_conditions_pre(conditions, ""),
                        conditions_tooltip::format_skill_modifier_conditions_post(
                            conditions, "", ""
                        )
                    )
                } else {
                    "".to_string()
                }
            )
        }
        StatType::RestoreOnHit {
            restore_type,
            skill_type,
        } => {
            format!(
                "{} gained on {}Hit",
                restore_type_str(Some(*restore_type)),
                skill_type_str(*skill_type)
            )
        }
        StatType::StatusOnHit {
            status_id,
            skill_type,
            item_slot,
            value_type,
        } => {
            let status_name = data_context.status_name(status_id);
            match value_type {
                StatusOnHitValueType::Power => format!(
                    "{} Effects on {}Hit{}",
                    status_name,
                    skill_type_str(*skill_type),
                    with_item_slot_str(item_slot)
                ),
                StatusOnHitValueType::Chance => format!(
                    "Chance to Apply {} on {}Hit{}",
                    status_name,
                    skill_type_str(*skill_type),
                    with_item_slot_str(item_slot)
                ),
            }
        }
        StatType::KillOnHit { .. } => "todo".to_string(),
        StatType::SkillLevel(skill_filter) => {
            format!("{} Skill Level", skill_filter_str(skill_filter, "", false))
        }
        StatType::SkillConditionalModifier {
            stat,
            skill_filter,
            conditions,
        } => format!(
            "{}{} against {}Enemies{}",
            format_multiplier_stat_name(stat),
            skill_filter_str(skill_filter, " with ", true),
            conditions_tooltip::format_skill_modifier_conditions_pre(conditions, ""),
            conditions_tooltip::format_skill_modifier_conditions_post(conditions, "", "")
        ),
        StatType::SkillTargetModifier { .. } => "TODO?".into(),
        StatType::SkillEffectModifier { .. } => "TODO?".into(),
        StatType::SkillRepeat {
            skill_filter,
            apply_triggers: _,
        } => {
            format!("{}Repeat/Chain", skill_filter_str(skill_filter, "", true))
        }
        StatType::TriggerEffectModifier {
            stat,
            source,
            skill_filter,
        } => format!(
            "{}{}{}",
            format_multiplier_stat_name(stat),
            trigger_tooltip::format_trigger_modifier_per(source),
            skill_filter_str(skill_filter, " with ", true)
        ),
        StatType::StatConditionalModifier {
            stat,
            conditions,
            conditions_duration,
        } => format!(
            "{} {}{}{}",
            format_multiplier_stat_name(stat),
            conditions_tooltip::format_skill_modifier_conditions_pre(conditions, "when "),
            conditions_tooltip::format_skill_modifier_conditions_post(
                conditions,
                "while",
                " on yourself"
            ),
            conditions_tooltip::format_conditions_duration(*conditions_duration),
        ),
        StatType::StatConverter(stat_converter_specs) => {
            if stat_converter_specs.is_extra {
                format!(
                    "Gain {} as {}{}",
                    stat_converter_source_str(
                        &stat_converter_specs.source,
                        stat_converter_specs.uncapped
                    ),
                    format_multiplier_stat_name(&stat_converter_specs.stat),
                    skill_filter_str(&stat_converter_specs.skill_filter, " with ", true),
                )
            } else {
                format!(
                    "Convert {} to {}{}",
                    stat_converter_source_str(
                        &stat_converter_specs.source,
                        stat_converter_specs.uncapped
                    ),
                    format_multiplier_stat_name(&stat_converter_specs.stat),
                    skill_filter_str(&stat_converter_specs.skill_filter, " with ", true),
                )
            }
        }
        StatType::AllocatePassive(_) => "XXX".into(),
        StatType::RemoveSlotUse(_) => "XXX".into(),
        StatType::Description(description) | StatType::Description2(description) => {
            description.clone()
        }
    }
}

pub fn format_flat_stat(stat: &StatType, value: Option<f64>) -> String {
    let data_context: DataContext = expect_context();
    match stat {
        StatType::MaxPlayerLevel => format!(
            "{} Maximum Player Level",
            format_adds_removes(value, false, "")
        ),
        StatType::Life => format!("{} Maximum Life", format_adds_removes(value, false, "")),
        StatType::LifeRegen => format!(
            "{} Life Regeneration per second",
            format_adds_removes(value.map(|value| value * 0.1), true, "%")
        ),
        StatType::Mana => format!("{} Maximum Mana", format_adds_removes(value, false, "")),
        StatType::ManaRegen => format!(
            "{} Mana Regeneration per second",
            format_adds_removes(value.map(|value| value * 0.1), true, "%")
        ),
        StatType::ManaCost { skill_filter } => format!(
            "{} Mana Cost{}",
            format_adds_removes(value, false, ""),
            skill_filter_str(skill_filter, " to ", true)
        ),
        StatType::Armor(armor_type) => format!(
            "{} {}",
            format_adds_removes(value, false, ""),
            armor_stat_type_str(armor_type)
        ),
        StatType::TakeFromManaBeforeLife => {
            format!(
                "{} Damage taken from Mana before Life",
                format_adds_removes(value, false, "% of")
            )
        }
        StatType::TakeFromLifeBeforeMana => {
            format!(
                "{} Life spent instead of Mana",
                format_adds_removes(value, false, "% of")
            )
        }
        StatType::Block(skill_type) => format!(
            "{} Chance to Block {}",
            format_adds_removes(value, false, "%"),
            skills_type_str(*skill_type)
        ),
        StatType::BlockDamageTaken => {
            format!(
                "Take {}% of Blocked Damage",
                format_flat_number(value, false)
            )
        }
        StatType::BlockBypass {
            skill_filter,
            item_slot,
        } => {
            format!(
                "Blocked {}Hits{} deal {}% of Damage",
                skill_filter_str(skill_filter, "", false),
                with_item_slot_str(item_slot),
                format_flat_number(value, false)
            )
        }
        StatType::Evade(damage_type) => format!(
            "{} Chance to Evade {}",
            format_adds_removes(value, false, "%"),
            damage_over_time_type_str(*damage_type)
        ),
        StatType::EvadeDamageTaken => {
            format!(
                "Take {}% of Evaded Damage over Time",
                format_flat_number(value, false)
            )
        }
        StatType::EvadeBypass {
            skill_filter,
            damage_type,
        } => {
            format!(
                "Avoided {}{} deal {}% of Damage",
                damage_over_time_type_str(*damage_type),
                skill_filter_str(skill_filter, " with ", true),
                format_flat_number(value, false)
            )
        }
        StatType::Damage {
            skill_filter,
            damage_type,
            min_max,
            is_hit,
        } => format!(
            "{} {}{}{}Damage{}",
            format_adds_removes(value, false, ""),
            min_max_str(*min_max),
            damage_stat_type_str(damage_type),
            is_hit_str(is_hit),
            skill_filter_str(skill_filter, " to ", true)
        ),
        StatType::Restore {
            restore_type,
            skill_filter,
            modifier_description,
        } => {
            format!(
                "Restore {}{} additional{}{}",
                format_flat_number(value, false),
                match modifier_description {
                    shared::data::skill::RestoreModifier::Flat => "",
                    shared::data::skill::RestoreModifier::Percent => "%",
                },
                restore_type_str(*restore_type),
                skill_filter_str(skill_filter, " with ", true)
            )
        }
        StatType::CritChance(skill_filter) => {
            let unwrap_value = value.unwrap_or_default();
            if unwrap_value >= 100.0 {
                format!(
                    "Guaranteed Critical Hit Chance{}",
                    skill_filter_str(skill_filter, " with ", true)
                )
            } else {
                format!(
                    "{} Critical Hit Chance{}",
                    format_adds_removes(value, false, "%"),
                    skill_filter_str(skill_filter, " to ", true)
                )
            }
        }
        StatType::CritDamage(skill_filter) => format!(
            "{} Critical Hit Damage{}",
            format_adds_removes(value, false, "%"),
            skill_filter_str(skill_filter, " to ", true)
        ),
        StatType::StatusPower {
            status_filter,
            skill_filter,
            min_max,
        } => format_status_power(value, status_filter, skill_filter, min_max),
        StatType::StatusDuration {
            status_filter,
            skill_filter,
        } => {
            if value.unwrap_or_default() >= 99999.0 {
                format!(
                    "{} never expire",
                    skill_status_filter_str(skill_filter, status_filter, true)
                )
            } else if value.unwrap_or_default() <= -99999.0 {
                format!(
                    "{} have no effects",
                    skill_status_filter_str(skill_filter, status_filter, true)
                )
            } else {
                format!(
                    "{} seconds Duration to {}",
                    format_adds_removes(value.map(|v| v * 0.1), true, ""),
                    skill_status_filter_str(skill_filter, status_filter, true)
                )
            }
        }
        StatType::StatusEscalation {
            status_filter,
            skill_filter,
        } => {
            format!(
                "{}{} Escalates by {}% More Damage per second",
                status_filter_str(status_filter),
                skill_filter_str(skill_filter, " inflicted by ", true),
                format_flat_number(value, false),
            )
        }
        StatType::StatusFaster {
            status_filter,
            skill_filter,
        } => {
            format!(
                "{}{} Deal Damage {}% Faster",
                status_filter_str(status_filter),
                skill_filter_str(skill_filter, " inflicted by ", true),
                format_flat_number(value, false),
            )
        }
        StatType::StatusStacks {
            status_filter,
            skill_filter,
        } => {
            format!(
                "{}{} can Stack up to {} additional time{}",
                status_filter_str(status_filter),
                skill_filter_str(skill_filter, " inflicted by ", true),
                format_flat_number(value, false),
                if value.unwrap_or(2.0) > 1.0 { "s" } else { "" }
            )
        }
        StatType::StatusApplyStacks {
            status_filter,
            skill_filter,
        } => {
            format!(
                "Apply {} extra Stacks of {}{}",
                format_flat_number(value, false),
                status_filter_str(status_filter),
                skill_filter_str(skill_filter, " inflicted by ", true),
            )
        }
        StatType::StatusResistance {
            status_id,
            status_tag,
        } => {
            let status_filter = StatStatusFilter {
                status_id: status_id.clone(),
                status_tag: *status_tag,
                ..Default::default()
            };
            if value.unwrap_or_default() >= 100.0 {
                format!("Immune to {}", status_type_value_str(&status_filter))
            } else {
                format!(
                    "{}% Resilience to {}",
                    format_adds_removes(value, false, ""),
                    status_type_value_str(&status_filter)
                )
            }
        }
        StatType::Speed(skill_filter) => {
            if value.unwrap_or_default() >= 0.0 {
                format!(
                    "Removes {}s Cooldown{}",
                    format_flat_number(value.map(|v| v * 0.1), true),
                    skill_filter_str(skill_filter, " to ", true)
                )
            } else {
                format!(
                    "Adds {}s Cooldown{}",
                    format_flat_number(value.map(|v| -v * 0.1), true),
                    skill_filter_str(skill_filter, " to ", true)
                )
            }
        }
        StatType::MovementSpeed => {
            format!("-{}s Movement Cooldown", format_flat_number(value, true))
        }
        StatType::GoldFind => format!("Adds {} Gold per Kill", format_flat_number(value, false)),
        StatType::GemsFind => "TODO".to_string(),
        StatType::ItemRarity => format!("Adds {}% Items Rarity", format_flat_number(value, false)),
        StatType::ItemAreaChance => format!(
            "Adds {}% Chance to Find Area Items",
            format_flat_number(value, false)
        ),
        StatType::ItemLevel => {
            format!(
                "+{} Levels to Items Power",
                format_flat_number(value, false)
            )
        }
        StatType::PowerLevel => {
            format!(
                "+{} Levels to Monsters Power",
                format_flat_number(value, false)
            )
        }
        StatType::ThreatGain => {
            if value.unwrap_or_default() >= 0.0 {
                format!("Gain {}% Extra Threat ", format_flat_number(value, false))
            } else {
                format!(
                    "Gain {}% Less Threat",
                    format_flat_number(value.map(|v| -v), false)
                )
            }
        }
        StatType::DamageTaken {
            skill_type,
            damage_type,
        } => {
            format!(
                "{} extra {}{}Damage Taken",
                format_flat_number(value, false),
                damage_type_str(*damage_type),
                skill_type_str(*skill_type)
            )
        }
        StatType::CritDamageTaken { skill_type } => format!(
            "{} extra {}Critical Hit Damage Taken",
            format_flat_number(value, false),
            skill_type_str(*skill_type)
        ),
        StatType::Lucky {
            skill_filter,
            roll_type,
        } => {
            let luck_type = skill_filter_str(skill_filter, "", false) + &lucky_roll_str(roll_type);
            let unwrap_value = value.unwrap_or_default();
            if unwrap_value >= 100.0 {
                format!("{luck_type} is Lucky",)
            } else if unwrap_value <= -100.0 {
                format!("{luck_type} is Unlucky",)
            } else {
                format!(
                    "{} Luck Chance to {luck_type}",
                    format_adds_removes(value, false, "%")
                )
            }
        }
        StatType::StatConverter(stat_converter_specs) => {
            let extra_str = match stat_converter_specs.is_extra {
                true => "gained as",
                false => "converted to",
            };
            format!(
                "{}% of {} {extra_str} {}{}",
                format_flat_number(value, false),
                stat_converter_source_str(
                    &stat_converter_specs.source,
                    stat_converter_specs.uncapped
                ),
                format_multiplier_stat_name(&stat_converter_specs.stat),
                skill_filter_str(&stat_converter_specs.skill_filter, " with ", true),
            )
        }
        StatType::SuccessChance {
            skill_filter,
            effect_type,
        } => {
            let unwrap_value = value.unwrap_or_default();
            if unwrap_value >= 100.0 {
                format!(
                    "Guaranteed to {}{}",
                    stat_skill_effect_type_str(effect_type.as_ref()),
                    skill_filter_str(skill_filter, " with ", true),
                )
            } else if unwrap_value <= -100.0 {
                format!(
                    "Impossible to {}{}",
                    stat_skill_effect_type_str(effect_type.as_ref()),
                    skill_filter_str(skill_filter, " with ", true),
                )
            } else {
                format!(
                    "{} Chance to {}{}",
                    format_adds_removes(value, false, "%"),
                    stat_skill_effect_type_str(effect_type.as_ref()),
                    skill_filter_str(skill_filter, " with ", true),
                )
            }
        }
        StatType::RefreshedCooldown { skill_filter } => {
            format!(
                "{} seconds to Refreshed Cooldown{}",
                format_adds_removes(value.map(|v| v * 0.1), true, ""),
                skill_filter_str(skill_filter, " with ", true)
            )
        }
        StatType::DamageChaining(StatDamageChaining {
            source_damage_type,
            target_damage_type,
            skill_filter,
            item_slot,
            conditions,
        }) => format!(
            "Hits{}{} deal {}% of {}Damage as {}Damage{}",
            with_item_slot_str(item_slot),
            skill_filter_str(skill_filter, " with ", true),
            format_flat_number(value, false),
            damage_type_str(Some(*source_damage_type)),
            damage_type_str(Some(*target_damage_type)),
            if !conditions.is_empty() {
                format!(
                    " against {}Enemies{}",
                    conditions_tooltip::format_skill_modifier_conditions_pre(conditions, ""),
                    conditions_tooltip::format_skill_modifier_conditions_post(conditions, "", "")
                )
            } else {
                "".to_string()
            }
        ),
        StatType::RestoreOnHit {
            restore_type,
            skill_type,
        } => format!(
            "Gain {} {} on {}Hit",
            format_flat_number(value, false),
            restore_type_str(Some(*restore_type)),
            skill_type_str(*skill_type)
        ),
        StatType::StatusOnHit {
            status_id,
            skill_type,
            item_slot,
            value_type,
        } => {
            let status_name = data_context.status_name(status_id);

            match value_type {
                StatusOnHitValueType::Power => format!(
                    "Apply {} at {}% Effectiveness on {}Hit{}",
                    status_name,
                    format_flat_number(value, false),
                    skill_type_str(*skill_type),
                    with_item_slot_str(item_slot),
                ),
                StatusOnHitValueType::Chance => format!(
                    "{}% Chance to Inflict {} on {}Hit{}",
                    format_flat_number(value, false),
                    status_name,
                    skill_type_str(*skill_type),
                    with_item_slot_str(item_slot),
                ),
            }
        }
        StatType::KillOnHit {
            skill_type,
            conditions,
        } => {
            format!(
                "{} Kill {}Enemies{}",
                skills_type_str(*skill_type),
                conditions_tooltip::format_skill_modifier_conditions_pre(conditions, ""),
                conditions_tooltip::format_skill_modifier_conditions_post(conditions, "", "")
            )
        }
        StatType::SkillLevel(skill_filter) => {
            let mut r = format!(
                "{} Level(s) to {}",
                format_adds_removes(value, false, ""),
                skill_filter_str(skill_filter, "", false),
            );
            if skill_filter.skill_id.is_none() {
                r += "Skills";
            }
            r
        }

        StatType::SkillTargetModifier {
            skill_filter,
            item_slot,
            range,
            shape,
            repeat,
        } => {
            let range_str = match range {
                Some(range) => match range {
                    SkillRange::Melee => "Melee range",
                    SkillRange::Distance => "Distance range",
                    SkillRange::Any => "Any range",
                },
                None => "",
            };

            let shape_str = match shape {
                Some(shape) => format!("Target {}", skill_tooltip::shape_str(*shape)),
                None => "".into(),
            };

            let repeat_str = repeat
                .as_ref()
                .map(|repeat| {
                    skill_tooltip::repeat_str(&SkillRepeat {
                        value: ChanceRange {
                            min: repeat.min_value,
                            max: repeat.max_value,
                            lucky_chance: Default::default(),
                        },
                        target: repeat.target,
                        repeat_cooldown: Default::default(), // TODO?
                    })
                })
                .unwrap_or_default();

            let result_str = vec![range_str, shape_str.as_str(), repeat_str.as_str()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ");

            format!(
                "{}{} become {result_str}",
                skill_filter_str(skill_filter, "", true),
                item_slot
                    .map(|item_slot| format!(" with {}", item_tooltip::item_slot_str(item_slot)))
                    .unwrap_or("".to_string())
            )
        }
        StatType::SkillRepeat {
            skill_filter,
            apply_triggers: _,
        } => {
            format!(
                "{} Repeat/Chain {} additional time{}",
                skill_filter_str(skill_filter, "", true),
                format_flat_number(value, false),
                if value.unwrap_or(2.0) > 1.0 { "s" } else { "" }
            )
        }
        StatType::SkillEffectModifier {
            skill_filter,
            unblockable,
            avoidable,
        } => {
            let unblockable_str = unblockable.map(|unblockable| match unblockable {
                true => "Unblockable",
                false => "Blockable",
            });

            let avoidable_str = avoidable.map(|avoidable| match avoidable {
                true => "Avoidable",
                false => "Unavoidable",
            });

            let result_str = vec![unblockable_str, avoidable_str]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ");

            format!(
                "{} become {result_str}",
                skill_filter_str(skill_filter, "", true),
            )
        }
        StatType::TriggerEffectModifier {
            stat,
            source,
            skill_filter,
        } => format!(
            "{}{}{}",
            format_flat_stat(stat, value),
            trigger_tooltip::format_trigger_modifier_per(source),
            skill_filter_str(skill_filter, " with ", true)
        ),
        StatType::SkillConditionalModifier {
            stat,
            skill_filter,
            conditions,
        } => format!(
            "{}{} against {}Enemies{}",
            format_flat_stat(stat, value),
            skill_filter_str(skill_filter, " with ", true),
            conditions_tooltip::format_skill_modifier_conditions_pre(conditions, ""),
            conditions_tooltip::format_skill_modifier_conditions_post(conditions, "", "")
        ),
        StatType::StatConditionalModifier {
            stat,
            conditions,
            conditions_duration,
        } => format!(
            "{} {}{}{}",
            format_flat_stat(stat, value),
            conditions_tooltip::format_skill_modifier_conditions_pre(conditions, "when "),
            conditions_tooltip::format_skill_modifier_conditions_post(
                conditions,
                "while",
                " on yourself"
            ),
            conditions_tooltip::format_conditions_duration(*conditions_duration),
        ),
        StatType::AllocatePassive(passive_id) => {
            format!("Allocate {} Passive", format_passive_str(passive_id))
        }
        StatType::RemoveSlotUse(item_slot) => {
            if let ItemSlot::Shield = item_slot {
                "Can be wielded One Handed".into()
            } else {
                format!("Don't use {} slot", item_tooltip::item_slot_str(*item_slot))
            }
        }
        StatType::Description(description) | StatType::Description2(description) => {
            description.clone()
        }
    }
}

fn format_adds_removes(value: Option<f64>, precise: bool, separator: &str) -> String {
    if value.unwrap_or_default() >= 0.0 {
        // format!("Adds {}", format_flat_number(value, precise),)
        format!("+{}{}", format_flat_number(value, precise), separator)
    } else if value.unwrap_or_default() < -1e300 {
        "Removes".to_string()
    } else {
        // format!("Removes {}", format_flat_number(value.map(|v| -v), precise),)
        format!(
            "-{}{}",
            format_flat_number(value.map(|v| -v), precise),
            separator
        )
    }
}

fn format_flat_number(value: Option<f64>, precise: bool) -> String {
    match value {
        Some(value) => {
            if precise {
                format!("{:.1}", value)
            } else {
                format!("{:.0}", value)
            }
        }
        None => if precise { ".#" } else { "#" }.to_string(),
    }
}

fn format_status_power(
    value: Option<f64>,
    status_filter: &StatStatusFilter,
    skill_filter: &StatSkillFilter,
    min_max: &Option<MinMax>,
) -> String {
    let data_context: DataContext = expect_context();
    if let Some(status_id) = &status_filter.status_id
        && let Some(status_specs) = data_context.statuses_specs.read_untracked().get(status_id)
    {
        let mut effects_str = Vec::new();
        let mut stop = false;
        for effect in status_specs.effects.iter() {
            match (&effect.status_effect_type, effect.modifier) {
                (
                    StatusEffectType::StatModifier {
                        stat,
                        modifier,
                        debuff,
                    },
                    StatusModifier::Percent,
                ) => {
                    let value = value
                        .map(|value| {
                            (if *debuff { -value } else { value }) * effect.value.get() * 0.01
                        })
                        .unwrap_or_default();
                    let stat_str = format_stat(&StatEffect {
                        stat: stat.clone(),
                        modifier: *modifier,
                        value,
                        bypass_ignore: false,
                    });
                    match modifier {
                        Modifier::Flat => {
                            effects_str.push(stat_str);
                        }
                        Modifier::Increased | Modifier::More => {
                            effects_str.push(format!("+{}", stat_str));
                        }
                    }
                }
                (_, StatusModifier::Percent) => {
                    stop = true;
                    break;
                }
                _ => {}
            }
        }

        if !stop {
            return format!(
                "{} {} {}{}",
                data_context.status_name(status_id),
                if status_specs.debuff {
                    "causes"
                } else {
                    "grants"
                },
                effects_str.join(", and "),
                skill_filter_str(skill_filter, " with ", true)
            );
        }
    }

    format!(
        "{} {}{}{}",
        format_adds_removes(value, false, " to"),
        min_max_str(*min_max),
        skill_filter_str(skill_filter, "", false),
        status_type_value_str(status_filter)
    )
}

fn format_passive_str(passive_id: &PassiveNodeId) -> String {
    let data_context: DataContext = expect_context();
    if passive_id.is_nil() {
        return "Socketed".to_string();
    }
    data_context
        .passives_tree_specs
        .read_untracked()
        .nodes
        .get(passive_id)
        .map(|passive_specs| passive_specs.name.clone())
        .unwrap_or(passive_id.to_string())
}

fn with_item_slot_str(item_slot: &Option<ItemSlot>) -> String {
    item_slot
        .map(|item_slot| format!(" with {}", item_tooltip::item_slot_str(item_slot)))
        .unwrap_or("".to_string())
}
