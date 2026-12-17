use std::sync::Arc;

use leptos::{html::*, prelude::*, task::spawn_local};

use shared::{
    data::{
        modifier::ModifiableValue,
        skill::{SkillId, SkillType},
        skill_mastery::{
            PlayerSkillMasteries, SkillMasteryState, SkillMasteryUpgrade,
            SkillMasteryUpgradeEffect, SkillMasteryUpgradeEffectType,
        },
        values::Damage,
    },
    http::client::{SaveFavoriteSkillsRequest, SaveSkillMasteryUpgradesRequest},
};
use strum::IntoEnumIterator;

use crate::components::{
    backend_client::BackendClient,
    data_context::DataContext,
    events::{EventsContext, Key},
    shared::{
        skills::{SkillMasteryCard, skill_specs_with_mastery},
        tooltips::{
            conditions_tooltip, effects_tooltip,
            skill_tooltip::{self, EffectLi},
            status_tooltip, trigger_tooltip,
        },
    },
    town::TownContext,
    ui::{
        Separator,
        buttons::MenuButton,
        card::{CardHeader, CardInset, CardInsetTitle, MenuCard},
        checkbox::Checkbox,
        confirm::warn_pending_changes_on_close,
        list_row::MenuListRow,
        menu_panel::MenuPanel,
        toast::*,
    },
};

#[component]
pub fn SkillMasteriesPanel(
    open: RwSignal<bool>,
    #[prop(default = false)] view_only: bool,
) -> impl IntoView {
    let town_context = expect_context::<TownContext>();

    let skill_masteries = RwSignal::new(PlayerSkillMasteries::default());
    let show_all_skills = RwSignal::new(false);

    Effect::new(move || {
        let player_skill_masteries = town_context.player_skill_masteries.get();
        if open.get() {
            skill_masteries.set(player_skill_masteries);
        }
    });

    view! {
        <MenuPanel open=open w_full=false h_full=true class:items-center>
            <MenuCard class="w-6xl mx-auto h-full">
                <CardHeader title="Skill Masteries" on_close=move || open.set(false)>
                    <div class="ml-auto mr-4">
                        <Checkbox
                            label="Show all Skills".to_string()
                            checked=show_all_skills
                            on_change=move |checked| show_all_skills.set(checked)
                        />
                    </div>
                </CardHeader>
                <CardInset class:h-full>
                    <FavoriteSkillsPicker skill_masteries view_only />
                    <MasterySkillShop skill_masteries show_all_skills view_only />
                </CardInset>
            </MenuCard>
        </MenuPanel>
    }
}

#[component]
pub fn SkillMasteryDetailsModal(#[prop(default = false)] view_only: bool) -> impl IntoView {
    let town_context = expect_context::<TownContext>();
    let open = town_context.open_skill_mastery_details;
    let selected_skill = town_context.selected_skill_mastery;

    let skill_masteries = RwSignal::new(PlayerSkillMasteries::default());

    let reset = move || {
        skill_masteries.set(town_context.player_skill_masteries.get_untracked());
    };

    Effect::new(move || {
        if open.get() {
            reset();
        }
    });

    let dirty = Signal::derive(move || {
        *town_context.player_skill_masteries.read() != *skill_masteries.read()
    });

    if !view_only {
        warn_pending_changes_on_close("Skill Mastery", open, dirty);
    }

    view! {
        <MenuPanel open=open w_full=true h_full=true>
            <MenuCard class="w-full h-full">
                <CardHeader title="Skill Mastery" on_close=move || open.set(false)>
                    {(!view_only)
                        .then(|| {
                            view! {
                                <div class="flex-1" />
                                <div class="flex h-full items-center gap-2">
                                    <MenuButton
                                        on:click=move |_| {
                                            reset();
                                            open.set(false);
                                        }
                                        disabled=Signal::derive(move || !dirty.get())
                                    >
                                        "Cancel"
                                    </MenuButton>
                                    <ConfirmButton skill_masteries dirty open />
                                </div>
                            }
                        })}
                </CardHeader>
                <CardInset>
                    <MasteryUpgradePanel skill_masteries selected_skill view_only />
                </CardInset>
            </MenuCard>
        </MenuPanel>
    }
}

