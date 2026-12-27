use leptos::{html::*, prelude::*, task::spawn_local};

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
};

use shared::{
    constants::DEFAULT_MAX_LEVEL,
    data::{
        item_affix::{AffixEffectScope, aggregate_effects},
        modifier::BaseModifiableValue,
        passive::{
            PassiveConnection, PassiveNodeId, PassiveNodeSpecs, PassivesTreeAscension,
            PassivesTreeSpecs, PurchasedNodes,
        },
        stat_effect::StatType,
        values::{Finite, NonNegative},
    },
    http::client::{AscendPassivesRequest, SavePassivesRequest, SocketPassiveRequest},
};

use crate::components::{
    backend_client::BackendClient,
    data_context::DataContext,
    events::{EventsContext, Key},
    shared::{
        inventory::InventoryEquipFilter,
        passives::{
            Connection, MetaStatus, Node, NodeStatus, PassiveSkillStats, PassiveTreeCanvas,
            PurchaseStatus,
        },
        resources::ShardsCounter,
    },
    town::TownContext,
    ui::{
        buttons::{MenuButton, TabButton},
        card::{CardHeader, CardInset, MenuCard},
        confirm::{ConfirmContext, warn_pending_changes_on_close},
        input::Input,
        menu_panel::MenuPanel,
        number::NumberInset,
        toast::*,
    },
    utils::file_loader::{save_json, use_json_loader},
};

type TreeConnections = HashMap<PassiveNodeId, HashSet<PassiveNodeId>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum PassivesTab {
    Ascend,
    Build,
}

