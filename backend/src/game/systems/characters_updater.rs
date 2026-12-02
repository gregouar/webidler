use std::time::Duration;
use strum::IntoEnumIterator;

use shared::{
    constants::{MAX_BLOCK, MAX_EVADE},
    data::{
        area::AreaThreat,
        character::{CharacterAttrs, CharacterId, CharacterState},
        character_status::StatusEffectType,
        conditional_modifier::ConditionalModifier,
        player::{CharacterSpecs, PlayerInventory},
        skill::{DamageType, RestoreModifier, RestoreType, SkillType},
        stat_effect::{
            EffectsMap, LuckyRollType, StatConverterSource, StatEffect, StatType, ToDamageTypes,
            compare_options,
        },
        values::Damage,
    },
};

use crate::game::{
    data::{
        event::{EventsQueue, GameEvent},
        master_store::StatusesStore,
    },
    systems::{characters_controller, skills_updater, stats_updater, triggers_updater},
};

use super::statuses_controller;

#[allow(clippy::too_many_arguments)]
pub fn update_character_state(
    statuses_store: &StatusesStore,
    events_queue: &mut EventsQueue,
    elapsed_time: Duration,
    character_id: CharacterId,
    character_specs: &CharacterSpecs,
    character_state: &mut CharacterState,
    character_inventory: Option<&PlayerInventory>,
    area_threat: &AreaThreat,
) {
    if !character_state.is_alive {
        return;
    }

    let elapsed_time_f64 = elapsed_time.as_secs_f64();

    statuses_controller::update_character_statuses(
        statuses_store,
        &character_specs.character_attrs,
        character_state,
        elapsed_time,
    );

    // character_state.life = character_specs.max_life.min(
    //     character_state.life
    //         + (elapsed_time_f64 * character_specs.life_regen * character_specs.max_life * 0.001),
    // );

    // character_state.mana = character_specs.max_mana.min(
    //     character_state.mana
    //         + (elapsed_time_f64 * character_specs.mana_regen * character_specs.max_mana * 0.001),
    // );

    character_state.life = character_state
        .life
        .get()
        .min(character_specs.character_attrs.max_life.get())
        .into();
    character_state.mana = character_state
        .mana
        .get()
        .min(character_specs.character_attrs.max_mana.get())
        .into();

    if character_state.life.get() < 0.5 {
        character_state.life = 0.0.into();
        character_state.is_alive = false;
        events_queue.register_event(GameEvent::Kill {
            target: character_id,
        });
    }

    characters_controller::regenerate_character(
        &mut (character_id, (character_specs, character_state)),
        RestoreType::Life,
        *character_specs.character_attrs.life_regen * elapsed_time_f64 * 0.1,
        RestoreModifier::Percent,
    );

    characters_controller::regenerate_character(
        &mut (character_id, (character_specs, character_state)),
        RestoreType::Mana,
        *character_specs.character_attrs.mana_regen * elapsed_time_f64 * 0.1,
        RestoreModifier::Percent,
    );

    for monitored_condition in character_state.monitored_conditions.values_mut() {
        monitored_condition.duration += elapsed_time_f64;
    }

    for conditional_modifier in character_specs.conditional_modifiers.iter() {
        for condition in conditional_modifier.conditions.iter() {
            let value = stats_updater::check_condition(
                statuses_store,
                area_threat,
                &character_specs.character_attrs,
                character_state,
                character_inventory,
                condition,
            );

            let monitored_condition = character_state
                .monitored_conditions
                .entry(condition.clone())
                .or_default();

            if monitored_condition.duration - elapsed_time_f64
                < conditional_modifier.conditions_duration as f64 * 0.1
                && monitored_condition.duration
                    >= conditional_modifier.conditions_duration as f64 * 0.1
            {
                character_state.dirty_specs = true;
            }

            if monitored_condition.value != value {
                monitored_condition.value = value;
                monitored_condition.duration = 0.0;
                character_state.dirty_specs = true;
            }
        }
    }

    if !character_state.is_stunned() {
        skills_updater::update_skills_states(
            elapsed_time,
            &character_specs.skills_specs,
            &mut character_state.skills_states,
        );

        skills_updater::update_repeated_skill_effects(
            elapsed_time,
            &mut character_state.repeated_skills,
        )
    }
}

