use chrono::Utc;
use leptos::prelude::*;
use std::sync::Arc;

use shared::{
    constants::GAMBLE_ITEM_CATEGORIES,
    data::{
        forge,
        item::{ItemCategory, ItemRarity},
        item_affix::AffixType,
    },
    http::client::{
        ForgeAffixOperation, ForgeAffixRequest, ForgeImbueRequest, ForgeRerollRequest,
        ForgeSacrificeRequest, ForgeTemperRequest, ForgeUpgradeRequest, GambleItemRequest,
        InventoryDeleteRequest, InventorySortRequest,
    },
};

use crate::{
    assets::img_asset,
    components::{
        backend_client::BackendClient,
        data_context::DataContext,
        shared::{
            bag_grid::BagSortButton,
            inventory::{SellAllButton, SellQueue, loot_filter_category_to_str},
            resources::GemsIcon,
        },
        town::{
            TownContext,
            items_browser::{
                InventoryItemEligibility, InventoryItemGrid, ItemDetails, SelectedItem,
                SelectedMarketItem, inventory_grid_item,
            },
        },
        ui::{
            Separator,
            buttons::{MenuButton, MenuButtonRed, TabButton},
            card::{CardHeader, CardInset, CardInsetTitle, MenuCard},
            checkbox::Checkbox,
            confirm::ConfirmContext,
            list_row::MenuListRow,
            menu_panel::MenuPanel,
            toast::*,
            tooltip::{HelpTooltip, StaticTooltip, StaticTooltipPosition},
        },
    },
};

use super::inventory::sell_inventory_items;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ForgeTab {
    Affix,
    Temper,
    Reroll,
    Sacrifice,
    Imbue,
    Gamble,
    UniqueUpgrade,
}

#[component]
pub fn ForgePanel(open: RwSignal<bool>) -> impl IntoView {
    let backend: BackendClient = expect_context();
    let town_context: TownContext = expect_context();
    let toaster: Toasts = expect_context();
    let selected_item = RwSignal::new(SelectedItem::None);
    let selected_soul = RwSignal::new(SelectedItem::None);
    let gamble_category = RwSignal::new(None);
    let active_tab = RwSignal::new(ForgeTab::Affix);
    let sell_queue = SellQueue::default();
    let sell_reward = RwSignal::new(Default::default());
    let busy = town_context.inventory_busy();

    let switch_tab = move |new_tab| {
        if busy.get_untracked() {
            return;
        }
        selected_item.set(SelectedItem::None);
        selected_soul.set(SelectedItem::None);
        town_context.selected_item_index.set(None);
        active_tab.set(new_tab);
    };

    Effect::new(move || {
        if open.get() || town_context.open_inventory.get() {
            selected_item.set(SelectedItem::None);
            selected_soul.set(SelectedItem::None);
            town_context.selected_item_index.set(None);
        }
    });

    Effect::new(move || {
        open.track();
        town_context.inventory.track();
        sell_queue.update(|queue| queue.clear());
    });

    Effect::new(move || {
        let inventory = town_context.inventory.read();
        let selection_is_current = |selected: &SelectedItem| match selected {
            SelectedItem::None => true,
            SelectedItem::InMarket(item) => inventory
                .bag
                .get(item.index)
                .is_some_and(|current_item| current_item == item.item_specs.as_ref()),
            SelectedItem::Removed(_) => false,
        };

        if town_context.open_inventory.get_untracked()
            || !selected_item.with_untracked(selection_is_current)
            || !selected_soul.with_untracked(selection_is_current)
        {
            selected_item.set(SelectedItem::None);
            selected_soul.set(SelectedItem::None);
        }
    });

    let sort_inventory = Callback::new(move |sort_type| {
        if busy.get_untracked() {
            return;
        }

        sell_queue.update(|queue| queue.clear());
        selected_item.set(SelectedItem::None);
        selected_soul.set(SelectedItem::None);
        town_context.selected_item_index.set(None);

        let character_id = town_context.character.read_untracked().character_id;
        town_context.spawn_inventory_request(async move {
            match backend
                .inventory_sort(&InventorySortRequest {
                    character_id,
                    sort_type,
                })
                .await
            {
                Ok(response) => town_context.inventory.set(response.inventory),
                Err(error) => show_toast(
                    toaster,
                    format!("Failed to sort inventory: {error}"),
                    ToastVariant::Error,
                ),
            }
        });
    });

    let on_sell = Callback::new(move |item_indexes| {
        town_context.spawn_inventory_request(async move {
            selected_item.set(SelectedItem::None);
            selected_soul.set(SelectedItem::None);
            sell_inventory_items(backend, town_context, toaster, sell_reward, item_indexes).await;
        });
    });

    view! {
        <MenuPanel open=open>
            <MenuCard class="h-full">
                <CardHeader title="Forge" on_close=move || open.set(false)>
                    <div class="flex self-end justify-center h-full ml-2 xl:ml-4 gap-2 xl:gap-4 -mb-2 overflow-clip">
                        <TabButton
                            is_active=Signal::derive(move || {
                                active_tab.get() == ForgeTab::Affix
                            })
                            on:click=move |_| { switch_tab(ForgeTab::Affix) }
                            disabled=busy
                            class:py-3
                        >
                            <div class="mx-1">"Affix"</div>
                        </TabButton>
                        <TabButton
                            is_active=Signal::derive(move || {
                                active_tab.get() == ForgeTab::Temper
                            })
                            on:click=move |_| { switch_tab(ForgeTab::Temper) }
                            disabled=busy
                            class:py-3
                        >
                            <div class="mx-1">"Temper"</div>
                        </TabButton>
                        <TabButton
                            is_active=Signal::derive(move || {
                                active_tab.get() == ForgeTab::Sacrifice
                            })
                            on:click=move |_| { switch_tab(ForgeTab::Sacrifice) }
                            disabled=busy
                            class:py-3
                        >
                            <div class="mx-1">"Sacrifice"</div>
                        </TabButton>
                        <TabButton
                            is_active=Signal::derive(move || {
                                active_tab.get() == ForgeTab::Imbue
                            })
                            on:click=move |_| { switch_tab(ForgeTab::Imbue) }
                            disabled=busy
                            class:py-3
                        >
                            <div class="mx-1">"Imbue"</div>
                        </TabButton>
                        <TabButton
                            is_active=Signal::derive(move || {
                                active_tab.get() == ForgeTab::UniqueUpgrade
                            })
                            on:click=move |_| { switch_tab(ForgeTab::UniqueUpgrade) }
                            disabled=busy
                            class:py-3
                        >
                            <div class="mx-1">"Empower"</div>
                        </TabButton>
                        <TabButton
                            is_active=Signal::derive(move || {
                                active_tab.get() == ForgeTab::Reroll
                            })
                            on:click=move |_| { switch_tab(ForgeTab::Reroll) }
                            disabled=busy
                            class:py-3
                        >
                            <div class="mx-1">"Reroll"</div>
                        </TabButton>
                        {move || {
                            if town_context.character.read().power_level < 100 {
                                view! {
                                    <StaticTooltip
                                        position=StaticTooltipPosition::Bottom
                                        tooltip=|| "Gambling becomes available at Power Level 100"
                                    >
                                        <TabButton
                                            is_active=Signal::derive(move || {
                                                active_tab.get() == ForgeTab::Gamble
                                            })
                                            on:click=move |_| { switch_tab(ForgeTab::Gamble) }
                                            class:py-3
                                            disabled=true
                                        >
                                            <div class="mx-1">"Gamble"</div>
                                        </TabButton>
                                    </StaticTooltip>
                                }
                                    .into_any()
                            } else {
                                view! {
                                    <TabButton
                                        is_active=Signal::derive(move || {
                                            active_tab.get() == ForgeTab::Gamble
                                        })
                                        on:click=move |_| { switch_tab(ForgeTab::Gamble) }
                                        disabled=busy
                                        class:py-3
                                    >
                                        <div class="mx-1">"Gamble"</div>
                                    </TabButton>
                                }
                                    .into_any()
                            }
                        }}
                    </div>
                    <div class="flex-1 mb-2" />
                    <div class="flex mb-2 gap-2 xl:gap-4">
                        <SellAllButton sell_queue sell_reward on_sell busy />
                        <BagSortButton on_sort=sort_inventory disabled=busy />
                    </div>
                </CardHeader>

                <div
                    class="grid grid-cols-2 gap-2 xl:gap-4 min-h-0 flex-1"
                    inert=move || busy.get()
                >
                    <CardInset class="w-full" pad=false>

                        {move || match active_tab.get() {
                            ForgeTab::Affix
                            | ForgeTab::Temper
                            | ForgeTab::Reroll
                            | ForgeTab::UniqueUpgrade
                            | ForgeTab::Sacrifice => {
                                let eligibility = match active_tab.get() {
                                    ForgeTab::Affix => InventoryItemEligibility::NonUnique,
                                    ForgeTab::Temper => InventoryItemEligibility::Quality,
                                    ForgeTab::Reroll => InventoryItemEligibility::Reroll,
                                    ForgeTab::UniqueUpgrade => InventoryItemEligibility::Unique,
                                    ForgeTab::Sacrifice => InventoryItemEligibility::Sacrifice,
                                    _ => InventoryItemEligibility::Any,
                                };
                                view! {
                                    <InventoryItemGrid
                                        selected_item
                                        eligibility
                                        sell_queue
                                        sell_disabled=busy
                                    />
                                }
                                    .into_any()
                            }
                            ForgeTab::Imbue => {
                                let on_item_select = Callback::new(move |item: SelectedMarketItem| {
                                    if item.item_specs.categories.contains(&ItemCategory::Soul) {
                                        selected_soul.set(SelectedItem::InMarket(item));
                                    } else {
                                        selected_item.set(SelectedItem::InMarket(item));
                                    }
                                });
                                let on_item_cancel = Callback::new(move |item: SelectedMarketItem| {
                                    if item.item_specs.categories.contains(&ItemCategory::Soul) {
                                        selected_soul.set(SelectedItem::None);
                                    } else {
                                        selected_item.set(SelectedItem::None);
                                    }
                                });
                                view! {
                                    <InventoryItemGrid
                                        selected_item
                                        eligibility=InventoryItemEligibility::Imbue
                                        on_item_select
                                        on_item_cancel
                                        sell_queue
                                        sell_disabled=busy
                                    />
                                }
                                    .into_any()
                            }
                            ForgeTab::Gamble => {
                                view! { <GambleBrowser gamble_category /> }.into_any()
                            }
                        }}
                    </CardInset>

                    <CardInset class="w-full">
                        {move || match active_tab.get() {
                            ForgeTab::Affix => {
                                view! { <ForgeAffixDetails selected_item /> }.into_any()
                            }
                            ForgeTab::Temper => view! { <TemperDetails selected_item /> }.into_any(),
                            ForgeTab::Reroll => view! { <RerollDetails selected_item /> }.into_any(),
                            ForgeTab::Sacrifice => {
                                view! { <SacrificeDetails selected_item /> }.into_any()
                            }
                            ForgeTab::Imbue => {
                                view! { <ImbueDetails selected_item selected_soul /> }.into_any()
                            }
                            ForgeTab::UniqueUpgrade => {
                                view! { <UpgradeUniqueDetails selected_item /> }.into_any()
                            }
                            ForgeTab::Gamble => {
                                view! { <GambleDetails selected_item gamble_category /> }.into_any()
                            }
                        }}
                    </CardInset>
                </div>
            </MenuCard>
        </MenuPanel>
    }
}