#[component]
pub fn PassivesPanel(
    open: RwSignal<bool>,
    #[prop(default = false)] view_only: bool,
) -> impl IntoView {
    let town_context = expect_context::<TownContext>();
    let data_context = expect_context::<DataContext>();

    let ascension_cost = RwSignal::new(Default::default());
    let passives_tree_ascension = RwSignal::new(PassivesTreeAscension::default());
    let passives_tree_build = RwSignal::new(PurchasedNodes::default());

    let tree_connections =
        Memo::new(move |_| data_context.passives_tree_specs.with(compute_connections));

    Effect::new(move || {
        let mut initial_cost = Finite(0.0);

        let temp = town_context.passives_tree_ascension.get();
        if passives_tree_ascension
            .read_untracked()
            .ascended_nodes
            .is_empty()
            && passives_tree_ascension
                .read_untracked()
                .socketed_nodes
                .is_empty()
        {
            passives_tree_ascension.update(|passives_tree_ascension| {
                *passives_tree_ascension = temp;
                passives_tree_ascension.ascended_nodes.retain(|node_id, v| {
                    let keep = data_context
                        .passives_tree_specs
                        .read_untracked()
                        .nodes
                        .contains_key(node_id);
                    if !keep {
                        initial_cost -= Finite(*v as f64);
                    }
                    keep
                });
            });
            ascension_cost.set(initial_cost.round());
        }

        if passives_tree_build.read_untracked().is_empty() {
            passives_tree_build.set(town_context.passives_tree_build.get());
        }
    });

    let active_tab = RwSignal::new(PassivesTab::Ascend);

    let search_node = RwSignal::new(None);
    let search_node_ref = NodeRef::<leptos::html::Input>::new();

    let validated_ascension = Memo::new(move |_| {
        passives_tree_ascension.with(|passives_tree_ascension| {
            data_context
                .passives_tree_specs
                .with(|passives_tree_specs| {
                    tree_connections.with(|tree_connections| {
                        validate_ascension(
                            passives_tree_specs,
                            passives_tree_ascension,
                            tree_connections,
                        )
                    })
                })
        })
    });

    let validated_build = Memo::new(move |_| {
        data_context
            .passives_tree_specs
            .with(|passives_tree_specs| {
                town_context
                    .passives_tree_ascension
                    .with(|passives_tree_ascension| {
                        passives_tree_build.with(|passives_tree_build| {
                            tree_connections.with(|tree_connections| {
                                validate_build(
                                    passives_tree_specs,
                                    passives_tree_ascension,
                                    tree_connections,
                                    passives_tree_build,
                                )
                            })
                        })
                    })
            })
    });

    let invalid_nodes = Signal::derive(move || match active_tab.get() {
        PassivesTab::Ascend => validated_ascension.get(),
        PassivesTab::Build => validated_build.get(),
    });
    let invalid_tree = Signal::derive(move || !invalid_nodes.read().is_empty());

    let (loaded_ascension, ascension_filename, on_ascension_change) =
        use_json_loader::<PassivesTreeAscension>();
    let ascension_file_input = NodeRef::<leptos::html::Input>::new();
    let (loaded_build, build_filename, on_build_change) = use_json_loader::<PurchasedNodes>();
    let build_file_input = NodeRef::<leptos::html::Input>::new();

    Effect::new(move || {
        loaded_ascension.with(|loaded_ascension| {
            if let Some(loaded_ascension) = loaded_ascension {
                let mut loaded_ascension = loaded_ascension.clone();
                let passives_tree_specs = data_context.passives_tree_specs.read_untracked();

                loaded_ascension
                    .ascended_nodes
                    .retain(|node_id, _| passives_tree_specs.nodes.contains_key(node_id));
                loaded_ascension
                    .socketed_nodes
                    .retain(|node_id, _| passives_tree_specs.nodes.contains_key(node_id));

                ascension_cost.set(compute_ascension_cost_delta(
                    &passives_tree_specs,
                    &town_context.passives_tree_ascension.get_untracked(),
                    &loaded_ascension,
                ));
                passives_tree_ascension.set(loaded_ascension);
            }
        });
    });

    Effect::new(move || {
        loaded_build.with(|loaded_build| {
            if let Some(loaded_build) = loaded_build {
                let passives_tree_specs = data_context.passives_tree_specs.read_untracked();
                passives_tree_build.set(
                    loaded_build
                        .iter()
                        .filter(|node_id| passives_tree_specs.nodes.contains_key(node_id))
                        .copied()
                        .collect(),
                );
            }
        });
    });

    Effect::new({
        let events_context: EventsContext = expect_context();
        move || {
            if events_context.key_pressed(Key::Ctrl)
                && events_context.key_pressed(Key::Character('f'))
                && let Some(input) = search_node_ref.get()
            {
                input.focus().unwrap();
                input.select();
            }
        }
    });

    let pending_changes = Signal::derive(move || {
        let ascension_changed = town_context.passives_tree_ascension.with(|base_ascension| {
            passives_tree_ascension
                .read()
                .ascended_nodes
                .ne(&base_ascension.ascended_nodes)
        });
        let build_changed = town_context
            .passives_tree_build
            .with(|base_build| passives_tree_build.read().iter().ne(base_build.iter()));

        ascension_changed || build_changed
    });

    if !view_only {
        warn_pending_changes_on_close("Passive Skills", open, pending_changes);
    }

    view! {
        <input
            node_ref=ascension_file_input
            type="file"
            accept="application/json"
            on:change=on_ascension_change
            class="hidden"
        />
        <input
            node_ref=build_file_input
            type="file"
            accept="application/json"
            on:change=on_build_change
            class="hidden"
        />
        <MenuPanel open=open always_mounted=true>
            <div class="w-full h-full">
                <MenuCard>
                    <CardHeader title="Passive Skills" on_close=move || open.set(false)>
                        <div class="flex self-end justify-center h-full ml-2 xl:ml-4 gap-2 xl:gap-4 -mb-2 overflow-clip">
                            <TabButton
                                is_active=Signal::derive(move || {
                                    active_tab.get() == PassivesTab::Ascend
                                })
                                on:click=move |_| { active_tab.set(PassivesTab::Ascend) }
                            >
                                <span class="mx-2">"Ascend"</span>
                            </TabButton>
                            <TabButton
                                is_active=Signal::derive(move || {
                                    active_tab.get() == PassivesTab::Build
                                })
                                on:click=move |_| { active_tab.set(PassivesTab::Build) }
                            >
                                <span class="mx-2">"Plan"</span>
                            </TabButton>
                        </div>

                        <div class="flex pl-2 pr-1 xl:pl-4 xl:pr-2">
                            <Input
                                node_ref=search_node_ref
                                id="search_node"
                                input_type="text"
                                placeholder="Search for node..."
                                bind=search_node
                            />
                        </div>

                        <PassiveTreeJsonButtons
                            view_only
                            active_tab
                            passives_tree_ascension
                            passives_tree_build
                            ascension_file_input
                            build_file_input
                            ascension_filename
                            build_filename
                        />

                        <div class="flex-1"></div>

                        {move || match active_tab.get() {
                            PassivesTab::Ascend => {
                                view! {
                                    <AscendPanelHeader
                                        passives_tree_ascension
                                        ascension_cost
                                        invalid_tree
                                        view_only
                                    />
                                }
                                    .into_any()
                            }
                            PassivesTab::Build => {
                                view! {
                                    <BuildPanelHeader passives_tree_build invalid_tree view_only />
                                }
                                    .into_any()
                            }
                        }}

                    </CardHeader>
                    <CardInset pad=false class="relative">
                        <PassiveSkillTree
                            active_tab
                            passives_tree_ascension
                            passives_tree_build
                            tree_connections
                            invalid_nodes
                            search_node
                            ascension_cost
                            view_only
                        />
                    </CardInset>
                </MenuCard>
            </div>
        </MenuPanel>
    }
}

#[component]
fn PassiveTreeJsonButtons(
    view_only: bool,
    active_tab: RwSignal<PassivesTab>,
    passives_tree_ascension: RwSignal<PassivesTreeAscension>,
    passives_tree_build: RwSignal<PurchasedNodes>,
    ascension_file_input: NodeRef<leptos::html::Input>,
    build_file_input: NodeRef<leptos::html::Input>,
    ascension_filename: RwSignal<Option<String>>,
    build_filename: RwSignal<Option<String>>,
) -> impl IntoView {
    let town_context = expect_context::<TownContext>();

    let on_save_tree = move |_| match active_tab.get_untracked() {
        PassivesTab::Ascend => {
            let character_name = town_context.character.read_untracked().name.clone();
            save_json(
                &passives_tree_ascension.get_untracked(),
                &ascension_filename
                    .get_untracked()
                    .unwrap_or(format!("passives_ascension_{character_name}.json")),
            );
        }
        PassivesTab::Build => {
            let character_name = town_context.character.read_untracked().name.clone();
            save_json(
                &passives_tree_build.get_untracked(),
                &build_filename
                    .get_untracked()
                    .unwrap_or(format!("passives_plan_{character_name}.json")),
            );
        }
    };

    let on_load_tree = move |_| match active_tab.get_untracked() {
        PassivesTab::Ascend => {
            if let Some(input) = ascension_file_input.get() {
                input.click();
            }
        }
        PassivesTab::Build => {
            if let Some(input) = build_file_input.get() {
                input.click();
            }
        }
    };

    view! {
        <div class=if view_only {
            "hidden"
        } else {
            "flex items-center gap-2 pl-1 pr-2 xl:pl-2 xl:pr-4"
        }>
            <MenuButton on:click=on_load_tree>"Load"</MenuButton>
            <MenuButton on:click=on_save_tree>"Save"</MenuButton>
        </div>
    }
}

