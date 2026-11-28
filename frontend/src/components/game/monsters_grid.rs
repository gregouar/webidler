use std::collections::HashMap;
use std::sync::Arc;

use leptos::{html::*, prelude::*};

use rand::RngExt;
use shared::data::monster::MonsterRarity;
use shared::data::skill::{DamageType, SkillEffectType, SkillType};
use shared::data::stat_effect::{StatSkillFilter, StatStatusFilter};
use shared::data::trigger::TriggerEffect;
use shared::data::{character::CharacterSize, monster::MonsterSpecs, skill::SkillSpecs};
use strum::IntoEnumIterator;

use crate::assets::img_asset;
use crate::components::icons::monster_tags::{
    ArmorIcon, EvadeIcon, LifeRegenIcon, ResilientIcon, ShieldIcon,
};
use crate::components::settings::{GraphicsQuality, SettingsContext};
use crate::components::shared::tooltips::effects_tooltip;
use crate::components::shared::tooltips::skill_tooltip::skill_type_str;
use crate::components::shared::{
    resources::{ResourceReward, ResourceRewardOverlay, show_resource_reward},
    skills::SkillProgressBar,
};
use crate::components::ui::progress_bars::predictive_cooldown;
use crate::components::{
    shared::tooltips::SkillTooltip,
    ui::{
        number::format_number,
        progress_bars::HorizontalProgressBar,
        tooltip::{
            DynamicTooltipContext, DynamicTooltipPosition, StaticTooltip, StaticTooltipPosition,
            TooltipLongPress,
        },
    },
};

use super::GameContext;
use super::portrait::CharacterPortrait;

#[component]
pub fn MonstersGrid() -> impl IntoView {
    let game_context = expect_context::<GameContext>();

    let all_monsters_dead = RwSignal::new(false);
    let switch_all_monsters_dead = Memo::new(move |_| {
        game_context.monster_states.with(|monster_states| {
            !monster_states.is_empty() && monster_states.iter().all(|x| !x.character_state.is_alive)
        })
    });
    Effect::new(move || {
        if switch_all_monsters_dead.get() {
            // Leave a second for the player to have time to process + play fade in when instant kill
            set_timeout(
                move || {
                    // Repeat in case the state would have change in-between
                    if switch_all_monsters_dead
                        .try_get_untracked()
                        .unwrap_or_default()
                    {
                        all_monsters_dead.set(true);
                    }
                },
                if game_context.player_specs.read().movement_cooldown.get() < 20.0 {
                    std::time::Duration::from_millis(100)
                } else {
                    std::time::Duration::from_secs(1)
                },
            );
        } else {
            all_monsters_dead.set(false);
        }
    });

    let flee = Memo::new(move |_| {
        !game_context.player_state.read().character_state.is_alive
            || game_context.area_state.read().going_back != 0
            || game_context.grind_rewards.read().is_some()
    });

    let player_skill_triggers = Memo::new(move |_| {
        game_context
            .player_specs
            .read()
            .character_specs
            .skills_specs
            .iter()
            .flat_map(|skill| &skill.targets)
            .flat_map(|target| &target.effects)
            .filter_map(|effect| match &effect.effect_type {
                SkillEffectType::ApplyStatus {
                    computed_status_triggers: Some(triggers),
                    ..
                } => Some(triggers),
                _ => None,
            })
            .fold(HashMap::new(), |mut result, triggers| {
                result.extend(
                    triggers
                        .iter()
                        .map(|(id, effect)| (id.clone(), effect.clone())),
                );
                result
            })
    });

    view! {
        <div class=move || {
            let animation_class = if all_monsters_dead.get() {
                "animate-monster-fade-out pointer-events-none"
            } else if flee.get() {
                "animate-monster-flee pointer-events-none"
            } else if !game_context.monster_states.read().is_empty() {
                "animate-monster-fade-in"
            } else {
                ""
            };
            format!(
                "flex-1 min-h-0
                grid grid-rows-2 grid-cols-3 p-1 xl:p-2 gap-1 xl:gap-2
                items-center
                will-change-transform-opacity transform-gpu
                {}
                ",
                animation_class,
            )
        }>
            <For
                each=move || 0..6
                key=|index| *index
                children=move |index| {
                    view! {
                        <Show when=move || {
                            game_context.monster_specs.read().get(index).is_some()
                        }>
                            {move || {
                                let _ = game_context.monster_specs_generation.get();
                                let specs = game_context
                                    .monster_specs
                                    .read_untracked()
                                    .get(index)
                                    .cloned()
                                    .expect("checked by Show");
                                let (x_size, y_size) = specs
                                    .character_specs
                                    .character_static
                                    .size
                                    .get_xy_size();
                                let (x_pos, y_pos) = (
                                    specs.character_specs.character_static.position_x,
                                    specs.character_specs.character_static.position_y,
                                );

                                view! {
                                    <div class=format!(
                                        "col-span-{} row-span-{} col-start-{} row-start-{} items-center h-full ",
                                        x_size,
                                        y_size,
                                        x_pos,
                                        y_pos,
                                    )>
                                        <MonsterCard
                                            specs=specs
                                            index=index
                                            player_skill_triggers
                                        />
                                    </div>
                                }
                            }}
                        </Show>
                    }
                }
            />
        </div>
    }
}

