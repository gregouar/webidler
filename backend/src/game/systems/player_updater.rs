use std::{collections::HashMap, time::Duration};

use shared::{
    computations::movement_recovery_factor,
    constants::{DEFAULT_MAX_LEVEL, DEFAULT_PLAYER_MOVEMENT_COOLDOWN, PLAYER_LIFE_PER_LEVEL},
    data::{
        area::{AreaLevel, AreaSpecs, AreaThreat},
        chance::{Chance, ChanceRange},
        character::{CharacterAttrs, CharacterId, CharacterSize, CharacterStatic},
        character_status::StatusId,
        item::ItemSlot,
        item_affix::{AffixEffectScope, aggregate_effects},
        modifier::{ModifiableValue, Modifier},
        passive::{self, PassivesTreeSpecs, PassivesTreeState},
        player::{PlayerBaseSpecs, PlayerInventory, PlayerSpecs, PlayerState},
        skill::{
            RestoreModifier, RestoreType, SkillEffect, SkillEffectType, SkillRange, SkillShape,
            SkillType,
        },
        skill_mastery::PlayerSkillMasteries,
        stat_effect::{
            DamageType, EffectsMap, StatConverterSource, StatConverterSpecs, StatDamageChaining,
            StatEffect, StatSkillFilter, StatType, StatusOnHitValueType,
        },
        trigger::{
            EventTrigger, HitTrigger, TriggerEffect, TriggerEffectModifier,
            TriggerEffectModifierSource, TriggerSpecs, TriggerTarget,
        },
        values::{AtLeastOne, Damage, Finite, MovementCooldown, NonNegative, Percent},
    },
};
use strum::IntoEnumIterator;

use crate::{
    app_state::MasterStore,
    game::{
        data::{DataInit, event::EventsQueue, master_store::StatusesStore},
        systems::{skill_masteries_controller, triggers_updater},
    },
};

use super::{characters_updater, skills_updater};

pub fn base_player_character_attrs(level: u8) -> CharacterAttrs {
    CharacterAttrs {
        max_life: AtLeastOne::new(100.0 + PLAYER_LIFE_PER_LEVEL * (level.saturating_sub(1)) as f64)
            .into(),
        life_regen: Finite(10.0).into(),
        max_mana: NonNegative::new(100.0).into(),
        mana_regen: Finite(10.0).into(),
        ..Default::default()
    }
}

pub fn init_player_base_specs(
    character_name: String,
    character_portrait: String,
    power_level: AreaLevel,
    effects: Vec<StatEffect>,
    skill_masteries: PlayerSkillMasteries,
    max_skills: u8,
) -> PlayerBaseSpecs {
    PlayerBaseSpecs {
        power_level,
        character_static: CharacterStatic {
            name: character_name,
            portrait: character_portrait,
            size: CharacterSize::Small,
            position_x: 0,
            position_y: 0,
        },
        character_attrs: base_player_character_attrs(1),
        effects,
        max_skills,
        skills: Default::default(),
        level: 1,
        experience_needed: 20.0.into(),
        movement_cooldown: DEFAULT_PLAYER_MOVEMENT_COOLDOWN.into(),
        gold_find: 100.0.into(),
        threat_gain: 100.0.into(),
        max_level: DEFAULT_MAX_LEVEL,
        skill_masteries,
    }
}

pub fn update_player_state(
    statuses_store: &StatusesStore,
    events_queue: &mut EventsQueue,
    elapsed_time: Duration,
    player_specs: &PlayerSpecs,
    player_state: &mut PlayerState,
    player_inventory: &PlayerInventory,
    area_threat: &AreaThreat,
) {
    if !player_state.character_state.is_alive {
        return;
    }

    let recovery_factor = if player_state.is_moving {
        movement_recovery_factor(player_specs.movement_cooldown)
    } else {
        1.0
    };

    characters_updater::update_character_state(
        statuses_store,
        events_queue,
        elapsed_time,
        CharacterId::Player,
        &player_specs.character_specs,
        &mut player_state.character_state,
        Some(player_inventory),
        area_threat,
        recovery_factor,
    );
}

pub fn reset_player(player_state: &mut PlayerState) {
    characters_updater::reset_character(&mut player_state.character_state);
}