#[component]
fn ConfirmButton(
    skill_masteries: RwSignal<PlayerSkillMasteries>,
    open: RwSignal<bool>,
    dirty: Signal<bool>,
) -> impl IntoView {
    let backend = expect_context::<BackendClient>();
    let town_context = expect_context::<TownContext>();
    let toaster = expect_context::<Toasts>();
    let character_id = town_context.character.read_untracked().character_id;

    let save = move |_| {
        let Some(skill_id) = town_context.selected_skill_mastery.get_untracked() else {
            return;
        };
        let Some(upgrades_bought) = skill_masteries
            .read_untracked()
            .masteries
            .get(&skill_id)
            .map(|mastery| mastery.upgrades_bought.clone())
        else {
            return;
        };

        spawn_local(async move {
            match backend
                .post_save_skill_mastery_upgrades(&SaveSkillMasteryUpgradesRequest {
                    character_id,
                    skill_id: skill_id.clone(),
                    upgrades_bought,
                })
                .await
            {
                Ok(response) => {
                    skill_masteries.update(|skill_masteries| {
                        if let Some(mastery) = skill_masteries.masteries.get_mut(&skill_id) {
                            *mastery = response.skill_mastery.clone();
                        }
                    });
                    town_context
                        .player_skill_masteries
                        .update(|skill_masteries| {
                            if let Some(mastery) = skill_masteries.masteries.get_mut(&skill_id) {
                                *mastery = response.skill_mastery;
                            }
                        });
                    town_context
                        .skill_mastery_skill_specs
                        .update(|skill_specs| {
                            skill_specs.insert(skill_id, response.skill_specs);
                        });
                    open.set(false);
                }
                Err(e) => show_toast(
                    toaster,
                    format!("Failed to save skill masteries: {e}"),
                    ToastVariant::Error,
                ),
            }
        });
    };

    view! {
        <MenuButton on:click=save disabled=Signal::derive(move || !dirty.get())>
            "Confirm"
        </MenuButton>
    }
}

#[component]
fn FavoriteSkillsPicker(
    skill_masteries: RwSignal<PlayerSkillMasteries>,
    view_only: bool,
) -> impl IntoView {
    let data_context = expect_context::<DataContext>();
    let town_context = expect_context::<TownContext>();

    let favorite_skill_slots = Memo::new(move |_| {
        let skill_specs = data_context.skill_specs.get();
        let skill_mastery_skill_specs = town_context.skill_mastery_skill_specs.get();
        let skill_masteries = skill_masteries.get();

        (0..4)
            .map(|index| {
                skill_masteries
                    .favorite_skills
                    .get(index)
                    .and_then(|skill_id| {
                        let mastery = skill_masteries
                            .masteries
                            .get(skill_id)
                            .cloned()
                            .unwrap_or_default();
                        let base_skill_specs = skill_specs.get(skill_id)?;
                        if base_skill_specs.required_weapon.is_some()
                            && mastery.experience.get() == 0.0
                        {
                            return None;
                        }
                        let skill_specs = skill_specs_with_mastery(
                            skill_id.clone(),
                            base_skill_specs,
                            &skill_mastery_skill_specs,
                        );
                        Some((skill_id.clone(), mastery, skill_specs))
                    })
            })
            .collect::<Vec<_>>()
    });

    view! {
        <div class="mb-4 space-y-2">
            <div class="flex items-center justify-center gap-3 px-1">
                <div class="h-[2px] flex-1 rounded-full bg-gradient-to-r from-transparent via-lime-300/70 to-transparent"></div>
                <h3 class="font-display text-sm xl:text-base tracking-[0.14em] uppercase text-lime-200">
                    "Favorites"
                </h3>
                <div class="h-[2px] flex-1 rounded-full bg-gradient-to-r from-transparent via-lime-300/70 to-transparent"></div>
            </div>
            <div class="grid grid-cols-2 md:grid-cols-4 gap-2 xl:gap-3">
                <For
                    each=move || 0..4
                    key=|index| *index
                    let:(index)
                >
                    {move || favorite_skill_slots.read().get(index).cloned().flatten()
                        .map(|(skill_id, skill_mastery_state, skill_specs)| {
                            let skill_id_for_click = skill_id.clone();
                            view! {
                                <div class="flex min-w-0 flex-col gap-2">
                                    <SkillMasteryCard
                                        skill_specs
                                        skill_mastery_state
                                        on_click=Callback::new(move |_| {
                                            town_context
                                                .selected_skill_mastery
                                                .set(Some(skill_id_for_click.clone()));
                                            town_context.open_skill_mastery_details.set(true);
                                        })
                                    />
                                    <FavoriteSkillButton skill_id skill_masteries view_only />
                                </div>
                            }
                                .into_any()
                        })
                        .unwrap_or_else(|| {
                            view! {
                                <div class="flex min-w-0 flex-col gap-2">
                                    <SkillMasteryCard empty_label=format!("Favorite {}", index + 1) />
                                    {(!view_only)
                                        .then(|| {
                                            view! {
                                                <MenuButton
                                                    disabled=Signal::derive(|| true)
                                                    class="w-full"
                                                >
                                                    "Remove Favorite"
                                                </MenuButton>
                                            }
                                        })}
                                </div>
                            }
                                .into_any()
                        })}
                </For>
            </div>
        </div>
    }
}