// Ascend Header
// -------------

#[component]
pub fn AscendPanelHeader(
    passives_tree_ascension: RwSignal<PassivesTreeAscension>,
    invalid_tree: Signal<bool>,
    ascension_cost: RwSignal<Finite>,
    #[prop(default = false)] view_only: bool,
) -> impl IntoView {
    let town_context = expect_context::<TownContext>();
    let data_context = expect_context::<DataContext>();

    let reset = move || {
        let mut initial_cost: Finite = Default::default();
        passives_tree_ascension.update(|passives_tree_ascension| {
            *passives_tree_ascension = town_context.passives_tree_ascension.get_untracked();
            passives_tree_ascension.ascended_nodes.retain(|node_id, v| {
                let keep = data_context
                    .passives_tree_specs
                    .read_untracked()
                    .nodes
                    .contains_key(node_id);
                if !keep {
                    initial_cost -= (*v as f64).into();
                }
                keep
            });
        });

        ascension_cost.set(initial_cost.round());
    };

    let has_changed = Memo::new(move |_| {
        town_context.passives_tree_ascension.with(|base_ascension| {
            !passives_tree_ascension
                .read()
                .ascended_nodes
                .eq(&base_ascension.ascended_nodes)
        })
    });

    view! {
        {(!view_only)
            .then(|| {
                view! {
                    <div class="text-sm xl:text-base text-zinc-400 flex items-center gap-2">
                        {move || match invalid_tree.get() {
                            true => {
                                view! {
                                    <span class="text-red-500 font-semibold ml-2">
                                        "Invalid Tree"
                                    </span>
                                }
                                    .into_any()
                            }
                            false => view! { "Cost:" }.into_any(),
                        }} <ShardsCounter w_full=true value=move || ascension_cost.get().into() />
                    </div>

                    <div class="flex-1" />

                    <div class="px-2 xl:px-4 relative z-10 flex items-center gap-2">
                        <RefundAscendButton passives_tree_ascension ascension_cost />
                    </div>

                    <div class="flex-1" />

                    <div class="flex items-center gap-2">
                        <MenuButton
                            on:click=move |_| reset()
                            disabled=Signal::derive(move || !has_changed.get())
                        >
                            "Cancel"
                        </MenuButton>
                        <ConfirmAscendButton
                            passives_tree_ascension
                            invalid_tree
                            ascension_cost
                            has_changed
                        />
                    </div>
                }
            })}
    }
}

#[component]
fn ConfirmAscendButton(
    passives_tree_ascension: RwSignal<PassivesTreeAscension>,
    invalid_tree: Signal<bool>,
    ascension_cost: RwSignal<Finite>,
    has_changed: Memo<bool>,
) -> impl IntoView {
    let backend = expect_context::<BackendClient>();
    let town_context = expect_context::<TownContext>();
    let toaster = expect_context::<Toasts>();

    let do_ascend = Arc::new({
        let character_id = town_context.character.read_untracked().character_id;
        move || {
            spawn_local({
                async move {
                    match backend
                        .post_ascend_passives(&AscendPassivesRequest {
                            character_id,
                            ascended_nodes: passives_tree_ascension
                                .read_untracked()
                                .ascended_nodes
                                .clone(),
                        })
                        .await
                    {
                        Ok(response) => {
                            town_context.character.set(response.character);
                            town_context.passives_tree_ascension.set(response.ascension);
                            ascension_cost.set(Default::default());
                            show_toast(toaster, "Ascension successful!", ToastVariant::Success)
                        }
                        Err(e) => show_toast(
                            toaster,
                            format!("Failed to ascend: {e}"),
                            ToastVariant::Error,
                        ),
                    }
                }
            });
        }
    });

    // let try_ascend = {
    //     let confirm_context = expect_context::<ConfirmContext>();
    //     move |_| {
    //         (confirm_context.confirm)(
    //             format! {"Do you confirm Ascension for {} Power Shards?",ascension_cost.get() },
    //             do_ascend.clone(),
    //         );
    //     }
    // };

    let disabled = Signal::derive(move || !has_changed.get() || invalid_tree.get());

    view! {
        <MenuButton on:click=move |_| do_ascend() disabled=disabled>
            "Confirm"
        </MenuButton>
    }
}

