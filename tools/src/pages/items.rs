use std::sync::Arc;

use indexmap::IndexMap;

use leptos::{html::*, prelude::*};
use leptos_use_watch_debounce_throttle::{WatchDebouncedOptions, watch_debounced_with_options};

use frontend::components::{
    backend_client::BackendClient,
    data_context::DataContext,
    events::{EventsContext, Key},
    shared::{item_card::ItemCard, tooltips::item_tooltip::name_color_rarity},
    ui::{
        buttons::MenuButton,
        card::{Card, CardInset, CardTitle},
        input::Input,
    },
    utils::file_loader::{save_json, use_json_loader},
};

use shared::data::{
    item::{AffixRoll, ArmorSpecs, ItemBase, ItemCategory, ItemModifiers, ItemSpecs, WeaponSpecs},
    item_affix::{AffixEffect, AffixEffectScope, AffixType, ItemAffix, aggregate_effects},
    modifier::Modifier,
    skill::SkillType,
    stat_effect::{
        DamageStatType, DamageType, LuckyRollType, Matchable, MinMax, StatEffect, StatSkillFilter,
        StatType, ToDamageTypes, compare_options,
    },
};

use crate::{header::HeaderMenu, utils::json_editor::JsonEditor};

type ItemsStore = IndexMap<String, ItemBase>;

#[component]
pub fn ItemsPage() -> impl IntoView {
    let events_context: EventsContext = expect_context();

    let backend: BackendClient = expect_context();
    let data_context: DataContext = expect_context();

    let _data_load = LocalResource::new({
        move || async move {
            let _ = data_context.load_data(backend).await;
        }
    });

    let items_store: RwSignal<ItemsStore> = RwSignal::new(Default::default());
    let selected_item = RwSignal::new(None);

    let (loaded_file, filename, on_file) = use_json_loader::<ItemsStore>();

    Effect::new(move || {
        *data_context.item_bases.write() = items_store
            .get()
            .into_iter()
            .map(|(k, v)| (k.into(), Arc::new(v)))
            .collect();
    });

    Effect::new(move || {
        loaded_file.with(|loaded_file| {
            if let Some(loaded_file) = loaded_file {
                selected_item.set(None);
                items_store.set(loaded_file.clone());
            }
        });
    });

    let save = move || {
        save_json(
            &items_store.get(),
            &filename.get().unwrap_or("items.json".into()),
        );
    };

    let file_input: NodeRef<Input> = NodeRef::new();

    let load = move || {
        if let Some(input) = file_input.get() {
            input.click();
        }
    };

    Effect::new({
        move || {
            if events_context.key_pressed(Key::Ctrl) {
                if events_context.key_pressed(Key::Character('s')) {
                    save();
                } else if events_context.key_pressed(Key::Character('o')) {
                    load();
                }
            }
        }
    });

    view! {
        <main class="my-0 mx-auto w-full text-center overflow-x-hidden flex flex-col min-h-screen">
            <input
                node_ref=file_input
                type="file"
                accept="application/json"
                on:change=on_file
                class="hidden"
            />
            <HeaderMenu />
            <div class="relative flex-1">
                <div class="absolute inset-0 flex p-1 xl:p-4 items-center gap-4">
                    <div class="w-6xl h-full">
                        <Card>
                            <div class="flex justify-between mx-4 items-center">
                                <div class="flex flex-row items-center gap-1 xl:gap-2">
                                    <CardTitle>"Items"</CardTitle>
                                </div>

                                <div class="flex gap-2 ml-4">
                                    <MenuButton on:click=move |_| { load() }>"Load"</MenuButton>
                                    <MenuButton on:click=move |_| { save() }>"Save"</MenuButton>
                                </div>

                                <div class="flex-1" />

                                <div class="flex gap-2 ml-4">
                                    <MenuButton on:click=move |_| {}>"Duplicate"</MenuButton>
                                    <MenuButton on:click=move |_| {}>"Add"</MenuButton>
                                </div>

                            </div>
                            <CardInset class:flex-1 class:z-1>
                                <ItemsList items_store selected_item />
                            </CardInset>
                        </Card>
                    </div>

                    <Card class="h-full w-full">
                        <ItemEditor items_store selected_item />
                    </Card>

                    <Card class="h-full w-lg">
                        <ItemPreview items_store selected_item />
                    </Card>

                </div>
            </div>
        </main>
    }
}

#[component]
fn ItemsList(
    items_store: RwSignal<ItemsStore>,
    selected_item: RwSignal<Option<String>>,
) -> impl IntoView {
    view! {
        <div class="flex flex-col gap-2">
            <For
                each=move || items_store.get().into_iter()
                key=|(item_id, _)| item_id.clone()
                let((item_id, item_specs))
            >
                <div
                    class={
                        let item_id = item_id.clone();
                        move || {
                            format!(
                                "flex justify-between hover:bg-zinc-700 {}",
                                match selected_item.get() {
                                    Some(selected_item_id) if selected_item_id == item_id => {
                                        "ring-1 ring-amber-500"
                                    }
                                    _ => "",
                                },
                            )
                        }
                    }
                    on:click=move |_| selected_item.set(Some(item_id.clone()))
                >

                    <span>{item_id.clone()}</span>
                    <span class=format!(
                        "font-semibold {}",
                        name_color_rarity(item_specs.rarity),
                    )>{item_specs.name}</span>
                </div>
            </For>
        </div>
    }
}