pub fn reset_character(character_state: &mut CharacterState) {
    character_state.just_hurt = false;
    character_state.just_hurt_crit = false;
    character_state.just_blocked = false;
    character_state.just_evaded = false;

    skills_updater::reset_skills(&mut character_state.skills_states);
}

/// Return converted stats for propagation
pub fn update_character_specs(
    statuses_store: &StatusesStore,
    area_threat: &AreaThreat,
    base_specs: &CharacterSpecs,
    character_state: &CharacterState,
    character_inventory: Option<&PlayerInventory>,
    mut effects: Vec<StatEffect>,
) -> CharacterSpecs {
    let mut character_specs = base_specs.clone();

    for skill_type in SkillType::iter() {
        character_specs
            .character_attrs
            .block
            .entry(skill_type)
            .or_default()
            .value
            .base_mut(|mut base| {
                base.set_bounds(Some(0.0), Some(MAX_BLOCK));
                base
            });
    }

    for damage_type in DamageType::iter() {
        character_specs
            .character_attrs
            .evade
            .entry(damage_type)
            .or_default()
            .value
            .base_mut(|mut base| {
                base.set_bounds(Some(0.0), Some(MAX_EVADE));
                base
            });
    }

    // for skill_type in SkillType::iter() {
    //     for damage_type in DamageType::iter() {
    //         character_specs
    //             .character_attrs
    //             .da
    //             .entry((skill_type, damage_type))
    //             .or_default()
    //             .base_mut()
    //             .set_bounds(None, Some(MAX_DAMAGE_RESISTANCE));
    //     }
    // }

    effects.extend(statuses_controller::generate_effects_from_statuses(
        statuses_store,
        &character_state.statuses,
    ));

    let conditional_modifiers = gather_condition_modifiers(&effects);
    effects.extend(stats_updater::compute_conditional_modifiers(
        statuses_store,
        area_threat,
        &character_specs.character_attrs,
        character_state,
        character_inventory,
        &conditional_modifiers,
    ));
    character_specs.conditional_modifiers = conditional_modifiers;

    effects.extend(compute_character_specs(&mut character_specs, &effects));

    // Aggregate effects
    character_specs.effects = EffectsMap::from(effects).into();

    character_specs
}

fn gather_condition_modifiers(effects: &[StatEffect]) -> Vec<ConditionalModifier> {
    effects
        .iter()
        .filter_map(|effect| match &effect.stat {
            StatType::StatConditionalModifier {
                stat,
                conditions,
                conditions_duration,
            } => Some(ConditionalModifier {
                conditions: conditions.clone(),
                conditions_duration: *conditions_duration,
                effects: [StatEffect {
                    stat: *(*stat).clone(),
                    modifier: effect.modifier,
                    value: effect.value,
                    bypass_ignore: effect.bypass_ignore,
                }]
                .into(),
            }),
            _ => None,
        })
        .collect()
}