#[component]
pub fn ForgeAffixDetails(selected_item: RwSignal<SelectedItem>) -> impl IntoView {
    let backend: BackendClient = expect_context();
    let town_context: TownContext = expect_context();
    let busy = town_context.inventory_busy();
    let toaster: Toasts = expect_context();
    let confirm_context: ConfirmContext = expect_context();
    let auto_confirm_destructive_actions = RwSignal::new(false);

    let user_gems = move || town_context.character.read().resource_gems.get();

    let item_level = move || {
        selected_item.with(|selected_item| match selected_item {
            SelectedItem::InMarket(item) => item.item_specs.modifiers.level,
            _ => 0,
        })
    };

    let do_affix_operation = {
        let character_id = town_context.character.read_untracked().character_id;
        move |operation| {
            if let SelectedItem::InMarket(item) = selected_item.get() {
                town_context.spawn_inventory_request({
                    async move {
                        match backend
                            .forge_affix(&ForgeAffixRequest {
                                character_id,
                                item_index: item.index as u32,
                                operation,
                            })
                            .await
                        {
                            Ok(response) => {
                                let updated_item_specs =
                                    response.inventory.bag.get(item.index).cloned();

                                if let Some(updated_item_specs) = updated_item_specs {
                                    selected_item.try_set(SelectedItem::InMarket(
                                        SelectedMarketItem {
                                            item_specs: Arc::new(updated_item_specs),
                                            ..item
                                        },
                                    ));
                                }

                                town_context.inventory.set(response.inventory);
                                town_context.character.write().resource_gems =
                                    response.resource_gems;
                            }
                            Err(e) => show_toast(
                                toaster,
                                format!("Failed to forge item: {e}"),
                                ToastVariant::Error,
                            ),
                        }
                    }
                });
            }
        }
    };

    let perform_replace_affix = {
        let character_id = town_context.character.read_untracked().character_id;
        move |affix_type| {
            if let SelectedItem::InMarket(item) = selected_item.get() {
                town_context.spawn_inventory_request(async move {
                    let remove_response = match backend
                        .forge_affix(&ForgeAffixRequest {
                            character_id,
                            item_index: item.index as u32,
                            operation: ForgeAffixOperation::Remove,
                        })
                        .await
                    {
                        Ok(response) => response,
                        Err(error) => {
                            show_toast(
                                toaster,
                                format!("Failed to replace affix: {error}"),
                                ToastVariant::Error,
                            );
                            return;
                        }
                    };

                    match backend
                        .forge_affix(&ForgeAffixRequest {
                            character_id,
                            item_index: item.index as u32,
                            operation: ForgeAffixOperation::Add(affix_type),
                        })
                        .await
                    {
                        Ok(response) => {
                            let updated_item_specs =
                                response.inventory.bag.get(item.index).cloned();

                            if let Some(updated_item_specs) = updated_item_specs {
                                selected_item.try_set(SelectedItem::InMarket(SelectedMarketItem {
                                    item_specs: Arc::new(updated_item_specs),
                                    ..item
                                }));
                            }

                            town_context.inventory.set(response.inventory);
                            town_context.character.write().resource_gems = response.resource_gems;
                        }
                        Err(error) => {
                            let updated_item_specs =
                                remove_response.inventory.bag.get(item.index).cloned();

                            if let Some(updated_item_specs) = updated_item_specs {
                                selected_item.try_set(SelectedItem::InMarket(SelectedMarketItem {
                                    item_specs: Arc::new(updated_item_specs),
                                    ..item
                                }));
                            }

                            town_context.inventory.set(remove_response.inventory);
                            town_context.character.write().resource_gems =
                                remove_response.resource_gems;
                            show_toast(
                                toaster,
                                format!(
                                    "Affix was removed, but adding its replacement failed: {error}"
                                ),
                                ToastVariant::Error,
                            );
                        }
                    }
                });
            }
        }
    };

    let try_add_affix = {
        let confirm_context = confirm_context.clone();
        move |affix_type| {
            let do_add_affix =
                Arc::new(move || do_affix_operation(ForgeAffixOperation::Add(affix_type)));
            if town_context.character.read_untracked().power_level < item_level() {
                (confirm_context
                        .confirm)(
                        "Your Character Power Level is lower than this item's level. Forging an Affix may make it unusable for your character. Continue?"
                            .to_string(),
                        do_add_affix.clone(),
                    );
            } else {
                do_add_affix();
            }
        }
    };

    let try_remove_affix = {
        let confirm_context = confirm_context.clone();
        move || {
            let do_remove_affix = Arc::new(move || do_affix_operation(ForgeAffixOperation::Remove));
            if auto_confirm_destructive_actions.get_untracked() {
                do_remove_affix();
            } else {
                (confirm_context.confirm)(
                    "Removing an affix is random and cannot be undone. Continue?".to_string(),
                    do_remove_affix,
                );
            }
        }
    };

    let try_replace_affix = {
        let confirm_context = confirm_context.clone();
        move |affix_type| {
            let do_replace_affix = Arc::new(move || perform_replace_affix(affix_type));
            if auto_confirm_destructive_actions.get_untracked() {
                do_replace_affix();
            } else {
                let message = if town_context.character.read_untracked().power_level < item_level()
                {
                    "Replacing an affix is random and cannot be undone. The new affix may make this item unusable for your character. Continue?"
                } else {
                    "Replacing an affix is random and cannot be undone. Continue?"
                };
                (confirm_context.confirm)(message.to_string(), do_replace_affix);
            }
        }
    };

    let is_equipped = move || {
        selected_item.with(|selected_item| match selected_item {
            SelectedItem::InMarket(selected_item) => selected_item.recipient.is_some(),
            _ => false,
        })
    };

    let affix_price = move || {
        selected_item.with(|selected_item| match selected_item {
            SelectedItem::InMarket(item) => {
                if item.item_specs.modifiers.rarity == ItemRarity::Unique {
                    return None;
                }
                forge::affix_operation_price(
                    ForgeAffixOperation::Add(None),
                    item.item_specs.modifiers.count_presuffixes(),
                    &item.item_specs,
                )
            }
            _ => None,
        })
    };

    let prefix_price = move || {
        selected_item.with(|selected_item| match selected_item {
            SelectedItem::InMarket(item) => {
                if item.item_specs.modifiers.rarity == ItemRarity::Unique {
                    return None;
                }

                let prefixes = item.item_specs.modifiers.count_affixes(AffixType::Prefix);
                let suffixes = item.item_specs.modifiers.count_affixes(AffixType::Suffix);

                if prefixes == suffixes {
                    forge::affix_operation_price(
                        ForgeAffixOperation::Add(Some(AffixType::Prefix)),
                        prefixes + suffixes,
                        &item.item_specs,
                    )
                } else {
                    None
                }
            }
            _ => None,
        })
    };

    let suffix_price = move || {
        selected_item.with(|selected_item| match selected_item {
            SelectedItem::InMarket(item) => {
                if item.item_specs.modifiers.rarity == ItemRarity::Unique {
                    return None;
                }

                let prefixes = item.item_specs.modifiers.count_affixes(AffixType::Prefix);
                let suffixes = item.item_specs.modifiers.count_affixes(AffixType::Suffix);

                if suffixes == prefixes {
                    forge::affix_operation_price(
                        ForgeAffixOperation::Add(Some(AffixType::Suffix)),
                        prefixes + suffixes,
                        &item.item_specs,
                    )
                } else {
                    None
                }
            }
            _ => None,
        })
    };

    let remove_price = move || {
        selected_item.with(|selected_item| match selected_item {
            SelectedItem::InMarket(item) => forge::affix_operation_price(
                ForgeAffixOperation::Remove,
                item.item_specs.modifiers.count_presuffixes(),
                &item.item_specs,
            ),
            _ => None,
        })
    };

    let replace_price = move |affix_type| {
        selected_item.with(|selected_item| match selected_item {
            SelectedItem::InMarket(item) => {
                if item.item_specs.modifiers.rarity == ItemRarity::Unique {
                    return None;
                }

                let prefixes = item.item_specs.modifiers.count_affixes(AffixType::Prefix);
                let suffixes = item.item_specs.modifiers.count_affixes(AffixType::Suffix);
                let available = match affix_type {
                    None => prefixes + suffixes > 0,
                    Some(AffixType::Prefix) => prefixes > suffixes,
                    Some(AffixType::Suffix) => suffixes > prefixes,
                    _ => false,
                };

                if !available {
                    return None;
                }

                let affixes_amount = prefixes + suffixes;
                let remove_price = forge::affix_operation_price(
                    ForgeAffixOperation::Remove,
                    affixes_amount,
                    &item.item_specs,
                )?;
                let add_price = forge::affix_operation_price(
                    ForgeAffixOperation::Add(affix_type),
                    affixes_amount.checked_sub(1)?,
                    &item.item_specs,
                )?;

                Some(remove_price + add_price)
            }
            _ => None,
        })
    };

    view! {
        <div class="w-full h-full flex flex-col justify-between relative">
            <CardInsetTitle>
                <span class="inline-flex items-center gap-1">
                    "Affix Item"
                    <HelpTooltip text="Add or remove Affixes from non-Unique Items. Items can have up to 2 Prefixes and 2 Suffixes, but cannot have 2 Prefixes without at least 1 Suffix, or 2 Suffixes without at least 1 Prefix." />
                </span>
            </CardInsetTitle>

            <div class="flex flex-col">
                <span class="text-pink-400 font-bold text-sm xl:text-base">
                    {move || is_equipped().then_some("Equipped Item")}
                </span>
                <ItemDetails selected_item show_affixes=true />
            </div>

            <div class="flex flex-col gap-1 xl:gap-2">
                <div class="w-full flex justify-end">
                    <Checkbox
                        label="Auto confirm remove".to_string()
                        checked=auto_confirm_destructive_actions
                        on_change=move |checked| auto_confirm_destructive_actions.set(checked)
                    />
                </div>
                <div class="flex gap-1 xl:gap-2 w-full mb-1 xl:mb-2">
                    <MenuButton
                        on:click={
                            let try_add_affix = try_add_affix.clone();
                            move |_| try_add_affix(None)
                        }
                        disabled=Signal::derive({
                            move || {
                                busy.get()
                                    || affix_price().is_none_or(|price| price.get() > user_gems())
                            }
                        })
                        class:w-full
                    >
                        <div class="w-full flex justify-center items-center gap-1 text-zinc-400 h-[2em]">
                            "Add random" <span class="text-white font-bold">"Affix"</span>
                            {move || {
                                affix_price()
                                    .map(|price| {
                                        view! {
                                            "for "
                                            <span class="text-fuchsia-300 font-bold">
                                                {price.get()}
                                            </span>
                                            <GemsIcon />
                                        }
                                    })
                            }}
                        </div>
                    </MenuButton>
                    <MenuButtonRed
                        on:click={
                            let try_replace_affix = try_replace_affix.clone();
                            move |_| try_replace_affix(None)
                        }
                        disabled=Signal::derive({
                            move || {
                                busy.get()
                                    || replace_price(None)
                                        .is_none_or(|price| price.get() > user_gems())
                            }
                        })
                        class:w-full
                    >
                        <div class="w-full flex justify-center items-center gap-1 text-zinc-400 h-[2em]">
                            "Replace random" <span class="text-white font-bold">"Affix"</span>
                            {move || {
                                replace_price(None)
                                    .map(|price| {
                                        view! {
                                            "for "
                                            <span class="text-fuchsia-300 font-bold">
                                                {price.get()}
                                            </span>
                                            <GemsIcon />
                                        }
                                    })
                            }}
                        </div>
                    </MenuButtonRed>
                </div>
                <div class="flex gap-1 xl:gap-2 w-full">
                    <MenuButton
                        on:click={
                            let try_add_affix = try_add_affix.clone();
                            move |_| try_add_affix(Some(AffixType::Prefix))
                        }
                        disabled=Signal::derive({
                            move || {
                                busy.get()
                                    || prefix_price().is_none_or(|price| price.get() > user_gems())
                            }
                        })
                        class:w-full
                    >
                        <div class="w-full flex justify-center items-center gap-1 text-zinc-400 h-[2em]">
                            "Add random" <span class="text-white font-bold">"Prefix"</span>
                            {move || {
                                prefix_price()
                                    .map(|price| {
                                        view! {
                                            "for "
                                            <span class="text-fuchsia-300 font-bold">
                                                {price.get()}
                                            </span>
                                            <GemsIcon />
                                        }
                                    })
                            }}
                        </div>
                    </MenuButton>
                    <MenuButtonRed
                        on:click={
                            let try_replace_affix = try_replace_affix.clone();
                            move |_| try_replace_affix(Some(AffixType::Prefix))
                        }
                        disabled=Signal::derive({
                            move || {
                                busy.get()
                                    || replace_price(Some(AffixType::Prefix))
                                        .is_none_or(|price| price.get() > user_gems())
                            }
                        })
                        class:w-full
                    >
                        <div class="w-full flex justify-center items-center gap-1 text-zinc-400 h-[2em]">
                            "Replace random" <span class="text-white font-bold">"Prefix"</span>
                            {move || {
                                replace_price(Some(AffixType::Prefix))
                                    .map(|price| {
                                        view! {
                                            "for "
                                            <span class="text-fuchsia-300 font-bold">
                                                {price.get()}
                                            </span>
                                            <GemsIcon />
                                        }
                                    })
                            }}
                        </div>
                    </MenuButtonRed>
                </div>
                <div class="flex gap-1 xl:gap-2 w-full">
                    <MenuButton
                        on:click=move |_| try_add_affix(Some(AffixType::Suffix))
                        disabled=Signal::derive({
                            move || {
                                busy.get()
                                    || suffix_price().is_none_or(|price| price.get() > user_gems())
                            }
                        })
                        class:w-full
                    >
                        <div class="w-full flex justify-center items-center gap-1 text-zinc-400 h-[2em]">
                            "Add random" <span class="text-white font-bold">"Suffix"</span>
                            {move || {
                                suffix_price()
                                    .map(|price| {
                                        view! {
                                            "for "
                                            <span class="text-fuchsia-300 font-bold">
                                                {price.get()}
                                            </span>
                                            <GemsIcon />
                                        }
                                    })
                            }}
                        </div>
                    </MenuButton>
                    <MenuButtonRed
                        on:click=move |_| try_replace_affix(Some(AffixType::Suffix))
                        disabled=Signal::derive({
                            move || {
                                busy.get()
                                    || replace_price(Some(AffixType::Suffix))
                                        .is_none_or(|price| price.get() > user_gems())
                            }
                        })
                        class:w-full
                    >
                        <div class="w-full flex justify-center items-center gap-1 text-zinc-400 h-[2em]">
                            "Replace random" <span class="text-white font-bold">"Suffix"</span>
                            {move || {
                                replace_price(Some(AffixType::Suffix))
                                    .map(|price| {
                                        view! {
                                            "for "
                                            <span class="text-fuchsia-300 font-bold">
                                                {price.get()}
                                            </span>
                                            <GemsIcon />
                                        }
                                    })
                            }}
                        </div>
                    </MenuButtonRed>
                </div>

                <div class="grid grid-cols-2 gap-1 xl:gap-2 w-full mt-1 xl:mt-2">
                    <div></div>
                    <MenuButtonRed
                        on:click=move |_| try_remove_affix()
                        disabled=Signal::derive({
                            move || {
                                busy.get()
                                    || remove_price().is_none_or(|price| price.get() > user_gems())
                            }
                        })
                        class:w-full
                    >
                        <div class="w-full flex justify-center items-center gap-1 text-zinc-400 h-[2em]">
                            "Remove random" <span class="text-white font-bold">"Affix"</span>
                            {move || {
                                remove_price()
                                    .map(|price| {
                                        view! {
                                            "for "
                                            <span class="text-fuchsia-300 font-bold">
                                                {price.get()}
                                            </span>
                                            <GemsIcon />
                                        }
                                    })
                            }}
                        </div>
                    </MenuButtonRed>
                </div>

            </div>
        </div>
    }
}