#[component]
fn RefundAscendButton(
    passives_tree_ascension: RwSignal<PassivesTreeAscension>,
    ascension_cost: RwSignal<Finite>,
) -> impl IntoView {
    let backend = expect_context::<BackendClient>();
    let town_context = expect_context::<TownContext>();
    let toaster = expect_context::<Toasts>();
    let do_reset = Arc::new({
        let character_id = town_context.character.read_untracked().character_id;
        move || {
            spawn_local({
                async move {
                    match backend
                        .post_ascend_passives(&AscendPassivesRequest {
                            character_id,
                            ascended_nodes: Default::default(),
                        })
                        .await
                    {
                        Ok(response) => {
                            passives_tree_ascension.set(response.ascension.clone());
                            ascension_cost.set(Default::default());
                            town_context.character.set(response.character);
                            town_context.passives_tree_ascension.set(response.ascension);
                        }
                        Err(e) => show_toast(
                            toaster,
                            format!("Failed to refund: {e}"),
                            ToastVariant::Error,
                        ),
                    }
                }
            });
        }
    });

    let try_reset = {
        let confirm_context = expect_context::<ConfirmContext>();
        move |_| {
            (confirm_context.confirm)(
                "Do you confirm to fully Refund Ascension and reclaim all Power Shards?"
                    .to_string(),
                do_reset.clone(),
            );
        }
    };

    view! { <MenuButton on:click=try_reset>"Refund"</MenuButton> }
}

// Build Header
// -------------

fn max_player_level(town_context: &TownContext) -> u8 {
    let extra_levels = town_context
        .player_benedictions
        .with(|player_benedictions| {
            player_benedictions
                .categories
                .get("max_level")
                .and_then(|benediction| {
                    benediction.purchased_benedictions.get("max_level").copied()
                })
                .unwrap_or_default()
        });
    DEFAULT_MAX_LEVEL.saturating_add(extra_levels.into_inner() as u8)
}

#[component]
pub fn BuildPanelHeader(
    passives_tree_build: RwSignal<PurchasedNodes>,
    invalid_tree: Signal<bool>,
    #[prop(default = false)] view_only: bool,
) -> impl IntoView {
    let town_context = expect_context::<TownContext>();

    let cancel = move || {
        passives_tree_build.set(town_context.passives_tree_build.get());
    };

    let has_changed = Memo::new(move |_| {
        town_context
            .passives_tree_build
            .with(|base_build| passives_tree_build.read().iter().ne(base_build.iter()))
    });

    let max_player_level = Memo::new(move |_| max_player_level(&town_context));

    view! {
        {(!view_only)
            .then(|| {
                view! {
                    <div class="text-sm xl:text-base text-zinc-400 flex items-center gap-1">
                        {move || match invalid_tree.get() {
                            true => {
                                view! {
                                    <span class="text-red-500 font-semibold ml-2">
                                        "Invalid Tree"
                                    </span>
                                }
                                    .into_any()
                            }
                            false => {
                                view! {
                                    "Required Level:"
                                    <NumberInset>
                                        <div class="w-[2ch] font-semibold text-white text-right">
                                            {move || passives_tree_build.read().len() + 1}
                                        </div>
                                    </NumberInset>
                                    "/"
                                    {max_player_level}
                                }
                                    .into_any()
                            }
                        }}
                    </div>

                    <div class="flex-1" />

                    <div class="px-2 xl:px-4 relative z-10 flex items-center gap-2">
                        <ResetBuildButton passives_tree_build />
                    </div>

                    <div class="flex-1" />

                    <div class="flex items-center gap-2">
                        <MenuButton
                            on:click=move |_| cancel()
                            disabled=Signal::derive(move || !has_changed.get())
                        >
                            "Cancel"
                        </MenuButton>
                        <ConfirmBuildButton passives_tree_build invalid_tree has_changed />
                    </div>
                }
            })}
    }
}

#[component]
fn ConfirmBuildButton(
    passives_tree_build: RwSignal<PurchasedNodes>,
    invalid_tree: Signal<bool>,
    has_changed: Memo<bool>,
) -> impl IntoView {
    let do_save = Arc::new({
        let backend = expect_context::<BackendClient>();
        let town_context = expect_context::<TownContext>();
        let toaster = expect_context::<Toasts>();

        let character_id = town_context.character.read_untracked().character_id;
        move || {
            spawn_local({
                async move {
                    match backend
                        .post_save_passives(&SavePassivesRequest {
                            character_id,
                            purchased_nodes: passives_tree_build.get(),
                        })
                        .await
                    {
                        Ok(_) => {
                            town_context
                                .passives_tree_build
                                .set(passives_tree_build.get());
                            show_toast(toaster, "Export successful!", ToastVariant::Success);
                        }
                        Err(e) => show_toast(
                            toaster,
                            format!("Failed to export: {e}"),
                            ToastVariant::Error,
                        ),
                    }
                }
            });
        }
    });

    let try_save = {
        let confirm_context = expect_context::<ConfirmContext>();
        move |_| {
            (confirm_context.confirm)(
                "This will erase your last saved build. Do you confirm saving planned build?"
                    .into(),
                do_save.clone(),
            );
        }
    };

    let disabled = Signal::derive(move || !has_changed.get() || invalid_tree.get());

    view! {
        <MenuButton on:click=try_save disabled=disabled>
            "Confirm"
        </MenuButton>
    }
}