#[component]
fn MasterySkillShop(
    skill_masteries: RwSignal<PlayerSkillMasteries>,
    show_all_skills: RwSignal<bool>,
    view_only: bool,
) -> impl IntoView {
    let data_context = expect_context::<DataContext>();
    let town_context = expect_context::<TownContext>();

    let available_skills = Memo::new(move |_| {
        let skill_specs = data_context.skill_specs.get();
        let skill_mastery_skill_specs = town_context.skill_mastery_skill_specs.get();
        let player_skill_masteries = skill_masteries.get();
        let mut sections = data_context
            .skill_mastery_specs
            .read()
            .keys()
            .filter_map(|skill_id| {
                if player_skill_masteries.favorite_skills.contains(skill_id) {
                    return None;
                }

                let mastery = player_skill_masteries
                    .masteries
                    .get(skill_id)
                    .filter(|mastery| mastery.experience.get() > 0.0)
                    .cloned();
                let base_skill_specs = skill_specs.get(skill_id)?;
                if mastery.is_none()
                    && (!show_all_skills.get()
                        || base_skill_specs.hidden
                        || base_skill_specs.required_weapon.is_some())
                {
                    return None;
                }

                let skill_specs = skill_specs_with_mastery(
                    skill_id.clone(),
                    base_skill_specs,
                    &skill_mastery_skill_specs,
                );
                Some((skill_id.clone(), mastery.unwrap_or_default(), skill_specs))
            })
            .fold(
                std::collections::HashMap::<SkillType, Vec<_>>::new(),
                |mut acc, skill| {
                    acc.entry(skill.2.skill_type).or_default().push(skill);
                    acc
                },
            );

        for section in sections.values_mut() {
            section.sort_by_key(|(_, _, skill_specs)| skill_specs.name.clone());
        }

        sections
    });
    let skill_sections = Memo::new(move |_| {
        available_skills.with(|available_skills| {
            SkillType::iter()
                .filter_map(|skill_type| {
                    let skills = available_skills
                        .get(&skill_type)
                        .cloned()
                        .unwrap_or_default();
                    (!skills.is_empty()).then_some((skill_type, skills))
                })
                .collect::<Vec<_>>()
        })
    });

    view! {
        <div class="space-y-3 xl:space-y-4">
            {move || {
                skill_sections
                    .get()
                    .into_iter()
                    .map(move |(skill_type, skills)| {
                        view! {
                            <div class="space-y-3 xl:space-y-4">
                                    <div class="flex items-center gap-3 px-1">
                                        <div class=format!(
                                            "h-[2px] flex-1 rounded-full bg-gradient-to-r from-transparent {} to-transparent",
                                            skill_type_glow(skill_type),
                                        )></div>
                                        <h3 class=format!(
                                            "font-display text-sm xl:text-base tracking-[0.14em] uppercase {}",
                                            skill_type_title_color(skill_type),
                                        )>
                                            {skill_type_title(skill_type)}
                                        </h3>
                                        <div class=format!(
                                            "h-[2px] flex-1 rounded-full bg-gradient-to-r from-transparent {} to-transparent",
                                            skill_type_glow(skill_type),
                                        )></div>
                                    </div>

                                    <div class="grid grid-cols-2 md:grid-cols-3 xl:grid-cols-4 gap-2 xl:gap-3">
                                        <For
                                            each=move || skills.clone().into_iter()
                                            key=|(skill_id, _, _)| skill_id.clone()
                                            let:((skill_id, skill_mastery_state, skill_specs))
                                        >
                                            {let skill_id_for_click = skill_id.clone();
                                            view! {
                                                <div class="flex min-w-0 flex-col gap-2">
                                                    <SkillMasteryCard
                                                        skill_specs
                                                        skill_mastery_state
                                                        on_click=Callback::new(move |_| {
                                                            town_context
                                                                .selected_skill_mastery
                                                                .set(Some(skill_id_for_click.clone()));
                                                            town_context.open_skill_mastery_details.set(true);
                                                        })
                                                    />
                                                    <FavoriteSkillButton skill_id skill_masteries view_only />
                                                </div>
                                            }}
                                        </For>
                                    </div>
                                </div>
                        }
                    })
                    .collect::<Vec<_>>()
            }}
        </div>
    }
}