#[component]
pub fn RerollDetails(selected_item: RwSignal<SelectedItem>) -> impl IntoView {
    let backend: BackendClient = expect_context();
    let town_context: TownContext = expect_context();
    let busy = town_context.inventory_busy();
    let toaster: Toasts = expect_context();

    let reroll_price = move || {
        selected_item.with(|selected| match selected {
            SelectedItem::InMarket(item) if forge::can_reroll(&item.item_specs) => Some(
                forge::reroll_price(&item.item_specs.affixes, item.item_specs.modifiers.rarity),
            ),
            _ => None,
        })
    };

    let do_reroll = {
        let character_id = town_context.character.read_untracked().character_id;
        move || {
            if let SelectedItem::InMarket(item) = selected_item.get() {
                town_context.spawn_inventory_request(async move {
                    match backend
                        .forge_reroll(&ForgeRerollRequest {
                            character_id,
                            item_index: item.index as u32,
                        })
                        .await
                    {
                        Ok(response) => {
                            let updated_item = response.inventory.bag.get(item.index).cloned();
                            town_context.inventory.set(response.inventory);
                            town_context.character.write().resource_gems = response.resource_gems;

                            if let Some(updated_item) = updated_item {
                                selected_item.set(SelectedItem::InMarket(SelectedMarketItem {
                                    item_specs: Arc::new(updated_item),
                                    ..item
                                }));
                            } else {
                                selected_item.set(SelectedItem::None);
                            }
                        }
                        Err(error) => show_toast(
                            toaster,
                            format!("Failed to reroll item: {error}"),
                            ToastVariant::Error,
                        ),
                    }
                });
            }
        }
    };

    view! {
        <div class="flex h-full w-full flex-col justify-between">
            <CardInsetTitle>
                <span class="inline-flex items-center gap-1">
                    "Reroll Item"
                    <HelpTooltip text="Reroll every Affix values within their level range." />
                </span>
            </CardInsetTitle>

            <ItemDetails selected_item show_affixes=true />

            <MenuButton
                on:click=move |_| do_reroll()
                disabled=Signal::derive(move || {
                    busy.get()
                        || reroll_price()
                            .is_none_or(|price| {
                                price.get() > town_context.character.read().resource_gems.get()
                            })
                })
            >
                <div class="flex h-[2em] w-full items-center justify-center gap-1 text-zinc-400">
                    {move || {
                        if selected_item.read().is_empty() {
                            view! { "Select an Item to Reroll" }.into_any()
                        } else {
                            match reroll_price() {
                                Some(price) => {
                                    view! {
                                        "Reroll for "
                                        <span class="font-bold text-fuchsia-300">
                                            {price.get()}
                                        </span>
                                        <GemsIcon />
                                    }
                                        .into_any()
                                }
                                None => view! { "This Item cannot be Rerolled" }.into_any(),
                            }
                        }
                    }}
                </div>
            </MenuButton>
        </div>
    }
}

