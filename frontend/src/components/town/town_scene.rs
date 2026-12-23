use std::sync::Arc;

use codee::string::JsonSerdeCodec;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use leptos_use_storage::use_session_storage;

use shared::{
    data::{
        area::StartAreaConfig,
        cosmetics::CosmeticType,
        grind::QuestSpecs,
        item::{ItemCategory, ItemSpecs},
        pets::PetButton,
        user::{UserCharacterActivity, UserGrindArea},
    },
    http::client::UpdateCharacterRequest,
    types::Username,
};

use crate::{
    assets::img_asset,
    components::{
        chat::chat_panel::ChatPanel,
        data_context::DataContext,
        game::portrait::CharacterPortrait,
        icons::{
            area::{BossAreaIcon, CrucibleAreaIcon, TrainingAreaIcon},
            battle_scene::RushIcon,
        },
        settings::SettingsContext,
        shared::{
            character_editor::CharacterEditor,
            inventory::InventoryEquipFilter,
            pets::PetSprite,
            portal::PortalVisual,
            skills::{SkillMasteryCard, skill_specs_with_mastery},
        },
        town::{TownContext, items_browser::ItemDetailsPanel},
        ui::{
            Separator,
            buttons::{CloseButton, MenuButton},
            card::{Card, CardInset, CardTitle, MenuCard},
            menu_panel::MenuPanel,
            number::{format_duration, format_duration_in_days},
            tooltip::{HelpTooltip, StaticTooltip, StaticTooltipPosition},
        },
    },
};