#[component]
fn FavoriteSkillButton(
    skill_id: SkillId,
    skill_masteries: RwSignal<PlayerSkillMasteries>,
    view_only: bool,
) -> impl IntoView {
    let backend = expect_context::<BackendClient>();
    let town_context = expect_context::<TownContext>();
    let toaster = expect_context::<Toasts>();
    let character_id = town_context.character.read_untracked().character_id;
    let is_favorite = Signal::derive({
        let skill_id = skill_id.clone();
        move || {
            skill_masteries
                .read()
                .favorite_skills
                .iter()
                .any(|favorite| favorite == &skill_id)
        }
    });
    let can_mark_favorite = Signal::derive(move || {
        !view_only && (is_favorite.get() || skill_masteries.read().favorite_skills.len() < 4)
    });
    let skill_id_for_toggle = skill_id.clone();

    view! {
        {(!view_only)
            .then(|| {
                view! {
                    <MenuButton
                        on:click=move |ev| {
                            ev.stop_propagation();
                            skill_masteries
                                .update(|skill_masteries| {
                                    if let Some(index) = skill_masteries
                                        .favorite_skills
                                        .iter()
                                        .position(|favorite| favorite == &skill_id_for_toggle)
                                    {
                                        skill_masteries.favorite_skills.remove(index);
                                    } else if skill_masteries.favorite_skills.len() < 4 {
                                        skill_masteries
                                            .favorite_skills
                                            .push(skill_id_for_toggle.clone());
                                    }
                                });
                            spawn_local(async move {
                                match backend
                                    .post_save_favorite_skills(
                                        &SaveFavoriteSkillsRequest {
                                            character_id,
                                            favorite_skills: skill_masteries
                                                .read_untracked()
                                                .favorite_skills
                                                .clone(),
                                        },
                                    )
                                    .await
                                {
                                    Ok(response) => {
                                        town_context
                                            .player_skill_masteries
                                            .update(|player_skill_masteries| {
                                                player_skill_masteries.favorite_skills = response
                                                    .favorite_skills;
                                            });
                                    }
                                    Err(e) => {
                                        show_toast(
                                            toaster,
                                            format!("Failed to save skill masteries: {e}"),
                                            ToastVariant::Error,
                                        )
                                    }
                                }
                            });
                        }
                        disabled=Signal::derive(move || !can_mark_favorite.get())
                        class="w-full"
                    >
                        {move || {
                            if is_favorite.get() { "Remove Favorite" } else { "Mark Favorite" }
                        }}
                    </MenuButton>
                }
            })}
    }
}