#[component]
pub fn TemperDetails(selected_item: RwSignal<SelectedItem>) -> impl IntoView {
    let backend: BackendClient = expect_context();
    let town_context: TownContext = expect_context();
    let busy = town_context.inventory_busy();
    let data_context: DataContext = expect_context();
    let toaster: Toasts = expect_context();

    let temper_result = RwSignal::new(None::<f32>);
    let selected_item_index = RwSignal::new(None::<usize>);

    Effect::new(move || {
        let current_index = selected_item.with(|selected_item| match selected_item {
            SelectedItem::InMarket(item) => Some(item.index),
            _ => None,
        });
        if current_index != selected_item_index.get_untracked() {
            selected_item_index.set(current_index);
            temper_result.set(None);
        }
    });

    let temper_price = move || {
        selected_item.with(|selected_item| match selected_item {
            SelectedItem::InMarket(item) => {
                let item_base = data_context.get_item_base(&item.item_specs);
                forge::temper_item_price(&item_base, &item.item_specs.modifiers)
            }
            _ => None,
        })
    };

    let do_temper = {
        let character_id = town_context.character.read_untracked().character_id;
        move || {
            if let SelectedItem::InMarket(item) = selected_item.get() {
                town_context.spawn_inventory_request(async move {
                    temper_result.try_set(None);
                    match backend
                        .forge_temper(&ForgeTemperRequest {
                            character_id,
                            item_index: item.index as u32,
                        })
                        .await
                    {
                        Ok(response) => {
                            let updated_item_specs =
                                response.inventory.bag.get(item.index).cloned();

                            if let Some(updated_item_specs) = updated_item_specs {
                                temper_result.try_set(Some(
                                    updated_item_specs.modifiers.quality
                                        - item.item_specs.modifiers.quality,
                                ));
                                selected_item.set(SelectedItem::InMarket(SelectedMarketItem {
                                    item_specs: Arc::new(updated_item_specs),
                                    ..item
                                }));
                            }

                            town_context.inventory.set(response.inventory);
                            town_context.character.write().resource_gems = response.resource_gems;
                        }
                        Err(error) => show_toast(
                            toaster,
                            format!("Failed to temper item: {error}"),
                            ToastVariant::Error,
                        ),
                    }
                });
            }
        }
    };

    view! {
        <div class="flex h-full w-full flex-col justify-between">
            <CardInsetTitle>
                <span class="inline-flex items-center gap-1">
                    "Temper Item"
                    <HelpTooltip text="Add Quality to an Item, up to a maximum of 50%." />
                </span>
            </CardInsetTitle>

            <div class="flex flex-col gap-2">
                <ItemDetails selected_item show_affixes=true />
                <div class="min-h-[1.5em] text-center text-sm font-semibold text-zinc-400 xl:text-base">
                    {move || {
                        temper_result.get().map(|quality| format!("+{quality:.0}% Quality"))
                    }}
                </div>
            </div>

            <MenuButton
                on:click=move |_| do_temper()
                disabled=Signal::derive(move || {
                    busy.get()
                        || temper_price()
                            .is_none_or(|price| {
                                price.get() > town_context.character.read().resource_gems.get()
                            })
                })
            >
                <div class="flex h-[2em] w-full items-center justify-center gap-1 text-zinc-400">
                    {move || {
                        if selected_item.read().is_empty() {
                            view! { "Select an Item to Temper" }.into_any()
                        } else {
                            match temper_price() {
                                Some(price) => {
                                    view! {
                                        "Add "
                                        <span class="text-white font-bold">"1-5% Quality"</span>
                                        " for "
                                        <span class="font-bold text-fuchsia-300">
                                            {price.get()}
                                        </span>
                                        <GemsIcon />
                                    }
                                        .into_any()
                                }
                                None => view! { "Item has reached Maximum Quality" }.into_any(),
                            }
                        }
                    }}
                </div>
            </MenuButton>
        </div>
    }
}

