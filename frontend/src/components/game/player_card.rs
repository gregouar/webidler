use std::sync::Arc;

use leptos::{html::*, prelude::*};

use shared::{
    computations::{movement_recovery_factor, player_level_up_cost, skill_cost_increase},
    constants::{MAX_SKILL_LEVEL, MAX_SKILL_SLOTS},
    data::{
        character::CharacterId,
        character_status::{StatusId, StatusState},
        pets::PetButton,
        values::Damage,
    },
    messages::client::{
        BuySkillMessage, LevelUpPlayerMessage, LevelUpSkillMessage, SetAutoSkillMessage,
        UseSkillMessage,
    },
};

use crate::{
    assets::img_asset,
    components::{
        data_context::DataContext,
        events::{EventsContext, Key},
        game::{
            GameContext, pet_automation::PetAutomation, portrait::CharacterPortrait,
            websocket::WebsocketContext,
        },
        icons::battle_scene::AutoUseIcon,
        shared::{
            portal::PortalVisual,
            skills::{SKILL_PROGRESS_RING_COLOR, SkillProgressBar},
            tooltips::SkillTooltip,
        },
        ui::{
            buttons::{FancyButton, Toggle},
            card::Card,
            number::{Number, NumberInset, format_number},
            progress_bars::{
                CircularProgressBar, HorizontalProgressBar, VerticalProgressBar,
                predictive_cooldown,
            },
            tooltip::{
                DynamicTooltipPosition, DynamicTooltipTarget, StaticTooltip, StaticTooltipPosition,
            },
            tutorial_popup::{TutorialPopup, TutorialPopupPosition},
        },
    },
};