#[component]
fn ResetBuildButton(passives_tree_build: RwSignal<PurchasedNodes>) -> impl IntoView {
    let redo_stack = RwSignal::new(Vec::new());

    let undo = move |_| {
        if let Some(node_id) = passives_tree_build.write().pop() {
            redo_stack.write().push(node_id);
        }
    };

    let disable_undo = Signal::derive(move || passives_tree_build.read().is_empty());

    let redo = move |_| {
        if let Some(node_id) = redo_stack.write().pop() {
            passives_tree_build.write().insert(node_id);
        }
    };

    let disable_redo = Signal::derive(move || redo_stack.read().is_empty());

    let reset = move |_| {
        passives_tree_build.set(Default::default());
        redo_stack.set(Default::default());
    };

    view! {
        <MenuButton on:click=undo disabled=disable_undo>
            "Undo"
        </MenuButton>
        <MenuButton on:click=redo disabled=disable_redo>
            "Redo"
        </MenuButton>
        <MenuButton on:click=reset>"Reset"</MenuButton>
    }
}

// Tree (shared for performances)
// ------------------------------

#[component]
fn PassiveSkillTree(
    active_tab: RwSignal<PassivesTab>,
    search_node: RwSignal<Option<String>>,
    passives_tree_ascension: RwSignal<PassivesTreeAscension>,
    passives_tree_build: RwSignal<PurchasedNodes>,
    tree_connections: Memo<TreeConnections>,
    invalid_nodes: Signal<HashSet<PassiveNodeId>>,
    ascension_cost: RwSignal<Finite>,
    view_only: bool,
) -> impl IntoView {
    let town_context = expect_context::<TownContext>();
    let data_context = expect_context::<DataContext>();
    let backend = expect_context::<BackendClient>();
    let toaster = expect_context::<Toasts>();

    let character_id = town_context.character.read_untracked().character_id;

    let purchased_nodes = Memo::new(move |_| {
        let mut purchased_nodes = passives_tree_build.get();
        for (_, item) in town_context.inventory.read().equipped_items() {
            for effect in item
                .affixes
                .iter()
                .flat_map(|affix| &affix.effects)
                .filter(|effect| effect.scope == AffixEffectScope::Global)
            {
                if let StatType::AllocatePassive(node_id) = &effect.stat_effect.stat {
                    purchased_nodes.insert(*node_id);
                }
            }
        }
        purchased_nodes
    });

    let points_available = Memo::new(move |_| {
        if view_only {
            0.0.into()
        } else {
            (town_context.character.read().resource_shards.get() - ascension_cost.get().get())
                .round()
                .into()
        }
    });

    let selected_socket_node = RwSignal::new(None);

    Effect::new(move || {
        if let Some(item_index) = town_context.selected_item_index.get()
            && let Some(passive_node_id) = selected_socket_node.get_untracked()
        {
            selected_socket_node.set(None);
            town_context.selected_item_index.set(None);
            town_context.spawn_inventory_request({
                async move {
                    match backend
                        .post_socket_passive(&SocketPassiveRequest {
                            character_id,
                            passive_node_id,
                            item_index: Some(item_index),
                        })
                        .await
                    {
                        Ok(response) => {
                            passives_tree_ascension.write().socketed_nodes =
                                response.ascension.socketed_nodes.clone();
                            town_context.passives_tree_ascension.set(response.ascension);
                            town_context.inventory.set(response.inventory);
                        }
                        Err(e) => show_toast(
                            toaster,
                            format!("Failed to socket: {e}"),
                            ToastVariant::Error,
                        ),
                    }
                }
            });
        }
    });

    let derived_passives_tree_specs = Memo::new(move |_| {
        let mut passives_tree_specs = data_context.passives_tree_specs.get();
        for (node_id, item_specs) in passives_tree_ascension.read().socketed_nodes.iter() {
            let item_base = data_context.get_item_base(item_specs);
            let node_specs = passives_tree_specs.nodes.entry(*node_id).or_default();
            node_specs.effects =
                (&aggregate_effects(&item_specs.affixes, AffixEffectScope::Global, false)).into();
            node_specs.triggers = item_base.triggers.clone();
        }
        passives_tree_specs
    });

    view! {
        <PassiveSkillStats
            passives_tree_specs=derived_passives_tree_specs
            passives_tree_ascension=passives_tree_ascension
            purchased_nodes
        />
        <PassiveTreeCanvas glow_allocated=Signal::derive(move || {
            active_tab.get() == PassivesTab::Build
        })>
            <For
                each=move || {
                    data_context.passives_tree_specs.read().connections.clone().into_iter()
                }
                key=|conn| (conn.from, conn.to)
                let(conn)
            >
                <AscendConnection
                    connection=conn
                    passives_tree_specs=data_context.passives_tree_specs
                    passives_tree_ascension
                    passives_tree_build
                    active_tab
                />
            </For>
            <For
                each=move || { data_context.passives_tree_specs.read().nodes.clone().into_iter() }
                key=|(id, _)| *id
                let((id, node))
            >
                <AscendNode
                    node_id=id
                    node_specs=node
                    points_available
                    ascension_cost
                    passives_tree_ascension
                    passives_tree_build
                    tree_connections
                    invalid_nodes
                    selected_socket_node
                    active_tab
                    search_node
                    purchased_nodes
                    view_only
                />
            </For>
        </PassiveTreeCanvas>
    }
}