#[component]
pub fn TownScene(
    #[prop(default = false)] view_only: bool,
    #[prop(default = false)] resume_grind: bool,
) -> impl IntoView {
    let town_context: TownContext = expect_context();
    let data_context: DataContext = expect_context();

    let open_grind_panel = RwSignal::new(false);
    let selected_area = RwSignal::new(None);

    let open_character_editor = RwSignal::new(false);
    let selected_character_id = RwSignal::new(None);
    let selected_character_name = RwSignal::new(None);
    let selected_character_portrait = RwSignal::new(None);
    let selected_character_title = RwSignal::new(None);
    let selected_character_badge = RwSignal::new(None);
    let edit_character = (!view_only).then(|| {
        Callback::new(move |()| {
            let character = town_context.character.read_untracked();
            selected_character_id.set(Some(character.character_id));
            selected_character_name.set(Username::try_new(&character.name).ok());
            selected_character_portrait.set(Some(character.portrait.clone()));
            selected_character_title.set(character.cosmetics.title.clone());
            selected_character_badge.set(character.cosmetics.badge.clone());
            open_character_editor.set(true);
        })
    });

    Effect::new(move || {
        if selected_area.read().is_some() {
            open_grind_panel.set(true)
        }
    });

    view! {
        <StartGrindPanel open=open_grind_panel selected_area />
        {edit_character
            .map(|_| {
                view! {
                    <CharacterEditor
                        open=open_character_editor
                        user_id=town_context.character.read_untracked().user_id
                        on_saved=Callback::new(move |update: Option<UpdateCharacterRequest>| {
                            if let Some(update) = update {
                                town_context.character_cosmetics.set(update.cosmetics.clone());
                                town_context
                                    .character
                                    .update(|character| {
                                        character.name = update.name.to_string();
                                        character.portrait = update.portrait;
                                        character.cosmetics = update.cosmetics;
                                    });
                            }
                        })
                        selected_character_id
                        selected_character_name
                        selected_character_portrait
                        selected_character_title
                        selected_character_badge
                        user_unlocks=town_context.user_unlocks
                    />
                }
            })}

        <div class="absolute inset-0 p-1 xl:p-4">
            <div class="relative w-full max-h-full flex justify-between gap-1 xl:gap-4 ">
                <div class="relative w-1/3 min-w-0">
                    <div class="absolute inset-0 flex flex-col gap-1 xl:gap-4">
                        <PlayerCard on_edit=edit_character />
                        {if view_only {
                            view! { <ChatPanel pinnable=true /> }
                        } else {
                            view! {
                                <ChatPanel
                                    character_id=town_context
                                        .character
                                        .read_untracked()
                                        .character_id
                                    pinnable=true
                                />
                            }
                        }}
                    </div>
                </div>

                <Card class="w-2/3 aspect-[12/8]">
                    <div class="px-2 xl:px-4 relative z-10 flex items-center justify-between gap-1 xl:gap-2 flex-wrap
                    flex justify-between">
                        <div class="flex items-center gap-2 items-center">
                            <CardTitle>"Grinds"</CardTitle>
                            <StaticTooltip
                                position=StaticTooltipPosition::Bottom
                                tooltip=move || {
                                    let stamina = town_context.character.read().resource_stamina;
                                    view! {
                                        <div class="max-w-xs whitespace-normal">
                                            {if stamina.is_zero() {
                                                "Stamina can only be accumulated while offline in a Grind."
                                                    .to_string()
                                            } else {
                                                format!(
                                                    "{} Stamina available for your next Grind.",
                                                    format_duration(stamina, false),
                                                )
                                            }}
                                        </div>
                                    }
                                }
                            >
                                <span class=move || {
                                    format!(
                                        "inline-flex text-base xl:text-xl text-amber-300 {}",
                                        if town_context.character.read().resource_stamina.is_zero()
                                        {
                                            "grayscale"
                                        } else {
                                            ""
                                        },
                                    )
                                }>
                                    <RushIcon />
                                </span>
                            </StaticTooltip>
                        </div>
                        <span class="text-shadow-md shadow-gray-950 text-zinc-400 text-base xl:text-lg">
                            {move || {
                                (!town_context.character.read().played_time.is_zero())
                                    .then(|| {
                                        view! {
                                            "Total Grind Time: "
                                            {format_duration_in_days(
                                                town_context.character.read().played_time,
                                            )}
                                        }
                                    })
                            }}
                        </span>
                    </div>

                    <CardInset class="relative min-h-0 flex-1" scrollable=!resume_grind>
                        <div
                            class="grid grid-cols-3 xl:grid-cols-4 gap-1 xl:gap-2 place-content-start"
                            inert=resume_grind
                        >
                            <For
                                each=move || {
                                    let mut areas = town_context.areas.get();
                                    areas
                                        .retain(|area| {
                                            data_context
                                                .areas_specs
                                                .read()
                                                .get(&area.area_id)
                                                .map(|area_specs| !area_specs.hidden)
                                                .unwrap_or_default()
                                        });
                                    areas
                                        .sort_by_key(|area| {
                                            data_context
                                                .areas_specs
                                                .read()
                                                .get(&area.area_id)
                                                .map(|area_specs| (
                                                    !area_specs.training,
                                                    area_specs.crucible,
                                                    area_specs.required_level,
                                                ))
                                                .unwrap_or_default()
                                        });
                                    areas
                                }
                                key=|area| area.area_id.clone()
                                children=move |area| {
                                    view! {
                                        <GrindingAreaCard
                                            area=area.clone()
                                            view_only
                                            selected_area
                                        />
                                    }
                                }
                            />
                        </div>
                        <div class="flex-1"></div>
                        {resume_grind.then(|| view! { <ResumeGrindPortal /> })}
                    </CardInset>
                </Card>

            </div>
        </div>
    }
}

#[component]
fn ResumeGrindPortal() -> impl IntoView {
    let settings = expect_context::<SettingsContext>();
    let town_context = expect_context::<TownContext>();
    let data_context = expect_context::<DataContext>();
    let navigate = use_navigate();
    let (_, set_area_config, _) =
        use_session_storage::<Option<StartAreaConfig>, JsonSerdeCodec>("area_config");

    view! {
        <button
            type="button"
            class="group absolute inset-0 z-10 flex cursor-pointer flex-col items-center justify-center gap-1 overflow-hidden bg-slate-950/75 p-2 text-sky-100 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-sky-300 xl:gap-2 xl:p-4"
            class:backdrop-blur-sm=move || settings.uses_surface_effects()
            on:click=move |_| {
                set_area_config.set(None);
                navigate("/game", Default::default());
            }
        >
            <span class="aspect-square min-h-0 h-[62%] max-h-[clamp(4.5rem,16vw,6rem)] max-w-[78%]
            transition-transform duration-150 ease-out
            group-hover:scale-105 group-focus-visible:scale-105
            group-active:scale-95
            xl:max-h-28">
                <PortalVisual />
            </span>
            <span class="max-w-full shrink-0 text-balance font-display text-sm text-blue-300 text-shadow-md shadow-slate-950 xl:text-lg">
                {move || {
                    let character = town_context.character.read();
                    if let UserCharacterActivity::Grinding(area_id, _) = &character.activity
                        && let Some(area) = data_context.areas_specs.read().get(area_id)
                    {
                        return format!("Return to {}", area.name);
                    }
                    "Return to current grind".to_owned()
                }}
            </span>
        </button>
    }
}

