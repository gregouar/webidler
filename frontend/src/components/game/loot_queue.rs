use std::sync::Arc;

use leptos::{html::*, prelude::*, reactive::traits::Track};

use leptos_use_watch_debounce_throttle::watch_throttled;
use shared::{
    computations,
    data::{
        area::AreaLevel,
        item::{ItemRarity, ItemSpecs},
        item_affix::{AffixEffectScope, affix_group_id, aggregate_effects},
        loot::{LootState, QueuedLoot},
        modifier::invert_formatted_effect_value,
        player::EquippedSlot,
        stat_effect::DamageType,
    },
    messages::client::PickUpLootMessage,
};

use crate::components::{
    accessibility::AccessibilityContext,
    data_context::DataContext,
    game::{GameContext, websocket::WebsocketContext},
    settings::SettingsContext,
    shared::{
        item_card::ItemCard,
        loot_filter::{FilterRule, FilterRuleType, LootFilter},
        resources::{ResourceReward, ResourceRewardOverlay},
    },
    ui::{toast::*, tooltip::DynamicTooltipPosition},
};

#[component]
pub fn LootQueue() -> impl IntoView {
    let conn: WebsocketContext = expect_context();
    let accessibility: AccessibilityContext = expect_context();
    let settings: SettingsContext = expect_context();
    let game_context: GameContext = expect_context();
    let data_context: DataContext = expect_context();
    let toaster: Toasts = expect_context();

    let pickup_loot = {
        let conn = conn.clone();
        move |loot_identifier| {
            game_context.queued_loot.update(|queued_loot| {
                if let Some(loot) = queued_loot
                    .iter_mut()
                    .find(|loot| loot.identifier == loot_identifier)
                {
                    loot.state = LootState::HasDisappeared
                }
            });

            conn.send(
                &PickUpLootMessage {
                    loot_identifier,
                    sell: false,
                }
                .into(),
            );
        }
    };

    let sell_loot = move |loot_identifier| {
        game_context.queued_loot.update(|queued_loot| {
            if let Some(loot) = queued_loot
                .iter_mut()
                .find(|loot| loot.identifier == loot_identifier)
            {
                loot.state = LootState::Sold
            }
        });

        conn.send(
            &PickUpLootMessage {
                loot_identifier,
                sell: true,
            }
            .into(),
        );
    };

    let hover_lock = RwSignal::new(None);
    Effect::new(move || {
        if let Some(hovered_identifier) = hover_lock.get() {
            let still_active = game_context.queued_loot.with(|queue| {
                queue.iter().any(|loot| {
                    loot.identifier == hovered_identifier && !loot.state.has_disappeared()
                })
            });
            if !still_active {
                // A card can disappear without firing mouseleave.
                hover_lock.set(None);
            }
        }
    });

    let loot_state = move |loot_identifier| {
        game_context
            .queued_loot
            .read()
            .iter()
            .find(|l| l.identifier == loot_identifier)
            .map(|l| l.state)
            .unwrap_or_default()
    };

    let position_index = move |loot_identifier| {
        game_context
            .queued_loot
            .read()
            .iter()
            .filter(|l| !l.state.has_disappeared() || l.identifier == loot_identifier)
            .rev()
            .position(|l| l.identifier == loot_identifier)
            .unwrap_or_default()
    };

    let position_index_untracked = move |loot_identifier| {
        game_context
            .queued_loot
            .read_untracked()
            .iter()
            .filter(|l| !l.state.has_disappeared() || l.identifier == loot_identifier)
            .rev()
            .position(|l| l.identifier == loot_identifier)
            .unwrap_or_default()
    };

    let position_style = move |loot_identifier| {
        format!(
            "left: {}%;",
            10 + position_index_untracked(loot_identifier).clamp(0, 4) * 18
        )
    };

    let animation_style = move |loot_identifier| {
        let state = loot_state(loot_identifier);
        match state {
            LootState::Normal => "animation: loot-float 2.5s ease-in-out infinite;",
            LootState::WillDisappear => "animation: loot-vibrate 0.3s linear infinite;",
            LootState::HasDisappeared | LootState::Sold => {
                "animation: loot-pickup 0.3s ease forwards; pointer-events: none;"
            }
        }
    };

    let loot_filter = game_context.loot_filter;
    let queued_loot = Signal::derive(move || {
        game_context.player_inventory.track(); // Track to retry pickup if inventory changes
        if loot_filter.read().immediate_mode {
            game_context
                .queued_loot
                .read()
                .iter()
                .find(|l| !l.state.has_disappeared())
                .cloned()
        } else {
            game_context
                .queued_loot
                .read()
                .iter()
                .find(|l| l.state == LootState::WillDisappear)
                .cloned()
        }
    });

    let no_more_space = RwSignal::new(false);
    let _ = watch_throttled(
        move || queued_loot.get(),
        {
            let pickup_loot = pickup_loot.clone();
            let sell_loot = sell_loot.clone();
            move |queued_loot: &Option<QueuedLoot>, _, _| {
                if let Some(queued_loot) = queued_loot {
                    match filter_loot(data_context, loot_filter, &queued_loot.item_specs) {
                        Some(FilterRuleType::Pickup) => {
                            if game_context.player_inventory.read_untracked().bag.len()
                                < game_context.player_inventory.read_untracked().max_bag_size
                                    as usize
                            {
                                pickup_loot(queued_loot.identifier);
                                if !game_context.open_inventory.get_untracked() {
                                    game_context.has_unseen_filtered_loot.set(true);
                                }
                                no_more_space.set(false);
                            } else {
                                no_more_space.set(true);
                            }
                        }
                        Some(FilterRuleType::Sell) => {
                            sell_loot(queued_loot.identifier);
                        }
                        None => {}
                    }
                }
            }
        },
        100.0,
    );

    let _ = watch_throttled(
        move || no_more_space.get(),
        move |no_more_space, _, _| {
            if *no_more_space {
                show_toast(toaster, "No more space in bag!", ToastVariant::Warning);
            }
        },
        5000.0,
    );

    view! {
        <div class="relative w-full z-0 pr-4">
            <For
                each=move || game_context.queued_loot.get().into_iter()
                key=|loot| loot.identifier
                let(loot)
            >
                {
                    let item_rarity = loot.item_specs.modifiers.rarity;
                    let gold_price = loot.item_specs.gold_price;
                    let gems_price = computations::item_gems_price(
                        loot.item_specs.modifiers.level,
                        item_rarity,
                        game_context.realm.get_untracked().is_ssf(),
                    );
                    let can_sell = !matches!(loot.item_specs.modifiers.rarity, ItemRarity::Unique);
                    let resource_reward = Signal::derive(move || {
                        if matches!(loot_state(loot.identifier), LootState::Sold) {
                            (loot.identifier as u64 + 1, gold_price, gems_price)
                        } else {
                            ResourceReward::default()
                        }
                    });
                    let is_new = RwSignal::new(true);
                    let stack_style = move || {
                        format!(
                            "animation: loot-drop 1.3s ease forwards; position: relative; z-index: {};",
                            position_index(loot.identifier),
                        )
                    };
                    let saved_position_style = RwSignal::new(position_style(loot.identifier));
                    Effect::new(move || {
                        if hover_lock.read().is_none() {
                            let _ = game_context.queued_loot.read();
                            saved_position_style.set(position_style(loot.identifier));
                            is_new.set(false);
                        }
                    });

                    view! {
                        <div style=stack_style>
                            <div
                                class="
                                absolute bottom-0 w-[12%] aspect-[2/3]
                                transition-all duration-500 ease
                                pointer-events-none
                                will-change-transform
                                "
                                style=move || {
                                    format!(
                                        "{} {}",
                                        animation_style(loot.identifier),
                                        saved_position_style.get(),
                                    )
                                }
                            >
                                <div
                                    class=move || {
                                        format!(
                                            "
                                            relative
                                            transition-all duration-200 ease-in-out
                                            translate-y-1/2 hover:translate-y-1/4
                                            {}
                                            ",
                                            if settings.uses_surface_effects() {
                                                "drop-shadow-[0_0_10px_rgba(0,0,0,0.45)]"
                                            } else {
                                                ""
                                            },
                                        )
                                    }
                                    class:pointer-events-auto=move || !is_new.get()
                                    class:pointer-events-none=move || is_new.get()
                                    on:click={
                                        let pickup_loot = pickup_loot.clone();
                                        move |_| pickup_loot(loot.identifier)
                                    }
                                    on:mouseenter=move |_| {
                                        if !accessibility.is_on_mobile() {
                                            hover_lock.set(Some(loot.identifier));
                                        }
                                    }
                                    on:mouseleave=move |_| {
                                        if hover_lock.get_untracked() == Some(loot.identifier) {
                                            hover_lock.set(None);
                                        }
                                    }

                                    on:contextmenu={
                                        let sell_loot = sell_loot.clone();
                                        move |_| {
                                            if !accessibility.is_on_mobile()
                                                && item_rarity != ItemRarity::Unique
                                            {
                                                sell_loot(loot.identifier);
                                                hover_lock.set(None);
                                            }
                                        }
                                    }
                                >
                                    <ItemCard
                                        comparable_item_specs=loot
                                            .item_specs
                                            .slot
                                            .and_then(|slot| {
                                                game_context
                                                    .player_inventory
                                                    .read()
                                                    .equipped
                                                    .get(&slot)
                                                    .and_then(|equipped_slot| match equipped_slot {
                                                        EquippedSlot::MainSlot(item_specs) => {
                                                            Some(Arc::from(item_specs.clone()))
                                                        }
                                                        EquippedSlot::ExtraSlot(_) => None,
                                                    })
                                            })
                                        item_specs=Arc::new(loot.item_specs)
                                        tooltip_position=DynamicTooltipPosition::TopLeft
                                        class:shadow-lg
                                        power_level=Signal::derive(|| AreaLevel::MAX)
                                        can_sell
                                    />
                                </div>
                            </div>

                            <div
                                class="absolute bottom-0 w-[12%] aspect-[2/3] z-30 pointer-events-none"
                                style=saved_position_style
                            >
                                <ResourceRewardOverlay reward=resource_reward />
                            </div>

                        </div>
                    }
                }
            </For>
        </div>
    }
}