#[component]
fn AscendNode(
    node_id: PassiveNodeId,
    node_specs: PassiveNodeSpecs,
    points_available: Memo<NonNegative>,
    ascension_cost: RwSignal<Finite>,
    active_tab: RwSignal<PassivesTab>,
    selected_socket_node: RwSignal<Option<PassiveNodeId>>,
    search_node: RwSignal<Option<String>>,
    passives_tree_ascension: RwSignal<PassivesTreeAscension>,
    passives_tree_build: RwSignal<PurchasedNodes>,
    #[prop(into)] purchased_nodes: Signal<PurchasedNodes>,
    tree_connections: Memo<TreeConnections>,
    invalid_nodes: Signal<HashSet<PassiveNodeId>>,
    view_only: bool,
) -> impl IntoView {
    let town_context: TownContext = expect_context();
    let data_context: DataContext = expect_context();
    let backend: BackendClient = expect_context();
    let toaster: Toasts = expect_context();
    let events_context: EventsContext = expect_context();

    let socket = Memo::new(move |_| match active_tab.get() {
        PassivesTab::Ascend => passives_tree_ascension
            .read()
            .socketed_nodes
            .get(&node_id)
            .cloned(),
        PassivesTab::Build => town_context
            .passives_tree_ascension
            .read()
            .socketed_nodes
            .get(&node_id)
            .cloned(),
    });

    let derived_node_specs = Memo::new({
        let node_specs = node_specs.clone();
        move |_| {
            if let Some(item_specs) = socket.get() {
                let item_base = data_context.get_item_base(&item_specs);
                let mut node_specs = node_specs.clone();
                node_specs.icon = item_base.icon.clone();
                node_specs.effects =
                    (&aggregate_effects(&item_specs.affixes, AffixEffectScope::Global, false))
                        .into(); // TODO: Better copy, don't aggregate?
                node_specs.triggers = item_base.triggers.clone();
                node_specs.root_node |= item_specs
                    .rune_specs
                    .as_ref()
                    .map(|rune_specs| rune_specs.root_node)
                    .unwrap_or_default();
                node_specs
            } else {
                node_specs.clone()
            }
        }
    });

    let node_level = Memo::new(move |_| match active_tab.get() {
        PassivesTab::Ascend => passives_tree_ascension
            .read()
            .ascended_nodes
            .get(&node_id)
            .copied()
            .unwrap_or_default(),
        PassivesTab::Build => town_context
            .passives_tree_ascension
            .read()
            .ascended_nodes
            .get(&node_id)
            .copied()
            .unwrap_or_default(),
    });

    let max_node_level = if node_specs.upgrade_effects.is_empty() {
        node_specs.locked as u8
    } else {
        node_specs.max_upgrade_level.unwrap_or(u8::MAX)
    };

    let max_upgrade_level = Memo::new(move |_| {
        let max_connection_level = match active_tab.get() {
            PassivesTab::Ascend => {
                if node_specs.root_node {
                    u8::MAX
                } else {
                    tree_connections
                        .read()
                        .get(&node_id)
                        .and_then(|tree_connections| {
                            tree_connections
                                .iter()
                                .map(|connected_node_id| {
                                    passives_tree_ascension
                                        .read()
                                        .ascended_nodes
                                        .get(connected_node_id)
                                        .copied()
                                        .unwrap_or_default()
                                })
                                .max()
                        })
                        .unwrap_or_default()
                }
            }
            PassivesTab::Build => {
                if (derived_node_specs.read().locked && node_level.get() == 0)
                    || (passives_tree_build.read().len() + 1
                        >= usize::from(max_player_level(&town_context)))
                {
                    0
                } else if derived_node_specs.read().root_node {
                    1
                } else {
                    tree_connections
                        .read()
                        .get(&node_id)
                        .map(|tree_connections| {
                            tree_connections.iter().any(|connected_node_id| {
                                passives_tree_build.read().contains(connected_node_id)
                            }) as u8
                        })
                        .unwrap_or_default()
                }
            }
        };

        max_node_level.min(max_connection_level)
    });

    let is_invalid = Memo::new(move |_| invalid_nodes.read().contains(&node_id));

    let node_status = Memo::new({
        let node_specs = node_specs.clone();
        move |_| {
            if is_invalid.get() {
                return NodeStatus {
                    purchase_status: PurchaseStatus::Purchased,
                    meta_status: MetaStatus::Locked,
                };
            }

            let meta_status = if node_level.get() > 0 {
                MetaStatus::Ascended
            } else if node_specs.locked {
                MetaStatus::Locked
            } else {
                MetaStatus::Normal
            };

            let purchase_status = match active_tab.get() {
                PassivesTab::Ascend => {
                    let upgradable = max_upgrade_level.get() > node_level.get();

                    if (view_only || (node_level.get() == max_node_level && !node_specs.socket))
                        && node_level.get() > 0
                    {
                        PurchaseStatus::Purchased
                    } else if (points_available.get().get()
                        >= node_specs.next_ascend_cost(node_level.get()) as f64
                        && upgradable)
                        || (node_specs.socket && (!node_specs.locked || node_level.get() > 0))
                    {
                        PurchaseStatus::Purchaseable
                    } else {
                        PurchaseStatus::Inactive
                    }
                }
                PassivesTab::Build => {
                    if purchased_nodes.read().contains(&node_id) {
                        PurchaseStatus::Purchased
                    } else if !view_only && max_upgrade_level.get() > 0 {
                        PurchaseStatus::Purchaseable
                    } else {
                        PurchaseStatus::Inactive
                    }
                }
            };
            NodeStatus {
                purchase_status,
                meta_status,
            }
        }
    });

    let purchase = {
        let node_specs = node_specs.clone();
        move || match active_tab.get() {
            PassivesTab::Ascend => {
                if node_specs.socket && (!node_specs.locked || node_level.get() > 0) {
                    selected_socket_node.set(Some(node_id));
                    town_context.selected_item_index.set(None);
                    town_context.equip_filter.set(InventoryEquipFilter::Rune);
                    town_context.open_inventory.set(true);
                } else {
                    let current_level = node_level.get_untracked();
                    let mut target_level = current_level;
                    let mut level_limit = max_upgrade_level.get_untracked();
                    if !events_context.key_pressed(Key::Ctrl) {
                        level_limit = level_limit.min(current_level.saturating_add(1));
                    } else if !node_specs.root_node {
                        // Raise this node provisionally so only the rest of the path can cap it.
                        let specs = data_context.passives_tree_specs.read_untracked();
                        let connections = tree_connections.read_untracked();
                        let ascension = passives_tree_ascension.read_untracked();
                        let reachable_levels =
                            propagate_ascension_levels(&specs, &connections, |id| {
                                if id == &node_id {
                                    level_limit
                                } else {
                                    ascension
                                        .ascended_nodes
                                        .get(id)
                                        .copied()
                                        .unwrap_or_default()
                                }
                            });
                        level_limit = reachable_levels.get(&node_id).copied().unwrap_or_default();
                    }

                    let available_shards = points_available.get_untracked().get();
                    let mut cost = 0;
                    while target_level < level_limit {
                        let next_cost = node_specs.next_ascend_cost(target_level);
                        if f64::from(cost + next_cost) > available_shards {
                            break;
                        }
                        cost += next_cost;
                        target_level += 1;
                    }

                    if target_level > current_level {
                        passives_tree_ascension
                            .write()
                            .ascended_nodes
                            .insert(node_id, target_level);
                        ascension_cost
                            .update(|ascension_cost| *ascension_cost += f64::from(cost).into());
                    }
                }
            }
            PassivesTab::Build => {
                passives_tree_build.write().insert(node_id);
            }
        }
    };

    let refund = {
        let character_id = town_context.character.read_untracked().character_id;
        move || {
            if view_only {
                return;
            }

            if let PassivesTab::Build = active_tab.get() {
            } else if passives_tree_ascension
                .read_untracked()
                .socketed_nodes
                .contains_key(&node_id)
            {
                town_context.spawn_inventory_request({
                    async move {
                        match backend
                            .post_socket_passive(&SocketPassiveRequest {
                                character_id,
                                passive_node_id: node_id,
                                item_index: None,
                            })
                            .await
                        {
                            Ok(response) => {
                                passives_tree_ascension.write().socketed_nodes =
                                    response.ascension.socketed_nodes.clone();
                                town_context.passives_tree_ascension.set(response.ascension);
                                town_context.inventory.set(response.inventory);
                            }
                            Err(e) => show_toast(
                                toaster,
                                format!("Failed to socket: {e}"),
                                ToastVariant::Error,
                            ),
                        }
                    }
                });
            } else {
                passives_tree_ascension.update(|passives_tree_ascension| {
                    let entry = passives_tree_ascension
                        .ascended_nodes
                        .entry(node_id)
                        .or_default();
                    if *entry > 0 {
                        *entry = entry.saturating_sub(1);
                        ascension_cost.update(|ascension_cost| {
                            *ascension_cost -= (node_specs.next_ascend_cost(*entry) as f64).into()
                        });
                    }
                });
            }
        }
    };

    view! {
        <Node
            node_id
            node_specs=derived_node_specs
            node_status
            node_level
            on_click=purchase
            on_right_click=refund
            show_upgrade=true
            show_upgrade_count=Signal::derive(move || active_tab.get() == PassivesTab::Ascend)
            socketable=true
            search_node
        />
    }
}