// I hate the fact player state influences player specs... But I couldn't figure out a way
// to have it working with the dynamic statuses.
#[allow(clippy::too_many_arguments)]
pub fn update_player_specs(
    master_store: &MasterStore,
    player_base_specs: &PlayerBaseSpecs,
    player_state: &PlayerState,
    player_inventory: &PlayerInventory,
    passives_tree_specs: &PassivesTreeSpecs,
    passives_tree_state: &PassivesTreeState,
    area_specs: &AreaSpecs,
    area_threat: &AreaThreat,
) -> PlayerSpecs {
    let mut effects: Vec<_> = [
        player_base_specs.effects.clone(),
        player_inventory
            .equipped_items()
            .flat_map(|(_, i)| {
                aggregate_effects(&i.affixes, AffixEffectScope::Global, false).into_iter()
            })
            .collect(),
        skill_masteries_controller::generate_player_stat_effects(
            &master_store.skill_masteries_store,
            player_base_specs,
        ),
    ]
    .concat();

    let mut purchased_nodes = passives_tree_state.purchased_nodes.clone();
    for effect in effects.iter() {
        if let StatType::AllocatePassive(passive_id) = &effect.stat
            && let Some(passive_specs) = passives_tree_specs.nodes.get(passive_id)
            && (!passive_specs.locked
                || passives_tree_state
                    .ascension
                    .ascended_nodes
                    .get(passive_id)
                    .copied()
                    .unwrap_or_default()
                    > 0)
        {
            purchased_nodes.insert(*passive_id);
        }
    }

    effects.extend(passive::generate_effects_fom_passives(
        passives_tree_specs,
        &passives_tree_state.ascension,
        &purchased_nodes,
    ));

    let mut player_specs = compute_player_specs(
        master_store,
        area_specs,
        area_threat,
        player_base_specs,
        player_state,
        player_inventory,
        effects,
    );
    player_specs.purchased_nodes = purchased_nodes;
    let effects = &player_specs.character_specs.effects;

    for trigger_specs in passives_tree_state
        .purchased_nodes
        .iter()
        .filter_map(|node_id| passives_tree_specs.nodes.get(node_id))
        .flat_map(|node| node.triggers.iter())
        .chain(
            player_inventory
                .equipped_items()
                .filter_map(|(_, item_specs)| {
                    master_store.items_store.get_item_base(item_specs).ok()
                })
                .flat_map(|item_base| item_base.triggers.iter()),
        )
    {
        player_specs.character_specs.triggers.push(
            trigger_specs.trigger.clone(),
            trigger_specs.trigger_effect.clone(),
            Some(CharacterId::Player),
        );
    }

    for trigger_effect in player_specs.character_specs.triggers.effects_iter_mut() {
        triggers_updater::compute_trigger_specs_effects(
            &master_store.statuses_store,
            trigger_effect,
            effects.iter(),
        );
    }

    characters_updater::extend_triggers_from_skills_and_statuses(
        &master_store.statuses_store,
        CharacterId::Player,
        &mut player_specs.character_specs,
        &player_state.character_state,
        &[],
    );

    player_specs
}

