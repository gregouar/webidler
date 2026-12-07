use anyhow::Result;
use std::time::Duration;

use shared::{
    constants::{THREAT_BOSS_COOLDOWN, THREAT_COOLDOWN},
    data::{area::AreaThreat, character::CharacterId, player::PlayerState},
};

use super::{
    data::{
        DataInit,
        event::{EventsQueue, GameEvent},
        master_store::MasterStore,
    },
    game_data::GameInstanceData,
    systems::{
        area_controller, events_resolver, monsters_controller, monsters_updater, monsters_wave,
        player_updater,
    },
    utils::LazySyncer,
};

const PLAYER_RESPAWN_PERIOD: Duration = Duration::from_secs(5);

pub async fn reset_entities(game_data: &mut GameInstanceData) {
    if game_data.end_grind {
        return;
    }

    player_updater::reset_player(&mut game_data.player_state);
    monsters_updater::reset_monsters(&mut game_data.monster_states);
}

pub async fn tick(
    events_queue: &mut EventsQueue,
    game_data: &mut GameInstanceData,
    master_store: &MasterStore,
    elapsed_time: Duration,
) -> Result<()> {
    if game_data.end_grind {
        return Ok(());
    }

    game_data.tick_number = game_data.tick_number.wrapping_add(1);
    events_queue.register_event(GameEvent::Tick {
        tick_number: game_data.tick_number,
    });

    update_threat(events_queue, game_data, elapsed_time);
    update_entities(events_queue, game_data, master_store, elapsed_time).await;

    if game_data.area_state.read().rush_mode {
        game_data.player_stamina = game_data.player_stamina.saturating_sub(elapsed_time);
        if game_data.player_stamina.is_zero() {
            game_data.area_state.mutate().rush_mode = false;
        }
    }

    // If client input altered the player specs (equip item, ...), we need to recompute the currents specs
    if game_data.player_base_specs.need_to_sync()
        // || game_data.player_specs.need_to_sync()
        || game_data.player_inventory.need_to_sync()
        || game_data.passives_tree_state.need_to_sync()
        || game_data.player_state.character_state.dirty_specs
    {
        // This feels so dirty =(
        game_data.player_state.character_state.dirty_specs = false;

        *game_data.player_specs.mutate() = player_updater::update_player_specs(
            &master_store.items_store,
            &master_store.skill_masteries_store,
            &master_store.statuses_store,
            game_data.player_base_specs.read(),
            &game_data.player_state,
            game_data.player_inventory.read(),
            &game_data.passives_tree_specs,
            game_data.passives_tree_state.read(),
            &game_data.area_specs,
            &game_data.area_threat,
        );
    }

    control_entities(events_queue, game_data, master_store).await?;
    update_monster_specs(game_data, master_store);
    events_resolver::resolve_events(events_queue, game_data, master_store).await;
    // TEST:
    update_monster_specs(game_data, master_store);
    // Some effects need to chain before next tick (eg. retaliate bleed)
    if !events_queue.is_empty() {
        events_resolver::resolve_events(events_queue, game_data, master_store).await;
    }
    // Old position, but moved to avoid have dot do effect immediately when applied:
    // update_entities(events_queue, game_data, master_store, elapsed_time).await;

    game_data.game_stats.elapsed_time += elapsed_time;
    Ok(())
}

fn update_monster_specs(game_data: &mut GameInstanceData, master_store: &MasterStore) {
    if game_data
        .monster_states
        .iter()
        .any(|m| m.character_state.dirty_specs)
    {
        for (i, ((base_specs, monster_specs), monster_state)) in game_data
            .monster_base_specs
            .read()
            .iter()
            .zip(game_data.monster_specs.iter_mut())
            .zip(game_data.monster_states.iter_mut())
            .enumerate()
        {
            if monster_state.character_state.dirty_specs {
                monster_state.character_state.dirty_specs = false;
                let previous_specs = monsters_updater::update_monster_specs(
                    &master_store.statuses_store,
                    CharacterId::Monster(i),
                    base_specs,
                    monster_specs,
                    monster_state,
                    &game_data.player_specs.read().character_specs.effects,
                    &game_data.area_threat,
                );

                game_data.monster_specs_to_patch.insert_changes(
                    i,
                    &previous_specs,
                    &monster_specs.character_specs,
                );
            }
        }
    }
}