#[component]
pub fn SacrificeDetails(selected_item: RwSignal<SelectedItem>) -> impl IntoView {
    let backend: BackendClient = expect_context();
    let town_context: TownContext = expect_context();
    let busy = town_context.inventory_busy();
    let toaster: Toasts = expect_context();

    let sacrifice_price = move || {
        selected_item.with(|selected| match selected {
            SelectedItem::InMarket(item)
                if !item.item_specs.categories.contains(&ItemCategory::Soul) =>
            {
                Some(forge::sacrifice_price(&item.item_specs))
            }
            _ => None,
        })
    };

    let soul_selected = move || {
        selected_item.with(|selected| {
            matches!(
                selected,
                SelectedItem::InMarket(item)
                    if item.item_specs.categories.contains(&ItemCategory::Soul)
            )
        })
    };

    let do_sacrifice = {
        let character_id = town_context.character.read_untracked().character_id;
        move || {
            if let SelectedItem::InMarket(item) = selected_item.get() {
                town_context.spawn_inventory_request(async move {
                    match backend
                        .forge_sacrifice(&ForgeSacrificeRequest {
                            character_id,
                            item_index: item.index as u32,
                        })
                        .await
                    {
                        Ok(response) => {
                            let updated_item = response.inventory.bag.get(item.index).cloned();
                            town_context.inventory.set(response.inventory);
                            town_context.character.write().resource_gems = response.resource_gems;
                            if let Some(updated_item) = updated_item {
                                selected_item.set(SelectedItem::InMarket(SelectedMarketItem {
                                    item_specs: Arc::new(updated_item),
                                    ..item
                                }));
                            } else {
                                selected_item.set(SelectedItem::None);
                            }
                        }
                        Err(error) => show_toast(
                            toaster,
                            format!("Failed to sacrifice item: {error}"),
                            ToastVariant::Error,
                        ),
                    }
                });
            }
        }
    };

    let do_discard = {
        let character_id = town_context.character.read_untracked().character_id;
        move || {
            if let SelectedItem::InMarket(item) = selected_item.get()
                && item.item_specs.categories.contains(&ItemCategory::Soul)
            {
                town_context.spawn_inventory_request(async move {
                    match backend
                        .inventory_delete(&InventoryDeleteRequest {
                            character_id,
                            item_indexes: vec![item.index as u8],
                        })
                        .await
                    {
                        Ok(response) => {
                            // Removing an item compacts the bag, so the item that was directly to
                            // its right now occupies the discarded item's index.
                            let next_item = response
                                .inventory
                                .bag
                                .get(item.index)
                                .and_then(|next_item| {
                                    inventory_grid_item(
                                        next_item,
                                        item.index,
                                        InventoryItemEligibility::Any,
                                    )
                                })
                                .map(SelectedItem::InMarket)
                                .unwrap_or(SelectedItem::None);

                            town_context.inventory.set(response.inventory);
                            town_context.character.update(|character| {
                                character.resource_gold = response.resource_gold;
                                character.resource_gems = response.resource_gems;
                            });
                            selected_item.set(next_item);
                        }
                        Err(error) => show_toast(
                            toaster,
                            format!("Failed to discard soul: {error}"),
                            ToastVariant::Error,
                        ),
                    }
                });
            }
        }
    };

    // let try_sacrifice = move || {
    //     (confirm_context.confirm)(
    //         "Sacrificing destroys this item and extracts one random affix. Continue?".into(),
    //         Arc::new(do_sacrifice),
    //     );
    // };

    view! {
        <div class="flex h-full w-full flex-col justify-between">
            <CardInsetTitle>
                <span class="inline-flex items-center gap-1">
                    "Sacrifice Item"
                    <HelpTooltip text="Destroy a Rare Item with four affixes to extract one affix as a matching Item Soul." />
                </span>
            </CardInsetTitle>
            <ItemDetails selected_item show_affixes=true />
            <div class="flex gap-1 xl:gap-2 w-full">
                <MenuButton
                    on:click=move |_| do_sacrifice()
                    disabled=Signal::derive(move || {
                        busy.get()
                            || sacrifice_price()
                                .is_none_or(|price| {
                                    price.get() > town_context.character.read().resource_gems.get()
                                })
                    })
                    class:w-full
                >
                    <div class="flex w-full items-center justify-center gap-1 text-zinc-400 h-[2em]">
                        {move || {
                            match sacrifice_price() {
                                Some(price) => {
                                    view! {
                                        "Sacrifice for "
                                        <span class="font-bold text-fuchsia-300">
                                            {price.get()}
                                        </span>
                                        <GemsIcon />
                                    }
                                        .into_any()
                                }
                                None => view! { "Sacrifice Item" }.into_any(),
                            }
                        }}
                    </div>
                </MenuButton>
                <MenuButtonRed
                    on:click=move |_| do_discard()
                    disabled=Signal::derive(move || busy.get() || !soul_selected())
                    class:w-full
                >
                    "Discard"
                </MenuButtonRed>
            </div>
        </div>
    }
}