#[allow(clippy::too_many_arguments)]
fn compute_player_specs(
    master_store: &MasterStore,
    area_specs: &AreaSpecs,
    area_threat: &AreaThreat,
    player_base_specs: &PlayerBaseSpecs,
    player_state: &PlayerState,
    player_inventory: &PlayerInventory,
    mut effects: Vec<StatEffect>,
) -> PlayerSpecs {
    let mut player_specs = PlayerSpecs::init(player_base_specs);

    let (total_armor, total_block) = player_inventory
        .equipped_items()
        .map(|(_, item)| item)
        .filter_map(|item| item.armor_specs.as_ref())
        .map(|spec| (spec.armor, spec.block))
        .fold((0.0, 0.0), |(a_sum, b_sum), (a, b)| {
            (a_sum + *a, b_sum + b.get())
        });

    player_specs
        .character_specs
        .character_attrs
        .armor
        .entry(DamageType::Physical)
        .or_default()
        .apply_modifier(total_armor, Modifier::Flat);
    player_specs
        .character_specs
        .character_attrs
        .block
        .entry(SkillType::Attack)
        .or_default()
        .value
        .apply_modifier(total_block as f64, Modifier::Flat);

    let skills_specs: Vec<_> = player_base_specs
        .skills
        .keys()
        .filter_map(|skill_id| {
            let base_skill_specs = master_store.skills_store.get(skill_id)?;
            Some(skills_updater::init_skill_specs(
                skill_id.clone(),
                base_skill_specs,
                &effects,
            ))
        })
        .collect();

    effects.extend(EffectsMap::combine_all(
        player_base_specs
            .skills
            .iter()
            .zip(skills_specs.iter())
            .filter_map(|((skill_id, player_base_skill), skill_specs)| {
                let base_skill_specs = master_store.skills_store.get(skill_id)?;
                Some(skills_updater::compute_skill_upgrade_effects(
                    base_skill_specs,
                    player_base_skill
                        .upgrade_level
                        .saturating_add(skill_specs.level_modifier),
                    AffixEffectScope::Global,
                ))
            }),
    ));

    player_specs.character_specs = characters_updater::update_character_specs(
        &master_store.statuses_store,
        area_threat,
        &player_specs.character_specs,
        &player_state.character_state,
        Some(player_inventory),
        effects,
    );

    let effects = &player_specs.character_specs.effects;

    let ModifiablePlayerSpecs {
        max_player_level,
        movement_cooldown,
        gold_find,
        threat_gain,
        damage_chaining,
        restore_on_hit,
        status_on_hit,
        extra_triggers,
    } = modify_player_specs(
        ModifiablePlayerSpecs {
            max_player_level: (player_base_specs.max_level as f64).into(),
            movement_cooldown: player_specs.movement_cooldown.into(),
            gold_find: player_specs.gold_find.into(),
            threat_gain: player_specs.threat_gain.into(),
            damage_chaining: Default::default(),
            restore_on_hit: Default::default(),
            status_on_hit: Default::default(),
            extra_triggers: Default::default(),
        },
        effects,
    );

    player_specs.max_level = (*max_player_level) as u8;
    player_specs.movement_cooldown = *movement_cooldown;
    player_specs.gold_find = *gold_find * *area_specs.gold_find * 0.01;
    player_specs.threat_gain = *threat_gain;

    for trigger in extra_triggers {
        player_specs.character_specs.triggers.push(
            trigger.trigger,
            trigger.trigger_effect,
            Some(CharacterId::Player),
        );
    }

    for (damage_chaining, value) in damage_chaining {
        player_specs.character_specs.triggers.push(
            EventTrigger::OnHit(HitTrigger {
                skill_filter: damage_chaining.skill_filter.clone(),
                range: None,
                is_crit: None,
                is_blocked: None,
                is_hurt: Some(true),
                is_triggered: Some(false),
                damage_type: Some(damage_chaining.source_damage_type),
                item_slot: damage_chaining.item_slot,
                conditions: damage_chaining.conditions.clone(),
            }),
            TriggerEffect {
                trigger_id: format!("damage_chaining_{:?}", damage_chaining).into(),
                target: TriggerTarget::SameTarget,
                modifiers: vec![
                    TriggerEffectModifier {
                        stat: StatType::Damage {
                            skill_filter: Default::default(),
                            damage_type: Some(damage_chaining.target_damage_type.into()),
                            min_max: None,
                            is_hit: None,
                        },
                        modifier: Modifier::Flat,
                        factor: value.get() * 0.01,
                        source: TriggerEffectModifierSource::HitDamage(Some(
                            damage_chaining.source_damage_type,
                        )),
                        hidden: false,
                    },
                    TriggerEffectModifier {
                        stat: StatType::CritChance(Default::default()),
                        modifier: Modifier::Flat,
                        factor: 1000.0,
                        source: TriggerEffectModifierSource::HitCrit,
                        hidden: true,
                    },
                ],
                trigger_propagate: false,
                skill_type: SkillType::Other, // TODO: Inherit?
                skill_range: SkillRange::Any, // TODO: Inherit?
                skill_shape: SkillShape::Single,
                skill_repeat: Default::default(),
                effects: vec![SkillEffect {
                    success_chance: Chance::new_sure(),
                    effect_type: SkillEffectType::FlatDamage {
                        damage: Default::default(),
                        damage_factors: Default::default(),
                        crit_chance: Default::default(),
                        crit_damage: Default::default(),
                        unblockable: true,
                        armor_penetration: Default::default(),
                        block_bypass: Default::default(),
                        item_slot: Default::default(), // TODO: Inherit?
                    },
                    ignore_stat_effects: [
                        StatType::Damage {
                            skill_filter: Default::default(),
                            damage_type: Some(damage_chaining.source_damage_type.into()),
                            min_max: Default::default(),
                            is_hit: Some(true),
                        },
                        StatType::CritChance(Default::default()),
                        StatType::CritDamage(Default::default()),
                    ]
                    .into(),
                    conditional_modifiers: Default::default(),
                    independent_application: false,
                    optional_application: false,
                    description: None,
                }],
            },
            Some(CharacterId::Player),
        );
    }

    for ((restore_type, skill_type), value) in restore_on_hit.into_iter() {
        player_specs.character_specs.triggers.push(
            EventTrigger::OnHit(HitTrigger {
                skill_filter: StatSkillFilter {
                    skill_type: Some(skill_type),
                    skill_id: None,
                },
                is_hurt: Some(true),
                is_triggered: Some(false),
                ..Default::default()
            }),
            TriggerEffect {
                trigger_id: format!("restore_on_hit_{:?}_{:?}", restore_type, skill_type).into(),
                target: TriggerTarget::Source,
                skill_range: SkillRange::Any,
                skill_type,
                skill_shape: SkillShape::Single,
                skill_repeat: Default::default(),
                modifiers: Vec::new(),
                effects: vec![SkillEffect {
                    success_chance: Chance::new_sure(),
                    effect_type: SkillEffectType::Restore {
                        restore_type,
                        value: ChanceRange {
                            min: value,
                            max: value,
                            lucky_chance: Default::default(),
                        },
                        modifier: RestoreModifier::Flat,
                    },
                    ignore_stat_effects: Default::default(),
                    conditional_modifiers: Default::default(),
                    independent_application: false,
                    optional_application: false,
                    description: None,
                    // as_skill_type: None,
                }],
                trigger_propagate: false,
                // inherit_source_effects: false,
            },
            Some(CharacterId::Player),
        );
    }

    for ((status_id, value_type, skill_type, item_slot), value) in status_on_hit.into_iter() {
        let Some(status_specs) = master_store.statuses_store.get(&status_id) else {
            continue;
        };
        let status_value = if value_type == StatusOnHitValueType::Power {
            value
        } else {
            ModifiableValue::from(Damage::new(100.0))
        };
        let (modifiers, status_value) = if let Some(damage_type) = status_specs.damage_type {
            (
                [TriggerEffectModifier {
                    stat: StatType::Damage {
                        skill_filter: Default::default(),
                        damage_type: None,
                        min_max: Default::default(),
                        is_hit: Default::default(),
                    },
                    modifier: Modifier::Flat,
                    factor: status_value.get() * 0.01,
                    source: TriggerEffectModifierSource::HitDamage(Some(damage_type)),
                    hidden: false,
                }]
                .into(),
                ModifiableValue::from(Damage::new(0.0)),
            )
        } else {
            (Vec::new(), status_value)
        };

        player_specs.character_specs.triggers.push(
            EventTrigger::OnHit(HitTrigger {
                skill_filter: StatSkillFilter {
                    skill_type,
                    skill_id: None,
                },
                is_hurt: Some(true),
                is_triggered: Some(false),
                item_slot,
                ..Default::default()
            }),
            TriggerEffect {
                trigger_id: format!("status_on_hit_{:?}_{:?}", status_id, skill_type).into(),
                target: TriggerTarget::SameTarget,
                skill_range: SkillRange::Any,
                skill_type: SkillType::Other,
                skill_shape: SkillShape::Single,
                skill_repeat: Default::default(),
                modifiers,
                effects: vec![SkillEffect {
                    success_chance: if value_type == StatusOnHitValueType::Chance {
                        Chance {
                            value: ModifiableValue::new(
                                Percent::new(value.base().get() as f32),
                                value.increased(),
                                value.decreased(),
                                value.more(),
                                value.converted(),
                            ),
                            lucky_chance: Default::default(),
                        }
                    } else {
                        Chance::new_sure()
                    },
                    effect_type: SkillEffectType::ApplyStatus {
                        status_id,
                        value: status_value.into(),
                        value_factor: 1.0,
                        stacks: 1.into(),
                        duration: None,
                        escalation: None,
                        max_stacks: None,
                        avoidable: None,
                        evade_bypass: Default::default(),
                        replace_on_value_only: false,
                        computed_status_triggers: None,
                    },
                    ignore_stat_effects: [StatType::Damage {
                        skill_filter: StatSkillFilter {
                            skill_type,
                            skill_id: None,
                        },
                        damage_type: Default::default(),
                        min_max: Default::default(),
                        is_hit: Some(true),
                    }]
                    .into(),
                    conditional_modifiers: Default::default(),
                    independent_application: false,
                    optional_application: false,
                    description: None,
                    // as_skill_type: None,
                }],
                trigger_propagate: false,
                // inherit_source_effects: false,
            },
            Some(CharacterId::Player),
        );
    }

    player_specs.character_specs.skills_specs = skills_specs
        .into_iter()
        .zip(player_base_specs.skills.values())
        .filter_map(|(skill_specs, player_base_skill)| {
            let skill_mastery = master_store
                .skill_masteries_store
                .get(&skill_specs.skill_id)
                .zip(
                    player_base_specs
                        .skill_masteries
                        .masteries
                        .get(&skill_specs.skill_id),
                );
            let base_skill_specs = master_store.skills_store.get(&skill_specs.skill_id)?;
            Some(skills_updater::update_skill_specs(
                &master_store.statuses_store,
                skill_specs,
                base_skill_specs,
                player_base_skill.upgrade_level,
                effects,
                &player_specs.character_specs.character_attrs,
                Some(player_inventory),
                skill_mastery,
            ))
        })
        .collect();

    player_specs
}