async fn control_entities(
    events_queue: &mut EventsQueue,
    game_data: &mut GameInstanceData,
    master_store: &MasterStore,
) -> Result<()> {
    if !game_data.player_state.character_state.is_alive {
        game_data.area_threat.cooldown = Default::default();

        if game_data.player_respawn_delay.is_zero() {
            respawn_player(game_data, master_store);
        }
        return Ok(());
    }

    game_data.player_respawn_delay = PLAYER_RESPAWN_PERIOD;

    let monsters_exist = !game_data.monster_specs.is_empty();
    let mut monsters_still_alive: Vec<_> = game_data
        .monster_specs
        .iter()
        .zip(game_data.monster_states.iter_mut())
        .enumerate()
        .filter(|(_, (_, m))| m.character_state.is_alive)
        .map(|(i, (x, y))| {
            (
                CharacterId::Monster(i),
                (&x.character_specs, &mut y.character_state),
            )
        })
        .collect();

    game_data.player_controller.control_player(
        &master_store.statuses_store,
        events_queue,
        &game_data.area_threat,
        game_data.player_base_specs.read(),
        game_data.player_specs.read(),
        game_data.player_inventory.read(),
        &mut game_data.player_state,
        &mut monsters_still_alive,
        game_data.new_wave,
    );
    game_data.new_wave = false;

    let wave_completed = monsters_still_alive.is_empty();

    if (wave_completed || game_data.area_state.read().going_back != 0)
        && !game_data.player_state.is_moving
    {
        if game_data.area_state.read().going_back != 0 {
            game_data.area_state.mutate().current_wave = 1;
        }
        game_data.player_state.is_moving = true;
        game_data.monster_wave_delay =
            Duration::from_secs_f64(game_data.player_specs.read().movement_cooldown.get() * 0.1);

        if wave_completed && !game_data.wave_completed && monsters_exist {
            game_data.wave_completed = true;
            events_queue.register_event(GameEvent::WaveCompleted(
                game_data.area_state.read().area_level,
            ));
        }
    }

    if game_data.player_state.is_moving {
        game_data.area_threat.cooldown = Default::default();

        if game_data.monster_wave_delay.is_zero() {
            game_data.player_state.is_moving = false;

            if game_data.area_state.read().going_back != 0 {
                let area_state = game_data.area_state.mutate();
                let amount = area_state.going_back;
                area_controller::decrease_area_level(area_state, amount);
                area_state.going_back = 0;
            }

            let (monster_specs, monster_states) = monsters_wave::generate_monsters_wave(
                &master_store.monster_specs_store,
                &master_store.statuses_store,
                &game_data.area_blueprint.waves,
                &game_data.area_blueprint.bosses,
                &game_data.area_specs,
                game_data.area_state.mutate(),
            )?;
            game_data.monster_base_specs = LazySyncer::new(monster_specs.clone());
            game_data.monster_specs = monster_specs;
            game_data.monster_states = monster_states;
            game_data.new_wave = true;

            if game_data.area_state.read().is_champion {
                game_data.player_state.character_state.life = game_data
                    .player_specs
                    .read()
                    .character_specs
                    .character_attrs
                    .max_life
                    .get()
                    .into();
                game_data.player_state.character_state.mana = *game_data
                    .player_specs
                    .read()
                    .character_specs
                    .character_attrs
                    .max_mana;
            }

            game_data.area_threat = AreaThreat {
                threat_level: 0,
                cooldown: if game_data.area_state.read().is_boss {
                    THREAT_BOSS_COOLDOWN.into()
                } else {
                    THREAT_COOLDOWN.into()
                },
                elapsed_cooldown: Default::default(),
                just_increased: false,
            };

            game_data.wave_completed = false;
        }
    } else {
        monsters_controller::control_monsters(
            &master_store.statuses_store,
            events_queue,
            &game_data.monster_specs,
            &mut game_data.monster_states,
            game_data.player_specs.read(),
            &mut game_data.player_state,
        );
    }

    Ok(())
}

pub fn update_threat(
    events_queue: &mut EventsQueue,
    game_data: &mut GameInstanceData,
    elapsed_time: Duration,
) {
    game_data.area_threat.just_increased = false;
    if game_data.area_threat.cooldown.get() > 0.0 {
        game_data.area_threat.elapsed_cooldown +=
            (elapsed_time.as_secs_f64() * game_data.player_specs.read().threat_gain.get() * 0.01
                / game_data.area_threat.cooldown.get())
            .into();
        if game_data.area_threat.elapsed_cooldown.get() >= 1.0 {
            game_data.area_threat.elapsed_cooldown -= 1.0.into();
            game_data.area_threat.threat_level =
                game_data.area_threat.threat_level.saturating_add(1);
            game_data.area_threat.just_increased = true;
            events_queue.register_event(GameEvent::ThreatIncreased(
                game_data.area_threat.threat_level,
            ));
        }
    }
}

async fn update_entities(
    events_queue: &mut EventsQueue,
    game_data: &mut GameInstanceData,
    master_store: &MasterStore,
    elapsed_time: Duration,
) {
    game_data.player_respawn_delay = game_data.player_respawn_delay.saturating_sub(elapsed_time);
    game_data.monster_wave_delay = game_data.monster_wave_delay.saturating_sub(elapsed_time);

    if !game_data.player_state.character_state.is_alive {
        return;
    }

    player_updater::update_player_state(
        &master_store.statuses_store,
        events_queue,
        elapsed_time,
        game_data.player_specs.read(),
        &mut game_data.player_state,
        game_data.player_inventory.read(),
        &game_data.area_threat,
    );
    monsters_updater::update_monster_states(
        &master_store.statuses_store,
        events_queue,
        elapsed_time,
        &game_data.monster_specs,
        &mut game_data.monster_states,
        &game_data.area_threat,
    );
}

fn respawn_player(game_data: &mut GameInstanceData, master_store: &MasterStore) {
    game_data.area_state.mutate().incense_lit = false;
    game_data.monster_base_specs.mutate().clear();
    game_data.monster_specs.clear();
    game_data.monster_states.clear();

    *game_data.player_specs.mutate() = player_updater::update_player_specs(
        &master_store.items_store,
        &master_store.skill_masteries_store,
        &master_store.statuses_store,
        game_data.player_base_specs.read(),
        &game_data.player_state,
        game_data.player_inventory.read(),
        &game_data.passives_tree_specs,
        game_data.passives_tree_state.read(),
        &game_data.area_specs,
        &game_data.area_threat,
    );

    game_data.player_state = PlayerState::init(game_data.player_specs.read());
    for skill_state in game_data
        .player_state
        .character_state
        .skills_states
        .iter_mut()
    {
        skill_state.elapsed_cooldown = 1.0.into();
    }

    if game_data.area_state.read().auto_progress || game_data.area_state.read().is_boss {
        area_controller::decrease_area_level(game_data.area_state.mutate(), 1);
    } else {
        game_data.area_state.mutate().current_wave = 1;
    }
}