#[component]
pub fn PlayerCard() -> impl IntoView {
    let game_context: GameContext = expect_context();
    let events_context: EventsContext = expect_context();
    let data_context: DataContext = expect_context();

    let quantize_ratio = |value: f64| (value.clamp(0.0, 1.0) * 200.0).round() / 200.0;
    let quantize_percent = |value: f64| (value.clamp(0.0, 100.0) * 2.0).round() / 2.0;

    let max_life = Memo::new(move |_| {
        game_context
            .player_specs
            .with(|player_specs| player_specs.character_specs.character_attrs.max_life.get())
    });
    let life = Signal::derive(move || game_context.player_state.read().character_state.life.get());

    let life_tooltip = move || {
        view! {
            "Life: "
            {format_number(life.get())}
            "/"
            {format_number(max_life.get())}
        }
    };

    let life_percent = Signal::derive(move || {
        let max_life = max_life.get();
        if max_life > 0.0 {
            quantize_ratio(life.get() / max_life)
        } else {
            0.0
        }
    });

    let max_mana = Memo::new(move |_| {
        game_context
            .player_specs
            .with(|player_specs| player_specs.character_specs.character_attrs.max_mana.get())
    });
    let reserved_mana = Memo::new(move |_| {
        game_context.player_specs.with(|player_specs| {
            let attrs = &player_specs.character_specs.character_attrs;
            if attrs.take_from_mana_before_life.get() > 0.0
                || attrs.take_from_life_before_mana.get() > 0.0
            {
                0.0
            } else {
                let max_skill_mana = player_specs
                    .character_specs
                    .skills_specs
                    .iter()
                    .map(|s| s.mana_cost.get())
                    .max_by(|a, b| a.total_cmp(b))
                    .unwrap_or_default();
                if max_skill_mana * 2.0 > (attrs.max_mana.get()) {
                    0.0
                } else {
                    max_skill_mana
                }
            }
        })
    });
    let mana = Signal::derive(move || game_context.player_state.read().character_state.mana.get());

    let mana_tooltip = move || {
        view! {
            "Mana: "
            {format_number(mana.get())}
            "/"
            {format_number(max_mana.get())}
        }
    };

    let mana_percent = Signal::derive(move || {
        let max_mana = max_mana.get();
        if max_mana > 0.0 {
            quantize_ratio(mana.get() / max_mana)
        } else {
            0.0
        }
    });
    let reserved_mana_percent = Memo::new(move |_| {
        let max_mana = max_mana.get();
        if max_mana > 0.0 {
            quantize_ratio(reserved_mana.get() / max_mana)
        } else {
            0.0
        }
    });
    let is_dead = Memo::new(move |_| !game_context.player_state.read().character_state.is_alive);

    let just_hurt = Memo::new(move |_| game_context.player_state.read().character_state.just_hurt);
    let just_hurt_crit = Memo::new(move |_| {
        game_context
            .player_state
            .read()
            .character_state
            .just_hurt_crit
    });
    let just_blocked = Memo::new(move |_| {
        game_context
            .player_state
            .read()
            .character_state
            .just_blocked
    });
    let just_evaded =
        Memo::new(move |_| game_context.player_state.read().character_state.just_evaded);

    let moving_status_id = StatusId::from("zz_moving");
    let statuses = Signal::derive(move || {
        let player_state = game_context.player_state.read();
        let mut statuses = player_state.character_state.statuses.clone();
        if player_state.is_moving
            && player_state.character_state.is_alive
            && data_context
                .statuses_specs
                .read()
                .contains_key(&moving_status_id)
        {
            let recovery =
                movement_recovery_factor(game_context.player_specs.read().movement_cooldown);
            let value = Damage::new(recovery * 100.0);
            // This status is derived from movement and only lives in the portrait's status list.
            statuses.insert(
                moving_status_id.clone(),
                vec![StatusState {
                    owner: CharacterId::Player,
                    value,
                    duration: Default::default(),
                    base_value: value,
                    elapsed_escalation: Default::default(),
                    max_duration: Default::default(),
                    escalation: Default::default(),
                }],
            );
        }
        statuses
    });

    let just_leveled_up = RwSignal::new(false);

    let conn = expect_context::<WebsocketContext>();
    let level_progress = Memo::new(move |_| {
        game_context.player_base_specs.with(|player_base_specs| {
            (player_base_specs.level, player_base_specs.experience_needed)
        })
    });
    let max_level = Memo::new(move |_| {
        let (level, _) = level_progress.get();
        level >= game_context.player_specs.read().max_level
    });

    let max_xp = Memo::new(move |_| {
        if max_level.get() {
            0.0
        } else {
            level_progress.get().1.get()
        }
    });
    let xp = Memo::new(move |_| game_context.player_resources.read().experience);

    let xp_tooltip = move || {
        if max_level.get() {
            view! { "Max Level" }.into_any()
        } else {
            view! {
                "Experience: "
                {format_number(xp.get().get())}
                "/"
                {format_number(max_xp.get())}
            }
            .into_any()
        }
    };

    let xp_percent = Signal::derive(move || {
        let max_xp = max_xp.get();
        if max_xp > 0.0 {
            quantize_percent(xp.get().get() / max_xp * 100.0) as f32
        } else {
            0.0
        }
    });

    let level_up = Arc::new(move |amount: u8| {
        game_context.player_base_specs.update(|player_base_specs| {
            game_context.player_resources.update(|player_resources| {
                for _ in 0..amount {
                    if player_resources.experience.get() < player_base_specs.experience_needed.get()
                        || player_base_specs.level
                            >= game_context.player_specs.read_untracked().max_level
                    {
                        break;
                    }
                    player_resources.passive_points += 1;
                    player_resources.experience -= player_base_specs.experience_needed;
                    player_base_specs.level += 1;
                    player_base_specs.experience_needed = player_level_up_cost(player_base_specs);
                }
            })
        });

        just_leveled_up.set(true);
        conn.send(&LevelUpPlayerMessage { amount }.into());
    });
    let disable_level_up = Memo::new(move |_| {
        max_xp.get() > game_context.player_resources.read().experience.get() || max_level.get()
    });

    let show_level_up_tutorial = Signal::derive(move || {
        game_context
            .area_id
            .with(|area_id| area_id == "inn_basement.json")
            && game_context.area_state.read().max_area_level_ever < 10
            && game_context.player_base_specs.read().level == 1
            && !disable_level_up.get()
    });

    let skill_capacity = Memo::new(move |_| {
        let skill_count = game_context
            .player_specs
            .with(|player_specs| player_specs.character_specs.skills_specs.len());
        let max_skills = game_context
            .player_base_specs
            .with(|player_base_specs| player_base_specs.max_skills as usize);
        (skill_count, max_skills)
    });
    let visible_skill_count = Memo::new(move |_| {
        let (skill_count, max_skills) = skill_capacity.get();
        skill_count.min(max_skills)
    });
    let character_triggers = Memo::new(move |_| {
        game_context
            .player_specs
            .read()
            .character_specs
            .triggers
            .clone()
    });

    // Effect::new({
    //     let toaster = expect_context::<Toasts>();
    //     move || {
    //         if is_dead.get() && just_hurt.get() {
    //             show_toast(
    //                 toaster,
    //                 "You are dead, going back one area level...",
    //                 ToastVariant::Normal,
    //             );
    //         }
    //     }
    // });

    view! {
        <Card class="w-full flex-1 min-h-0 xl:px-1">


            <PlayerName class:-mb-2/>

            <div
                class="flex-1 min-h-0 flex justify-around items-stretch gap-1 xl:gap-2"
                style="contain: layout paint;"
            >
                <StaticTooltip tooltip=life_tooltip position=StaticTooltipPosition::Right>
                    <VerticalProgressBar
                        class="w-6 xl:w-8"
                        bar_color="bg-gradient-to-l from-[#6b221d] to-[#c44a3d]"
                        value=life_percent
                    />
                </StaticTooltip>
                <div class="flex flex-col gap-1">
                    <div class="relative flex-1 min-h-0">
                        <CharacterPortrait
                            image_uri=game_context
                                .player_base_specs
                                .read_untracked()
                                .character_static
                                .portrait
                                .clone()
                            character_name="player".to_string()
                            just_hurt=just_hurt
                            just_hurt_crit=just_hurt_crit
                            just_blocked=just_blocked
                            just_evaded=just_evaded
                            is_dead=is_dead
                            statuses=statuses
                            character_triggers
                        />
                        <Show when=move || game_context.opening_town_portal.get()>
                            <div
                                class="pointer-events-none absolute inset-0 z-30 grid place-items-center overflow-hidden bg-slate-950/60 p-1 xl:p-2"
                                aria-hidden="true"
                            >
                                <span class="aspect-square h-[95%] max-w-full">
                                    <PortalVisual opening=true />
                                </span>
                            </div>
                        </Show>
                    </div>

                    <div class="flex items-center gap-1 xl:gap-2 xl:px-2 w-full">
                        <StaticTooltip tooltip= || "Player Level" position=StaticTooltipPosition::Top>
                            <NumberInset>
                                <div class="xl:px-2 text-shadow-lg/100 shadow-gray-950 text-amber-200 text-sm xl:text-lg font-bold font-number">
                                    <span class="w-[2ch]">
                                        {move || game_context.player_base_specs.read().level}
                                    </span>
                                </div>
                            </NumberInset>
                        </StaticTooltip>
                        <div class="flex-1">
                            <StaticTooltip tooltip=xp_tooltip position=StaticTooltipPosition::Top>
                                <HorizontalProgressBar
                                    class="h-3 xl:h-4"
                                    bar_color="bg-gradient-to-b from-neutral-300 to-neutral-500"
                                    value=xp_percent
                                    reset=just_leveled_up
                                />
                            </StaticTooltip>
                        </div>
                        <TutorialPopup
                            show=show_level_up_tutorial
                            position=TutorialPopupPosition::AboveRight
                            message="Click here to Level Up and gain a Passive Point."
                        >
                            <PetAutomation
                                pet_button=PetButton::LevelUp
                                callback=Callback::new({
                                    let level_up = level_up.clone();
                                    move |_| level_up(1)
                                })
                                disabled=disable_level_up
                            >
                                <FancyButton
                                    class="w-full"
                                    disabled=disable_level_up
                                    on:click={
                                        let level_up = level_up.clone();
                                        move |_| level_up(
                                            if events_context.key_pressed(Key::Ctrl) { 10 } else { 1 },
                                        )
                                    }
                                >
                                    <span class="text-base xl:text-lg">
                                        <span class="inline 2xl:hidden"> {move || if max_level.get() { "Max" } else { "+" }}</span>
                                        <span class="hidden 2xl:inline"> {move || if max_level.get() { "Max Level" } else { "Level Up" }}</span>
                                    </span>
                                </FancyButton>
                            </PetAutomation>
                        </TutorialPopup>
                    </div>
                </div>

                <StaticTooltip tooltip=mana_tooltip position=StaticTooltipPosition::Left>
                    <VerticalProgressBar
                        class="w-6 xl:w-8"
                        bar_color="bg-gradient-to-l from-[#224173] to-[#3f79c2]"
                        value=mana_percent
                    >
                        <div
                            class="h-full w-full origin-bottom"
                            style=move || {
                                format!("transform: scaleY({});", reserved_mana_percent.get())
                            }
                        >
                            <StaticTooltip
                                position=StaticTooltipPosition::Bottom
                                tooltip=move || {
                                    view! {
                                        <div class="flex flex-col xl:space-y-1 text-sm max-w-xs">
                                            <span class="font-semibold text-white">
                                                {"Mana Reserved"}
                                            </span>
                                            <span class="text-zinc-300 text-wrap">
                                                {format!(
                                                    "{} Mana Reserved for Manual Skill Use. This amount of Mana will never be used for Auto Skill Use.",
                                                    reserved_mana.get(),
                                                )}
                                            </span>
                                        </div>
                                    }
                                }
                                class:w-full
                                class:h-full
                            >
                                <div class="w-full h-full bg-[#1b2f52] opacity-55 "></div>
                            </StaticTooltip>
                        </div>
                    </VerticalProgressBar>
                </StaticTooltip>
            </div>

            // <StaticTooltip tooltip=xp_tooltip position=StaticTooltipPosition::Top>
            //     <HorizontalProgressBar
            //         class="h-2 xl:h-4"
            //         bar_color="bg-gradient-to-b from-neutral-300 to-neutral-500"
            //         value=xp_percent
            //         reset=just_leveled_up
            //     />
            // </StaticTooltip>

            <div class="flex-none items-center grid grid-cols-4 gap-1 xl:gap-4">
                <For each=move || { 0..visible_skill_count.get() } key=|i| *i let(i)>
                    <PlayerSkill index=i is_dead />
                </For>
                <For
                    each=move || {
                        let (skill_count, max_skills) = skill_capacity.get();
                        skill_count.min(max_skills)..max_skills
                    }
                    key=|i| *i
                    let(i)
                >
                    <EmptySkillSlotButton index=i locked=false />
                </For>
                <For
                    each=move || {
                        let (_, max_skills) = skill_capacity.get();
                        max_skills..MAX_SKILL_SLOTS as usize
                    }
                    key=|i| *i
                    let(i)
                >
                    <EmptySkillSlotButton index=i locked=true />
                </For>
            </div>
        </Card>
    }
}

