use leptos::prelude::*;
use std::sync::Arc;

use shared::http::client::{
    InventoryDeleteRequest, InventoryEquipRequest, InventorySortRequest, InventoryUnequipRequest,
};

use crate::components::{
    backend_client::BackendClient,
    shared::{
        inventory::{Inventory, InventoryConfig, InventoryEquipFilter},
        loot_filter::LootFilterPanel,
        resources::{ResourceReward, show_resource_reward},
    },
    town::TownContext,
    ui::toast::*,
};

pub(super) async fn sell_inventory_items(
    backend: BackendClient,
    town_context: TownContext,
    toaster: Toasts,
    sell_reward: RwSignal<ResourceReward>,
    item_indexes: Vec<u8>,
) {
    let character_id = town_context.character.read_untracked().character_id;
    match backend
        .inventory_delete(&InventoryDeleteRequest {
            character_id,
            item_indexes: item_indexes.clone(),
        })
        .await
    {
        Ok(response) => {
            town_context
                .selected_item_index
                .update(|selected_item_index| {
                    if let Some(index) = *selected_item_index {
                        *selected_item_index = if item_indexes.contains(&index) {
                            None
                        } else {
                            let removed_before =
                                item_indexes.iter().filter(|&&sold| sold < index).count();
                            Some(index.saturating_sub(removed_before as u8))
                        };
                    }
                });
            town_context.inventory.set(response.inventory);
            town_context.character.update(|character| {
                character.resource_gold = response.resource_gold;
                character.resource_gems = response.resource_gems;
            });
            show_resource_reward(sell_reward, response.gold_reward, response.gems_reward);
        }
        Err(error) => show_toast(
            toaster,
            format!("Failed to sell items: {error}"),
            ToastVariant::Error,
        ),
    }
}

#[component]
pub fn TownInventoryPanel(
    open: RwSignal<bool>,
    #[prop(default = false)] view_only: bool,
) -> impl IntoView {
    let backend = expect_context::<BackendClient>();
    let toaster = expect_context::<Toasts>();
    let town_context = expect_context::<TownContext>();
    let busy = town_context.inventory_busy();

    let open_loot_filter = RwSignal::new(false);
    let sell_reward = RwSignal::new(Default::default());

    let on_equip = move |item_index| {
        if busy.get_untracked() {
            return;
        }
        let character_id = town_context.character.read_untracked().character_id;
        town_context
            .equip_filter
            .with(|equip_filter| match equip_filter {
                InventoryEquipFilter::Slot => town_context.spawn_inventory_request({
                    async move {
                        match backend
                            .inventory_equip(&InventoryEquipRequest {
                                character_id,
                                item_index,
                            })
                            .await
                        {
                            Ok(response) => {
                                town_context.inventory.set(response.inventory);
                            }
                            Err(e) => show_toast(
                                toaster,
                                format!("Failed to equip item: {e}"),
                                ToastVariant::Error,
                            ),
                        }
                    }
                }),
                InventoryEquipFilter::Map(_)
                | InventoryEquipFilter::Rune
                | InventoryEquipFilter::Bag => {
                    town_context.selected_item_index.set(Some(item_index));
                    town_context.open_inventory.set(false);
                }
            })
    };

    let on_unequip = move |item_slot| {
        let character_id = town_context.character.read_untracked().character_id;
        town_context
            .equip_filter
            .with(|equip_filter| match equip_filter {
                InventoryEquipFilter::Slot => town_context.spawn_inventory_request({
                    async move {
                        match backend
                            .inventory_unequip(&InventoryUnequipRequest {
                                character_id,
                                item_slot,
                            })
                            .await
                        {
                            Ok(response) => town_context.inventory.set(response.inventory),
                            Err(e) => show_toast(
                                toaster,
                                format!("Failed to unequip item: {e}"),
                                ToastVariant::Error,
                            ),
                        }
                    }
                }),
                InventoryEquipFilter::Map(_)
                | InventoryEquipFilter::Rune
                | InventoryEquipFilter::Bag => {}
            })
    };

    let on_sell = move |item_indexes: Vec<u8>| {
        town_context.spawn_inventory_request(sell_inventory_items(
            backend,
            town_context,
            toaster,
            sell_reward,
            item_indexes,
        ))
    };

    let on_sort = move |sort_type| {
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
                Err(e) => show_toast(
                    toaster,
                    format!("Failed to sort inventory: {e}"),
                    ToastVariant::Error,
                ),
            }
        });
    };

    let inventory_config = if view_only {
        InventoryConfig {
            player_inventory: town_context.inventory,
            ..Default::default()
        }
    } else {
        InventoryConfig {
            player_inventory: town_context.inventory,
            // loot_preference: None,
            on_loot_filter: Some(Arc::new(move || open_loot_filter.set(true))),
            on_unequip: Some(Arc::new(on_unequip)),
            on_equip: Some(Arc::new(on_equip)),
            on_sell: Some(Arc::new(on_sell)),
            on_sort: Some(Arc::new(on_sort)),
            busy: Some(busy),
            sell_reward,
            power_level: Signal::derive(move || town_context.character.read().power_level),
            equip_filter: town_context.equip_filter.into(),
        }
    };

    Effect::new(move || {
        if !open.get() {
            open_loot_filter.set(false);
        }
    });

    let loot_filter = RwSignal::new(Default::default());

    view! {
        <Inventory open=open inventory=inventory_config />
        <LootFilterPanel
            open=open_loot_filter
            loot_filter=loot_filter
            character_id=town_context.character.read_untracked().character_id
            character_name=town_context.character.read_untracked().name.clone()
        />
    }
}
