use std::collections::HashSet;

use anyhow::Result;

use shared::{
    computations,
    constants::{
        CHAMPION_LEVEL_INC, MONSTER_LIFE_INCREASE_FACTOR, MONSTER_REWARD_INCREASE_FACTOR,
        MONSTERS_DEFAULT_DAMAGE_INCREASE, SKILL_REWARD_INCREASE_FACTOR,
    },
    data::{
        area::{AreaLevel, AreaSpecs, AreaState},
        chance::ChanceRange,
        item_affix::AffixEffectScope,
        modifier::Modifier,
        monster::{MonsterRarity, MonsterSpecs, MonsterState},
        stat_effect::{StatEffect, StatType},
    },
};

use crate::game::{
    data::{
        DataInit,
        area::{BossBlueprint, MonsterWaveBlueprint, MonsterWaveSpawnBlueprint},
        master_store::{MonstersSpecsStore, StatusesStore},
        monster::BaseMonsterSpecs,
    },
    systems::characters_updater,
    utils::rng::{self, RandomWeighted, Rollable},
};

use super::skills_updater;

struct IndexedWave<'a> {
    index: usize,
    wave: &'a MonsterWaveBlueprint,
}

impl RandomWeighted for IndexedWave<'_> {
    fn random_weight(&self) -> u64 {
        self.wave.weight
    }
}

impl RandomWeighted for &BossBlueprint {
    fn random_weight(&self) -> u64 {
        1
    }
}

/// Return generated monsters
pub fn generate_monsters_wave(
    monsters_specs_store: &MonstersSpecsStore,
    statuses_store: &StatusesStore,
    waves: &[MonsterWaveBlueprint],
    bosses: &[BossBlueprint],
    area_specs: &AreaSpecs,
    area_state: &mut AreaState,
) -> Result<(Vec<MonsterSpecs>, Vec<MonsterState>)> {
    if !computations::can_light_incense(area_state) {
        area_state.incense_lit = false;
    }
    if area_state.incense_lit {
        area_state.used_wave_indices.clear();
    }
    let (monster_specs, is_boss, is_champion) = generate_monsters_wave_specs(
        monsters_specs_store,
        statuses_store,
        waves,
        bosses,
        area_specs,
        area_state,
    )?;
    let mut monster_states: Vec<_> = monster_specs.iter().map(MonsterState::init).collect();
    area_state.is_boss = is_boss;
    area_state.is_champion = is_champion;
    if area_state.incense_lit {
        if is_boss {
            area_state.incense_lit = false;
            area_state.is_champion = false;
        } else {
            for skill_state in monster_states
                .iter_mut()
                .flat_map(|monster_state| monster_state.character_state.skills_states.iter_mut())
            {
                skill_state.elapsed_cooldown = ChanceRange {
                    min: 0.0,
                    max: 0.1,
                    ..Default::default()
                }
                .roll()
                .into();
            }
            area_state.demonic_incense = area_state.demonic_incense.saturating_sub(1);
            area_state.incense_lit = area_state.demonic_incense > 0;
        }
    }
    Ok((monster_specs, monster_states))
}

/// Return generated monsters + if it is boss
fn generate_monsters_wave_specs(
    monsters_specs_store: &MonstersSpecsStore,
    statuses_store: &StatusesStore,
    waves: &[MonsterWaveBlueprint],
    bosses: &[BossBlueprint],
    area_specs: &AreaSpecs,
    area_state: &mut AreaState,
) -> Result<(Vec<MonsterSpecs>, bool, bool)> {
    // Can only fight boss once per level
    if area_state.max_area_level < area_state.area_level || area_specs.training {
        let available_bosses: Vec<_> = bosses
            .iter()
            .filter(|b| {
                area_state.area_level >= b.level
                    && (area_state.area_level - b.level)
                        .is_multiple_of(b.interval.unwrap_or(AreaLevel::MAX))
            })
            .collect();

        if let Some(boss) = rng::random_weighted_pick(&available_bosses) {
            return Ok((
                generate_all_monsters_specs(
                    monsters_specs_store,
                    statuses_store,
                    area_specs,
                    area_state,
                    &boss.spawns,
                    false,
                ),
                true,
                false,
            ));
        }
    }

    if let Some(wave) = pick_monster_wave(waves, area_state) {
        let force_champions = area_state.incense_lit;
        return Ok((
            generate_all_monsters_specs(
                monsters_specs_store,
                statuses_store,
                area_specs,
                area_state,
                &wave.spawns,
                force_champions,
            ),
            false,
            force_champions,
        ));
    }

    Err(anyhow::format_err!("no monster wave available"))
}