#[component]
fn MasteryUpgradePanel(
    skill_masteries: RwSignal<PlayerSkillMasteries>,
    selected_skill: RwSignal<Option<SkillId>>,
    view_only: bool,
) -> impl IntoView {
    let data_context = expect_context::<DataContext>();
    let town_context = expect_context::<TownContext>();

    view! {
        <div class="w-full h-full mb-4">
            {move || {
                let Some(skill_id) = selected_skill.get() else {
                    return view! {
                        <div class="flex h-full items-center justify-center text-sm text-zinc-400">
                            "Select a skill."
                        </div>
                    }
                        .into_any();
                };
                let Some(mastery_specs) = data_context
                    .skill_mastery_specs
                    .read()
                    .get(&skill_id)
                    .cloned() else {
                    return view! {
                        <div class="flex h-full items-center justify-center text-sm text-zinc-400">
                            "No mastery upgrades available."
                        </div>
                    }
                        .into_any();
                };
                let skill_name = data_context.skill_name(&skill_id);
                let skill_specs = data_context
                    .skill_specs
                    .read()
                    .get(&skill_id)
                    .map(|base_skill_specs| {
                        skill_specs_with_mastery(
                            skill_id.clone(),
                            base_skill_specs,
                            &town_context.skill_mastery_skill_specs.read(),
                        )
                    });
                let skill_mastery_state = skill_masteries
                    .read()
                    .masteries
                    .get(&skill_id)
                    .cloned()
                    .unwrap_or_default();
                let mastery_level = u64::from(skill_mastery_state.level(mastery_specs.max_level));
                let spent_points = spent_mastery_points(
                    &skill_mastery_state,
                    &mastery_specs.upgrades,
                );
                let upgrades = mastery_specs.upgrades.clone();
                let skill_id_for_reset = skill_id.clone();
                view! {
                    <section class="w-full min-w-0 space-y-4">
                        <div class="mx-auto w-full max-w-xs">
                            {skill_specs
                                .map(|skill_specs| {
                                    view! {
                                        <SkillMasteryCard
                                            skill_specs
                                            skill_mastery_state
                                        />
                                    }
                                        .into_any()
                                })
                                .unwrap_or_else(|| {
                                    view! {
                                        <SkillMasteryCard
                                            empty_label=skill_name.clone()
                                        />
                                    }
                                        .into_any()
                                })}
                        </div>

                        <Separator />

                        <div class="mb-2 mt-1 grid grid-cols-1 gap-2 px-1 text-xs xl:grid-cols-[1fr_auto_1fr] xl:text-sm">
                            <div class="flex flex-wrap items-center justify-center gap-x-4 gap-y-1 xl:justify-start">
                                {(!view_only)
                                    .then(|| {
                                        view! {
                                            <MenuButton
                                                on:click=move |_| {
                                                    skill_masteries
                                                        .update(|skill_masteries| {
                                                            if let Some(mastery) = skill_masteries
                                                                .masteries
                                                                .get_mut(&skill_id_for_reset)
                                                            {
                                                                mastery.upgrades_bought.clear();
                                                            }
                                                        });
                                                }
                                                disabled=Signal::derive(move || spent_points == 0)
                                            >
                                                "Reset"
                                            </MenuButton>
                                        }
                                    })}


                                <div class="flex gap-1">
                                    <span class="font-bold text-zinc-100">{mastery_level.saturating_sub(spent_points)}</span>
                                    <span class="text-zinc-400">"/"</span>
                                    <span class="font-bold text-zinc-400">{mastery_level}</span>
                                    <span class="text-zinc-400">" Remaining Points"</span>
                                </div>

                            </div>
                            <div class="flex justify-center">
                                <CardInsetTitle separator=false>"Mastery Upgrades"</CardInsetTitle>
                            </div>
                            <div />
                        </div>

                        <div class="grid grid-cols-1 gap-2 xl:grid-cols-2">
                            <For
                                each=move || upgrades.clone().into_iter()
                                key=|(upgrade_id, _)| upgrade_id.clone()
                                let:((upgrade_id, upgrade_specs))
                            >
                                <MasteryUpgradeRow
                                    skill_id=skill_id.clone()
                                    upgrade_id
                                    upgrade_specs
                                    skill_masteries
                                    view_only
                                />
                            </For>
                        </div>
                    </section>
                }
                    .into_any()
            }}
        </div>
    }
}