#[component]
fn PlayerCard(#[prop(optional_no_strip)] on_edit: Option<Callback<()>>) -> impl IntoView {
    let town_context = expect_context::<TownContext>();

    view! {
        <Card class="w-full flex-1 min-h-0" clip_content=false>
            <PlayerName />

            <div class="flex-1 min-h-0 flex justify-around items-stretch gap-1 xl:gap-2">
                <div class="flex flex-col gap-1 xl:gap-2">
                    <div class="relative flex-1 min-h-0">
                        {move || {
                            view! {
                                <CharacterPortrait
                                    image_uri=town_context.character.read().portrait.clone()
                                    character_name="Player".into()
                                    just_hurt=Signal::derive(|| false)
                                    just_hurt_crit=Signal::derive(|| false)
                                    just_blocked=Signal::derive(|| false)
                                    just_evaded=Signal::derive(|| false)
                                    is_dead=Signal::derive(|| false)
                                    statuses=Signal::derive(Default::default)
                                />
                            }
                        }}
                        {on_edit
                            .map(|on_edit| {
                                view! {
                                    <div class="absolute top-2 left-2 z-10 xl:top-3 xl:left-3">
                                        <MenuButton
                                            button_type="button"
                                            title="Edit Character"
                                            on:click=move |_| on_edit.run(())
                                        >
                                            "Edit"
                                        </MenuButton>
                                    </div>
                                }
                            })}
                    </div>
                </div>
            </div>

            // <div class="min-h-0 overflow-y-auto grid grid-cols-2 gap-1 xl:gap-2">
            <div class="flex-none items-center grid grid-cols-4 gap-1 xl:gap-2">
                <PlayerFavoriteSkillMastery index=0 />
                <PlayerFavoriteSkillMastery index=1 />
                <PlayerFavoriteSkillMastery index=2 />
                <PlayerFavoriteSkillMastery index=3 />
            </div>
        </Card>
    }
}