fn pick_monster_wave<'a>(
    waves: &'a [MonsterWaveBlueprint],
    area_state: &mut AreaState,
) -> Option<&'a MonsterWaveBlueprint> {
    let mut available_waves =
        available_monster_waves(waves, area_state.area_level, &area_state.used_wave_indices);

    if available_waves.is_empty() {
        area_state.used_wave_indices.clear();
        available_waves =
            available_monster_waves(waves, area_state.area_level, &area_state.used_wave_indices);
    }

    let picked_wave = rng::random_weighted_pick(&available_waves)?;
    area_state.used_wave_indices.insert(picked_wave.index);
    Some(picked_wave.wave)
}

fn available_monster_waves<'a>(
    waves: &'a [MonsterWaveBlueprint],
    area_level: AreaLevel,
    used_wave_indices: &HashSet<usize>,
) -> Vec<IndexedWave<'a>> {
    waves
        .iter()
        .enumerate()
        .filter(|(index, wave)| {
            !used_wave_indices.contains(index)
                && area_level >= wave.min_level.unwrap_or(AreaLevel::MIN)
                && area_level <= wave.max_level.unwrap_or(AreaLevel::MAX)
        })
        .map(|(index, wave)| IndexedWave { index, wave })
        .collect()
}

fn generate_all_monsters_specs(
    monsters_specs_store: &MonstersSpecsStore,
    statuses_store: &StatusesStore,
    area_specs: &AreaSpecs,
    area_state: &mut AreaState,
    spawns: &[MonsterWaveSpawnBlueprint],
    force_champions: bool,
) -> Vec<MonsterSpecs> {
    let mut grid = [[true; 3]; 2];
    let mut monsters = Vec::with_capacity(6);

    for spawn in spawns {
        let Some(base_monster_specs) = monsters_specs_store.get(&spawn.monster) else {
            tracing::error!("missing monster specs '{:?}'", spawn.monster);
            continue;
        };

        for _ in 0..spawn.quantity.roll() {
            if let Some((x, y)) = find_free_slot(
                &grid,
                base_monster_specs
                    .character_specs
                    .character_static
                    .size
                    .get_xy_size(),
            ) {
                occupy_space(
                    &mut grid,
                    (x, y),
                    base_monster_specs
                        .character_specs
                        .character_static
                        .size
                        .get_xy_size(),
                );

                let mut specs = generate_monster_specs(
                    statuses_store,
                    area_specs,
                    area_state,
                    base_monster_specs,
                    force_champions,
                );
                specs.character_specs.character_static.position_x = (x + 1) as u8;
                specs.character_specs.character_static.position_y = (y + 1) as u8;
                monsters.push(specs);

                // Early exit if grid is full
                if grid.iter().flat_map(|row| row.iter()).all(|cell| !cell) {
                    return monsters;
                }
            }
        }
    }

    monsters
}

fn find_free_slot(
    grid: &[[bool; 3]; 2],
    (x_size, y_size): (usize, usize),
) -> Option<(usize, usize)> {
    itertools::iproduct!(0..3, 0..2).find(|&(x, y)| {
        itertools::iproduct!(0..x_size, 0..y_size).all(|(dx, dy)| {
            grid.get(y + dy)
                .and_then(|row| row.get(x + dx))
                .copied()
                .unwrap_or_default()
        })
    })
}