#[component]
fn ItemEditor(
    items_store: RwSignal<ItemsStore>,
    selected_item: RwSignal<Option<String>>,
) -> impl IntoView {
    let item_base = RwSignal::new(Default::default());

    Effect::new(move || {
        if let Some(selected_item) = selected_item.get()
            && let Some(selected_item_specs) = items_store.read().get(&selected_item)
        {
            item_base.set(selected_item_specs.clone());
        }
    });

    let _ = watch_debounced_with_options(
        move || item_base.get(),
        move |value, _, _| {
            if let Some(item_id) = selected_item.get_untracked()
                && items_store
                    .read_untracked()
                    .get(&item_id)
                    .map(|item_base| *item_base != *value)
                    .unwrap_or_default()
            {
                items_store.write().insert(item_id, value.clone());
            }
        },
        250.0,
        WatchDebouncedOptions::default().immediate(false),
    );

    view! {
        <div class="flex flex-col gap-2">
            <div class="flex justify-between">
                <span>{move || selected_item.get()}</span>

                <MenuButton class:ml-2 on:click=move |_| {}>
                    "❌"
                </MenuButton>
            </div>
            <JsonEditor label="Item" value=item_base h_size="h-160" />
        </div>
    }
}

#[component]
fn ItemPreview(
    items_store: RwSignal<ItemsStore>,
    selected_item: RwSignal<Option<String>>,
) -> impl IntoView {
    let upgrade_level = RwSignal::new(Some(0));

    let item_specs = move || {
        selected_item
            .get()
            .and_then(|item_id| {
                items_store
                    .read()
                    .get(&item_id)
                    .cloned()
                    .map(|item_base| (item_id, item_base))
            })
            .map(|(item_id, item_base)| {
                let unique_effects = item_base
                    .affixes
                    .iter()
                    .map(|(effect_id, effect_bp)| AffixRoll {
                        affix_type: if item_base.categories.contains(ItemCategory::Soul) {
                            AffixType::Soul
                        } else if effect_bp.is_unique {
                            AffixType::Unique
                        } else {
                            AffixType::Base
                        },
                        base_item_id: Some(item_id.clone().into()),
                        affix_id: effect_id.clone(),
                        value: 100,
                    })
                    .collect();
                let modifiers = ItemModifiers {
                    base_item_id: item_id.into(),
                    name: item_base.name.clone(),
                    rarity: item_base.rarity,
                    level: 999,
                    affixes: unique_effects,
                    quality: 0.0,
                    upgrade_level: upgrade_level.get().unwrap_or_default(),
                };
                Arc::new(create_item_specs(item_base, modifiers))
            })
    };
    view! {
        {move || item_specs().map(|item_specs| view! { <ItemCard item_specs /> })}
        <Input
            id="upgrade_level"
            input_type="number"
            placeholder="Empower Level"
            bind=upgrade_level
        />
    }
}

pub fn create_item_specs(base: ItemBase, modifiers: ItemModifiers) -> ItemSpecs {
    let mut affixes = base
        .affixes
        .iter()
        .filter_map(|(effect_id, blueprint)| {
            let effects = &blueprint.effects;
            modifiers
                .affixes
                .iter()
                .find(|roll| {
                    roll.base_item_id.as_deref() == Some(modifiers.base_item_id.as_str())
                        && roll.affix_id == *effect_id
                })
                .map(|roll| {
                    let affix_type = roll.affix_type;
                    ItemAffix {
                        base_item_id: Some(modifiers.base_item_id.clone()),
                        affix_id: effect_id.clone(),
                        affix_type,
                        effects: effects
                            .iter()
                            .map(|effect| AffixEffect {
                                scope: effect.scope,
                                stat_effect: StatEffect {
                                    stat: effect.stat.clone(),
                                    modifier: effect.modifier,
                                    value: ((effect.value.min
                                        + (effect.value.max - effect.value.min)
                                            * f64::from(roll.value)
                                            * 0.01)
                                        * if affix_type == AffixType::Base {
                                            1.0 + f64::from(modifiers.quality.max(0.0)) * 0.01
                                        } else {
                                            1.0
                                        })
                                    .round(),
                                    bypass_ignore: effect.bypass_ignore,
                                },
                            })
                            .collect(),
                        item_level: base.min_area_level,
                    }
                })
        })
        .collect::<Vec<_>>();
    affixes.extend(compute_upgrade_affix(&base, &modifiers));

    let required_level = base.min_area_level.max(
        affixes
            .iter()
            .map(|affix| affix.item_level)
            .max()
            .unwrap_or_default(),
    );
    let effects: Vec<StatEffect> =
        (&aggregate_effects(&affixes, AffixEffectScope::Local, false)).into();

    ItemSpecs {
        slot: base.slot,
        extra_slots: base.extra_slots,
        categories: base.categories,
        required_level,
        weapon_specs: base.weapon_specs.as_ref().map(|weapon_specs| {
            compute_weapon_specs(weapon_specs.clone(), modifiers.quality, &effects)
        }),
        armor_specs: base.armor_specs.as_ref().map(|armor_specs| {
            compute_armor_specs(armor_specs.clone(), modifiers.quality, &effects)
        }),
        map_specs: base.map_specs.clone(),
        rune_specs: base.rune_specs.clone(),
        modifiers,
        affixes,
        disable_reroll: base.disable_reroll,
        gold_price: Default::default(),
    }
}