#[component]
pub fn ImbueDetails(
    selected_item: RwSignal<SelectedItem>,
    selected_soul: RwSignal<SelectedItem>,
) -> impl IntoView {
    let backend: BackendClient = expect_context();
    let town_context: TownContext = expect_context();
    let busy = town_context.inventory_busy();
    let toaster: Toasts = expect_context();
    let data_context: DataContext = expect_context();

    let compatible = move || {
        selected_item.with(|selected_item| {
            selected_soul.with(|selected_soul| match (selected_item, selected_soul) {
                (SelectedItem::InMarket(item), SelectedItem::InMarket(soul)) => {
                    data_context.item_affixes.with(|item_affixes| {
                        forge::is_compatible_soul(item_affixes, &item.item_specs, &soul.item_specs)
                    })

                    // soul.item_specs
                    //     .categories
                    //     .is_superset(&item.item_specs.categories)
                    //     && soul.item_specs.affixes.first().is_some_and(|soul_affix| {
                    //         soul_affix.base_item_id.is_some()
                    //             || !item.item_specs.affixes.iter().any(|affix| {
                    //                 let item_affixes = data_context.item_affixes.read_untracked();
                    //                 let affix_family =
                    //                     item_affixes.get(&affix.affix_id).map(|a| &a.family);
                    //                 let soul_affix_family =
                    //                     item_affixes.get(&soul_affix.affix_id).map(|a| &a.family);

                    //                 affix.affix_type != AffixType::Soul
                    //                     && soul_affix_family == affix_family
                    //             }) && (item.item_specs.modifiers.rarity != ItemRarity::Unique
                    //                 || soul.item_specs.categories.contains(&ItemCategory::Eldritch))
                    //     })
                }
                _ => false,
            })
        })
    };

    let do_imbue = {
        let character_id = town_context.character.read_untracked().character_id;
        move || {
            if let (SelectedItem::InMarket(item), SelectedItem::InMarket(soul)) =
                (selected_item.get(), selected_soul.get())
            {
                town_context.spawn_inventory_request(async move {
                    match backend
                        .forge_imbue(&ForgeImbueRequest {
                            character_id,
                            item_index: item.index as u32,
                            soul_index: soul.index as u32,
                        })
                        .await
                    {
                        Ok(response) => {
                            let result_index = if soul.index < item.index {
                                item.index.saturating_sub(1)
                            } else {
                                item.index
                            };
                            let result_item = response.inventory.bag.get(result_index).cloned();

                            town_context.inventory.set(response.inventory);
                            selected_soul.set(SelectedItem::None);
                            if let Some(result_item) = result_item {
                                selected_item.set(SelectedItem::InMarket(SelectedMarketItem {
                                    index: result_index,
                                    item_specs: Arc::new(result_item),
                                    ..item
                                }));
                            } else {
                                selected_item.set(SelectedItem::None);
                            }
                        }
                        Err(error) => show_toast(
                            toaster,
                            format!("Failed to imbue item: {error}"),
                            ToastVariant::Error,
                        ),
                    }
                });
            }
        }
    };

    // let try_imbue = move || {
    //     let replacing = selected_item.with(|selected| match selected {
    //         SelectedItem::InMarket(item) => {
    //             item.item_specs.modifiers.count_affixes(AffixType::Soul) > 0
    //         }
    //         _ => false,
    //     });
    //     let message = if replacing {
    //         "Imbuing consumes the selected Soul and replaces the existing Soul affix. Continue?"
    //     } else {
    //         "Imbuing consumes the selected Soul. Continue?"
    //     };
    //     (confirm_context.confirm)(message.into(), Arc::new(do_imbue));
    // };

    view! {
        <div class="flex h-full w-full min-h-0 flex-col justify-between gap-2">
            <CardInsetTitle>
                <span class="inline-flex items-center gap-1">
                    "Imbue Item"
                    <HelpTooltip text="Imbue a Rare or Soulforged Item using an Item Soul of the same category." />
                </span>
            </CardInsetTitle>
            <div class="flex flex-col gap-2 xl:gap-4 overflow-y-auto">
                <ItemDetails selected_item show_affixes=true />
                <ItemDetails selected_item=selected_soul show_affixes=true compact=true />
            </div>
            <MenuButton
                on:click=move |_| do_imbue()
                disabled=Signal::derive(move || busy.get() || !compatible())
            >
                {move || {
                    if compatible() { "Imbue Item" } else { "Select a compatible Item and Soul" }
                }}
            </MenuButton>
        </div>
    }
}