fn occupy_space(
    grid: &mut [[bool; 3]; 2],
    (x, y): (usize, usize),
    (x_size, y_size): (usize, usize),
) {
    for (dx, dy) in itertools::iproduct!(0..x_size, 0..y_size) {
        if let Some(cell) = grid.get_mut(y + dy).and_then(|row| row.get_mut(x + dx)) {
            *cell = false;
        }
    }
}

fn generate_monster_specs(
    statuses_store: &StatusesStore,
    area_specs: &AreaSpecs,
    area_state: &mut AreaState,
    base_monster_specs: &BaseMonsterSpecs,
    force_champion: bool,
) -> MonsterSpecs {
    let mut monster_specs = MonsterSpecs::init(base_monster_specs);
    let mut monster_level = area_state.area_level + *area_specs.power_level;

    // TODO: Add owner?
    monster_specs.character_specs.triggers = area_specs.triggers.clone();

    if force_champion && monster_specs.rarity != MonsterRarity::Champion {
        monster_specs.rarity = MonsterRarity::Champion;
        monster_level += CHAMPION_LEVEL_INC;
    };

    // Level power
    monster_specs.experience_reward = (monster_specs.experience_reward.get()
        * computations::exponential(
            area_state.area_level + *area_specs.power_level / 2,
            MONSTER_REWARD_INCREASE_FACTOR,
        ))
    .round()
    .into();
    monster_specs.gold_reward.apply_modifier(
        (computations::exponential(area_state.area_level, MONSTER_REWARD_INCREASE_FACTOR) - 1.0)
            * 100.0,
        Modifier::More,
    );
    monster_specs.skill_reward = (monster_specs.skill_reward.get()
        * computations::exponential(
            area_state.area_level + *area_specs.power_level + *area_specs.item_level_modifier,
            SKILL_REWARD_INCREASE_FACTOR,
        ))
    .round()
    .into();
    monster_specs
        .character_specs
        .character_attrs
        .max_life
        .apply_modifier(
            (computations::exponential(monster_level, MONSTER_LIFE_INCREASE_FACTOR) - 1.0) * 100.0,
            Modifier::More,
        );

    // Apply upgrade effects
    let upgrade_effects = [StatEffect {
        stat: StatType::Damage {
            skill_filter: Default::default(),
            damage_type: None,
            min_max: None,
            is_hit: None,
        },
        modifier: Modifier::Increased,
        value: (monster_level as f64 - 1.0) * MONSTERS_DEFAULT_DAMAGE_INCREASE,
        bypass_ignore: true,
    }];

    monster_specs.character_specs.skills_specs = base_monster_specs
        .skills
        .iter()
        .map(|base_skill_specs| {
            if base_skill_specs.upgrade_effects.is_empty() {
                skills_updater::update_skill_specs(
                    statuses_store,
                    skills_updater::init_skill_specs(
                        "monster".to_string().into(),
                        base_skill_specs,
                        &upgrade_effects,
                    ),
                    base_skill_specs,
                    1,
                    &upgrade_effects,
                    &monster_specs.character_specs.character_attrs,
                    None,
                    None,
                )
            } else {
                let effects: Vec<_> = (&skills_updater::compute_skill_upgrade_effects(
                    base_skill_specs,
                    monster_level,
                    AffixEffectScope::Local,
                ))
                    .into();
                skills_updater::update_skill_specs(
                    statuses_store,
                    skills_updater::init_skill_specs(
                        "monster".to_string().into(),
                        base_skill_specs,
                        &effects,
                    ),
                    base_skill_specs,
                    1,
                    &effects,
                    &monster_specs.character_specs.character_attrs,
                    None,
                    None,
                )
            }
        })
        .collect();

    monster_specs.character_specs = characters_updater::update_character_specs(
        statuses_store,
        &Default::default(),
        &monster_specs.character_specs,
        &Default::default(),
        None,
        (&area_specs.effects).into(),
    );

    let effects = &monster_specs.character_specs.effects;
    for skill_specs in monster_specs.character_specs.skills_specs.iter_mut() {
        skills_updater::apply_effects_to_skill_specs(
            statuses_store,
            skill_specs,
            false,
            effects.iter(),
        );
    }

    monster_specs
}