type StatusOnHitMap = HashMap<
    (
        StatusId,
        StatusOnHitValueType,
        Option<SkillType>,
        Option<ItemSlot>,
    ),
    ModifiableValue<Damage>,
>;

#[derive(Clone, Default)]
struct ModifiablePlayerSpecs {
    max_player_level: ModifiableValue<f64>,
    movement_cooldown: ModifiableValue<MovementCooldown>,
    gold_find: ModifiableValue<NonNegative>,
    threat_gain: ModifiableValue<NonNegative>,

    damage_chaining: HashMap<StatDamageChaining, ModifiableValue<NonNegative>>,
    restore_on_hit: HashMap<(RestoreType, SkillType), ModifiableValue<NonNegative>>,
    status_on_hit: StatusOnHitMap,
    extra_triggers: Vec<TriggerSpecs>,
}

fn modify_player_specs(
    mut modifiable_player_specs: ModifiablePlayerSpecs,
    effects: &[StatEffect],
) -> ModifiablePlayerSpecs {
    for effect in effects.iter() {
        match &effect.stat {
            StatType::MaxPlayerLevel => modifiable_player_specs.max_player_level.apply_effect(effect),
            StatType::MovementSpeed => modifiable_player_specs
                .movement_cooldown
                .apply_negative_effect(effect),
            StatType::GoldFind => modifiable_player_specs.gold_find.apply_effect(effect),
            StatType::ThreatGain => modifiable_player_specs.threat_gain.apply_effect(effect),
            // TODO: Move to character specs
            StatType::DamageChaining(damage_chaining) => {
                modifiable_player_specs.damage_chaining.entry(damage_chaining.clone()).or_default().apply_effect(effect);
            }
            StatType::RestoreOnHit {
                restore_type,
                skill_type,
            } => {
                let skill_types = match skill_type {
                    Some(skill_type) => vec![*skill_type],
                    None => SkillType::iter().collect(),
                };

                for skill_type in skill_types {
                    modifiable_player_specs
                        .restore_on_hit
                        .entry((*restore_type, skill_type))
                        .or_default()
                        .apply_effect(effect);
                }
            }
            StatType::StatusOnHit {
                status_id,
                skill_type,
                item_slot,
                value_type,
            } => {
                modifiable_player_specs
                    .status_on_hit
                    .entry((
                        status_id.clone(),
                        *value_type,
                        *skill_type,
                        *item_slot,
                    ))
                    .or_default()
                    .apply_effect(effect);
            }
            StatType::KillOnHit {
                skill_type,
                conditions,
            } => {
                modifiable_player_specs.extra_triggers.push(TriggerSpecs {
                    trigger: EventTrigger::OnHit(HitTrigger {
                        skill_filter: StatSkillFilter{
                            skill_type: *skill_type,
                            skill_id: None
                        },
                        range: None,
                        is_crit: None,
                        is_blocked: None,
                        is_hurt: Some(true),
                        is_triggered: None,
                        damage_type: None,
                        item_slot: None,
                        conditions: conditions.clone(),
                    }),
                    description: None,
                    trigger_effect: TriggerEffect {
                        trigger_id: format!("kill_on_hit_{:?}",skill_type).into(),
                        target: TriggerTarget::SameTarget,
                        modifiers: Default::default(),
                        trigger_propagate: false,
                        skill_type: SkillType::Other,
                        skill_range: SkillRange::Any,
                        skill_shape: SkillShape::Single,
                        skill_repeat: Default::default(),
                        effects: vec![SkillEffect{
                            success_chance: Chance::new_sure(),
                            effect_type: SkillEffectType::Kill,
                            ignore_stat_effects: Default::default(),
                            conditional_modifiers: Default::default(),
                            independent_application: false,
                            optional_application: false,
                            description: None,
                            // as_skill_type: None,
                        }],
                    },
                })
            }
            // /!\ No magic _ to be sure we don't forget when adding new Stats
            // Handled by character
            StatType::Life
            | StatType::LifeRegen
            | StatType::Mana
            | StatType::ManaRegen
            | StatType::Armor(_)
            | StatType::TakeFromManaBeforeLife
            | StatType::TakeFromLifeBeforeMana
            | StatType::Block(_)
            | StatType::BlockDamageTaken
            | StatType::Evade(_)
            | StatType::EvadeDamageTaken
            | StatType::DamageTaken { .. }
            | StatType::CritDamageTaken { .. }
            | StatType::StatusResistance { .. }
            | StatType::StatConverter(StatConverterSpecs {
                source:
                    StatConverterSource::MaxLife
                    | StatConverterSource::LifeRegen
                    | StatConverterSource::MaxMana
                    | StatConverterSource::Armor { .. }
                    | StatConverterSource::ManaRegen
                    | StatConverterSource::Block(_)
                    | StatConverterSource::Evade(_),
                ..
            })
            | StatType::StatConditionalModifier { .. } => {}
            // Delegate to skills
            StatType::ManaCost { .. }
            | StatType::EvadeBypass { .. }
            | StatType::BlockBypass { .. }
            | StatType::Damage { .. }
            | StatType::Restore { .. }
            | StatType::CritChance(_)
            | StatType::CritDamage(_)
            | StatType::StatusDuration { .. }
            | StatType::StatusPower { .. }
            | StatType::StatusEscalation { .. }
            | StatType::StatusFaster { .. }
            | StatType::StatusStacks { .. }
            | StatType::StatusApplyStacks { .. }
            | StatType::Speed(_)
            | StatType::Lucky { .. }
            | StatType::StatConverter(StatConverterSpecs {
                source: StatConverterSource::CritDamage | StatConverterSource::Damage { .. } | StatConverterSource::StatusDuration{..}, // | StatConverterSource::DamageOverTime { .. }
                ..
            })
            | StatType::SuccessChance { .. }
            | StatType::RefreshedCooldown { .. }
            | StatType::SkillLevel(_)
            | StatType::SkillTargetModifier { .. }
            | StatType::SkillRepeat { .. }
            | StatType::SkillEffectModifier { .. }
            | StatType::SkillConditionalModifier { .. }
            | StatType::TriggerEffectModifier { .. } => {}
            // Other
            StatType::ItemRarity
            | StatType::ItemAreaChance
            | StatType::ItemLevel
            | StatType::GemsFind
            | StatType::PowerLevel
            | StatType::AllocatePassive(_) // Done in init_player_specs
            | StatType::RemoveSlotUse(_)
            | StatType::Description(_)
            | StatType::Description2(_) => {}
        }
    }

    modifiable_player_specs
}