#[component]
fn AscendConnection(
    connection: PassiveConnection,
    active_tab: RwSignal<PassivesTab>,
    passives_tree_specs: RwSignal<PassivesTreeSpecs>,
    passives_tree_ascension: RwSignal<PassivesTreeAscension>,
    passives_tree_build: RwSignal<PurchasedNodes>,
) -> impl IntoView {
    let town_context: TownContext = expect_context();

    let amount_connections = Memo::new(move |_| match active_tab.get() {
        PassivesTab::Ascend => passives_tree_ascension.with(|passives_tree_ascension| {
            passives_tree_ascension
                .ascended_nodes
                .get(&connection.from)
                .map(|x| (*x > 0) as usize)
                .unwrap_or_default()
                + passives_tree_ascension
                    .ascended_nodes
                    .get(&connection.to)
                    .map(|x| (*x > 0) as usize)
                    .unwrap_or_default()
        }),
        PassivesTab::Build => {
            passives_tree_build.read().contains(&connection.from) as usize
                + passives_tree_build.read().contains(&connection.to) as usize
        }
    });

    let node_levels = Memo::new(move |_| match active_tab.get() {
        PassivesTab::Ascend => passives_tree_ascension.with(|passives_tree_ascension| {
            (
                passives_tree_ascension
                    .ascended_nodes
                    .get(&connection.from)
                    .cloned()
                    .unwrap_or_default(),
                passives_tree_ascension
                    .ascended_nodes
                    .get(&connection.to)
                    .cloned()
                    .unwrap_or_default(),
            )
        }),
        PassivesTab::Build => (
            town_context
                .passives_tree_ascension
                .read()
                .ascended_nodes
                .get(&connection.from)
                .cloned()
                .unwrap_or_default(),
            town_context
                .passives_tree_ascension
                .read()
                .ascended_nodes
                .get(&connection.to)
                .cloned()
                .unwrap_or_default(),
        ),
    });

    view! { <Connection connection passives_tree_specs amount_connections node_levels /> }
}

