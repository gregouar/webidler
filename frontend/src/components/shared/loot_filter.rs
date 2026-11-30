use codee::string::JsonSerdeCodec;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use strum::IntoEnumIterator;
use uuid::Uuid;

use leptos::{html::*, prelude::*};
use leptos_use_storage::use_local_storage;

use shared::{
    data::{
        area::AreaLevel,
        item::{BaseItemId, ItemCategory, ItemRarity},
        market::{AFFIX_FILTERS_AMOUNT, MarketAffixFilter, STAT_FILTERS_AMOUNT},
        modifier::Modifier,
        stat_effect::StatType,
        user::UserCharacterId,
    },
    types::ItemName,
};

use crate::components::{
    data_context::DataContext,
    shared::{
        affix_filters::AffixFilters,
        inventory::loot_filter_category_to_str,
        item_filters::item_name_options,
        stat_filters::{StatFilterSignals, StatFilters},
    },
    town::panels::market::item_rarity_str,
    ui::{
        buttons::{FancyButton, MenuButton, Toggle},
        card::{CardHeader, CardInset, MenuCard},
        checkbox::Checkbox,
        confirm::ConfirmContext,
        dropdown::{DropdownMenu, SearchableDropdownMenu},
        input::ValidatedInput,
        list_row::MenuListRow,
        menu_panel::MenuPanel,
        tooltip::{StaticTooltip, StaticTooltipPosition},
    },
    utils::file_loader::{save_json, use_json_loader},
};

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct LootFilter {
    pub rules: IndexMap<Uuid, FilterRule>,

    #[serde(default)]
    pub immediate_mode: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, Default, Hash, PartialEq, Eq)]