#[component]
pub fn PlayerName() -> impl IntoView {
    let game_context = expect_context::<GameContext>();
    let data_context = expect_context::<DataContext>();

    let player_name = Memo::new(move |_| {
        game_context
            .player_base_specs
            .read()
            .character_static
            .name
            .clone()
    });

    view! {
        <div class="text-shadow-lg/100 shadow-gray-950 text-amber-200 text-base xl:text-xl">
            <div class="flex items-center justify-center gap-1 font-bold">
                {move || {
                    game_context
                        .character_cosmetics
                        .read()
                        .badge
                        .as_ref()
                        .and_then(|id| {
                            let cosmetics = data_context.cosmetics_specs.read();
                            let shared::data::cosmetics::CosmeticType::Badge(badge) = cosmetics
                                .get(id)? else { return None };
                            Some(
                                view! {
                                    <img
                                        src=img_asset(&badge.icon)
                                        class="h-7 w-7 object-contain"
                                    />
                                },
                            )
                        })
                }} <span class="font-display">{player_name}</span>
                <span class="hidden xl:block text-sm xl:text-base italic">
                    {move || {
                        game_context
                            .character_cosmetics
                            .read()
                            .title
                            .as_ref()
                            .and_then(|id| {
                                let cosmetics = data_context.cosmetics_specs.read();
                                let shared::data::cosmetics::CosmeticType::Title(title) = cosmetics
                                    .get(id)? else { return None };
                                Some(format!(" — {}", title))
                            })
                    }}
                </span>
            </div>

        </div>
    }
}