#[component]
fn MasteryUpgradeRow(
    skill_id: SkillId,
    upgrade_id: String,
    upgrade_specs: SkillMasteryUpgrade,
    skill_masteries: RwSignal<PlayerSkillMasteries>,
    view_only: bool,
) -> impl IntoView {
    let data_context = expect_context::<DataContext>();
    let events_context: EventsContext = expect_context();
    let upgrade_specs = Arc::new(upgrade_specs);

    let upgrade_level = Memo::new({
        let skill_id = skill_id.clone();
        let upgrade_id = upgrade_id.clone();
        move |_| {
            skill_masteries.with(|skill_masteries| {
                skill_masteries
                    .masteries
                    .get(&skill_id)
                    .and_then(|mastery| mastery.upgrades_bought.get(&upgrade_id))
                    .copied()
                    .unwrap_or_default()
            })
        }
    });

    let available_points = Memo::new({
        let skill_id = skill_id.clone();
        move |_| {
            skill_masteries.with(|skill_masteries| {
                let Some(mastery) = skill_masteries.masteries.get(&skill_id) else {
                    return 0;
                };
                let Some(mastery_specs) = data_context
                    .skill_mastery_specs
                    .read()
                    .get(&skill_id)
                    .cloned()
                else {
                    return 0;
                };
                u64::from(mastery.level(mastery_specs.max_level))
                    .saturating_sub(spent_mastery_points(mastery, &mastery_specs.upgrades))
            })
        }
    });

    let next_cost = Signal::derive({
        let upgrade_specs = upgrade_specs.clone();
        move || {
            upgrade_specs
                .compute_cost(upgrade_level.get().saturating_add(1))
                .saturating_sub(upgrade_specs.compute_cost(upgrade_level.get()))
        }
    });
    let can_add = Signal::derive({
        let upgrade_specs = upgrade_specs.clone();
        move || {
            !view_only
                && upgrade_level.get() < upgrade_specs.max_level
                && available_points.get() >= next_cost.get()
        }
    });
    let can_remove = Signal::derive(move || !view_only && upgrade_level.get() > 0);

    let add_point = {
        let skill_id = skill_id.clone();
        let upgrade_id = upgrade_id.clone();
        let upgrade_specs = upgrade_specs.clone();
        move |_| {
            let max_steps = if events_context.key_pressed(Key::Ctrl) {
                10
            } else {
                1
            };

            skill_masteries.update(|skill_masteries| {
                let Some(mastery) = skill_masteries.masteries.get_mut(&skill_id) else {
                    return;
                };
                let Some(mastery_specs) = data_context
                    .skill_mastery_specs
                    .read()
                    .get(&skill_id)
                    .cloned()
                else {
                    return;
                };

                for _ in 0..max_steps {
                    let current_level = mastery
                        .upgrades_bought
                        .get(&upgrade_id)
                        .copied()
                        .unwrap_or_default();
                    if current_level >= upgrade_specs.max_level {
                        break;
                    }

                    let spent_points = spent_mastery_points(mastery, &mastery_specs.upgrades);
                    let available_points = u64::from(mastery.level(mastery_specs.max_level))
                        .saturating_sub(spent_points);
                    let cost = upgrade_specs
                        .compute_cost(current_level.saturating_add(1))
                        .saturating_sub(upgrade_specs.compute_cost(current_level));

                    if available_points < cost {
                        break;
                    }

                    *mastery
                        .upgrades_bought
                        .entry(upgrade_id.clone())
                        .or_default() += 1;
                }
            });
        }
    };
    let remove_point = {
        let skill_id = skill_id.clone();
        let upgrade_id = upgrade_id.clone();
        move |_| {
            let amount = if events_context.key_pressed(Key::Ctrl) {
                10
            } else {
                1
            };

            skill_masteries.update(|skill_masteries| {
                let Some(mastery) = skill_masteries.masteries.get_mut(&skill_id) else {
                    return;
                };
                let Some(level) = mastery.upgrades_bought.get_mut(&upgrade_id) else {
                    return;
                };

                *level = level.saturating_sub(amount);
                if *level == 0 {
                    mastery.upgrades_bought.remove(&upgrade_id);
                }
            });
        }
    };

    let title = upgrade_specs.title.clone();

    view! {
        <MenuListRow class="min-w-0 overflow-hidden">
            <div class=if view_only {
                "grid grid-cols-1 gap-2 p-2 xl:p-3"
            } else {
                "grid grid-cols-[minmax(0,1fr)_auto] gap-2 p-2 xl:p-3"
            }>
                <div class="flex min-w-0 flex-col gap-2">
                    <div class="flex min-w-0 items-center justify-between gap-2">
                        <span class="text-shadow-lg/30 shadow-gray-950 text-amber-300 font-semibold text-sm xl:text-base">
                            {title}
                        </span>
                        <div class="flex shrink-0 items-center gap-3 text-xs xl:text-sm text-zinc-400">

                            {if view_only {
                                let bold = upgrade_level.get() > 0;
                                view! {
                                    <div>
                                        "Level "
                                        <span class=if bold {
                                            "font-bold text-zinc-100"
                                        } else {
                                            ""
                                        }>{move || upgrade_level.get()}</span> " / "
                                        {upgrade_specs.max_level}
                                    </div>
                                }
                                    .into_any()
                            } else {
                                view! {
                                    {
                                        let max_level = upgrade_specs.max_level;
                                        move || {
                                            (next_cost.get() > 0 && upgrade_level.get() < max_level)
                                                .then(|| {
                                                    view! {
                                                        <div>
                                                            "Cost: "
                                                            <span class=move || {
                                                                if available_points.get() < next_cost.get() {
                                                                    "font-bold text-red-400"
                                                                } else {
                                                                    "font-bold text-zinc-100"
                                                                }
                                                            }>{move || next_cost.get()}</span>
                                                        </div>
                                                    }
                                                })
                                        }
                                    }
                                    <div>"Max Level: " {upgrade_specs.max_level}</div>
                                }
                                    .into_any()
                            }}
                        // <div>
                        // "Level "
                        // <span class="font-bold text-zinc-100">
                        // {move || upgrade_level.get()}
                        // </span> <span class="text-zinc-400">" / "</span>
                        // <span class="font-bold text-zinc-400">
                        // {upgrade_specs.max_level}
                        // </span>
                        // </div>
                        </div>
                    </div>

                    <div class="grid grid-cols-1 2xl:grid-cols-2 gap-2">
                        <div class="min-w-0 rounded-[7px] border border-black/70 bg-[linear-gradient(180deg,rgba(255,255,255,0.02),transparent),linear-gradient(180deg,rgba(15,15,19,1),rgba(9,9,12,1))] p-2 shadow-[inset_0_1px_0_rgba(255,255,255,0.04),inset_0_-1px_0_rgba(0,0,0,0.45)]">
                            <div class="text-xs text-zinc-400 mb-1">"Current"</div>
                            <UpgradeEffectDescription
                                upgrade_specs=upgrade_specs.clone()
                                upgrade_level=Signal::derive(move || upgrade_level.get())
                            />
                        </div>

                        <div class="min-w-0 rounded-[7px] border border-black/70 bg-[linear-gradient(180deg,rgba(255,255,255,0.02),transparent),linear-gradient(180deg,rgba(15,15,19,1),rgba(9,9,12,1))] p-2 shadow-[inset_0_1px_0_rgba(255,255,255,0.04),inset_0_-1px_0_rgba(0,0,0,0.45)]">
                            <div class="text-xs text-zinc-400 mb-1">"Next"</div>
                            <UpgradeEffectDescription
                                upgrade_specs=upgrade_specs.clone()
                                upgrade_level=Signal::derive(move || {
                                    upgrade_level.get().saturating_add(1)
                                })
                            />

                        </div>
                    </div>
                </div>
                {(!view_only)
                    .then(|| {
                        let bold = move || upgrade_level.get() > 0;
                        view! {
                            <div class="flex w-9 flex-col items-center gap-1 ml-2">
                                <MenuButton
                                    on:click=add_point
                                    disabled=Signal::derive(move || !can_add.get())
                                    class="w-9 px-0"
                                >
                                    "+"
                                </MenuButton>
                                <div class="min-w-9 text-center text-sm xl:text-base font-number">
                                    <span class=move || {
                                        if bold() {
                                            "font-bold text-zinc-100"
                                        } else {
                                            "text-zinc-400"
                                        }
                                    }>{move || upgrade_level.get()}</span>
                                </div>
                                <MenuButton
                                    on:click=remove_point
                                    disabled=Signal::derive(move || !can_remove.get())
                                    class="w-9 px-0"
                                >
                                    "-"
                                </MenuButton>
                            </div>
                        }
                    })}
            </div>
        </MenuListRow>
    }
}

