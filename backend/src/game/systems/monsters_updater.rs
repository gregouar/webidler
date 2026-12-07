use std::time::Duration;

use shared::{
    constants::THREAT_EFFECT,
    data::{
        area::AreaThreat,
        character::{CharacterId, CharacterSpecs},
        modifier::Modifier,
        monster::{MonsterSpecs, MonsterState},
        stat_effect::{StatEffect, StatType},
    },
};

use crate::game::{
    data::{event::EventsQueue, master_store::StatusesStore},
    systems::triggers_updater,
};

use super::{characters_updater, skills_updater};

pub fn update_monster_states(
    statuses_store: &StatusesStore,
    events_queue: &mut EventsQueue,
    elapsed_time: Duration,
    monster_specs: &[MonsterSpecs],
    monster_states: &mut [MonsterState],
    area_threat: &AreaThreat,
) {
    for (monster_id, (monster_state, monster_specs)) in monster_states
        .iter_mut()
        .zip(monster_specs.iter())
        .enumerate()
        .filter(|(_, (s, _))| s.character_state.is_alive)
    {
        characters_updater::update_character_state(
            statuses_store,
            events_queue,
            elapsed_time,
            CharacterId::Monster(monster_id),
            &monster_specs.character_specs,
            &mut monster_state.character_state,
            None,
            area_threat,
            1.0,
        );
    }
}

pub fn reset_monsters(monster_states: &mut [MonsterState]) {
    for monster_state in monster_states.iter_mut() {
        characters_updater::reset_character(&mut monster_state.character_state);
    }
}

pub fn update_monster_specs(
    statuses_store: &StatusesStore,
    character_id: CharacterId,
    base_specs: &MonsterSpecs,
    monster_specs: &mut MonsterSpecs,
    monster_state: &MonsterState,
    player_effects: &[StatEffect],
    area_threat: &AreaThreat,
) -> CharacterSpecs {
    let mut character_specs = characters_updater::update_character_specs(
        statuses_store,
        area_threat,
        &base_specs.character_specs,
        &monster_state.character_state,
        None,
        [StatEffect {
            stat: StatType::Damage {
                skill_filter: Default::default(),
                damage_type: None,
                min_max: None,
                is_hit: None,
            },
            modifier: Modifier::More,
            value: ((1.0 + THREAT_EFFECT).powf(area_threat.threat_level as f64) - 1.0) * 100.0,
            bypass_ignore: false,
        }]
        .into(),
    );
    let effects = &character_specs.effects;

    monster_specs.gold_reward = base_specs.gold_reward;
    for effect in effects.iter() {
        if let StatType::GoldFind = &effect.stat {
            monster_specs.gold_reward.apply_effect(effect);
        }
    }

    for skill_specs in character_specs.skills_specs.iter_mut() {
        skills_updater::apply_effects_to_skill_specs(
            statuses_store,
            skill_specs,
            false,
            effects.iter(),
        );
    }

    for trigger_effect in character_specs.triggers.effects_iter_mut() {
        triggers_updater::compute_trigger_specs_effects(
            statuses_store,
            trigger_effect,
            effects.iter(),
        );
    }

    characters_updater::extend_triggers_from_skills_and_statuses(
        statuses_store,
        character_id,
        &mut character_specs,
        &monster_state.character_state,
        player_effects,
    );
    std::mem::replace(&mut monster_specs.character_specs, character_specs)
}
