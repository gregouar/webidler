mod canvas;
mod painter;
mod tiles;

pub use canvas::{Connection, Node, PassiveTreeCanvas};

use itertools::Itertools;
use leptos::{html::*, prelude::*};

use std::sync::Arc;

use shared::data::passive::{
    self, PassiveNodeSpecs, PassivesTreeAscension, PassivesTreeSpecs, PurchasedNodes,
};

use crate::components::{
    settings::{GraphicsQuality, SettingsContext},
    shared::tooltips::{
        effects_tooltip::{self, formatted_effects_list},
        frame::{TooltipFrame, TooltipFramePalette},
        trigger_tooltip::{self, format_trigger},
    },
    ui::{Separator, card::CardInsetTitle},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PurchaseStatus {
    #[default]
    Inactive,
    Purchaseable,
    Purchased,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MetaStatus {
    #[default]
    Normal,
    Locked,
    Ascended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct NodeStatus {
    pub purchase_status: PurchaseStatus,
    pub meta_status: MetaStatus,
}

pub fn node_meta_status(
    node_level: u8,
    locked: bool,
    // max_upgrade_level: Option<u8>,
) -> MetaStatus {
    if node_level > 0 {
        // if locked && node_level == 1 && max_upgrade_level.unwrap_or_default() > 0 {
        //     MetaStatus::Normal
        // } else {
        //     MetaStatus::Ascended
        // }
        MetaStatus::Ascended
    } else if locked {
        MetaStatus::Locked
    } else {
        MetaStatus::Normal
    }
}

fn status_color(purchase_status: PurchaseStatus, meta_status: MetaStatus) -> &'static str {
    match (purchase_status, meta_status) {
        (PurchaseStatus::Inactive, MetaStatus::Normal) => "gray",
        (PurchaseStatus::Purchaseable, MetaStatus::Normal) => "darkgoldenrod",
        (PurchaseStatus::Purchased, MetaStatus::Normal) => "gold",

        (PurchaseStatus::Inactive, MetaStatus::Ascended) => "teal",
        (PurchaseStatus::Purchaseable, MetaStatus::Ascended) => "darkcyan",
        (PurchaseStatus::Purchased, MetaStatus::Ascended) => "cyan",

        (PurchaseStatus::Inactive, MetaStatus::Locked) => "#69272a",
        (_, MetaStatus::Locked) => "red",
    }
}

#[component]
pub fn NodeTooltip(
    node_specs: Arc<PassiveNodeSpecs>,
    node_level: Memo<u8>,
    show_upgrade: bool,
    socketable: bool,
) -> impl IntoView {
    let palette = TooltipFramePalette {
        border_class: "border-teal-700/90",
        inner_border_class: "border-teal-200/10",
        shine_color: "rgba(153,244,234,0.35)",
    };

    view! {
        <TooltipFrame palette class="max-w-xs">
            <NodeTooltipContent node_specs node_level show_upgrade socketable />
        </TooltipFrame>
    }
}

#[component]
pub fn NodeTooltipContent(
    node_specs: Arc<PassiveNodeSpecs>,
    node_level: Memo<u8>,
    show_upgrade: bool,
    socketable: bool,
) -> impl IntoView {
    let node_level = move || node_level.try_get().unwrap_or_default();

    let effects_text = {
        let node_specs = node_specs.clone();
        move || formatted_effects_list((&node_specs.aggregate_effects(node_level())).into())
    };

    let node_specs_locked = node_specs.locked;
    let max_upgrade_level = node_specs.max_upgrade_level;
    // let triggers_text: Vec<_> = node_specs.triggers.iter().map(|trigger| view! { <li class="text-blue-400 text-sm ">{trigger.description.clone()}</li> }).collect();
    let triggers_text: Vec<_> = node_specs
        .triggers
        .clone()
        .into_iter()
        .map(|trigger| format_trigger(trigger, false, None, None))
        .collect();

    let is_locked = move || node_specs_locked && node_level() == 0;

    let starting_node_text = (node_specs.root_node).then(|| {
        view! {
            <ul class="list-none xl:space-y-1">
                <li class="text-zinc-400 text-sm ">"Root Node"</li>
            </ul>
            <Separator />
        }
    });
    let locked_text = {
        let node_specs = node_specs.clone();
        move || {
            is_locked().then(|| {
                view! {
                    <Separator />
                    <ul class="list-none xl:space-y-1">
                        <li class="text-sm text-zinc-400">
                            <span class="text-red-500">"Locked"</span>
                            {show_upgrade
                                .then(|| {
                                    view! {
                                        " | Unlock Cost: "
                                        <span class="text-cyan-300">
                                            <span class="font-semibold">
                                                {node_specs.next_ascend_cost(node_level())}
                                            </span>
                                            " Power Shard(s)"
                                        </span>
                                    }
                                })}
                        </li>
                    </ul>
                }
            })
        }
    };

    let socket_text = {
        (node_specs.socket).then(|| {
            view! {
                {(node_specs.effects.is_empty() && node_specs.triggers.is_empty())
                    .then(|| {
                        view! {
                            <ul class="list-none xl:space-y-1">
                                <li class="text-sm text-zinc-400  italic">"Empty"</li>
                            </ul>
                        }
                    })}
                <Separator />
                <ul>
                    <li class="text-sm text-zinc-400 ">
                        {if socketable { "Click to Socket Rune" } else { "Socket Rune in Town" }}
                    </li>
                </ul>
            }
            .into_any()
        })
    };

    let upgrade_text = {
        let node_specs = node_specs.clone();
        move || {
            if is_locked() && !show_upgrade {
                Some(
                    view! {
                        <Separator />
                        <ul>
                            <li>
                                <span class="text-sm text-zinc-400 ">
                                    "Ascend in Town to Unlock"
                                </span>
                            </li>
                        </ul>
                    }
                    .into_any(),
                )
            } else if !show_upgrade && node_level() > 0 && !node_specs.upgrade_effects.is_empty() {
                Some(
                    view! {
                        <Separator />
                        <p class="text-xs xl:text-sm text-zinc-400 ">
                            "Ascended Level: " <span class="text-white">{node_level}</span>
                            {max_upgrade_level
                                .map(|max_upgrade_level| format!("/{}", max_upgrade_level))
                                .unwrap_or_default()}
                        </p>
                    }
                    .into_any(),
                )
            } else if show_upgrade && !node_specs.upgrade_effects.is_empty() {
                let max_level = node_level() >= max_upgrade_level.unwrap_or(u8::MAX);
                Some(
                    view! {
                        <Separator />
                        <p class="text-xs xl:text-sm text-zinc-400 ">
                            "Level: " <span class="text-white">{node_level}</span>
                            {max_upgrade_level
                                .map(|max_upgrade_level| format!("/{}", max_upgrade_level))
                                .unwrap_or_default()}
                            {if max_level {
                                view! {
                                    " | "
                                    <span class="text-cyan-300">"Ascended"</span>
                                }
                                    .into_any()
                            } else {
                                view! {
                                    " | Ascend Cost: "
                                    <span class="text-cyan-300">
                                        <span class="font-semibold">
                                            {node_specs.next_ascend_cost(node_level())}
                                        </span>
                                        " Power Shard(s)"
                                    </span>
                                }
                                    .into_any()
                            }}
                        </p>
                        {(!max_level)
                            .then(|| {
                                view! {
                                    <Separator />
                                    <ul class="text-xs xl:text-sm">
                                        <li>
                                            <span class="text-zinc-400 ">"Ascend to get:"</span>
                                        </li>
                                        {effects_tooltip::formatted_effects_list(
                                            node_specs.upgrade_effects.clone(),
                                        )}
                                    </ul>
                                }
                            })}
                    }
                    .into_any(),
                )
            } else {
                None
            }
        }
    };

    view! {
        <strong class="text-sm xl:text-base font-bold text-teal-300 font-display text-shadow-md/80">
            <ul class="list-none xl:space-y-1 mb-2">
                <li class=" whitespace-pre-line">{node_specs.name.clone()}</li>
            </ul>
        </strong>
        <Separator />
        {starting_node_text}
        <ul class="list-none xl:space-y-1 text-xs xl:text-sm">{effects_text}{triggers_text}</ul>
        {socket_text}
        {locked_text}
        {upgrade_text}
    }
}

pub fn node_text(node_specs: &PassiveNodeSpecs) -> String {
    format!(
        "{} {} {}",
        node_specs.name,
        node_specs
            .effects
            .iter()
            .map(effects_tooltip::format_stat)
            .join(" "),
        node_specs
            .triggers
            .iter()
            .cloned()
            .map(trigger_tooltip::trigger_text)
            .join(" ")
    )
}

#[component]
pub fn PassiveSkillStats(
    #[prop(into)] passives_tree_specs: Signal<PassivesTreeSpecs>,
    #[prop(into)] passives_tree_ascension: Signal<PassivesTreeAscension>,
    #[prop(into)] purchased_nodes: Signal<PurchasedNodes>,
) -> impl IntoView {
    let settings: SettingsContext = expect_context();
    let stats = Memo::new(move |_| {
        let Some(passives_tree_specs) = passives_tree_specs.try_get() else {
            return Default::default();
        };
        let Some(passives_tree_ascension) = passives_tree_ascension.try_get() else {
            return Default::default();
        };
        let Some(purchased_nodes) = purchased_nodes.try_get() else {
            return Default::default();
        };

        passive::generate_effects_map_from_passives(
            &passives_tree_specs,
            &passives_tree_ascension,
            &purchased_nodes,
        )
    });

    let wide_viewport = window()
        .inner_width()
        .ok()
        .and_then(|width| width.as_f64())
        .is_none_or(|width| width >= 640.0);
    let (panel_open, set_panel_open) = signal(wide_viewport);

    view! {
        <div class=move || {
            format!(
                "absolute left-0 top-0 h-full z-10
                transition-transform duration-300 ease-in-out {}",
                if panel_open.get() { "translate-x-0" } else { "-translate-x-full" },
            )
        }>
            <div class=move || {
                format!(
                    "h-full w-xs max-w-[calc(100vw-3rem)] xl:w-md overflow-y-auto p-2 xl:p-3 border-r {} {} {}",
                    match settings.graphics_quality() {
                        GraphicsQuality::High => "border-[#5a4a30]/70",
                        GraphicsQuality::Medium => "border-[#5a4a30]/70",
                        GraphicsQuality::Low => "border-[#54462f]/80",
                    },
                    match settings.graphics_quality() {
                        GraphicsQuality::High => {
                            "bg-[linear-gradient(180deg,rgba(226,193,122,0.04),rgba(0,0,0,0.02)_24%,rgba(0,0,0,0.14)_100%),linear-gradient(180deg,rgba(19,19,23,0.98),rgba(10,10,12,1))]"
                        }
                        GraphicsQuality::Medium => {
                            "bg-[linear-gradient(180deg,rgba(204,172,105,0.035),rgba(0,0,0,0.02)_24%,rgba(0,0,0,0.12)_100%),linear-gradient(180deg,rgba(19,19,23,0.98),rgba(10,10,12,1))]"
                        }
                        GraphicsQuality::Low => {
                            "bg-[linear-gradient(180deg,rgba(174,145,88,0.03),rgba(0,0,0,0.03)_26%,rgba(0,0,0,0.1)_100%),linear-gradient(180deg,rgba(20,20,24,0.98),rgba(11,11,13,1))]"
                        }
                    },
                    if settings.graphics_quality() == GraphicsQuality::High {
                        "shadow-[inset_0_1px_0_rgba(255,255,255,0.03),inset_-1px_0_0_rgba(0,0,0,0.35)]"
                    } else {
                        ""
                    },
                )
            }>
                <Show when=move || settings.graphics_quality() != GraphicsQuality::Low>
                    <div class="pointer-events-none absolute inset-[1px] border-r border-white/5"></div>
                </Show>

                <CardInsetTitle>"Total Effects"</CardInsetTitle>

                <ul class="list-none xl:space-y-1 text-xs xl:text-sm">
                    {move || {
                        let stats = stats.with(|stats| stats.into());
                        effects_tooltip::formatted_effects_list(stats)
                    }}
                </ul>

                {move || {
                    let Some(purchased_nodes) = purchased_nodes.try_get() else {
                        return Vec::new();
                    };
                    let Some(passives_tree_specs) = passives_tree_specs.try_get() else {
                        return Vec::new();
                    };
                    passives_tree_specs
                        .nodes
                        .iter()
                        .filter(|(node_id, _)| purchased_nodes.contains(*node_id))
                        .flat_map(|(_, node_specs)| node_specs.triggers.iter())
                        .cloned()
                        .map(|trigger_specs| {

                            view! {
                                <div class="pb-2 list-none">
                                    <Separator />
                                    {trigger_tooltip::format_trigger(
                                        trigger_specs,
                                        false,
                                        None,
                                        None,
                                    )}
                                </div>
                            }
                        })
                        .collect::<Vec<_>>()
                }}
            </div>

            <button
                aria-label="Toggle total passive effects"
                aria-expanded=move || panel_open.get().to_string()
                class=move || {
                    format!(
                        "absolute top-1/2 right-0 -translate-y-1/2 translate-x-full
                        rounded-r-[7px] flex items-center justify-center
                        w-7 h-18 font-extrabold text-stone-200 text-shadow shadow-black/80
                        border border-l-0 active:brightness-90 {} {}",
                        match settings.graphics_quality() {
                            GraphicsQuality::High => "border-[#5a4a30]/75",
                            GraphicsQuality::Medium => "border-[#5a4a30]/75",
                            GraphicsQuality::Low => "border-[#54462f]/80",
                        },
                        match settings.graphics_quality() {
                            GraphicsQuality::High => {
                                "bg-[linear-gradient(180deg,rgba(214,177,102,0.08),rgba(0,0,0,0.14)),linear-gradient(180deg,rgba(39,38,44,0.98),rgba(18,18,22,1))] shadow-[0_4px_10px_rgba(0,0,0,0.28),inset_0_1px_0_rgba(236,210,148,0.12),inset_0_-1px_0_rgba(0,0,0,0.35)] hover:text-[#f1e4c4] hover:border-[#7b6440]"
                            }
                            GraphicsQuality::Medium => {
                                "bg-[linear-gradient(180deg,rgba(199,166,101,0.06),rgba(0,0,0,0.12)),linear-gradient(180deg,rgba(39,38,44,0.98),rgba(18,18,22,1))] hover:text-[#f1e4c4] hover:border-[#7b6440]"
                            }
                            GraphicsQuality::Low => {
                                "bg-[linear-gradient(180deg,rgba(174,145,88,0.05),rgba(0,0,0,0.1)),linear-gradient(180deg,rgba(37,36,42,0.99),rgba(18,18,22,1))] hover:text-[#e8d8b0] hover:border-[#6d5a3c]"
                            }
                        },
                    )
                }
                on:click=move |_| {
                    set_panel_open.update(|v| *v = !*v);
                }
            >
                {move || if panel_open.get() { "<" } else { ">" }}
            </button>
        </div>
    }
}