#[component]
pub fn UpgradeUniqueDetails(selected_item: RwSignal<SelectedItem>) -> impl IntoView {
    let backend: BackendClient = expect_context();
    let town_context: TownContext = expect_context();
    let busy = town_context.inventory_busy();
    let data_context: DataContext = expect_context();
    let toaster: Toasts = expect_context();
    let confirm_context: ConfirmContext = expect_context();

    let user_gems = move || town_context.character.read().resource_gems.get();

    let wrong_item = move || {
        selected_item.with(|selected_item| match selected_item {
            SelectedItem::InMarket(item) => {
                let item_base = data_context.get_item_base(&item.item_specs);
                item_base.upgrade_levels.is_empty()
            }
            _ => true,
        })
    };

    let do_upgrade_item = {
        let character_id = town_context.character.read_untracked().character_id;
        move || {
            if let SelectedItem::InMarket(item) = selected_item.get() {
                town_context.spawn_inventory_request({
                    async move {
                        match backend
                            .forge_upgrade(&ForgeUpgradeRequest {
                                character_id,
                                item_index: item.index as u32,
                            })
                            .await
                        {
                            Ok(response) => {
                                let updated_item_specs =
                                    response.inventory.bag.get(item.index).cloned();

                                if let Some(updated_item_specs) = updated_item_specs {
                                    selected_item.try_set(SelectedItem::InMarket(
                                        SelectedMarketItem {
                                            item_specs: Arc::new(updated_item_specs),
                                            ..item
                                        },
                                    ));
                                }

                                town_context.inventory.set(response.inventory);
                                town_context.character.write().resource_gems =
                                    response.resource_gems;
                            }
                            Err(e) => show_toast(
                                toaster,
                                format!("Failed to forge item: {e}"),
                                ToastVariant::Error,
                            ),
                        }
                    }
                });
            }
        }
    };

    let try_upgrade_item = {
        let confirm_context = confirm_context.clone();
        move || {
            let do_upgrade_item = Arc::new(do_upgrade_item);
            let next_power_level = selected_item.with(|selected_item| match selected_item {
                SelectedItem::InMarket(item) => {
                    let item_base = data_context.get_item_base(&item.item_specs);
                    item_base
                        .upgrade_levels
                        .get(item.item_specs.modifiers.upgrade_level as usize)
                        .map(|next_upgrade_level| {
                            item.item_specs.required_level.max(*next_upgrade_level)
                        })
                }
                _ => None,
            });
            let character_power_level = town_context.character.read_untracked().power_level;

            if let Some(next_power_level) = next_power_level
                && next_power_level > character_power_level
            {
                (confirm_context.confirm)(
                    format!(
                        "Empowering this item will raise its required Power Level to {next_power_level}, above your Character Power Level of {character_power_level}, and make it unusable. Continue?"
                    ),
                    do_upgrade_item,
                );
            } else {
                do_upgrade_item();
            }
        }
    };

    let is_equipped = move || {
        selected_item.with(|selected_item| match selected_item {
            SelectedItem::InMarket(selected_item) => selected_item.recipient.is_some(),
            _ => false,
        })
    };

    let upgrade_price = move || {
        selected_item.with(|selected_item| match selected_item {
            SelectedItem::InMarket(item) => {
                let item_base = data_context.get_item_base(&item.item_specs);
                forge::upgrade_item_price(&item_base, &item.item_specs.modifiers)
            }
            _ => None,
        })
    };

    view! {
        <div class="w-full h-full flex flex-col justify-between relative">
            <CardInsetTitle>
                <span class="inline-flex items-center gap-1">
                    "Empower Unique Item"
                    <HelpTooltip text="Empower upgrades a low-level Unique Item into a stronger version of itself. The maximum Empower level is determined by the Item Level." />
                </span>
            </CardInsetTitle>

            <div class="flex flex-col">
                <span class="text-pink-400 font-bold text-sm xl:text-base">
                    {move || is_equipped().then_some("Equipped Item")}
                </span>
                <ItemDetails selected_item show_affixes=true />
            </div>

            <div class="flex flex-col gap-1 xl:gap-2">
                <MenuButton
                    on:click=move |_| try_upgrade_item()
                    disabled=Signal::derive({
                        move || {
                            busy.get()
                                || upgrade_price().is_none_or(|price| price.get() > user_gems())
                        }
                    })
                >
                    // class:mb-1
                    // class:xl:mb-2
                    <div class="w-full flex justify-center items-center gap-1 text-zinc-400 h-[2em]">
                        {move || {
                            if wrong_item() {
                                view! { "Item cannot be empowered" }.into_any()
                            } else if selected_item.read().is_empty() {
                                view! { "Select a Unique item to empower" }.into_any()
                            } else {
                                let upgrade_price = upgrade_price();
                                match upgrade_price {
                                    Some(upgrade_price) => {
                                        view! {
                                            "Empower for "
                                            <span class="text-fuchsia-300 font-bold">
                                                {upgrade_price.get()}
                                            </span>
                                            <GemsIcon />
                                        }
                                            .into_any()
                                    }
                                    None => {
                                        view! { "Item has reached its maximum potential" }
                                            .into_any()
                                    }
                                }
                            }
                        }}
                    </div>
                </MenuButton>

            </div>
        </div>
    }
}

#[component]
fn GambleBrowser(gamble_category: RwSignal<Option<ItemCategory>>) -> impl IntoView {
    // let settings: SettingsContext = expect_context();

    view! {
        <div class="grid h-full min-h-0 w-full grid-cols-3 sm:grid-cols-6 content-start overflow-y-auto
        gap-1 xl:gap-x-3 xl:gap-y-2 px-2 xl:px-3 py-1 xl:py-2">
            {GAMBLE_ITEM_CATEGORIES
                .map(|item_category| {
                    let label = loot_filter_category_to_str(item_category);
                    view! {
                        <div class="relative aspect-[2/3] w-full min-w-0">
                            <MenuListRow
                                class="group h-full min-w-0 overflow-hidden"
                                selected=Signal::derive(move || {
                                    gamble_category.get() == item_category
                                })
                                on_click=move || gamble_category.set(item_category)
                                title=label
                            >
                                <div class="flex h-full flex-col items-center">
                                    <div class="relative min-h-0 w-full flex-1">
                                        <img
                                            draggable="false"
                                            src=img_asset(gamble_category_icon(item_category))
                                            alt=format!("{label} gamble category")
                                            class="absolute sepia-70 brightness-70 inset-0 h-full w-full object-contain p-1 opacity-80 transition-opacity duration-150 group-hover:opacity-100 xl:p-2"
                                        />
                                        <div
                                            aria-hidden="true"
                                            class="pointer-events-none absolute inset-0 flex items-center justify-center"
                                        >
                                            <span class="relative font-display text-7xl font-bold text-black/50 [-webkit-text-stroke:1px_rgba(254,243,199,0.35)] [text-shadow:0_4px_4px_rgba(0,0,0,0.95),0_0_12px_rgba(245,158,11,0.4)] xl:text-8xl">
                                                "?"
                                            </span>
                                        </div>
                                    </div>
                                // <div class="flex h-10 w-full shrink-0 items-center justify-center overflow-hidden px-1 pb-1.5 text-center text-[0.55rem] font-semibold leading-[1.05] text-zinc-200 xl:h-11 xl:text-[0.65rem]">
                                // {label}
                                // </div>
                                </div>
                            </MenuListRow>
                        </div>
                    }
                })}
        </div>
    }
}