#[component]
fn EmptySkillSlotButton(index: usize, locked: bool) -> impl IntoView {
    let game_context: GameContext = expect_context();
    let data_context = expect_context::<DataContext>();
    let conn = expect_context::<WebsocketContext>();

    let disable_auto = move || {
        if locked {
            return true;
        }

        let base = game_context.player_base_specs.read();
        if index != base.skills.len() || index >= base.max_skills as usize {
            return true;
        }

        base.skill_masteries
            .favorite_skills
            .iter()
            .find(|skill_id| {
                !base.skills.contains_key(*skill_id)
                    && data_context
                        .skill_specs
                        .read()
                        .get(*skill_id)
                        .is_some_and(|skill| !skill.hidden)
            })
            .is_none()
    };

    let auto_assign = Callback::new(move |_| {
        let base = game_context.player_base_specs.read_untracked();
        let Some(skill_id) = base
            .skill_masteries
            .favorite_skills
            .iter()
            .find(|skill_id| {
                !base.skills.contains_key(*skill_id)
                    && data_context
                        .skill_specs
                        .read_untracked()
                        .get(*skill_id)
                        .is_some_and(|skill| !skill.hidden)
            })
            .cloned()
        else {
            return;
        };

        conn.send(&BuySkillMessage { skill_id }.into());
    });

    let skill_slot_tooltip = move || {
        if locked {
            view! {
                <div class="flex flex-col xl:space-y-1 text-sm max-w-xs">
                    <span class="font-semibold text-white">{"Locked Skill Slot"}</span>
                    <span class="text-zinc-300">
                        {"Unlock this Skill Slot at the Temple in Town."}
                    </span>
                </div>
            }
            .into_any()
        } else {
            view! {
                <div class="flex flex-col xl:space-y-1 text-sm max-w-xs">
                    <span class="font-semibold text-white">{"Empty Skill Slot"}</span>
                    <span class="text-zinc-300">{"Select a Skill for this Slot."}</span>
                </div>
            }
            .into_any()
        }
    };

    view! {
        <div class="flex flex-col  xl:gap-1">
            <StaticTooltip tooltip=skill_slot_tooltip position=StaticTooltipPosition::Top>
                <PetAutomation
                    pet_button=PetButton::from_skill_index(index)
                    flipped=true
                    callback=auto_assign
                    disabled=disable_auto
                >
                    <button
                        class="btn button-press-skill-slot relative w-full h-full
                        hover:brightness-125
                        active:brightness-50 active:sepia active:translate-y-[2px]
                        disabled:brightness-75 disabled:saturate-10 disabled:opacity-40"
                        on:click=move |_| game_context.open_skills.set(true)
                        disabled=locked
                    >
                        <CircularProgressBar
                            bar_color=SKILL_PROGRESS_RING_COLOR
                            value=Signal::derive(|| 0.0)
                            bar_width=4
                        >
                            <svg
                                width="100%"
                                height="100%"
                                viewBox="0 0 24 24"
                                fill="none"
                                xmlns="http://www.w3.org/2000/svg"
                                class="xl:drop-shadow-[0px_4px_black] text-zinc-300"
                            >
                                <path
                                    d="M12 5V19"
                                    stroke="currentColor"
                                    stroke-width="2"
                                    stroke-linecap="round"
                                />
                                <path
                                    d="M5 12H19"
                                    stroke="currentColor"
                                    stroke-width="2"
                                    stroke-linecap="round"
                                />
                            </svg>
                        </CircularProgressBar>
                    </button>
                </PetAutomation>
            </StaticTooltip>

            <div class="flex h-6 items-stretch justify-around xl:px-1 gap-1 xl:h-8 xl:gap-2  invisible">
                <Toggle
                    toggle_callback=|_| {}
                    disabled=Signal::derive(|| true)
                    class="h-full max-h-full leading-none  py-1 xl:py-1.5"
                >
                    <AutoUseIcon />
                </Toggle>
                <div class="flex-1 h-full">
                    <FancyButton
                        disabled=Signal::derive(|| true)
                        class="w-full h-full max-h-full leading-none py-1"
                    >
                        <span class="inline 2xl:hidden text-base">"+"</span>
                        <span class="hidden 2xl:inline text-lg">"Upg."</span>
                    </FancyButton>
                </div>
            </div>
        </div>
    }
}