fn compute_weapon_specs(
    mut weapon_specs: WeaponSpecs,
    quality: f32,
    effects: &[StatEffect],
) -> WeaponSpecs {
    weapon_specs.damage.values_mut().for_each(|value| {
        value.min.apply_modifier(quality as f64, Modifier::More);
        value.max.apply_modifier(quality as f64, Modifier::More);
    });

    for effect in effects {
        match &effect.stat {
            StatType::Speed(skill_filter)
                if skill_filter.is_match(&StatSkillFilter {
                    skill_type: Some(SkillType::Attack),
                    ..Default::default()
                }) =>
            {
                weapon_specs.cooldown.apply_negative_effect(effect)
            }
            StatType::Damage {
                skill_filter,
                damage_type,
                min_max,
                is_hit,
            } if skill_filter.is_match(&StatSkillFilter {
                skill_type: Some(SkillType::Attack),
                ..Default::default()
            }) =>
            {
                for damage_type in damage_type.to_damage_types() {
                    if compare_options(is_hit, &Some(!matches!(damage_type, DamageType::Poison))) {
                        let value = weapon_specs.damage.entry(*damage_type).or_default();
                        if let Some(MinMax::Min) | None = min_max {
                            value.min.apply_effect(effect);
                        }
                        if let Some(MinMax::Max) | None = min_max {
                            value.max.apply_effect(effect);
                        }
                    }
                }
            }
            StatType::CritChance(skill_filter)
                if skill_filter.is_match(&StatSkillFilter {
                    skill_type: Some(SkillType::Attack),
                    ..Default::default()
                }) =>
            {
                weapon_specs.crit_chance.value.apply_effect(effect)
            }
            StatType::CritDamage(skill_filter)
                if skill_filter.is_match(&StatSkillFilter {
                    skill_type: Some(SkillType::Attack),
                    ..Default::default()
                }) =>
            {
                weapon_specs.crit_damage.apply_effect(effect)
            }
            StatType::Lucky {
                roll_type: LuckyRollType::CritChance,
                ..
            } => weapon_specs.crit_chance.lucky_chance.apply_effect(effect),

            StatType::Lucky {
                roll_type: LuckyRollType::Damage { damage_type },
                ..
            } => {
                match damage_type {
                    Some(damage_type) => {
                        let value = weapon_specs.damage.entry(*damage_type).or_default();
                        value.lucky_chance.apply_effect(effect);
                    }
                    None => {
                        for value in weapon_specs.damage.values_mut() {
                            value.lucky_chance.apply_effect(effect);
                        }
                    }
                };
            }
            _ => {}
        }
    }

    weapon_specs
}

fn compute_armor_specs(
    mut armor_specs: ArmorSpecs,
    quality: f32,
    effects: &[StatEffect],
) -> ArmorSpecs {
    armor_specs
        .armor
        .apply_modifier(quality as f64, Modifier::More);
    for effect in effects {
        match effect.stat {
            StatType::Armor(Some(DamageStatType::Physical)) => {
                armor_specs.armor.apply_effect(effect)
            }
            StatType::Block(Some(SkillType::Attack) | None) => {
                armor_specs.block.apply_effect(effect);
            }
            _ => {}
        }
    }

    armor_specs
}

fn compute_upgrade_affix(base: &ItemBase, item_modifiers: &ItemModifiers) -> Option<ItemAffix> {
    (item_modifiers.upgrade_level > 0 && !base.upgrade_effects.is_empty()).then(|| ItemAffix {
        base_item_id: None,
        affix_id: "empowered".into(),
        affix_type: AffixType::Upgrade,
        effects: base
            .upgrade_effects
            .iter()
            .cloned()
            .map(|upgrade_effect| AffixEffect {
                scope: upgrade_effect.scope,
                stat_effect: StatEffect {
                    value: upgrade_effect.stat_effect.value * item_modifiers.upgrade_level as f64,
                    ..upgrade_effect.stat_effect
                },
            })
            .collect(),
        item_level: base
            .upgrade_levels
            .get(item_modifiers.upgrade_level.saturating_sub(1) as usize)
            .copied()
            .unwrap_or_default(),
    })
}