#[component]
pub fn PlayerName() -> impl IntoView {
    let town_context = expect_context::<TownContext>();
    let data_context = expect_context::<DataContext>();
    let power_level = move || town_context.character.read().power_level;

    let character_name = move || town_context.character.read().name.clone();
    view! {
        <div class="text-shadow-lg/100 shadow-gray-950 text-amber-200 text-l xl:text-xl">
            <div class="relative flex items-center justify-center gap-1 px-10 xl:px-16">
                <div class="absolute left-0 top-1/2 -translate-y-1/2">
                    <TownAssignedPet button=PetButton::LevelUp flipped=true />
                </div>
                <div class="flex flex-col">
                    <div class="flex items-center justify-center gap-1 font-bold">
                        {move || {
                            town_context
                                .character
                                .read()
                                .cosmetics
                                .badge
                                .as_ref()
                                .and_then(|id| {
                                    let cosmetics = data_context.cosmetics_specs.read();
                                    let CosmeticType::Badge(badge) = cosmetics.get(id)? else {
                                        return None
                                    };
                                    Some(
                                        view! {
                                            <img
                                                src=img_asset(&badge.icon)
                                                alt=badge.name.clone()
                                                class="h-8 w-8 object-contain mr-1"
                                            />
                                        },
                                    )
                                })
                        }} <span class="font-bold font-display">{character_name}</span>
                        <span class="hidden xl:block text-sm xl:text-base italic">
                            {move || {
                                town_context
                                    .character
                                    .read()
                                    .cosmetics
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
                    <div class="hidden xl:block text-sm text-zinc-300">
                        {move || {
                            (power_level() > 0)
                                .then(|| {
                                    view! {
                                        <span class="text-shadow-md shadow-gray-950 text-amber-200 text-base xl:text-lg">
                                            "Power Level: "
                                            <span class="font-semibold">{power_level()}</span>
                                        </span>
                                    }
                                })
                        }}
                    </div>
                </div>
                <div class="absolute right-0 top-1/2 -translate-y-1/2">
                    <TownAssignedPet button=PetButton::AutoPassive />
                </div>
            </div>
        </div>
    }
}

#[component]
fn PlayerFavoriteSkillMastery(index: usize) -> impl IntoView {
    let town_context: TownContext = expect_context();
    let data_context: DataContext = expect_context();

    let favorite_mastery = Memo::new(move |_| {
        let player_skill_masteries = town_context.player_skill_masteries.get();
        let skill_mastery_skill_specs = town_context.skill_mastery_skill_specs.get();
        let skill_id = player_skill_masteries.favorite_skills.get(index)?.clone();
        let mastery = player_skill_masteries
            .masteries
            .get(&skill_id)
            .cloned()
            .unwrap_or_default();
        let base_skill_specs = data_context.skill_specs.read().get(&skill_id)?.clone();
        let skill_specs = skill_specs_with_mastery(
            skill_id.clone(),
            &base_skill_specs,
            &skill_mastery_skill_specs,
        );

        Some((skill_id, mastery, skill_specs))
    });

    view! {
        <div class="relative min-w-0">
            {move || {
                favorite_mastery
                    .get()
                    .map(|(skill_id, skill_mastery_state, skill_specs)| {
                        let skill_id_for_click = skill_id.clone();
                        view! {
                            <SkillMasteryCard
                                skill_specs
                                skill_mastery_state
                                compact=true
                                on_click=Callback::new(move |_| {
                                    town_context
                                        .selected_skill_mastery
                                        .set(Some(skill_id_for_click.clone()));
                                    town_context.open_skill_mastery_details.set(true);
                                })
                            />
                        }
                            .into_any()
                    })
                    .unwrap_or_else(|| {
                        view! {
                            <SkillMasteryCard
                                empty_label=format!("Favorite {}", index + 1)
                                compact=true
                                on_click=Callback::new(move |_| {
                                    town_context.selected_skill_mastery.set(None);
                                    town_context.open_skill_masteries.set(true);
                                })
                            />
                        }
                            .into_any()
                    })
            }} <div class="absolute top-0 left-1/2 z-20 -translate-x-1/2 -translate-y-1/2">
                <TownAssignedPet button=PetButton::from_skill_index(index) flipped=true />
            </div>
        </div>
    }
}

#[component]
fn TownAssignedPet(button: PetButton, #[prop(default = false)] flipped: bool) -> impl IntoView {
    let town_context = expect_context::<TownContext>();
    view! {
        {move || {
            town_context
                .player_pets
                .read()
                .get(&button)
                .cloned()
                .map(|pet_id| view! { <PetSprite pet_id flipped tooltip=true /> })
        }}
    }
}

#[component]
fn GrindingAreaCard(
    area: UserGrindArea,
    view_only: bool,
    selected_area: RwSignal<Option<UserGrindArea>>,
) -> impl IntoView {
    let town_context: TownContext = expect_context();
    let data_context: DataContext = expect_context();
    let settings: SettingsContext = expect_context();

    let area_specs = Memo::new({
        let area_id = area.area_id.clone();
        move |_| {
            data_context
                .areas_specs
                .read()
                .get(&area_id)
                .cloned()
                .unwrap_or_default()
        }
    });

    let locked = move || {
        town_context.character.read().power_level < area_specs.read().required_level
            || area_specs.read().coming_soon
    };

    let select_area = {
        let area = area.clone();
        move |_| {
            if !locked() && !view_only {
                selected_area.set(Some(area.clone()));
            }
        }
    };

    view! {
        <div
            class="relative flex flex-col max-h-full transition-all active:scale-95"
            on:click=select_area
            style=move || {
                format!(
                    "pointer-events: {}; {}",
                    if locked() { "none" } else { "auto" },
                    if settings.uses_heavy_effects() {
                        "filter: drop-shadow(0 10px 25px rgba(0,0,0,0.45));"
                    } else {
                        ""
                    },
                )
            }
        >
            <div class="absolute inset-0 bg-black clip-octagon" aria-hidden="true"></div>

            <div
                class=move || {
                    format!(
                        "clip-octagon absolute inset-0 border {}",
                        if settings.uses_heavy_effects() {
                            "border-[#6c5734]/45 shadow-[inset_2px_2px_1px_rgba(255,255,255,0.06),inset_-2px_-2px_1px_rgba(0,0,0,0.15)]"
                        } else if settings.uses_surface_effects() {
                            "border-[#665131]/50"
                        } else {
                            "border-[#5c4a2e]/60"
                        },
                    )
                }
                style=move || {
                    format!(
                        "
                        {};
                        background-color: rgb(39, 39, 42);
                        ",
                        if settings.uses_textures() {
                            format!(
                                "background-image: url('{}'); background-blend-mode: normal;",
                                img_asset("ui/dark_stone.webp"),
                            )
                        } else {
                            "background-image: linear-gradient(180deg, rgba(74,69,76,0.98), rgba(30,29,34,1));"
                                .to_string()
                        },
                    )
                }
            >
                <Show when=move || settings.uses_surface_effects()>
                    <div class="pointer-events-none clip-octagon [--cut:11px] absolute inset-[1px] border border-[#d4b57a]/8"></div>
                </Show>
            </div>

            <div class=move || {
                format!(
                    "relative clip-octagon z-10 flex flex-col h-full transition-all overflow-clip {}",
                    if locked() || view_only {
                        "cursor-default"
                    } else {
                        "cursor-pointer hover:brightness-110"
                    },
                )
            }>
                <div class="m-[3px] flex-1 overflow-hidden">
                    <div class=move || {
                        format!(
                            "flex flex-col h-full transition-[filter,transform,opacity] duration-200 {}",
                            if locked() {
                                "blur-[5px] scale-[1.1] saturate-75 brightness-75"
                            } else {
                                ""
                            },
                        )
                    }>
                        <div class="h-10 xl:h-16 w-full relative flex-shrink-0">
                            <img
                                draggable="false"
                                src=move || img_asset(&area_specs.read().header_background)
                                class="object-cover w-full h-full"
                            />
                        </div>

                        <div class="p-2 xl:p-3 xl:space-y-1 flex-1 flex flex-col justify-around">
                            <div class="text-base xl:text-lg font-semibold text-amber-200 text-shadow-lg/100 shadow-gray-950 font-display">
                                {move || area_specs.read().name.clone()}
                            // {move || {
                            // (area.quest_completed && area_specs.read().quest.is_some())
                            // .then(|| {
                            // view! {
                            // <span class="ml-2 text-emerald-400" title="Quest completed">
                            // "✓"
                            // </span>
                            // }
                            // })
                            // }}
                            </div>

                            <div class="text-xs xl:text-sm text-zinc-400">
                                {move || {
                                    format!(
                                        "Power level: +{}",
                                        *area_specs.read().power_level
                                            + *area_specs.read().item_level_modifier,
                                    )
                                }}
                            </div>

                            <div class="text-xs xl:text-sm text-zinc-400">
                                {move || {
                                    if area_specs.read().training {
                                        "Training".to_string()
                                    } else if area.max_power_shard_level > 0 {
                                        format!(
                                            "Level Reached: {} ({})",
                                            area.max_level_reached,
                                            area.max_power_shard_level,
                                        )
                                    } else if area.max_level_reached > 0 {
                                        format!("Level Reached: {}", area.max_level_reached)
                                    } else {
                                        "New Grind!".to_string()
                                    }
                                }}
                            </div>
                        </div>

                        <div class="h-10 xl:h-16 w-full relative flex-shrink-0">
                            <img
                                draggable="false"
                                src=move || img_asset(&area_specs.read().footer_background)
                                class="object-cover w-full h-full"
                            />
                        </div>
                    </div>
                </div>

                <Show when=move || locked()>
                    <div class="absolute inset-[3px] z-20 flex flex-col items-center justify-center bg-black/65 text-center p-2">
                        <div class="text-amber-400 text-lg font-bold tracking-wide">
                            {if area_specs.read().coming_soon {
                                "Coming Soon..."
                            } else {
                                "Locked"
                            }}
                        </div>
                        <div class="text-zinc-300 text-xs mt-1">
                            {format!("Requires Level {}", area_specs.read().required_level)}
                        </div>
                        <div class="mt-2 text-xs text-gray-500 italic">
                            {if area_specs.read().coming_soon {
                                "Wait for a future update!"
                            } else {
                                "Keep grinding to unlock this area!"
                            }}

                        </div>
                    </div>
                </Show>
            </div>
        </div>
    }
}

#[component]
pub fn StartGrindPanel(
    open: RwSignal<bool>,
    selected_area: RwSignal<Option<UserGrindArea>>,
) -> impl IntoView {
    let town_context: TownContext = expect_context();
    let data_context: DataContext = expect_context();

    Effect::new(move || {
        if open.get() {
            town_context.selected_item_index.set(None);
        }
    });

    let area_specs = move || {
        selected_area.read().as_ref().map(|selected_area| {
            data_context
                .areas_specs
                .read()
                .get(&selected_area.area_id)
                .cloned()
                .unwrap_or_default()
        })
    };

    let power_level = Signal::derive(move || town_context.character.read().power_level);

    let selected_map = Signal::derive(move || {
        town_context
            .selected_item_index
            .get()
            .and_then(|item_index: u8| {
                town_context
                    .inventory
                    .read()
                    .bag
                    .get(item_index as usize)
                    .cloned()
                    .and_then(|item_specs: ItemSpecs| {
                        item_specs
                            .categories
                            .contains(ItemCategory::Map)
                            .then(|| Arc::new(item_specs))
                    })
            })
    });

    let choose_map = move || {
        town_context.selected_item_index.set(None);
        town_context.equip_filter.set(InventoryEquipFilter::Map(
            selected_area
                .read_untracked()
                .as_ref()
                .map(|area| area.area_id.clone())
                .unwrap_or_default(),
        ));
        town_context.open_inventory.set(true);
    };

    let disable_confirm = Signal::derive(move || {
        town_context.inventory_busy().get()
            || selected_map
                .read()
                .as_ref()
                .is_some_and(|map| map.required_level > town_context.character.read().power_level)
    });

    let (_, set_area_config_storage, _) =
        use_session_storage::<Option<StartAreaConfig>, JsonSerdeCodec>("area_config");

    view! {
        <MenuPanel open=open w_full=false h_full=false class:items-center>
            {move || {
                area_specs()
                    .map(|area_specs| {
                        view! {
                            <MenuCard class="max-w-4xl mx-auto overflow-clip" pad=false gap=false>
                                <div class="h-10 xl:h-16 w-full relative">
                                    <img
                                        draggable="false"
                                        src=img_asset(&area_specs.header_background)
                                        class="object-cover w-full h-full"
                                    />
                                    <div class="absolute inset-0">
                                        <div class="w-full h-full flex justify-end items-center px-4">
                                            <CloseButton on:click=move |_| open.set(false) />
                                        </div>
                                    </div>
                                </div>

                                <CardInset class="xl:space-y-4">
                                    <div class="w-full flex text-lg xl:text-2xl font-bold text-shadow-lg/100 shadow-gray-950 text-amber-200 justify-center items-center gap-4">
                                        {area_specs
                                            .crucible
                                            .then(|| view! { <CrucibleAreaIcon /> })}
                                        {area_specs
                                            .training
                                            .then(|| view! { <TrainingAreaIcon /> })}
                                        {area_specs.boss.then(|| view! { <BossAreaIcon /> })}
                                        <span class="[font-variant:small-caps] font-display">
                                            {area_specs.name}
                                        </span>
                                    </div>

                                    <span class="block text-xs xl:text-sm font-medium text-zinc-400 italic
                                    xl:mb-4 max-w-xl mx-auto">{area_specs.description}</span>

                                    <Separator />

                                    {area_specs
                                        .quest
                                        .clone()
                                        .map(|quest| {
                                            let completed = selected_area
                                                .read_untracked()
                                                .as_ref()
                                                .map(|area| area.quest_completed)
                                                .unwrap_or_default();
                                            view! {
                                                <QuestDescription quest completed />
                                                <Separator />
                                            }
                                        })}

                                    <ul class="text-xs xl:text-sm text-zinc-400 list-none xl:space-y-1">
                                        <li class=" ">
                                            "Power Level Modifier: "
                                            <span class="font-semibold text-white">
                                                "+"
                                                {*area_specs.power_level + *area_specs.item_level_modifier}
                                            </span>
                                        </li>
                                        {if !area_specs.crucible && !area_specs.training
                                            && !area_specs.hidden
                                        {
                                            view! {
                                                <li>
                                                    "Power Shards unlocked up to Area Level: "
                                                    <span class="font-semibold text-white">
                                                        {selected_area
                                                            .read_untracked()
                                                            .as_ref()
                                                            .map(|area| area.max_power_shard_level)
                                                            .unwrap_or_default()}
                                                    </span>
                                                </li>
                                            }
                                                .into_any()
                                        } else {
                                            view! { <li>"No Power Shards in this Grind"</li> }
                                                .into_any()
                                        }}

                                    </ul>

                                    <div class="w-full h-full px-4 flex items-center justify-center">
                                        <ItemDetailsPanel
                                            item_specs=selected_map
                                            power_level
                                            selected=Signal::derive(move || {
                                                selected_map.get().is_some()
                                            })
                                            on_click=choose_map
                                        >
                                            "Proclaim Edict"
                                            <HelpTooltip
                                                position=StaticTooltipPosition::Top
                                                class="ml-1"
                                                text="An Edict is a special kind of item that drops at Power Level 100 or higher. It makes enemies stronger during a Grind, but increases rewards."
                                            />
                                        </ItemDetailsPanel>
                                    </div>

                                </CardInset>

                                <div class="h-10 xl:h-16 w-full relative">
                                    <img
                                        draggable="false"
                                        src=img_asset(&area_specs.footer_background)
                                        class="object-cover w-full h-full"
                                    />
                                    <div class="absolute inset-0">
                                        <div class="w-full h-full flex justify-around px-4 py-1 xl:py-2">
                                            <MenuButton
                                                on:click={
                                                    let navigate = use_navigate();
                                                    move |e| {
                                                        e.stop_propagation();
                                                        if disable_confirm.get_untracked() {
                                                            return;
                                                        }
                                                        if let Some(selected_area) = selected_area.get_untracked() {
                                                            set_area_config_storage
                                                                .set(
                                                                    Some(StartAreaConfig {
                                                                        area_id: selected_area.area_id,
                                                                        map_item_index: town_context
                                                                            .selected_item_index
                                                                            .get_untracked(),
                                                                    }),
                                                                );
                                                            navigate("/game", Default::default());
                                                        }
                                                    }
                                                }
                                                disabled=disable_confirm
                                            >
                                                "Confirm & Start Grind"
                                            </MenuButton>
                                        </div>
                                    </div>
                                </div>
                            </MenuCard>
                        }
                    })
            }}
        </MenuPanel>
    }
}

// #[component]
// fn QuestDescription(quest: QuestSpecs, completed: bool) -> impl IntoView {
//     view! {
//         <div class="px-1 xl:px-3 text-xs xl:text-sm">
//             <div class="flex items-baseline gap-1">
//                 <span class="font-semibold text-amber-200">"Quest: "</span>
//                 <span class="mt-1 leading-relaxed text-zinc-400">{quest.description}</span>
//             </div>
//             <div class="flex items-baseline gap-1">
//                 <span class="font-semibold text-amber-200">"Goal: "</span>
//                 <span class=if completed {
//                     "font-semibold text-emerald-400"
//                 } else {
//                     "font-semibold text-red-400"
//                 }>{if completed { "✓" } else { "✕" }}</span>
//                 <span class="font-medium text-zinc-400">
//                     {format!("Area Level {}", quest.area_level)}
//                 </span>
//             </div>
//         </div>
//     }
// }

#[component]
fn QuestDescription(quest: QuestSpecs, completed: bool) -> impl IntoView {
    view! {
        <div class="px-1 xl:px-3 text-xs xl:text-sm">
            <div class="flex items-baseline justify-around gap-4">
                <span>
                    <span class="font-semibold text-amber-200">"Quest: "</span>
                    <span class=if completed {
                        "font-semibold text-emerald-400"
                    } else {
                        "font-semibold text-red-400"
                    }>{if completed { "✓" } else { "✕" }}</span>
                </span>
                <span>
                    <span class="font-semibold text-amber-200">"Goal: "</span>
                    <span class="font-medium text-zinc-400">
                        {format!("Beat Area Level {}", quest.area_level)}
                    </span>
                </span>
            </div>
            <p class="mt-1 leading-relaxed text-zinc-400">{quest.description}</p>
        </div>
    }
}