fn compute_character_specs(
    character_specs: &mut CharacterSpecs,
    effects: &[StatEffect],
) -> Vec<StatEffect> {
    let mut stats_converters = Vec::new();
    let character_attrs = &mut character_specs.character_attrs;

    for effect in effects.iter() {
        match &effect.stat {
            StatType::Life => character_attrs.max_life.apply_effect(effect),
            StatType::LifeRegen => character_attrs.life_regen.apply_effect(effect),
            StatType::Mana => character_attrs.max_mana.apply_effect(effect),
            StatType::ManaRegen => character_attrs.mana_regen.apply_effect(effect),
            StatType::Armor(armor_type) => {
                for damage_type in armor_type.to_damage_types() {
                    character_attrs
                        .armor
                        .entry(*damage_type)
                        .or_default()
                        .apply_effect(effect)
                }
            }
            StatType::TakeFromManaBeforeLife => character_attrs
                .take_from_mana_before_life
                .apply_effect(effect),
            StatType::TakeFromLifeBeforeMana => character_attrs
                .take_from_life_before_mana
                .apply_effect(effect),
            StatType::Block(skill_type) => match skill_type {
                Some(skill_type) => character_attrs
                    .block
                    .entry(*skill_type)
                    .or_default()
                    .value
                    .apply_effect(effect),
                None => {
                    for skill_type in SkillType::iter() {
                        character_attrs
                            .block
                            .entry(skill_type)
                            .or_default()
                            .value
                            .apply_effect(effect)
                    }
                }
            },
            StatType::BlockDamageTaken => character_attrs.block_damage.apply_effect(effect),
            StatType::Evade(damage_type) => match damage_type {
                Some(damage_type) => character_attrs
                    .evade
                    .entry(*damage_type)
                    .or_default()
                    .value
                    .apply_effect(effect),
                None => {
                    for damage_type in DamageType::iter() {
                        character_attrs
                            .evade
                            .entry(damage_type)
                            .or_default()
                            .value
                            .apply_effect(effect)
                    }
                }
            },
            StatType::EvadeDamageTaken => character_attrs.evade_damage.apply_effect(effect),
            StatType::DamageTaken {
                skill_type,
                damage_type,
            } => {
                let skill_types = match skill_type {
                    Some(skill_type) => vec![*skill_type],
                    None => SkillType::iter().collect(),
                };

                let damage_types = match damage_type {
                    Some(damage_type) => vec![*damage_type],
                    None => DamageType::iter().collect(),
                };

                for &skill in &skill_types {
                    for &damage in &damage_types {
                        character_attrs
                            .damage_taken
                            .entry((skill, damage))
                            .or_insert(Damage(100.0).into())
                            .apply_effect(effect);
                    }
                }
            }
            StatType::CritDamageTaken { skill_type } => {
                let skill_types = match skill_type {
                    Some(skill_type) => vec![*skill_type],
                    None => SkillType::iter().collect(),
                };

                for skill_type in skill_types {
                    character_attrs
                        .crit_damage_taken
                        .entry(skill_type)
                        .or_insert(Damage(100.0).into())
                        .apply_effect(effect);
                }
            }
            StatType::StatusResistance {
                skill_type,
                status_id,
            } => {
                let skill_types = match skill_type {
                    Some(skill_type) => vec![*skill_type],
                    None => SkillType::iter().collect(),
                };

                for &skill in &skill_types {
                    character_attrs
                        .status_resistances
                        .entry((skill, status_id.clone()))
                        .or_default()
                        .apply_effect(effect);
                }
            }
            StatType::Lucky {
                skill_filter,
                roll_type: LuckyRollType::Block,
            } => match skill_filter.skill_type {
                Some(skill_type) => character_attrs
                    .block
                    .entry(skill_type)
                    .or_default()
                    .lucky_chance
                    .apply_effect(effect),
                None => {
                    for skill_type in SkillType::iter() {
                        character_attrs
                            .block
                            .entry(skill_type)
                            .or_default()
                            .lucky_chance
                            .apply_effect(effect)
                    }
                }
            },
            StatType::Lucky {
                skill_filter: _,
                roll_type: LuckyRollType::Evade(damage_type),
            } => match damage_type {
                Some(damage_type) => character_attrs
                    .evade
                    .entry(*damage_type)
                    .or_default()
                    .lucky_chance
                    .apply_effect(effect),
                None => {
                    for damage_type in DamageType::iter() {
                        character_attrs
                            .evade
                            .entry(damage_type)
                            .or_default()
                            .lucky_chance
                            .apply_effect(effect)
                    }
                }
            },

            StatType::StatConverter(specs) => {
                stats_converters.push((
                    specs.clone(),
                    effect.modifier,
                    effect.value,
                    effect.bypass_ignore,
                ));
            }
            StatType::StatConditionalModifier { .. } => {}

            // /!\ No magic _ to be sure we don't forget when adding new Stats
            // Only for player (for now...)
            StatType::RestoreOnHit { .. }
            | StatType::StatusOnHit { .. }
            | StatType::KillOnHit { .. } => {}
            // Only for player
            StatType::MaxPlayerLevel
            | StatType::MovementSpeed
            | StatType::GoldFind
            | StatType::ThreatGain
            | StatType::AllocatePassive(_) => {}
            // Delegate to skills
            StatType::ManaCost { .. }
            | StatType::Damage { .. }
            | StatType::Restore { .. }
            | StatType::CritChance(_)
            | StatType::CritDamage(_)
            | StatType::StatusDuration { .. }
            | StatType::StatusPower { .. }
            | StatType::StatusEscalation { .. }
            | StatType::StatusFaster { .. }
            | StatType::StatusStacks { .. }
            | StatType::Speed(_)
            | StatType::Lucky { .. }
            | StatType::SuccessChance { .. }
            | StatType::RefreshedCooldown { .. }
            | StatType::SkillLevel(_)
            | StatType::SkillConditionalModifier { .. }
            | StatType::SkillTargetModifier { .. }
            | StatType::SkillRepeat { .. }
            | StatType::SkillEffectModifier { .. }
            | StatType::TriggerEffectModifier { .. } => {}
            // Other
            StatType::ItemRarity
            | StatType::ItemAreaChance
            | StatType::ItemLevel
            | StatType::GemsFind
            | StatType::PowerLevel
            | StatType::RemoveSlotUse(_)
            | StatType::Description(_)
            | StatType::Description2(_) => {}
        }
    }

    let mut stats_converted = Vec::with_capacity(stats_converters.len());
    if !stats_converters.is_empty() {
        stats_converters.sort_by_key(|(stat_converter, modifier, _, _)| {
            (
                stat_converter.source.clone(),
                stat_converter.stat.clone(),
                *modifier,
            )
        });

        for (specs, modifier, factor, bypass_ignore) in stats_converters {
            // let factor = factor * 0.01;
            let amount = match specs.source {
                StatConverterSource::MaxLife => character_attrs
                    .max_life
                    .convert_value(factor, specs.is_extra, false)
                    .get(),
                StatConverterSource::MaxMana => character_attrs
                    .max_mana
                    .convert_value(factor, specs.is_extra, false)
                    .get(),
                StatConverterSource::ManaRegen => character_attrs
                    .mana_regen
                    .convert_value(factor, specs.is_extra, false)
                    .get(),
                StatConverterSource::LifeRegen => character_attrs
                    .life_regen
                    .convert_value(factor, specs.is_extra, false)
                    .get(),
                StatConverterSource::Block(skill_type) => {
                    if let Some(block) = character_attrs.block.get_mut(&skill_type) {
                        let bounded_value =
                            block.value.convert_value(factor, specs.is_extra, false);

                        if specs.uncapped {
                            bounded_value.get_uncapped() as f64
                        } else {
                            bounded_value.get() as f64
                        }
                    } else {
                        0.0
                    }
                }
                StatConverterSource::Evade(damage_type) => {
                    let bounded_value = match damage_type {
                        Some(damage_type) => character_attrs
                            .evade
                            .get_mut(damage_type)
                            .map(|evade| evade.value.convert_value(factor, specs.is_extra, false)),
                        None => character_attrs
                            .evade
                            .values_mut()
                            .map(|evade| evade.value.convert_value(factor, specs.is_extra, false))
                            .min_by_key(|f| f.get_uncapped() as usize),
                    };

                    if let Some(bounded_value) = bounded_value {
                        if specs.uncapped {
                            bounded_value.get_uncapped() as f64
                        } else {
                            bounded_value.get() as f64
                        }
                    } else {
                        0.0
                    }
                }
                StatConverterSource::Armor { damage_type } => character_attrs
                    .armor
                    .iter_mut()
                    .map(|(armor_type, value)| {
                        if compare_options(&Some(armor_type), &damage_type) {
                            value.convert_value(factor, specs.is_extra, false).get()
                        } else {
                            Default::default()
                        }
                    })
                    .sum(),

                StatConverterSource::CritDamage
                | StatConverterSource::Damage { .. }
                | StatConverterSource::StatusDuration { .. } => {
                    continue;
                }
            };

            stats_converted.push(StatEffect {
                stat: (*specs.stat).clone(),
                modifier,
                value: amount,
                bypass_ignore,
            });
        }

        compute_character_specs(character_specs, &stats_converted);
    }

    stats_converted
}