// TODO: make a full component to handle all that damages tick thing
#[derive(Clone)]
struct DamageTick {
    pub id: usize,
    pub amount: ArcRwSignal<f64>,
    pub is_crit: bool,
    pub cur_avg_damage: f64,
}

#[component]
fn DamageNumber(tick: DamageTick) -> impl IntoView {
    let mut rng = rand::rng();

    let angle = rng.random_range(-0.4_f32..=0.4_f32);
    let rotate = angle.to_degrees() * 0.8;
    let x_offset_start = rng.random_range(-2..=2);
    let duration = 2.0;

    let amount = tick.amount.clone();
    let style = move || {
        let importance = if tick.cur_avg_damage > 0.0 {
            (amount.get() / tick.cur_avg_damage)
                .powf(1.0 / 3.0)
                .clamp(0.0, 2.0) as f32
        } else {
            1.0
        };
        let font_scale = 0.5 + 0.5 * importance;
        let motion_scale = 1.0 + 0.5 * importance;
        let distance = 2.0 * motion_scale;
        let x_offset = -angle.sin() * distance;
        let y_offset = angle.cos() * distance;
        let scale_start = font_scale * 0.5;
        let scale_end = font_scale;
        format!(
            "--x-offset: {}em; --y-offset: {}em; --rotate: {}deg; --duration: {}s; \
         --scale-start: {}; --scale-end: {}; --x-offset-start: {}em;
         text-shadow: 0px 1px rgba(0, 0, 0, 0.9), 0px 0px 4px rgba(255, 0, 0, 0.5);",
            x_offset, y_offset, rotate, duration, scale_start, scale_end, x_offset_start
        )
    };

    view! {
        <div
            class="absolute left-1/2 top-1 -translate-x-1/2 z-30
            text-red-500 text-shadow-sm font-extrabold text-sm xl:text-lg
            animate-damage-float select-none font-number pointer-events-none"
            style=style
        >
            {move || {
                format!(
                    "{}{}",
                    format_number(tick.amount.get()),
                    if tick.is_crit { "!" } else { "" },
                )
            }}
        </div>
    }
}

#[component]
fn MonsterFeedbackOverlay(
    damage_ticks: ArcRwSignal<Vec<DamageTick>>,
    resource_reward: RwSignal<ResourceReward>,
) -> impl IntoView {
    view! {
        <div class="absolute inset-0 z-30 pointer-events-none" style="contain: paint;">
            <For each=move || damage_ticks.get() key=|tick| tick.id let(tick)>
                <DamageNumber tick />
            </For>

            <ResourceRewardOverlay reward=resource_reward />
        </div>
    }
}