fn gamble_category_icon(item_category: Option<ItemCategory>) -> &'static str {
    use ItemCategory::*;

    match item_category {
        None => "ui/gamble/any_item.webp",
        Some(MeleeWeapon1H | AttackWeapon | MeleeWeapon) => "ui/gamble/melee_weapon_1h.webp",
        Some(MeleeWeapon2H) => "ui/gamble/melee_weapon_2h.webp",
        Some(RangedWeapon) => "ui/gamble/ranged_weapon.webp",
        Some(SpellWeapon) => "ui/gamble/spell_weapon.webp",
        Some(Shield) => "ui/gamble/shield.webp",
        Some(Focus) => "ui/gamble/focus.webp",
        Some(Helmet) => "ui/gamble/helmet.webp",
        Some(Body | Armor) => "ui/gamble/body.webp",
        Some(Gloves) => "ui/gamble/gloves.webp",
        Some(Boots) => "ui/gamble/boots.webp",
        Some(Accessory | Cloak) => "ui/gamble/accessory.webp",
        Some(Amulet) => "ui/gamble/amulet.webp",
        Some(Ring | Jewelry) => "ui/gamble/ring.webp",
        Some(Map) => "ui/gamble/edict.webp",
        Some(Rune | Soul | Eldritch | Remnant) => "ui/gamble/any_item.webp",
    }
}

#[component]
pub fn GambleDetails(
    selected_item: RwSignal<SelectedItem>,
    gamble_category: RwSignal<Option<ItemCategory>>,
) -> impl IntoView {
    let backend: BackendClient = expect_context();
    let town_context: TownContext = expect_context();
    let busy = town_context.inventory_busy();
    let toaster: Toasts = expect_context();

    let user_gems = move || town_context.character.read().resource_gems.get();

    let gamble_price = move || {
        forge::gamble_price(
            town_context.character.read().power_level,
            gamble_category.get(),
        )
        .get()
    };

    let gamble = {
        let character_id = town_context.character.read_untracked().character_id;
        move || async move {
            match backend
                .gamble_item(&GambleItemRequest {
                    character_id,
                    item_category: gamble_category.get_untracked(),
                })
                .await
            {
                Ok(response) => {
                    let updated_item_specs = { response.inventory.bag.last().cloned() };
                    if let Some(updated_item_specs) = updated_item_specs {
                        selected_item.try_set(SelectedItem::InMarket(SelectedMarketItem {
                            item_specs: Arc::new(updated_item_specs),
                            index: response.inventory.bag.len().saturating_sub(1),
                            owner_id: None,
                            owner_name: None,
                            recipient: None,
                            price: 0.0,
                            rejected: false,
                            created_at: Utc::now(),
                            deleted_at: None,
                            deleted_by: None,
                        }));
                    }

                    town_context.inventory.set(response.inventory);
                    town_context.character.write().resource_gems = response.resource_gems;
                }
                Err(e) => show_toast(
                    toaster,
                    format!("Failed to gamble item: {e}"),
                    ToastVariant::Error,
                ),
            }
        }
    };

    let do_sell_and_gamble = {
        let character_id = town_context.character.read_untracked().character_id;
        move |retry| {
            if let SelectedItem::InMarket(in_selected_item) = selected_item.get() {
                town_context.spawn_inventory_request({
                    async move {
                        match backend
                            .inventory_delete(&InventoryDeleteRequest {
                                character_id,
                                item_indexes: [in_selected_item.index as u8].into(),
                            })
                            .await
                        {
                            Ok(response) => {
                                town_context.inventory.set(response.inventory);
                                town_context.character.update(|character| {
                                    character.resource_gold = response.resource_gold;
                                    character.resource_gems = response.resource_gems;
                                });
                                selected_item.try_set(SelectedItem::None);
                                if retry {
                                    gamble().await;
                                }
                            }
                            Err(e) => show_toast(
                                toaster,
                                format!("Failed to sell item: {e}"),
                                ToastVariant::Error,
                            ),
                        }
                    }
                });
            }
        }
    };

    view! {
        <div class="w-full h-full flex flex-col justify-between relative">
            <CardInsetTitle>
                <span class="inline-flex items-center gap-1">
                    "Gamble"
                    <HelpTooltip text="Purchase a random Rare Item with 4 guaranteed Affixes and the highest available Base Level." />
                </span>
            </CardInsetTitle>

            <div class="flex flex-col w-full">
                // <div class="w-full flex items-center justify-center text-sm xl:text-base text-amber-400 font-bold gap-2">
                // {move || { loot_filter_category_to_str(gamble_category.get()) }}
                // </div>
                // <div class="w-full p-2 gap-2 flex items-center justify-center text-zinc-400 text-sm">
                // <span>"Item Category:"</span>
                // <SearchableDropdownMenu
                // options=GAMBLE_ITEM_CATEGORIES
                // .iter()
                // .map(|item_category| (
                // *item_category,
                // loot_filter_category_to_str(*item_category).to_string(),
                // ))
                // .collect()
                // chosen_option=gamble_category
                // />
                // </div>
                <ItemDetails selected_item show_affixes=true />
            </div>

            <div class="flex flex-col gap-2 w-full">
                <div class="w-full flex items-center justify-center text-sm xl:text-base text-amber-300 font-display gap-2">
                    {move || { loot_filter_category_to_str(gamble_category.get()) }}
                </div>
                <Separator />
                <div class="w-full flex items-center gap-1 text-lg text-zinc-400 p-2">
                    "Price: "
                    <span class="text-fuchsia-300 font-bold">
                        {move || format!("{:.0}", gamble_price())}
                    </span> <GemsIcon />
                </div>
                <div class="flex gap-1 xl:gap-2 w-full text-white">
                    <MenuButton
                        on:click=move |_| town_context.spawn_inventory_request(gamble())
                        disabled=Signal::derive(move || busy.get() || gamble_price() > user_gems())
                        class:w-full
                    >
                        {move || {
                            if selected_item.read().is_empty() { "Gamble" } else { "Keep & Retry" }
                        }}
                    </MenuButton>

                    <MenuButtonRed
                        on:click=move |_| do_sell_and_gamble(true)
                        disabled=Signal::derive({
                            move || {
                                busy.get() || gamble_price() > user_gems()
                                    || selected_item.read().is_empty()
                            }
                        })
                        class:w-full
                    >
                        "Discard & Retry"
                    </MenuButtonRed>
                </div>

                <div class="grid grid-cols-2 gap-1 xl:gap-2 w-full xl:mt-2 mb-1">
                    <div></div>

                    <MenuButtonRed
                        on:click=move |_| do_sell_and_gamble(false)
                        disabled=Signal::derive(move || {
                            busy.get() || selected_item.read().is_empty()
                        })
                        class:w-full
                    >
                        "Discard"
                    </MenuButtonRed>
                </div>
            </div>
        </div>
    }
}