pub fn compute_stat_converter(
    character_attrs: &CharacterAttrs,
    source: &StatConverterSource,
    uncapped: bool,
) -> f64 {
    match source {
        StatConverterSource::MaxLife => character_attrs.max_life.get(),
        StatConverterSource::MaxMana => character_attrs.max_mana.get(),
        StatConverterSource::ManaRegen => character_attrs.mana_regen.get(),
        StatConverterSource::LifeRegen => character_attrs.life_regen.get(),
        StatConverterSource::Block(skill_type) => {
            if let Some(block) = character_attrs.block.get(skill_type) {
                if uncapped {
                    block.value.get_uncapped() as f64
                } else {
                    block.value.get() as f64
                }
            } else {
                0.0
            }
        }
        StatConverterSource::Evade(damage_type) => {
            let bounded_value = match damage_type {
                Some(damage_type) => character_attrs
                    .evade
                    .get(*damage_type)
                    .map(|evade| evade.value),
                None => character_attrs
                    .evade
                    .values()
                    .map(|evade| evade.value)
                    .min_by_key(|f| f.get_uncapped() as usize),
            };

            if let Some(bounded_value) = bounded_value {
                if uncapped {
                    bounded_value.get_uncapped() as f64
                } else {
                    bounded_value.get() as f64
                }
            } else {
                0.0
            }
        }
        StatConverterSource::Armor { damage_type } => character_attrs
            .armor
            .iter()
            .map(|(armor_type, value)| {
                if compare_options(&Some(armor_type), damage_type) {
                    value.get()
                } else {
                    Default::default()
                }
            })
            .sum(),

        StatConverterSource::CritDamage
        | StatConverterSource::Damage { .. }
        | StatConverterSource::StatusDuration { .. } => 0.0,
    }
}