#[component]
fn MonsterCard(
    specs: MonsterSpecs,
    index: usize,
    player_skill_triggers: Memo<HashMap<String, TriggerEffect>>,
) -> impl IntoView {
    let game_context: GameContext = expect_context();
    let settings: SettingsContext = expect_context();

    let monster_name = specs.character_specs.character_static.name.clone();
    let is_big = match specs.character_specs.character_static.size {
        CharacterSize::Small | CharacterSize::Large | CharacterSize::Tall => false,
        CharacterSize::Huge | CharacterSize::Gargantuan => true,
    };

    let is_dead = Memo::new(move |_| {
        game_context
            .monster_states
            .read()
            .get(index)
            .map(|x| !x.character_state.is_alive)
            .unwrap_or_default()
    });

    let just_hurt = Memo::new(move |_| {
        game_context
            .monster_states
            .read()
            .get(index)
            .map(|x| x.character_state.just_hurt)
            .unwrap_or_default()
    });

    let just_hurt_crit = Memo::new(move |_| {
        game_context
            .monster_states
            .read()
            .get(index)
            .map(|x| x.character_state.just_hurt_crit)
            .unwrap_or_default()
    });

    let just_blocked = Memo::new(move |_| {
        game_context
            .monster_states
            .read()
            .get(index)
            .map(|x| x.character_state.just_blocked)
            .unwrap_or_default()
    });

    let just_evaded = Memo::new(move |_| {
        game_context
            .monster_states
            .read()
            .get(index)
            .map(|x| x.character_state.just_evaded)
            .unwrap_or_default()
    });

    let mut damage_tick_id = 0;
    let damage_ticks = ArcRwSignal::new(Vec::new());
    let dot_tick = ArcRwSignal::new(None);

    let mut old_life = specs.character_specs.character_attrs.max_life.get();
    let life = RwSignal::new(old_life);

    Effect::new({
        let damage_ticks = damage_ticks.clone();
        move || {
            let new_life = game_context
                .monster_states
                .read()
                .get(index)
                .map(|s| {
                    if s.character_state.is_alive {
                        s.character_state.life.get().round()
                    } else {
                        0.0
                    }
                })
                .unwrap_or_default();

            let diff = (old_life - new_life).round();
            old_life = new_life;

            if diff > 0.0 {
                if just_hurt.get_untracked() {
                    let tick_id = damage_tick_id;
                    damage_tick_id += 1;
                    game_context.game_local_stats.add_damage_tick(diff);
                    damage_ticks.write().push(DamageTick {
                        id: tick_id,
                        amount: ArcRwSignal::new(diff),
                        is_crit: just_hurt_crit.get(),
                        cur_avg_damage: game_context.game_local_stats.average_damage_tick(),
                    });

                    set_timeout(
                        {
                            let damage_ticks = damage_ticks.clone();
                            move || {
                                damage_ticks.write().retain(|tick| tick.id != tick_id);
                            }
                        },
                        std::time::Duration::from_secs(3),
                    );
                } else if let Some(dot_tick) = dot_tick.get() {
                    if let Some(tick) = damage_ticks
                        .write()
                        .iter_mut()
                        .find(|tick| tick.id == dot_tick)
                    {
                        *tick.amount.write() += diff
                    }
                } else {
                    let tick_id = damage_tick_id;
                    damage_tick_id += 1;
                    damage_ticks.write().push(DamageTick {
                        id: tick_id,
                        amount: ArcRwSignal::new(diff),
                        is_crit: false,
                        cur_avg_damage: game_context.game_local_stats.average_damage_tick(),
                    });
                    dot_tick.set(Some(tick_id));

                    set_timeout(
                        {
                            let damage_ticks = damage_ticks.clone();
                            let dot_tick = dot_tick.clone();
                            move || {
                                if let Some(amount) = damage_ticks
                                    .read()
                                    .get(tick_id)
                                    .map(|tick: &DamageTick| tick.amount.get_untracked())
                                {
                                    game_context.game_local_stats.add_damage_tick(amount)
                                }
                                dot_tick.set(None);
                            }
                        },
                        std::time::Duration::from_secs(1),
                    );

                    set_timeout(
                        {
                            let damage_ticks = damage_ticks.clone();
                            move || {
                                damage_ticks.write().retain(|tick| tick.id != tick_id);
                            }
                        },
                        std::time::Duration::from_secs(3),
                    );
                }
            }

            if diff != 0.0 {
                life.set(new_life.max(0.0));
            }
        }
    });

    let max_life = Signal::derive(move || {
        game_context
            .monster_specs
            .read()
            .get(index)
            .map(|specs| specs.character_specs.character_attrs.max_life.get())
            .unwrap_or_default()
    });

    let life_tooltip = move || {
        view! {
            "Life: "
            {format_number(life.get())}
            "/"
            {format_number(max_life.get())}
        }
    };

    let life_percent = Memo::new(move |_| {
        let max_life = max_life.get();
        if max_life > 0.0 {
            (life.get() / max_life * 100.0) as f32
        } else {
            0.0
        }
    });

    let statuses = Signal::derive(move || {
        game_context
            .monster_states
            .read()
            .get(index)
            .map(|x| x.character_state.statuses.clone())
            .unwrap_or_default()
    });

    let resource_reward = RwSignal::<ResourceReward>::new(Default::default());

    Effect::new(move |_| {
        if is_dead.get() {
            let (gold, gems) = game_context
                .monster_states
                .read()
                .get(index)
                .map(|x| (x.gold_reward, x.gems_reward))
                .unwrap_or_default();

            let current_reward = resource_reward.get_untracked();
            if (gold.get() > 0.0 || gems.get() > 0.0)
                && (gold != current_reward.1 || gems != current_reward.2)
            {
                show_resource_reward(resource_reward, gold, gems);
            }
        } else if resource_reward.get_untracked() != ResourceReward::default() {
            resource_reward.set(Default::default());
        }
    });

    let title_style = match specs.rarity {
        MonsterRarity::Normal => "",
        MonsterRarity::Champion => "champion-title",
        MonsterRarity::Boss => "boss-title xl:text-base font-display",
    };

    let skill_size = match specs.character_specs.character_static.size {
        CharacterSize::Small | CharacterSize::Tall => "w-full",
        CharacterSize::Huge => "w-2/3",
        CharacterSize::Large | CharacterSize::Gargantuan => "w-1/2",
    };
    // let x_size = spe000000000cs.character_specs.character_static.size.get_xy_size().0;
    // if x_size == 1 { "w-full" } else { "w-1/2" };

    let skill_bar_width = match specs.character_specs.character_static.size {
        CharacterSize::Gargantuan => 4,
        _ => 2,
    };

    view! {
        <div
            class=move || {
                format!(
                    "relative grid {} h-full rounded-md gap-1 xl:gap-2 p-1 xl:p-2 isolate",
                    match specs.character_specs.character_static.size {
                        CharacterSize::Huge => "grid-cols-5",
                        _ => "grid-cols-4",
                    },
                )
            }
            style="contain: layout paint style;"
        >
            <div
                class=move || {
                    format!(
                        "pointer-events-none absolute inset-0 -z-10 rounded-md {}",
                        match settings.graphics_quality() {
                            GraphicsQuality::High => {
                                "border border-[#6c5734]/45 shadow-[inset_2px_2px_1px_rgba(255,255,255,0.06),inset_-2px_-2px_1px_rgba(0,0,0,0.15)]"
                            }
                            GraphicsQuality::Medium => "border border-[#6c5734]/50",
                            GraphicsQuality::Low => "border border-[#4f4532] bg-zinc-800",
                        },
                    )
                }
                style=move || {
                    if settings.uses_textures() {
                        format!(
                            "background-image: url('{}'); contain: paint;",
                            img_asset("ui/dark_stone.webp"),
                        )
                    } else {
                        "contain: paint;".to_string()
                    }
                }
                aria-hidden="true"
            />
            <div
                class=format!(
                    "relative flex flex-col gap-1 xl:gap-2 {} h-full min-h-0",
                    match specs.character_specs.character_static.size {
                        CharacterSize::Huge => "col-span-4",
                        _ => "col-span-3",
                    },
                )
                style="contain: layout paint;"
            >
                <StaticTooltip tooltip=life_tooltip position=StaticTooltipPosition::Bottom>
                    <HorizontalProgressBar
                        class=if is_big { "h-6 xl:h-10" } else { "h-4 xl:h-7" }
                        bar_color="bg-gradient-to-b from-[#bc4539] to-[#5d1e19]"
                        value=life_percent
                    >
                        <span class=title_style>{monster_name}</span>
                    </HorizontalProgressBar>
                </StaticTooltip>
                <div class="flex-1 min-h-0">
                    <CharacterPortrait
                        image_uri=specs.character_specs.character_static.portrait.clone()
                        character_name=specs.character_specs.character_static.name.clone()
                        rarity=specs.rarity
                        just_hurt=just_hurt
                        just_hurt_crit=just_hurt_crit
                        just_blocked=just_blocked
                        just_evaded=just_evaded
                        is_dead=is_dead
                        statuses=statuses
                        character_triggers=player_skill_triggers
                    />
                // enable_blink=true
                </div>
                <MonsterFeedbackOverlay damage_ticks resource_reward />
            </div>

            <div class="w-full flex flex-col justify-center gap-1">
                <MonsterTags monster_index=index size=specs.character_specs.character_static.size />
                <div class=format!(
                    "flex-1 flex flex-col justify-evenly {skill_size} mx-auto",
                )>
                    {specs
                        .character_specs
                        .skills_specs
                        .into_iter()
                        .enumerate()
                        .map(|(i, p)| {
                            view! {
                                <MonsterSkill
                                    skill_specs=p
                                    index=i
                                    monster_index=index
                                    bar_width=skill_bar_width
                                />
                            }
                        })
                        .collect::<Vec<_>>()}
                </div>
            </div>
        </div>
    }
}