#[component]
fn PlayerSkill(index: usize, is_dead: Memo<bool>) -> impl IntoView {
    let game_context: GameContext = expect_context();
    let data_context: DataContext = expect_context();

    let rush_mode = Memo::new(move |_| game_context.area_state.read().rush_mode);

    let skill_specs = Memo::new(move |_| {
        game_context.player_specs.with(|player_specs| {
            player_specs
                .character_specs
                .skills_specs
                .get(index)
                .cloned()
                .map(Arc::new)
        })
    });

    let is_disabled = Memo::new(move |_| {
        is_dead.get()
            || !skill_specs
                .read()
                .as_ref()
                .map(|skill_specs| skill_specs.usable)
                .unwrap_or_default()
    });

    let skill_cooldown = Signal::derive(move || {
        let elapsed_cooldown = game_context.player_state.with(|player_state| {
            player_state
                .character_state
                .skills_states
                .get(index)
                .map(|x| x.elapsed_cooldown.get())
                .unwrap_or_default()
        });
        let cooldown = skill_specs.with(|skill_specs| {
            skill_specs
                .as_ref()
                .map(|skill_specs| skill_specs.cooldown.get() * 0.1)
                .unwrap_or_default()
        });

        if is_disabled.get() {
            0.0
        } else {
            (1.0 - elapsed_cooldown) * cooldown
        }
    });

    let auto_use = Signal::derive(move || {
        *game_context
            .player_auto_skills
            .read()
            .get(index)
            .unwrap_or(&true)
    });

    let just_triggered = Memo::new(move |_| {
        !rush_mode.get()
            && game_context
                .player_state
                .read()
                .character_state
                .skills_states
                .get(index)
                .map(|x| x.just_triggered)
                .unwrap_or_default()
            && !is_disabled.get()
    });

    let is_ready = Memo::new(move |_| {
        !rush_mode.get()
            && game_context
                .player_state
                .read()
                .character_state
                .skills_states
                .get(index)
                .map(|x| x.is_ready)
                .unwrap_or_default()
    });

    let conn = expect_context::<WebsocketContext>();
    let use_skill = Arc::new(move || {
        conn.send(
            &UseSkillMessage {
                skill_index: index as u8,
            }
            .into(),
        );
    });

    let conn = expect_context::<WebsocketContext>();
    let set_auto_skill = move |value| {
        game_context.player_auto_skills.update(|auto_skills| {
            if let Some(auto_skill) = auto_skills.get_mut(index) {
                *auto_skill = value;
            }
        });

        conn.send(
            &SetAutoSkillMessage {
                skill_index: index as u8,
                auto_use: value,
            }
            .into(),
        );
    };

    let skill_id = Memo::new(move |_| {
        game_context.player_base_specs.with(|player_base_specs| {
            player_base_specs
                .skills
                .get_index(index)
                .map(|(skill_id, _)| skill_id.clone())
        })
    });

    let player_skill_upgrade = Memo::new(move |_| {
        game_context.player_base_specs.with(|player_base_specs| {
            player_base_specs
                .skills
                .get_index(index)
                .map(|(_, player_skill_upgrade)| *player_skill_upgrade)
        })
    });

    let level_up_cost = Memo::new(move |_| {
        player_skill_upgrade.with(|player_skill_upgrade| {
            player_skill_upgrade
                .as_ref()
                .map(|player_skill_upgrade| player_skill_upgrade.next_upgrade_cost)
                .unwrap_or_default()
        })
    });

    let level_up_batch = Memo::new(move |_| {
        let mut total_level = 0u8;
        let mut total_cost = 0.0;
        let gold = game_context.player_resources.read().gold;
        if let Some(mut player_skill_upgrade) = player_skill_upgrade.get() {
            for _ in 0..10 {
                if total_cost + player_skill_upgrade.next_upgrade_cost.get() > gold.get()
                    || player_skill_upgrade.upgrade_level >= MAX_SKILL_LEVEL
                {
                    break;
                }
                total_level += 1;
                total_cost += player_skill_upgrade.next_upgrade_cost.get();
                player_skill_upgrade.upgrade_level += 1;
                player_skill_upgrade.next_upgrade_cost = skill_cost_increase(&player_skill_upgrade);
            }
        }

        (total_level, total_cost)
    });

    let conn = expect_context::<WebsocketContext>();
    let events_context: EventsContext = expect_context();
    let upgrade_skill = Arc::new(move |amount: u8, cost: f64| {
        game_context.player_base_specs.update(|player_base_specs| {
            if let Some((_, player_base_skill)) = player_base_specs.skills.get_index_mut(index) {
                game_context.player_resources.write().gold -= cost.into();
                for _ in 0..amount {
                    player_base_skill.upgrade_level =
                        player_base_skill.upgrade_level.saturating_add(1);
                    player_base_skill.next_upgrade_cost = skill_cost_increase(player_base_skill);
                }
            }
        });

        conn.send(
            &LevelUpSkillMessage {
                skill_index: index as u8,
                amount,
            }
            .into(),
        );
    });
    let level_up = {
        let upgrade_skill = upgrade_skill.clone();
        move || {
            let (amount, cost) = if events_context.key_pressed(Key::Ctrl) {
                level_up_batch.get()
            } else {
                (1, level_up_cost.get().get())
            };
            upgrade_skill(amount, cost);
        }
    };

    let disable_level_up = Memo::new(move |_| {
        level_up_cost.get().get() > game_context.player_resources.read().gold.get()
            || player_skill_upgrade
                .read()
                .as_ref()
                .map(|player_skill_upgrade| player_skill_upgrade.upgrade_level >= MAX_SKILL_LEVEL)
                .unwrap_or(true)
    });
    let show_skill_upgrade_tutorial = Signal::derive(move || {
        game_context.area_state.read().max_area_level_ever < 10
            && game_context
                .area_id
                .with(|area_id| area_id == "inn_basement.json")
            && player_skill_upgrade
                .read()
                .as_ref()
                .is_some_and(|player_skill_upgrade| player_skill_upgrade.upgrade_level == 1)
            && !disable_level_up.get()
    });

    let disabled_auto = Memo::new(move |_| {
        skill_specs.with(|skill_specs| {
            skill_specs
                .as_ref()
                .map(|x| x.cooldown.get())
                .unwrap_or_default()
                == 0.0
        })
    });

    let cost_tooltip = move || {
        if player_skill_upgrade
            .read()
            .as_ref()
            .map(|player_skill_upgrade| player_skill_upgrade.upgrade_level >= MAX_SKILL_LEVEL)
            .unwrap_or(true)
        {
            view! { <span class="text-zinc-300">"Max Level"</span> }.into_any()
        } else {
            view! {
                <div class="flex flex-col xl:space-y-1 text-sm max-w-xs">
                    <span class="font-semibold text-white">{"Upgrade Cost"}</span>
                    <span class="text-zinc-300">
                        <Number class:font-semibold value=move || level_up_cost.get().get() />
                        " Gold"
                    </span>
                    <span class="text-xs italic text-zinc-400">
                        {format!("Hold CTRL: +{}", level_up_batch.get().0)}
                    </span>
                </div>
            }
            .into_any()
        }
    };

    let skill_static = Memo::new(move |_| {
        skill_id.with(|skill_id| {
            skill_id.as_ref().and_then(|skill_id| {
                data_context
                    .skill_specs
                    .read()
                    .get(skill_id)
                    .map(|base_skill_specs| {
                        (base_skill_specs.skill_type, base_skill_specs.icon.clone())
                    })
            })
        })
    });

    let tooltip = {
        move || {
            view! {
                {skill_specs
                    .get()
                    .map(|skill_specs| {
                        let player_skill_upgrade = player_skill_upgrade.get();
                        view! {
                            <SkillTooltip
                                skill_specs=skill_specs
                                player_skill_upgrade
                                // effects_map=Some(effects_map)
                                display_skill_upgrades=true
                            />
                        }
                    })}
            }
            .into_any()
        }
    };

    let reset_progress = Signal::derive(move || just_triggered.get() || rush_mode.get());
    let progress_value = predictive_cooldown(
        skill_cooldown,
        reset_progress,
        Signal::derive(move || is_disabled.get() || rush_mode.get() || disabled_auto.get()),
        if disabled_auto.get_untracked() {
            0.0
        } else {
            game_context
                .player_state
                .read_untracked()
                .character_state
                .skills_states
                .get(index)
                .map(|x| x.elapsed_cooldown.get())
                .unwrap_or_default()
        },
    );

    view! {
        <div class="flex flex-col xl:gap-1">
            <DynamicTooltipTarget content=tooltip position=DynamicTooltipPosition::TopRight>
                {
                    let use_skill = use_skill.clone();
                    view! {
                        <button
                            class="btn relative w-full h-full isolate active:brightness-50 active:sepia active:translate-y-[2px]"
                            on:click=move |_| use_skill()
                            disabled=move || !is_ready.get() || disabled_auto.get()
                        >
                            {move || {
                                skill_static
                                    .read()
                                    .as_ref()
                                    .map(|(skill_type, skill_icon)| {
                                        view! {
                                            <SkillProgressBar
                                                skill_type=*skill_type
                                                skill_icon=skill_icon.clone()
                                                value=progress_value
                                                reset=just_triggered
                                                disabled=is_disabled
                                                bar_width=4
                                            />
                                        }
                                            .into_any()
                                    })
                            }}
                        </button>
                    }
                }
            </DynamicTooltipTarget>

            <div class="flex h-6 items-stretch justify-around xl:px-1 gap-1 xl:h-8 xl:gap-2">
                <StaticTooltip
                    tooltip=|| "Auto-use Skill"
                    position=StaticTooltipPosition::Top
                    class="flex h-full"
                >
                    <Toggle
                        toggle_callback=set_auto_skill
                        initial=auto_use
                        disabled=disabled_auto
                        class="h-full max-h-full leading-none  py-1 xl:py-1.5"
                    >
                        <AutoUseIcon />
                    </Toggle>
                </StaticTooltip>
                <div class="relative flex-1 h-full">
                    <TutorialPopup
                        show=show_skill_upgrade_tutorial
                        position=TutorialPopupPosition::AboveLeft
                        class="h-full w-full"
                        message="Click here to Upgrade your Skill."
                    >
                        <StaticTooltip
                            tooltip=cost_tooltip
                            position=StaticTooltipPosition::Top
                            class="flex h-full w-full"
                        >
                            <PetAutomation
                                pet_button=PetButton::from_skill_index(index)
                                flipped=true
                                callback=Callback::new({
                                    let level_up = level_up.clone();
                                    move |_| level_up()
                                })
                                disabled=disable_level_up
                            >
                                <FancyButton
                                    disabled=disable_level_up
                                    on:click=move |_| level_up()
                                    class="w-full h-full max-h-full leading-none py-1"
                                >
                                    <span class="inline 2xl:hidden text-base">"+"</span>
                                    <span class="hidden 2xl:inline text-lg">"Upg."</span>
                                </FancyButton>
                            </PetAutomation>
                        </StaticTooltip>
                    </TutorialPopup>
                </div>
            </div>
        </div>
    }
}