pub enum FilterRuleType {
    #[default]
    Pickup,
    Sell,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct FilterRule {
    pub rule_type: FilterRuleType,
    pub rule_name: String,

    pub enabled: bool,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_name: Option<ItemName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_level: Option<AreaLevel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub req_item_level: Option<AreaLevel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub req_affix_level: Option<AreaLevel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_power_shard_level: Option<AreaLevel>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_rarity: Option<ItemRarity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_category: Option<ItemCategory>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_damages: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_damage_physical: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_damage_fire: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_damage_poison: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_damage_storm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_crit_chance: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_crit_damage: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_cooldown: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_armor: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_block: Option<f64>,

    #[allow(clippy::type_complexity)]
    // TODO: MarketStatFilter?
    pub stat_filters: [Option<((StatType, Modifier), Option<f64>, bool)>; STAT_FILTERS_AMOUNT],
    #[serde(default)]
    pub affix_filters: [Option<MarketAffixFilter>; AFFIX_FILTERS_AMOUNT],
}

impl FilterRule {
    fn new() -> Self {
        Self {
            // rule_id: Uuid::new_v4(),
            rule_type: FilterRuleType::Pickup,
            rule_name: "New Rule".into(),
            enabled: true,
            ..Default::default()
        }
    }
}

#[component]
pub fn LootFilterPanel(
    open: RwSignal<bool>,
    loot_filter: RwSignal<LootFilter>,
    character_id: UserCharacterId,
    character_name: String,
) -> impl IntoView {
    let selected_rule = RwSignal::new(None);

    let (get_loot_filter, set_loot_filter, _) =
        use_local_storage::<LootFilter, JsonSerdeCodec>(format!("loot_filter_{}", character_id));

    loot_filter.set(get_loot_filter.get_untracked());
    let local_loot_filter = RwSignal::new(loot_filter.get_untracked());

    Effect::new(move || {
        if open.get() {
            local_loot_filter.set(loot_filter.get());
        } else {
            loot_filter.set(local_loot_filter.get());
            set_loot_filter.set(local_loot_filter.get());
        }
    });

    let (loaded_file, filename, on_change) = use_json_loader::<LootFilter>();
    let file_input: NodeRef<Input> = NodeRef::new();

    Effect::new(move || {
        loaded_file.with(|loaded_file| {
            if let Some(loaded_filter) = loaded_file {
                local_loot_filter.set(loaded_filter.clone());
            }
        });
    });

    let on_export = {
        let character_name = character_name.clone();
        move |_| {
            save_json(
                &local_loot_filter.get_untracked(),
                &filename
                    .get()
                    .unwrap_or(format!("loot_filter_{}.json", character_name)),
            );
        }
    };

    let on_import = move |_| {
        if let Some(input) = file_input.get() {
            input.click();
        }
    };

    let new_rule = move || {
        let rule_id = Uuid::new_v4();
        local_loot_filter
            .write()
            .rules
            .insert(rule_id, FilterRule::new());
        selected_rule.set(Some(rule_id));
    };

    view! {
        <input
            node_ref=file_input
            type="file"
            accept="application/json"
            on:change=on_change
            class="hidden"
        />
        <MenuPanel open=open class:items-center>
            {
                let on_export = on_export.clone();
                view! {
                    <MenuCard class="w-full h-full" clip_content=false>
                        <CardHeader title="Loot Filter" on_close=move || open.set(false)>
                            <div class="flex gap-4 mx-4">
                                <MenuButton on:click=move |_| new_rule()>"New Rule"</MenuButton>
                                <div class="flex items-center">
                                    <Checkbox
                                        label="Immediate Mode".into()
                                        on_change=move |value| {
                                            local_loot_filter.write().immediate_mode = value
                                        }
                                        checked=Signal::derive(move || {
                                            local_loot_filter.read().immediate_mode
                                        })
                                    />

                                    <StaticTooltip
                                        position=StaticTooltipPosition::Bottom
                                        tooltip=|| {
                                            view! {
                                                <div class="flex flex-col xl:space-y-1 w-[20vw] whitespace-normal">
                                                    "By default, loot filter automatically picks up and/or sells items when they reach the end of the loot queue at the bottom right of the screen. In Immediate Mode, it instantly triggers instead."
                                                </div>
                                            }
                                        }
                                    >
                                        <span class="ml-1 inline-flex h-5 w-5 items-center justify-center rounded-full border border-zinc-500 text-xs text-zinc-300 cursor-help">
                                            "?"
                                        </span>
                                    </StaticTooltip>
                                </div>
                            </div>

                            // <div class="flex-1" />
                            // <p class="text-xs xl:text-sm font-medium text-zinc-400">
                            // "Loot filter automatically picks up and/or sells items when they reach the end of the loot queue at the bottom right of the screen."
                            // </p>
                            <div class="flex-1" />

                            <div class="flex gap-2 mx-4">
                                <MenuButton on:click=on_import>"Import"</MenuButton>
                                <MenuButton on:click=on_export>"Export"</MenuButton>
                            </div>
                        </CardHeader>
                        <div class="grid grid-cols-2 gap-2 min-h-0 flex-1">
                            <RulesList loot_filter=local_loot_filter selected_rule />
                            <EditRule loot_filter=local_loot_filter selected_rule />
                        </div>
                    </MenuCard>
                }
            }
        </MenuPanel>
    }
}

#[component]
pub fn RulesList(
    loot_filter: RwSignal<LootFilter>,
    selected_rule: RwSignal<Option<Uuid>>,
) -> impl IntoView {
    view! {
        <CardInset composited_scroll=true>
            <div class="gap-2 flex flex-col">
                <p class="text-xs xl:text-sm font-medium text-zinc-400">
                    "Rules are evaluated in order, from top to bottom."
                </p>
                <For
                    each=move || {
                        let keys = loot_filter.read().rules.keys().copied().collect::<Vec<_>>();
                        keys.into_iter()
                    }
                    key=|rule_id| *rule_id
                    let(rule_id)
                >
                    <RuleRow rule_id=rule_id loot_filter selected_rule />
                </For>
            </div>
        </CardInset>
    }
}

#[component]
fn RuleRow(
    rule_id: Uuid,
    loot_filter: RwSignal<LootFilter>,
    selected_rule: RwSignal<Option<Uuid>>,
) -> impl IntoView {
    let is_selected = Signal::derive(move || {
        selected_rule
            .read()
            .map(|selected_rule| selected_rule == rule_id)
            .unwrap_or_default()
    });

    let rule_name = move || {
        loot_filter
            .read()
            .rules
            .get(&rule_id)
            .map(|rule| rule.rule_name.clone())
            .unwrap_or_default()
    };

    let is_enabled = loot_filter
        .read_untracked()
        .rules
        .get(&rule_id)
        .map(|rule| rule.enabled)
        .unwrap_or_default();

    let enable_toggle = move |value| {
        if let Some(rule) = loot_filter.write().rules.get_mut(&rule_id) {
            rule.enabled = value;
        }
    };

    let move_up = move |ev: web_sys::MouseEvent| {
        ev.stop_propagation();
        loot_filter.update(|filter| {
            if let Some(index) = filter.rules.get_index_of(&rule_id)
                && index > 0
            {
                filter.rules.swap_indices(index, index - 1);
            }
        });
    };

    let move_down = move |ev: web_sys::MouseEvent| {
        ev.stop_propagation();
        loot_filter.update(|filter| {
            if let Some(index) = filter.rules.get_index_of(&rule_id)
                && index + 1 < filter.rules.len()
            {
                filter.rules.swap_indices(index, index + 1);
            }
        });
    };

    let is_first = Signal::derive(move || {
        loot_filter
            .read()
            .rules
            .first()
            .map(|(k, _)| *k == rule_id)
            .unwrap_or(false)
    });

    let is_last = Signal::derive(move || {
        loot_filter
            .read()
            .rules
            .last()
            .map(|(k, _)| *k == rule_id)
            .unwrap_or(false)
    });

    view! {
        <MenuListRow selected=is_selected on_click=move || { selected_rule.set(Some(rule_id)) }>
            <div class="flex flex-col flex-1 gap-1 p-2">

                <div class="flex items-center justify-between gap-2">
                    <div class="flex items-center gap-1 shrink-0">
                        <FancyButton on:click=move_up disabled=is_first>
                            "↑"
                        </FancyButton>
                        <FancyButton on:click=move_down disabled=is_last>
                            "↓"
                        </FancyButton>
                        {move || {
                            match loot_filter
                                .read()
                                .rules
                                .get(&rule_id)
                                .map(|rule| rule.rule_type)
                                .unwrap_or_default()
                            {
                                FilterRuleType::Pickup => {
                                    view! {
                                        <span class="ml-2 w-12 text-emerald-400">"Pickup"</span>
                                    }
                                }
                                FilterRuleType::Sell => {
                                    view! { <span class="ml-2 w-12 text-orange-400">"Sell"</span> }
                                }
                            }
                        }}
                    </div>

                    <div class="min-w-0 flex-1 px-2 text-center text-sm xl:text-base font-semibold text-white truncate">
                        {rule_name}
                    </div>

                    <div class="flex items-center gap-1 shrink-0">
                        <Toggle initial=is_enabled toggle_callback=enable_toggle>
                            {move || {
                                if loot_filter
                                    .read()
                                    .rules
                                    .get(&rule_id)
                                    .map(|rule| rule.enabled)
                                    .unwrap_or_default()
                                {
                                    "On"
                                } else {
                                    "Off"
                                }
                            }}
                        </Toggle>
                    </div>
                </div>

            </div>
        </MenuListRow>
    }
}

fn with_selected_rule<F>(
    selected_rule: RwSignal<Option<Uuid>>,
    loot_filter: RwSignal<LootFilter>,
    f: F,
) where
    F: FnOnce(&FilterRule),
{
    if let Some(id) = selected_rule.get()
        && let Some(rule) = loot_filter.read_untracked().rules.get(&id)
    {
        f(rule);
    }
}

fn update_selected_rule<F>(
    selected_rule: RwSignal<Option<Uuid>>,
    loot_filter: RwSignal<LootFilter>,
    f: F,
) where
    F: FnOnce(&mut FilterRule),
{
    if let Some(id) = selected_rule.get()
        && let Some(rule) = loot_filter.write().rules.get_mut(&id)
    {
        f(rule);
    }
}

#[component]
pub fn EditRule(
    loot_filter: RwSignal<LootFilter>,
    selected_rule: RwSignal<Option<Uuid>>,
) -> impl IntoView {
    let has_selected_rule = Signal::derive(move || {
        selected_rule
            .get()
            .is_some_and(|rule_id| loot_filter.read().rules.contains_key(&rule_id))
    });

    let do_delete = Arc::new({
        move || {
            if let Some(rule_id) = selected_rule.get_untracked() {
                loot_filter.write().rules.shift_remove(&rule_id);
                selected_rule.set(None);
            }
        }
    });

    let try_delete = {
        let confirm_context: ConfirmContext = expect_context();
        move |_| (confirm_context.confirm)("Confirm delete rule?".into(), do_delete.clone())
    };

    // Fields
    macro_rules! rule_field {
        ($name:ident) => {
            let $name = RwSignal::new(None);

            Effect::new({
                move |_| {
                    with_selected_rule(selected_rule, loot_filter, |rule| {
                        $name.set(Some(rule.$name.clone()));
                    });
                }
            });

            Effect::new({
                move |_| {
                    if let Some(value) = $name.get() {
                        update_selected_rule(selected_rule, loot_filter, |rule| {
                            rule.$name = value;
                        });
                    }
                }
            });
        };
    }

    rule_field!(rule_name);
    rule_field!(req_item_level);
    rule_field!(req_affix_level);
    rule_field!(item_level);
    rule_field!(max_power_shard_level);
    rule_field!(item_damages);
    rule_field!(item_damage_physical);
    rule_field!(item_damage_fire);
    rule_field!(item_damage_poison);
    rule_field!(item_damage_storm);
    rule_field!(item_crit_chance);
    rule_field!(item_crit_damage);
    rule_field!(item_cooldown);
    rule_field!(item_armor);
    rule_field!(item_block);

    // Stats
    let stat_filters: StatFilterSignals = std::array::from_fn(|_| {
        (
            RwSignal::new(None),
            RwSignal::new(None),
            RwSignal::new(false),
        )
    });

    Effect::new(move || {
        with_selected_rule(selected_rule, loot_filter, move |rule| {
            for (i, (stat_type, stat_value, stat_excluded)) in stat_filters.iter().enumerate() {
                if let Some((stat_type_2, stat_value_2, stat_excluded_2)) = &rule.stat_filters[i] {
                    stat_type.set(Some(stat_type_2.clone()));
                    stat_value.set(*stat_value_2);
                    stat_excluded.set(*stat_excluded_2);
                } else {
                    stat_type.set(None);
                    stat_value.set(None);
                    stat_excluded.set(false);
                }
            }
        });
    });

    Effect::new(move || {
        for (i, (stat_type, stat_value, stat_excluded)) in stat_filters.iter().enumerate() {
            update_selected_rule(selected_rule, loot_filter, move |rule| {
                rule.stat_filters[i] = stat_type
                    .get()
                    .map(|stat_type| (stat_type, stat_value.get(), stat_excluded.get()));
            });
        }
    });

    // Dropdowns
    let data_context: DataContext = expect_context();

    let item_name = RwSignal::new(None);
    Effect::new(move |_| {
        with_selected_rule(selected_rule, loot_filter, |rule| {
            item_name.set(rule.item_name.clone())
        });
    });
    Effect::new(move |_| {
        update_selected_rule(selected_rule, loot_filter, |rule| {
            rule.item_name = item_name.get()
        });
    });

    let rule_type = RwSignal::new(FilterRuleType::Pickup);
    Effect::new(move |_| {
        with_selected_rule(selected_rule, loot_filter, |rule| {
            rule_type.set(rule.rule_type)
        });
    });
    Effect::new(move |_| {
        update_selected_rule(selected_rule, loot_filter, |rule| {
            rule.rule_type = rule_type.get()
        });
    });
    let rule_type_options = IndexMap::from([
        (FilterRuleType::Pickup, "Pickup".to_string()),
        (FilterRuleType::Sell, "Sell".to_string()),
    ]);

    let item_rarity = RwSignal::new(None);
    Effect::new(move |_| {
        with_selected_rule(selected_rule, loot_filter, |rule| {
            item_rarity.set(rule.item_rarity)
        });
    });
    Effect::new(move |_| {
        update_selected_rule(selected_rule, loot_filter, |rule| {
            rule.item_rarity = item_rarity.get()
        });
    });
    let item_rarity_options = std::iter::once(None)
        .chain(ItemRarity::iter().map(Some))
        .map(|rarity| (rarity, item_rarity_str(rarity).into()))
        .collect();

    let item_category = RwSignal::new(None);
    Effect::new(move |_| {
        with_selected_rule(selected_rule, loot_filter, |rule| {
            item_category.set(rule.item_category)
        });
    });
    Effect::new(move |_| {
        update_selected_rule(selected_rule, loot_filter, |rule| {
            rule.item_category = item_category.get()
        });
    });
    let item_category_options = std::iter::once(None)
        .chain(
            ItemCategory::iter()
                .filter(|item_category| *item_category != ItemCategory::Cloak)
                .map(Some),
        )
        .map(|category| (category, loot_filter_category_to_str(category).into()))
        .collect();

    Effect::new(move |_| {
        let options = item_name_options(data_context, item_category.get(), item_rarity.get());
        if !options.contains_key(&item_name.get()) {
            item_name.set(None);
        }
    });

    let affix_filters: [(_, _); AFFIX_FILTERS_AMOUNT] = std::array::from_fn(|_| {
        (
            RwSignal::new(None::<(Option<BaseItemId>, String)>),
            RwSignal::new(None::<AreaLevel>),
        )
    });
    Effect::new(move |_| {
        with_selected_rule(selected_rule, loot_filter, move |rule| {
            for (index, (affix_id, min_level)) in affix_filters.iter().enumerate() {
                if let Some(filter) = &rule.affix_filters[index] {
                    affix_id.set(Some((
                        filter.base_item_id.clone(),
                        filter.affix_group_id.clone(),
                    )));
                    min_level.set(filter.min_level);
                } else {
                    affix_id.set(None);
                    min_level.set(None);
                }
            }
        });
    });

    Effect::new(move |_| {
        for (index, (affix_id, min_level)) in affix_filters.iter().enumerate() {
            update_selected_rule(selected_rule, loot_filter, move |rule| {
                rule.affix_filters[index] =
                    affix_id
                        .get()
                        .map(|(base_item_id, affix_group_id)| MarketAffixFilter {
                            base_item_id,
                            affix_group_id,
                            min_level: min_level.get(),
                        });
            });
        }
    });

    view! {
        <CardInset composited_scroll=true>
            <fieldset
                disabled=move || !has_selected_rule.get()
                aria-disabled=move || !has_selected_rule.get()
                class=move || {
                    format!(
                        "flex flex-col gap-1 xl:gap-2 transition-opacity {}",
                        if !has_selected_rule.get() {
                            "pointer-events-none select-none opacity-50"
                        } else {
                            ""
                        },
                    )
                }
            >
                <div class="flex justify-between items-center px-4 pb-4 border-b border-zinc-700">
                <ValidatedInput
                    id="rule_name"
                    label="Rule Name:"
                    input_type="text"
                    placeholder="Enter custom rule name"
                    bind=rule_name
                />

                <DropdownMenu options=rule_type_options chosen_option=rule_type />

                <MenuButton on:click=try_delete>"❌"</MenuButton>
            </div>
            <div class="grid grid-cols-1 xl:grid-cols-2 gap-4 p-4 border-b border-zinc-700">
                <div class="flex flex-col gap-4">
                    <div class="flex items-center justify-between text-zinc-400 text-sm">
                        <span>"Item Name:"</span>
                        {move || {
                            let options = item_name_options(
                                data_context,
                                item_category.get(),
                                item_rarity.get(),
                            );
                            view! { <SearchableDropdownMenu options chosen_option=item_name /> }
                        }}
                    </div>

                    <div class="flex items-center justify-between text-zinc-400 text-sm">
                        <span>"Item Category:"</span>
                        <SearchableDropdownMenu
                            options=item_category_options
                            chosen_option=item_category
                        />
                    </div>

                    <div class="flex items-center justify-between text-zinc-400 text-sm">
                        <span>"Item Rarity:"</span>
                        <DropdownMenu options=item_rarity_options chosen_option=item_rarity />
                    </div>
                </div>

                <div class="flex flex-col gap-4">
                    <ValidatedInput
                        id="req_item_level"
                        label="Required Base Level:"
                        input_type="number"
                        placeholder="Enter required base level"
                        bind=req_item_level
                    />

                    <ValidatedInput
                        id="req_affix_level"
                        label="Required Affix Level:"
                        input_type="number"
                        placeholder="Enter required affix level"
                        bind=req_affix_level
                    />

                    <ValidatedInput
                        id="item_level"
                        label="Item Level:"
                        input_type="number"
                        placeholder="Enter item level"
                        bind=item_level
                    />

                </div>
            </div>

            <div class="border-b border-zinc-700">
                <StatFilters stat_filters />
            </div>

            <div class="border-b border-zinc-700">
                <AffixFilters affix_filters item_category />
            </div>

            <div class="grid grid-cols-1 xl:grid-cols-2 gap-4 p-4">
                <div class="flex flex-col gap-4">
                    <ValidatedInput
                        id="item_damages"
                        label="Damage:"
                        input_type="number"
                        placeholder="Damage per second"
                        bind=item_damages
                    />
                    <ValidatedInput
                        id="item_damage_physical"
                        label="Physical Damage:"
                        input_type="number"
                        placeholder="Physical Damage"
                        bind=item_damage_physical
                    />
                    <ValidatedInput
                        id="item_damage_fire"
                        label="Fire Damage:"
                        input_type="number"
                        placeholder="Fire Damage"
                        bind=item_damage_fire
                    />
                    <ValidatedInput
                        id="item_damage_poison"
                        label="Poison Damage:"
                        input_type="number"
                        placeholder="Poison Damage"
                        bind=item_damage_poison
                    />
                    <ValidatedInput
                        id="item_damage_storm"
                        label="Storm Damage:"
                        input_type="number"
                        placeholder="Storm Damage"
                        bind=item_damage_storm
                    />
                </div>
                <div class="flex flex-col gap-4">
                    <ValidatedInput
                        id="item_cooldown"
                        label="Cooldown:"
                        input_type="number"
                        placeholder="Cooldown"
                        bind=item_cooldown
                    />
                    <ValidatedInput
                        id="item_damages"
                        label="Critical Hit Chance:"
                        input_type="number"
                        placeholder="Critical Percent Chance"
                        bind=item_crit_chance
                    />
                    <ValidatedInput
                        id="item_damages"
                        label="Critical Hit Damage:"
                        input_type="number"
                        placeholder="Critical Percent Damage"
                        bind=item_crit_damage
                    />
                    <ValidatedInput
                        id="item_armor"
                        label="Armor:"
                        input_type="number"
                        placeholder="Armor"
                        bind=item_armor
                    />
                    <ValidatedInput
                        id="item_block"
                        label="Block %:"
                        input_type="number"
                        placeholder="Block Percent Chance"
                        bind=item_block
                    />
                    <ValidatedInput
                        id="max_power_shard_level"
                        label="Power Shards Unlock Level:"
                        input_type="number"
                        placeholder="Power Shards Unlock Level"
                        bind=max_power_shard_level
                    />
                </div>
                </div>

            </fieldset>
        </CardInset>
    }
}