#[component]
fn UpgradeEffectDescription(
    upgrade_specs: Arc<SkillMasteryUpgrade>,
    upgrade_level: Signal<u16>,
) -> impl IntoView {
    view! {
        <ul class="text-xs xl:text-sm text-amber-100 break-words">
            {move || {
                let upgrade_level = upgrade_level.get();
                if upgrade_level > upgrade_specs.max_level {
                    view! { <li class="text-zinc-400">"Max Level"</li> }.into_any()
                } else if upgrade_level == 0 {
                    view! { <li class="text-zinc-400">"No effect"</li> }.into_any()
                } else {
                    let stat_effects: Vec<_> = upgrade_specs
                        .effects
                        .iter()
                        .filter(|effect| !effect.hidden)
                        .filter_map(|effect| effect.compute_stat_effect(upgrade_level))
                        .collect();
                    let upgrade_effects: Vec<_> = upgrade_specs
                        .effects
                        .iter()
                        .filter(|effect| !effect.hidden)
                        .filter_map(|upgrade_effect| format_mastery_upgrade_effect(
                            upgrade_effect,
                            upgrade_level,
                        ))
                        .collect();
                    let add_separator = !stat_effects.is_empty() && !upgrade_effects.is_empty();
                    view! {
                        {effects_tooltip::formatted_effects_list(stat_effects)}
                        {(add_separator).then(|| view! { <Separator /> })}
                        {upgrade_effects}
                    }
                        .into_any()
                }
            }}
        </ul>
    }
}