fn filter_loot(
    data_context: DataContext,
    loot_filter: RwSignal<LootFilter>,
    item_specs: &ItemSpecs,
) -> Option<FilterRuleType> {
    for rule in loot_filter
        .read()
        .rules
        .values()
        .filter(|rule| rule.enabled)
    {
        if verify_filter_rule(data_context, rule, item_specs) {
            return Some(rule.rule_type);
        }
    }
    None
}

fn verify_filter_rule(
    data_context: DataContext,
    filter_rule: &FilterRule,
    item_specs: &ItemSpecs,
) -> bool {
    let FilterRule {
        rule_type,
        rule_name: _,
        enabled,
        item_name,
        item_level,
        req_item_level,
        req_affix_level,
        max_power_shard_level,
        item_rarity,
        item_category,
        affix_filters,
        item_damages,
        item_damage_physical,
        item_damage_fire,
        item_damage_poison,
        item_damage_storm,
        item_crit_chance,
        item_crit_damage,
        item_cooldown,
        item_armor,
        item_block,
        stat_filters,
    } = filter_rule;

    if !enabled {
        return true;
    }

    let item_base = data_context.get_item_base(item_specs);

    if item_name
        .as_ref()
        .map(|item_name| item_base.name.as_str() != item_name.as_str())
        .unwrap_or_default()
    {
        return false;
    }

    if item_category
        .map(|item_category| !item_specs.categories.contains(&item_category))
        .unwrap_or_default()
    {
        return false;
    }

    if item_rarity
        .map(|item_rarity| !match rule_type {
            FilterRuleType::Pickup => item_specs.modifiers.rarity >= item_rarity,
            FilterRuleType::Sell => item_specs.modifiers.rarity <= item_rarity,
        })
        .unwrap_or_default()
    {
        return false;
    }

    for affix_filter in affix_filters.iter().flatten() {
        if !item_specs.affixes.iter().any(|affix| {
            affix.base_item_id == affix_filter.base_item_id
                && affix_group_id(&affix.affix_id) == affix_filter.affix_group_id
                && affix_filter
                    .min_level
                    .is_none_or(|min_level| match rule_type {
                        FilterRuleType::Pickup => affix.item_level >= min_level,
                        FilterRuleType::Sell => affix.item_level <= min_level,
                    })
        }) {
            return false;
        }
    }

    if item_level
        .map(|item_level| !match rule_type {
            FilterRuleType::Pickup => item_specs.modifiers.level >= item_level,
            FilterRuleType::Sell => item_specs.modifiers.level <= item_level,
        })
        .unwrap_or_default()
    {
        return false;
    }

    if req_item_level
        .map(|req_item_level| !match rule_type {
            FilterRuleType::Pickup => item_base.min_area_level >= req_item_level,
            FilterRuleType::Sell => item_base.min_area_level <= req_item_level,
        })
        .unwrap_or_default()
    {
        return false;
    }

    if req_affix_level
        .map(|req_affix_level| !match rule_type {
            FilterRuleType::Pickup => item_specs
                .affixes
                .iter()
                .any(|affix| affix.item_level >= req_affix_level),
            FilterRuleType::Sell => item_specs
                .affixes
                .iter()
                .all(|affix| affix.item_level <= req_affix_level),
        })
        .unwrap_or_default()
    {
        return false;
    }

    if max_power_shard_level
        .map(|max_power_shard_level| {
            item_specs
                .map_specs
                .as_ref()
                .and_then(|map_specs| map_specs.max_power_shard_level)
                .map(|item_max_power_shard_level| match rule_type {
                    FilterRuleType::Pickup => item_max_power_shard_level < max_power_shard_level,
                    FilterRuleType::Sell => item_max_power_shard_level > max_power_shard_level,
                })
                .unwrap_or(true)
        })
        .unwrap_or_default()
    {
        return false;
    }

    if item_damages
        .map(|item_damages| {
            item_specs
                .weapon_specs
                .as_ref()
                .map(|weapon_specs| {
                    let weapon_damage = weapon_specs.average_damages();
                    match rule_type {
                        FilterRuleType::Pickup => weapon_damage < item_damages,
                        FilterRuleType::Sell => weapon_damage > item_damages,
                    }
                })
                .unwrap_or(true)
        })
        .unwrap_or_default()
    {
        return false;
    }

    if item_damage_physical
        .map(|item_damage_physical| {
            item_specs
                .weapon_specs
                .as_ref()
                .map(|weapon_specs| {
                    let weapon_damage = weapon_specs.average_damage_type(DamageType::Physical);
                    match rule_type {
                        FilterRuleType::Pickup => weapon_damage < item_damage_physical,
                        FilterRuleType::Sell => weapon_damage > item_damage_physical,
                    }
                })
                .unwrap_or(true)
        })
        .unwrap_or_default()
    {
        return false;
    }

    if item_damage_fire
        .map(|item_damage_fire| {
            item_specs
                .weapon_specs
                .as_ref()
                .map(|weapon_specs| {
                    let weapon_damage = weapon_specs.average_damage_type(DamageType::Fire);
                    match rule_type {
                        FilterRuleType::Pickup => weapon_damage < item_damage_fire,
                        FilterRuleType::Sell => weapon_damage > item_damage_fire,
                    }
                })
                .unwrap_or(true)
        })
        .unwrap_or_default()
    {
        return false;
    }

    if item_damage_poison
        .map(|item_damage_poison| {
            item_specs
                .weapon_specs
                .as_ref()
                .map(|weapon_specs| {
                    let weapon_damage = weapon_specs.average_damage_type(DamageType::Poison);
                    match rule_type {
                        FilterRuleType::Pickup => weapon_damage < item_damage_poison,
                        FilterRuleType::Sell => weapon_damage > item_damage_poison,
                    }
                })
                .unwrap_or(true)
        })
        .unwrap_or_default()
    {
        return false;
    }

    if item_damage_storm
        .map(|item_damage_storm| {
            item_specs
                .weapon_specs
                .as_ref()
                .map(|weapon_specs| {
                    let weapon_damage = weapon_specs.average_damage_type(DamageType::Storm);
                    match rule_type {
                        FilterRuleType::Pickup => weapon_damage < item_damage_storm,
                        FilterRuleType::Sell => weapon_damage > item_damage_storm,
                    }
                })
                .unwrap_or(true)
        })
        .unwrap_or_default()
    {
        return false;
    }

    if item_crit_chance
        .map(|item_crit_chance| {
            item_specs
                .weapon_specs
                .as_ref()
                .map(|weapon_specs| {
                    let weapon_crit_chance = weapon_specs.crit_chance.value.get() as f64;
                    match rule_type {
                        FilterRuleType::Pickup => weapon_crit_chance < item_crit_chance,
                        FilterRuleType::Sell => weapon_crit_chance > item_crit_chance,
                    }
                })
                .unwrap_or(true)
        })
        .unwrap_or_default()
    {
        return false;
    }

    if item_crit_damage
        .map(|item_crit_damage| {
            item_specs
                .weapon_specs
                .as_ref()
                .map(|weapon_specs| {
                    let weapon_crit_damage = *weapon_specs.crit_damage;
                    match rule_type {
                        FilterRuleType::Pickup => weapon_crit_damage.get() < item_crit_damage,
                        FilterRuleType::Sell => weapon_crit_damage.get() > item_crit_damage,
                    }
                })
                .unwrap_or(true)
        })
        .unwrap_or_default()
    {
        return false;
    }

    if item_cooldown
        .map(|item_cooldown| {
            item_specs
                .weapon_specs
                .as_ref()
                .map(|weapon_specs| {
                    let weapon_cooldown = weapon_specs.cooldown.get() * 0.1;
                    match rule_type {
                        FilterRuleType::Pickup => weapon_cooldown > item_cooldown,
                        FilterRuleType::Sell => weapon_cooldown < item_cooldown,
                    }
                })
                .unwrap_or(true)
        })
        .unwrap_or_default()
    {
        return false;
    }

    if item_armor
        .map(|item_armor| {
            item_specs
                .armor_specs
                .as_ref()
                .map(|armor_specs| {
                    let armor = *armor_specs.armor;
                    match rule_type {
                        FilterRuleType::Pickup => armor < item_armor,
                        FilterRuleType::Sell => armor > item_armor,
                    }
                })
                .unwrap_or(true)
        })
        .unwrap_or_default()
    {
        return false;
    }

    if item_block
        .map(|item_block| {
            item_specs
                .armor_specs
                .as_ref()
                .map(|armor_specs| {
                    let block = armor_specs.block.get() as f64;
                    match rule_type {
                        FilterRuleType::Pickup => block < item_block,
                        FilterRuleType::Sell => block > item_block,
                    }
                })
                .unwrap_or(true)
        })
        .unwrap_or_default()
    {
        return false;
    }

    let effects = aggregate_effects(&item_specs.affixes, AffixEffectScope::Global, true).0;
    for stat_filter in stat_filters.iter() {
        if let Some(((stat_type, stat_modifier), stat_value, stat_excluded)) = stat_filter.as_ref()
        {
            let effect_value = effects
                .get(&(stat_type.clone(), *stat_modifier, false))
                .copied();

            if !stat_filter_matches(
                effect_value,
                *stat_value,
                *stat_excluded,
                *stat_modifier,
                *rule_type,
            ) {
                return false;
            }
        }
    }

    true
}