fn compute_connections(passives_tree_specs: &PassivesTreeSpecs) -> TreeConnections {
    passives_tree_specs
        .connections
        .iter()
        .fold(HashMap::new(), |mut acc, connection| {
            acc.entry(connection.from)
                .or_default()
                .insert(connection.to);
            acc.entry(connection.to)
                .or_default()
                .insert(connection.from);
            acc
        })
}

fn compute_ascension_cost_delta(
    passives_tree_specs: &PassivesTreeSpecs,
    base_ascension: &PassivesTreeAscension,
    target_ascension: &PassivesTreeAscension,
) -> Finite {
    let node_ids = base_ascension
        .ascended_nodes
        .keys()
        .chain(target_ascension.ascended_nodes.keys())
        .copied()
        .collect::<HashSet<_>>();

    node_ids
        .iter()
        .filter_map(|node_id| {
            passives_tree_specs.nodes.get(node_id).map(|node_specs| {
                let base_level = base_ascension
                    .ascended_nodes
                    .get(node_id)
                    .copied()
                    .unwrap_or_default();
                let target_level = target_ascension
                    .ascended_nodes
                    .get(node_id)
                    .copied()
                    .unwrap_or_default();

                node_specs.total_ascend_cost(target_level) as f64
                    - node_specs.total_ascend_cost(base_level) as f64
            })
        })
        .sum::<f64>()
        .round()
        .into()
}

fn validate_ascension(
    passives_tree_specs: &PassivesTreeSpecs,
    passives_tree_ascension: &PassivesTreeAscension,
    tree_connections: &TreeConnections,
) -> HashSet<PassiveNodeId> {
    let propagated_tree =
        propagate_ascension_levels(passives_tree_specs, tree_connections, |node_id| {
            passives_tree_ascension
                .ascended_nodes
                .get(node_id)
                .copied()
                .unwrap_or_default()
        });

    passives_tree_ascension.ascended_nodes.iter().fold(
        HashSet::new(),
        |mut acc, (node_id, node_level)| {
            if propagated_tree.get(node_id).copied().unwrap_or_default() < *node_level {
                acc.insert(*node_id);
            }
            acc
        },
    )
}

fn propagate_ascension_levels(
    passives_tree_specs: &PassivesTreeSpecs,
    tree_connections: &TreeConnections,
    node_level: impl Fn(&PassiveNodeId) -> u8,
) -> HashMap<PassiveNodeId, u8> {
    let mut propagated_tree = HashMap::new();

    let mut queue: VecDeque<(PassiveNodeId, u8)> = passives_tree_specs
        .nodes
        .iter()
        .filter(|(_, node_specs)| node_specs.root_node)
        .map(|(node_id, _)| (*node_id, node_level(node_id)))
        .collect();

    while let Some((node_id, level)) = queue.pop_front() {
        let level = node_level(&node_id).min(level);

        let entry = propagated_tree.entry(node_id).or_default();
        if level <= *entry {
            continue;
        }
        *entry = level;

        if let Some(connections) = tree_connections.get(&node_id) {
            for connection in connections.iter() {
                queue.push_back((*connection, level));
            }
        }
    }

    propagated_tree
}

fn validate_build(
    passives_tree_specs: &PassivesTreeSpecs,
    passives_tree_ascension: &PassivesTreeAscension,
    tree_connections: &TreeConnections,
    passives_tree_build: &PurchasedNodes,
) -> HashSet<PassiveNodeId> {
    let mut invalid_nodes = HashSet::new();
    let mut allocated_nodes = HashSet::new();

    for node_step in passives_tree_build.iter() {
        let invalid = if passives_tree_specs
            .nodes
            .get(node_step)
            .map(|node_specs| node_specs.root_node)
            .unwrap_or_default()
            || passives_tree_ascension
                .socketed_nodes
                .get(node_step)
                .and_then(|item_specs| {
                    item_specs
                        .rune_specs
                        .as_ref()
                        .map(|rune_specs| rune_specs.root_node)
                })
                .unwrap_or_default()
        {
            false
        } else {
            tree_connections
                .get(node_step)
                .map(|connections| connections.is_disjoint(&allocated_nodes))
                .unwrap_or_default()
        };

        if invalid {
            invalid_nodes.insert(*node_step);
        }

        allocated_nodes.insert(*node_step);
    }

    invalid_nodes
}