fn format_mastery_upgrade_effect(
    upgrade_effect: &SkillMasteryUpgradeEffect,
    _upgrade_level: u16,
) -> Option<impl IntoView> {
    let data_context: DataContext = expect_context();
    match &upgrade_effect.effect_type {
        SkillMasteryUpgradeEffectType::StatEffect { .. }
        // | SkillMasteryUpgradeEffectType::PlayerStatEffect { .. }
        => None,
        SkillMasteryUpgradeEffectType::SkillEffect {
            skill_effect,
            target_index: _,
            affect_triggers:_,
        } => {
            Some(
                skill_tooltip::format_skill_effect((**skill_effect).clone(), false, None, None, None,None)
                    .into_any(),
            )
        },
        SkillMasteryUpgradeEffectType::SkillTarget(targets_group) => {
            Some(skill_tooltip::format_target(targets_group.clone()).into_any())
        }
        SkillMasteryUpgradeEffectType::SkillModifierEffect { modifier_effect } => Some(skill_tooltip::format_skill_modifier(modifier_effect.clone()).into_any()),
        SkillMasteryUpgradeEffectType::Trigger(trigger_specs) => Some(
            trigger_tooltip::format_trigger(trigger_specs.clone(), false, None, None).into_any(),
        ),
        SkillMasteryUpgradeEffectType::ReplaceStatusId { old_status_id, new_status_id } => {
            let old_status_str = data_context.status_name(old_status_id);
            let new_status_str = data_context.status_name(new_status_id);
            let status_specs = data_context.statuses_specs.read().get(new_status_id).cloned()?;
            let value: ModifiableValue<_> = Damage::new(100.0).into();
            Some(view! {
                <EffectLi>"Apply "{new_status_str}" instead of "{old_status_str}</EffectLi>
                {status_tooltip::format_status_effects(
                    new_status_id,
                    status_specs,
                    &(value.into()),
                    None,
                    1,
                    None,
                    None,
                    None,
                    None,
                    None,
                )}
            }.into_any())
        },
        SkillMasteryUpgradeEffectType::SkillAutoUse { auto_use_conditions, append_only: _ } => {
            let auto_use_conditions=auto_use_conditions.clone();
            Some(view! {
                <EffectLi>
                    "Auto-use only when "
                    {conditions_tooltip::format_skill_modifier_conditions_pre(
                        &auto_use_conditions,
                        "",
                    )}
                    {conditions_tooltip::format_skill_modifier_conditions_post(
                        &auto_use_conditions,
                        "",
                        "",
                    )}
                </EffectLi>
            }.into_any())},
    }
}

fn spent_mastery_points(
    mastery: &SkillMasteryState,
    upgrades: &indexmap::IndexMap<String, SkillMasteryUpgrade>,
) -> u64 {
    mastery
        .upgrades_bought
        .iter()
        .filter_map(|(upgrade_id, upgrade_level)| {
            upgrades
                .get(upgrade_id)
                .map(|upgrade| upgrade.compute_cost(*upgrade_level))
        })
        .sum()
}

fn skill_type_title(skill_type: SkillType) -> &'static str {
    match skill_type {
        SkillType::Attack => "Attacks",
        SkillType::Spell => "Spells",
        SkillType::Curse => "Curses",
        SkillType::Blessing => "Blessings",
        SkillType::Other => "Others",
    }
}

fn skill_type_title_color(skill_type: SkillType) -> &'static str {
    match skill_type {
        SkillType::Attack => "text-red-300",
        SkillType::Spell => "text-sky-300",
        SkillType::Curse => "text-purple-300",
        SkillType::Blessing => "text-amber-200",
        SkillType::Other => "text-slate-300",
    }
}

fn skill_type_glow(skill_type: SkillType) -> &'static str {
    match skill_type {
        SkillType::Attack => "via-red-400/70",
        SkillType::Spell => "via-sky-400/70",
        SkillType::Curse => "via-purple-400/70",
        SkillType::Blessing => "via-amber-300/75",
        SkillType::Other => "via-slate-300/60",
    }
}