fn stat_filter_matches(
    effect_value: Option<f64>,
    filter_value: Option<f64>,
    exclude: bool,
    stat_modifier: shared::data::modifier::Modifier,
    rule_type: FilterRuleType,
) -> bool {
    let effect_value = effect_value.filter(|value| *value != 0.0);
    let filter_value = filter_value.filter(|value| *value != 0.0).map(|value| {
        (
            invert_formatted_effect_value(value, stat_modifier),
            value < 0.0,
        )
    });

    if exclude {
        match filter_value {
            Some((filter_value, is_negative)) => effect_value
                .map(|value| match (rule_type, is_negative) {
                    (FilterRuleType::Pickup, false) | (FilterRuleType::Sell, true) => {
                        value < filter_value
                    }
                    (FilterRuleType::Pickup, true) | (FilterRuleType::Sell, false) => {
                        value > filter_value
                    }
                })
                .unwrap_or(true),
            None => effect_value.is_none(),
        }
    } else {
        effect_value
            .map(|value| {
                filter_value
                    .map(
                        |(filter_value, is_negative)| match (rule_type, is_negative) {
                            (FilterRuleType::Pickup, false) | (FilterRuleType::Sell, true) => {
                                value >= filter_value
                            }
                            (FilterRuleType::Pickup, true) | (FilterRuleType::Sell, false) => {
                                value <= filter_value
                            }
                        },
                    )
                    .unwrap_or(true)
            })
            .unwrap_or_default()
    }
}