#[component]
fn MonsterTags(monster_index: usize, size: CharacterSize) -> impl IntoView {
    let game_context = expect_context::<GameContext>();
    let attrs = Signal::derive(move || {
        game_context
            .monster_specs
            .read()
            .get(monster_index)
            .map(|specs| specs.character_specs.character_attrs.clone())
            .unwrap_or_default()
    });

    let armor_values = Signal::derive(move || {
        attrs.with(|attrs| {
            DamageType::iter()
                .filter_map(|damage_type| {
                    let value = *attrs.armor.get(damage_type).copied().unwrap_or_default();
                    (value.get() > 0.0).then_some((damage_type, value))
                })
                .collect::<Vec<_>>()
        })
    });
    let armored_tooltip = move || {
        view! {
            <div class="flex flex-col xl:space-y-1 text-sm max-w-xs text-zinc-300">
                <span class="font-semibold text-white">{"Armored"}</span>
                {move || {
                    armor_values
                        .read()
                        .iter()
                        .map(|(damage_type, value)| {
                            view! {
                                <span>
                                    <span class="font-semibold">
                                        {format!("{:.0}", value.get())}
                                    </span>
                                    {format!(
                                        " {}Armor",
                                        effects_tooltip::damage_type_str(Some(*damage_type)),
                                    )}
                                </span>
                            }
                        })
                        .collect::<Vec<_>>()
                }}
            </div>
        }
    };

    let shield_values = Signal::derive(move || {
        attrs.with(|attrs| {
            let values = [SkillType::Attack, SkillType::Spell]
                .into_iter()
                .filter_map(|skill_type| {
                    let value = attrs
                        .block
                        .get(&skill_type)
                        .copied()
                        .unwrap_or_default()
                        .value
                        .get();
                    (value > 0.0).then_some((skill_type, value))
                })
                .collect::<Vec<_>>();
            (values, attrs.block_damage.get())
        })
    });
    let shielded_tooltip = move || {
        view! {
            <div class="flex flex-col xl:space-y-1 text-sm max-w-xs text-zinc-300">
                <span class="font-semibold text-white">{"Shielded"}</span>
                {move || {
                    shield_values
                        .read()
                        .0
                        .iter()
                        .map(|(skill_type, value)| {
                            view! {
                                <span>
                                    <span class="font-semibold">{format!("{:.0}%", value)}</span>
                                    {format!(" {} Block Chance", skill_type_str(Some(*skill_type)))}
                                </span>
                            }
                        })
                        .collect::<Vec<_>>()
                }}
                {move || {
                    let block_damage = shield_values.read().1;
                    (block_damage > 0.0)
                        .then(|| {
                            view! {
                                <span>
                                    <span class="font-semibold">
                                        {format!("{:.0}%", block_damage)}
                                    </span>
                                    " Blocked Damage Taken"
                                </span>
                            }
                        })
                }}
            </div>
        }
    };

    let evade_values = Signal::derive(move || {
        attrs.with(|attrs| {
            let values = DamageType::iter()
                .filter_map(|damage_type| {
                    let value = attrs
                        .evade
                        .get(damage_type)
                        .copied()
                        .unwrap_or_default()
                        .value
                        .get();
                    (value > 0.0 && damage_type != DamageType::Storm)
                        .then_some((damage_type, value))
                })
                .collect::<Vec<_>>();
            (values, attrs.evade_damage.get())
        })
    });
    let evasive_tooltip = move || {
        view! {
            <div class="flex flex-col xl:space-y-1 text-sm max-w-xs text-zinc-300">
                <span class="font-semibold text-white">{"Evasive"}</span>
                {move || {
                    evade_values
                        .read()
                        .0
                        .iter()
                        .map(|(damage_type, value)| {
                            view! {
                                <span>
                                    <span class="font-semibold">{format!("{:.0}%", value)}</span>
                                    {format!(
                                        " {} Evade Chance",
                                        effects_tooltip::damage_over_time_type_str(
                                            Some(*damage_type),
                                        ),
                                    )}
                                </span>
                            }
                        })
                        .collect::<Vec<_>>()
                }}
                {move || {
                    let evade_damage = evade_values.read().1;
                    (evade_damage > 0.0)
                        .then(|| {
                            view! {
                                <span>
                                    <span class="font-semibold">
                                        {format!("{:.0}%", evade_damage)}
                                    </span>
                                    " Evaded Damage Taken"
                                </span>
                            }
                        })
                }}
            </div>
        }
    };

    let resilient_values = Signal::derive(move || {
        attrs.with(|attrs| {
            let mut grouped: HashMap<StatStatusFilter, Vec<(SkillType, f64)>> = HashMap::new();
            for ((skill_type, status_id), value) in attrs.status_resistances.iter() {
                if value.get() > 0.0 {
                    grouped
                        .entry(StatStatusFilter {
                            status_id: status_id.clone(),
                            ..Default::default()
                        })
                        .or_default()
                        .push((*skill_type, value.get() as f64));
                }
            }

            let skill_type_count = SkillType::iter().count();
            let mut values = Vec::new();
            for (status_filter, mut entries) in grouped {
                entries.sort_by_key(|(skill_type, _)| *skill_type);
                if entries.len() == skill_type_count
                    && entries
                        .iter()
                        .map(|(_, v)| *v)
                        .collect::<Vec<_>>()
                        .windows(2)
                        .all(|w| w[0] == w[1])
                {
                    values.push((
                        entries[0].1,
                        format!(
                            "{} Resilience",
                            effects_tooltip::status_filter_str(&status_filter),
                        ),
                    ));
                } else {
                    values.extend(entries.into_iter().map(|(skill_type, value)| {
                        (
                            value,
                            format!(
                                "{} Resilience",
                                effects_tooltip::skill_status_filter_str(
                                    &StatSkillFilter {
                                        skill_type: Some(skill_type),
                                        ..Default::default()
                                    },
                                    &status_filter,
                                    true,
                                ),
                            ),
                        )
                    }));
                }
            }
            values
        })
    });
    let resilient_tooltip = move || {
        view! {
            <div class="flex flex-col xl:space-y-1 text-sm max-w-xs text-zinc-300">
                <span class="font-semibold text-white">{"Resilient"}</span>

                {move || {
                    resilient_values
                        .read()
                        .iter()
                        .map(|(value, label)| {
                            let label = label.clone();
                            view! {
                                <span>
                                    <span class="font-semibold">{format!("{:.0}%", value)}</span>
                                    {format!(" {label}")}
                                </span>
                            }
                        })
                        .collect::<Vec<_>>()
                }}
            </div>
        }
    };

    let life_regen = Signal::derive(move || attrs.with(|attrs| (*attrs.life_regen * 0.1).get()));
    let regenerating_tooltip = move || {
        view! {
            <div class="flex flex-col xl:space-y-1 text-sm max-w-xs text-zinc-300">
                <span class="font-semibold text-white">{"Regenerating"}</span>
                <span>
                    <span class="font-semibold">{move || format!("{:.1}%", life_regen.get())}</span>
                    " Life Regenerated per second"
                </span>
            </div>
        }
    };

    let grid_size = match size {
        CharacterSize::Small | CharacterSize::Tall => "grid-cols-3",
        CharacterSize::Large | CharacterSize::Huge | CharacterSize::Gargantuan => "grid-cols-6",
    };

    view! {
        <div class=format!("h-5 xl:h-8 grid {grid_size} text-zinc-300")>
            <Show when=move || !armor_values.read().is_empty()>
                <StaticTooltip tooltip=armored_tooltip position=StaticTooltipPosition::Bottom>
                    <ArmorIcon />
                </StaticTooltip>
            </Show>
            <Show when=move || !shield_values.read().0.is_empty()>
                <StaticTooltip tooltip=shielded_tooltip position=StaticTooltipPosition::Bottom>
                    <ShieldIcon />
                </StaticTooltip>
            </Show>
            <Show when=move || !evade_values.read().0.is_empty()>
                <StaticTooltip tooltip=evasive_tooltip position=StaticTooltipPosition::Bottom>
                    <EvadeIcon />
                </StaticTooltip>
            </Show>
            <Show when=move || !resilient_values.read().is_empty()>
                <StaticTooltip tooltip=resilient_tooltip position=StaticTooltipPosition::Bottom>
                    <ResilientIcon />
                </StaticTooltip>
            </Show>
            <Show when=move || { life_regen.get() > 0.0 }>
                <StaticTooltip tooltip=regenerating_tooltip position=StaticTooltipPosition::Bottom>
                    <LifeRegenIcon />
                </StaticTooltip>
            </Show>
        </div>
    }
}