pub fn extend_triggers_from_skills_and_statuses(
    statuses_store: &StatusesStore,
    character_id: CharacterId,
    character_specs: &mut CharacterSpecs,
    character_state: &CharacterState,
    player_effects: &[StatEffect],
) {
    let effects = &character_specs.effects;

    for (status_id, status_stacks) in character_state.statuses.iter() {
        let Some(status_specs) = statuses_store.get(status_id) else {
            tracing::warn!("missing status: {status_id}");
            continue;
        };

        for status_effect in &status_specs.effects {
            if let StatusEffectType::Trigger {
                trigger_specs,
                inherit_owner_effects,
                inherit_player_effects,
            } = &status_effect.status_effect_type
            {
                let mut trigger_effect = trigger_specs.trigger_effect.clone();

                let owner_effects = if *inherit_owner_effects {
                    effects.iter()
                } else {
                    [].iter()
                };

                let player_effects = if *inherit_player_effects {
                    player_effects.iter()
                } else {
                    [].iter()
                };

                triggers_updater::compute_status_trigger_specs_effects(
                    statuses_store,
                    &mut trigger_effect,
                    owner_effects.chain(player_effects),
                    status_stacks,
                );

                character_specs.triggers.push(
                    trigger_specs.trigger.clone(),
                    trigger_effect,
                    Some(character_id),
                );
            }
        }
    }

    for trigger_specs in character_specs
        .skills_specs
        .iter()
        .flat_map(|skill_specs| skill_specs.triggers.iter())
    {
        character_specs.triggers.push(
            trigger_specs.trigger.clone(),
            trigger_specs.trigger_effect.clone(),
            Some(character_id),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::data::{
        character_status::StatusState,
        modifier::Modifier,
        skill::{SkillEffect, SkillEffectType},
        stat_effect::{StatConverterSpecs, StatSkillFilter},
    };

    #[test]
    fn bees_converts_flat_damage_from_status_stacks() {
        let statuses_store: StatusesStore =
            serde_json::from_str(include_str!("../../../../data/skills/spells_statuses.json"))
                .unwrap();
        let attacker = CharacterId::Player;
        let stacks = [100.0, 300.0].map(|value| StatusState {
            owner: attacker,
            value: value.into(),
            duration: 50.0.into(),
            skill_type: SkillType::Spell,
            base_value: value.into(),
            elapsed_escalation: Default::default(),
            max_duration: 50.0.into(),
            escalation: Default::default(),
        });
        let character_state = CharacterState {
            statuses: [("bees".into(), stacks.to_vec())].into(),
            ..Default::default()
        };
        let mut character_specs = CharacterSpecs::default();
        let flat_damage = StatEffect {
            stat: StatType::Damage {
                skill_filter: Default::default(),
                damage_type: Some(DamageType::Physical.into()),
                min_max: None,
                is_hit: Some(true),
            },
            modifier: Modifier::Flat,
            value: 2.0,
            bypass_ignore: false,
        };
        let conversion = StatEffect {
            stat: StatType::StatConverter(StatConverterSpecs {
                source: StatConverterSource::Damage {
                    damage_type: Some(DamageType::Physical),
                    min_max: None,
                },
                stat: Box::new(StatType::Damage {
                    skill_filter: Default::default(),
                    damage_type: Some(DamageType::Fire.into()),
                    min_max: None,
                    is_hit: Some(true),
                }),
                is_extra: false,
                skill_filter: StatSkillFilter {
                    skill_type: Some(SkillType::Spell),
                    skill_id: Some("bees".into()),
                },
                uncapped: false,
            }),
            modifier: Modifier::Flat,
            value: 50.0,
            bypass_ignore: false,
        };
        let player_effects = [flat_damage, conversion];

        extend_triggers_from_skills_and_statuses(
            &statuses_store,
            CharacterId::Monster(0),
            &mut character_specs,
            &character_state,
            &player_effects,
        );

        let trigger = character_specs.triggers.effects_iter_mut().next().unwrap();
        let SkillEffectType::FlatDamage { damage, .. } = &trigger.effects[0].effect_type else {
            panic!("Bees should trigger a hit");
        };
        let physical = damage.get(DamageType::Physical).unwrap();
        let fire = damage.get(DamageType::Fire).unwrap();
        assert_eq!((physical.min.get(), physical.max.get()), (3.0, 5.0));
        assert_eq!((fire.min.get(), fire.max.get()), (3.0, 5.0));
    }

    #[test]
    fn bees_status_effects_round_trip_with_converted_damage() {
        let mut statuses: serde_json::Value =
            serde_json::from_str(include_str!("../../../../data/skills/spells_statuses.json"))
                .unwrap();
        let boots_statuses: serde_json::Value =
            serde_json::from_str(include_str!("../../../../data/statuses/items_boots.json"))
                .unwrap();
        statuses["storm_claquettes"] = boots_statuses["storm_claquettes"].clone();
        let statuses_store: StatusesStore = serde_json::from_value(statuses).unwrap();
        let helmets: serde_json::Value =
            serde_json::from_str(include_str!("../../../../data/items/helmets.json")).unwrap();
        let crown = &helmets["treasure_crown"]["affixes"];
        let mut storm_more = crown["unique_2"]["effects"][0].clone();
        storm_more["value"] = storm_more["value"][1].clone();
        let passives: serde_json::Value =
            serde_json::from_str(include_str!("../../../../data/passives/passives.json")).unwrap();
        let mut player_effects: Vec<StatEffect> = serde_json::from_value(
            passives["default"]["nodes"]["453ed12d-79ee-421f-aaca-fc21f58dc2d9"]["effects"].clone(),
        )
        .unwrap();
        player_effects.push(serde_json::from_value(storm_more).unwrap());
        player_effects
            .push(serde_json::from_value(crown["unique_4"]["effects"][0].clone()).unwrap());

        let stack = |value: f64| StatusState {
            owner: CharacterId::Player,
            value: value.into(),
            duration: 40.0.into(),
            skill_type: SkillType::Spell,
            base_value: value.into(),
            elapsed_escalation: Default::default(),
            max_duration: 40.0.into(),
            escalation: Default::default(),
        };
        player_effects.extend(statuses_controller::generate_effects_from_statuses(
            &statuses_store,
            &[("storm_claquettes".into(), vec![stack(100.0)])].into(),
        ));

        let range = |damage: &shared::data::stat_effect::DamageMap, kind| {
            let range = damage.get(kind).unwrap();
            (range.min.get(), range.max.get())
        };

        let mut application: SkillEffect =
            serde_json::from_str(r#"{"ApplyStatus":{"status_id":"bees","value":400}}"#).unwrap();
        skills_updater::compute_skill_specs_effects(
            &statuses_store,
            &"summon_bees".into(),
            SkillType::Spell,
            &mut application,
            player_effects.iter(),
        );
        let SkillEffectType::ApplyStatus {
            computed_status_triggers: Some(previews),
            ..
        } = application.effect_type
        else {
            panic!("Bees should have a computed trigger preview");
        };
        let preview = &previews["bees"];
        assert!(preview.modifiers.is_empty());
        let SkillEffectType::FlatDamage {
            damage: preview_damage,
            ..
        } = &preview.effects[0].effect_type
        else {
            panic!("Bees should preview a hit");
        };

        let sync_trigger = |status_id: &str, stacks: Vec<StatusState>| {
            let status_id = status_id.into();
            let status_specs = statuses_store.get(&status_id).unwrap();
            let StatusEffectType::Trigger { trigger_specs, .. } =
                &status_specs.effects[0].status_effect_type
            else {
                panic!("Bees should define a trigger");
            };
            let character_state = CharacterState {
                statuses: [(status_id, stacks)].into(),
                ..Default::default()
            };
            let mut character_specs = CharacterSpecs::default();
            extend_triggers_from_skills_and_statuses(
                &statuses_store,
                CharacterId::Monster(0),
                &mut character_specs,
                &character_state,
                &player_effects,
            );
            let patch = shared::data::monster::MonsterSpecsPatch {
                character_attrs: character_specs.character_attrs,
                skill_specs_targets: Vec::new(),
                triggers: character_specs.triggers,
            };
            let payload = rmp_serde::to_vec(&patch).unwrap();
            let patch: shared::data::monster::MonsterSpecsPatch =
                rmp_serde::from_slice(&payload).unwrap();
            patch
                .triggers
                .get(
                    &trigger_specs.trigger,
                    &trigger_specs.trigger_effect.trigger_id,
                )
                .unwrap()
                .effects
                .clone()
        };
        let effects = sync_trigger("bees", vec![stack(100.0), stack(300.0)]);
        let SkillEffectType::FlatDamage { damage, .. } = &effects[0].effect_type else {
            panic!("Bees should sync a computed hit");
        };
        assert_eq!(range(damage, DamageType::Physical), (4.0, 8.0));
        assert_eq!(range(damage, DamageType::Storm), (2.0, 30.0));
        for kind in [DamageType::Physical, DamageType::Storm] {
            assert_eq!(range(preview_damage, kind), range(damage, kind));
        }
        assert_eq!(
            damage.get(DamageType::Storm).unwrap().lucky_chance.get(),
            100.0
        );
        let poison_effects = sync_trigger("bees_poison", vec![stack(400.0)]);
        let SkillEffectType::ApplyStatus {
            status_id, value, ..
        } = &poison_effects[0].effect_type
        else {
            panic!("Stinging Bees should sync a computed status application");
        };
        assert_eq!(status_id.as_str(), "bees_poison_damage");
        assert_eq!((value.min.get(), value.max.get()), (8.0, 16.0));
    }
}