#[component]
fn MonsterSkill(
    skill_specs: SkillSpecs,
    index: usize,
    monster_index: usize,
    bar_width: u8,
) -> impl IntoView {
    let game_context = expect_context::<GameContext>();
    let skill_type = skill_specs.skill_type;
    let skill_icon = skill_specs.icon.clone();
    let current_skill_specs = Signal::derive(move || {
        game_context
            .monster_specs
            .read()
            .get(monster_index)
            .and_then(|monster_specs| monster_specs.character_specs.skills_specs.get(index))
            .cloned()
            .map(Arc::new)
    });

    let is_dead = Memo::new(move |_| {
        game_context
            .monster_states
            .read()
            .get(monster_index)
            .map(|x| !x.character_state.is_alive)
            .unwrap_or(false)
    });

    let skill_cooldown = Signal::derive(move || {
        if is_dead.get() {
            0.0
        } else if game_context
            .monster_states
            .read()
            .get(monster_index)
            .map(|monster_state| monster_state.character_state.is_stunned())
            .unwrap_or_default()
        {
            f64::MAX
        } else {
            (1.0 - game_context
                .monster_states
                .read()
                .get(monster_index)
                .and_then(|m| m.character_state.skills_states.get(index))
                .map(|s| s.elapsed_cooldown.get())
                .unwrap_or_default())
                * game_context
                    .monster_specs
                    .read()
                    .get(monster_index)
                    .and_then(|m| m.character_specs.skills_specs.get(index))
                    .map(|s| s.cooldown.get() * 0.1)
                    .unwrap_or_default()
        }
    });

    let tooltip_context = expect_context::<DynamicTooltipContext>();
    let tooltip_id = RwSignal::new(0);
    let show_tooltip = {
        move || {
            tooltip_id.set(tooltip_context.set_content(
                move || {
                    view! {
                        {move || {
                            current_skill_specs
                                .get()
                                .map(|skill_specs| {
                                    view! { <SkillTooltip skill_specs=skill_specs /> }
                                })
                        }}
                    }
                    .into_any()
                },
                DynamicTooltipPosition::Auto,
            ));
        }
    };

    let hide_tooltip = move || {
        tooltip_context.hide(tooltip_id.get_untracked());
    };
    let long_press = TooltipLongPress::new(show_tooltip, hide_tooltip);
    on_cleanup(move || long_press.cancel());

    let just_triggered = Memo::new(move |_| {
        if !is_dead.get() {
            game_context
                .monster_states
                .read()
                .get(monster_index)
                .and_then(|m| m.character_state.skills_states.get(index))
                .map(|s| s.just_triggered)
                .unwrap_or_default()
        } else {
            false
        }
    });

    let progress_value = predictive_cooldown(
        skill_cooldown,
        just_triggered.into(),
        is_dead.into(),
        game_context
            .monster_states
            .read_untracked()
            .get(monster_index)
            .and_then(|m| m.character_state.skills_states.get(index))
            .map(|s| s.elapsed_cooldown.get())
            .unwrap_or_default(),
    );

    view! {
        <SkillProgressBar
            skill_type=skill_type
            skill_icon=skill_icon
            value=progress_value
            reset=just_triggered
            disabled=is_dead
            bar_width
            icon_class="w-full h-full flex-no-shrink fill-current invert"

            on:touchstart=move |_| long_press.start()
            on:touchmove=move |_| long_press.cancel()
            on:touchend=move |_| long_press.cancel()
            on:touchcancel=move |_| long_press.cancel()
            on:contextmenu=move |ev| {
                ev.prevent_default();
            }

            on:pointerenter=move |ev| {
                if ev.pointer_type() == "mouse" {
                    long_press.show();
                }
            }
            on:pointerleave=move |ev| {
                if ev.pointer_type() == "mouse" {
                    long_press.cancel();
                }
            }
        />
    }
}
