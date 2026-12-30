use std::sync::Arc;
use strum::IntoEnumIterator;

use leptos::{html::*, prelude::*};

use shared::data::{
    area::AreaLevel,
    item::{ItemBase, ItemCategory, ItemCategorySet, ItemRarity, ItemSlot, ItemSpecs},
    item_affix::{AffixEffectScope, AffixTag, AffixType, ItemAffix, aggregate_effects},
    modifier::Modifier,
    skill::SkillRange,
    stat_effect::DamageType,
};

use crate::components::{
    data_context::DataContext,
    shared::tooltips::{
        effects_tooltip::scope_str,
        frame::{TooltipFrame, TooltipFramePalette},
        skill_tooltip,
        trigger_tooltip::format_trigger,
    },
    town::panels::market::item_rarity_str,
    ui::{Separator, number},
};

use super::effects_tooltip;

pub enum ComparableType {
    NotComparable,
    Comparable,
    Compared,
    Equipped,
}

#[component]
pub fn ItemTooltip(
    item_specs: Arc<ItemSpecs>,
    #[prop(default = false)] show_affixes: bool,
    #[prop(default = false)] can_sell: bool,
    #[prop(default = ComparableType::NotComparable)] comparable: ComparableType,
    #[prop(default = Signal::derive(|| AreaLevel::MAX))] power_level: Signal<AreaLevel>,
    // #[prop(default = Signal::derive(|| AreaLevel::MAX))] max_item_level: RwSignal<AreaLevel>,
) -> impl IntoView {
    let palette = tooltip_rarity_palette(item_specs.modifiers.rarity);

    view! {
        <TooltipFrame palette class="max-w-sm">
            <span class="pointer-events-none absolute inset-x-4 top-[1px] h-px bg-gradient-to-r from-transparent via-[#edd39a]/45 to-transparent"></span>
            <ItemTooltipContent
                item_specs=item_specs.clone()
                show_affixes
                comparable
                power_level
                can_sell
            />
        </TooltipFrame>
    }
}

#[component]
pub fn ItemTooltipContent(
    item_specs: Arc<ItemSpecs>,
    #[prop(default = false)] show_affixes: bool,
    #[prop(default = false)] hide_description: bool,
    #[prop(default = false)] can_sell: bool,
    #[prop(default = ComparableType::NotComparable)] comparable: ComparableType,
    power_level: Signal<AreaLevel>,
    // #[prop(default = Signal::derive(|| AreaLevel::MAX))] max_item_level: RwSignal<AreaLevel>,
) -> impl IntoView {
    let data_context: DataContext = expect_context();
    let item_base = data_context.get_item_base(&item_specs);

    let (has_effects, effects) = if show_affixes {
        let base_affixes = formatted_affixes_list(&item_specs.affixes, AffixType::Base);
        let unique_affixes = formatted_affixes_list(&item_specs.affixes, AffixType::Unique);
        let prefixes = formatted_affixes_list(&item_specs.affixes, AffixType::Prefix);
        let suffixes = formatted_affixes_list(&item_specs.affixes, AffixType::Suffix);
        let upgrade_affixes = formatted_affixes_list(&item_specs.affixes, AffixType::Upgrade);
        let soul_affixes = formatted_affixes_list(&item_specs.affixes, AffixType::Soul);
        let eldritch_affixes = formatted_affixes_list(&item_specs.affixes, AffixType::Eldritch);
        // let effects = formatted_affixes_list(&item_specs.modifiers.affixes);
        (
            !base_affixes.is_empty()
                || !prefixes.is_empty()
                || !suffixes.is_empty()
                || !unique_affixes.is_empty()
                || !upgrade_affixes.is_empty()
                || !soul_affixes.is_empty()
                || !eldritch_affixes.is_empty(),
            view! {
                {(!base_affixes.is_empty())
                    .then(|| {
                        view! { {base_affixes} }
                    })}
                {(!prefixes.is_empty())
                    .then(|| {
                        view! { {prefixes} }
                    })}
                {(!suffixes.is_empty())
                    .then(|| {
                        view! { {suffixes} }
                    })}
                {(!unique_affixes.is_empty()).then(|| view! { {unique_affixes} })}
                {(!upgrade_affixes.is_empty())
                    .then(|| {
                        view! { {upgrade_affixes} }
                    })}
                {(!soul_affixes.is_empty())
                    .then(|| {
                        view! { {soul_affixes} }
                    })}
                {(!eldritch_affixes.is_empty())
                    .then(|| {
                        view! { {eldritch_affixes} }
                    })}
            }
            .into_any(),
        )
    } else {
        let mut effects = effects_tooltip::formatted_effects_list(
            (&aggregate_effects(&item_specs.affixes, AffixEffectScope::Local, false)).into(),
        );
        effects.extend(effects_tooltip::formatted_effects_list(
            (&aggregate_effects(&item_specs.affixes, AffixEffectScope::Global, false)).into(),
        ));
        (!effects.is_empty(), view! { {effects} }.into_any())
    };

    let (has_triggers, triggers) = {
        let trigger_lines = item_base
            .triggers
            .clone()
            .into_iter()
            .map(|trigger| format_trigger(trigger, show_affixes, None, None))
            .collect::<Vec<_>>();

        (
            !trigger_lines.is_empty(),
            if show_affixes {
                view! {
                    {(!trigger_lines.is_empty())
                        .then(|| {
                            view! {
                                <li class="text-zinc-400 text-xs ">"Triggers:"</li>
                                {trigger_lines}
                            }
                        })}
                }
                .into_any()
            } else {
                view! { {trigger_lines} }.into_any()
            },
        )
    };

    let (has_upgrades, upgrades) = {
        if show_affixes && !item_base.upgrade_effects.is_empty() {
            let upgrade_effects = item_base
                .upgrade_effects
                .iter()
                .map(|effect| effect.stat_effect.clone())
                .collect::<Vec<_>>();

            (
                item_base
                    .upgrade_levels
                    .get(item_specs.modifiers.upgrade_level as usize)
                    .map(|next_level| *next_level <= item_specs.modifiers.level)
                    .unwrap_or_default(),
                Some(effects_tooltip::formatted_effects_list(upgrade_effects)),
            )
        } else {
            (false, None)
        }
    };

    let max_upgrade_level = item_base
        .upgrade_levels
        .iter()
        .filter(|upgrade_level| **upgrade_level <= item_specs.modifiers.level)
        .count();

    let name_color = name_color_rarity(item_specs.modifiers.rarity);

    let required_level = item_specs.required_level;

    view! {
        <div class="space-y-2">
            {match comparable {
                ComparableType::Compared | ComparableType::Equipped => {
                    Some(
                        view! {
                            <p class="text-xs xl:text-sm italic text-zinc-400  whitespace-pre-line">
                                {match comparable {
                                    ComparableType::Compared => "Selected",
                                    ComparableType::Equipped => "Equipped",
                                    _ => "",
                                }}
                            </p>
                            <Separator />
                        },
                    )
                }
                _ => None,
            }}
            <strong class=format!(
                "text-sm xl:text-base font-bold font-display tracking-[0.03em] text-shadow-md/80 {}",
                name_color,
            )>
                <ul class="list-none xl:space-y-1 mb-2">
                    <li class=" whitespace-pre-line">{item_specs.modifiers.name.clone()}</li>
                    {match item_specs.modifiers.rarity {
                        ItemRarity::Rare | ItemRarity::Masterwork => {
                            Some(view! { <li class="">{item_base.name.clone()}</li> })
                        }
                        _ => None,
                    }}

                </ul>
            </strong> <Separator /> <ul class="list-none xl:space-y-1">
                <ItemSlotTooltip
                    item_specs=item_specs.clone()
                    base_item_level=item_base.min_area_level
                    show_level=show_affixes
                />
                {(max_upgrade_level > 0)
                    .then(|| {
                        view! {
                            <li class="text-xs xl:text-sm text-zinc-400">
                                "Empower level: "
                                <span class="font-bold text-[#ff8c4d]">
                                    {item_specs.modifiers.upgrade_level}
                                </span>"/"{max_upgrade_level}
                            </li>
                        }
                    })}
                <QualityTooltip item_specs=item_specs.clone() />
                <SoulTooltip item_specs=item_specs.clone() />
                <ArmorTooltip item_specs=item_specs.clone() item_base=item_base.clone() />
                <WeaponTooltip item_specs=item_specs.clone() item_base=item_base.clone() />
                <RuneTooltip item_specs=item_specs.clone() />
                <MapTooltip item_specs=item_specs.clone() />
                {(item_specs.disable_reroll)
                    .then(|| {
                        view! {
                            <li class="text-xs xl:text-sm text-zinc-400">"Immutable Affixes"</li>
                        }
                    })}
            </ul>
            {(has_triggers || has_effects)
                .then(|| {
                    view! {
                        <Separator />
                        <ul class="list-none xl:space-y-1 text-xs xl:text-sm">
                            {effects}{triggers}
                        </ul>
                    }
                })}
            {(has_upgrades)
                .then(|| {
                    view! {
                        <Separator />
                        <span class="text-xs xl:text-sm text-zinc-400">"Empower effects:"</span>
                        <ul class="list-none xl:space-y-1 text-xs xl:text-sm">{upgrades}</ul>
                    }
                })} <Separator /> <ul class="list-none xl:space-y-1">
                <li class="text-xs xl:text-sm text-zinc-400">
                    "Required Power Level: "
                    <span class=move || {
                        if power_level.get() < required_level {
                            "font-bold text-red-500"
                        } else {
                            "text-stone-100"
                        }
                    }>{required_level}</span>
                </li>
                <li class="text-xs xl:text-sm text-zinc-400">
                    "Item Level: " <span class="text-stone-100">{item_specs.modifiers.level}</span>
                </li>
            </ul>
            {(!hide_description)
                .then(|| {
                    item_base
                        .description
                        .clone()
                        .map(|description| {
                            view! {
                                <Separator />
                                <p class="text-xs xl:text-sm italic text-zinc-400  whitespace-pre-line">
                                    {description}
                                </p>
                            }
                        })
                })}
            {((can_sell
                && !matches!(comparable, ComparableType::Compared | ComparableType::Equipped))
                || matches!(comparable, ComparableType::Comparable))
                .then(|| view! { <Separator /> })}
            <ul class="list-none">
                {matches!(comparable, ComparableType::Comparable)
                    .then(|| {
                        view! {
                            <li class="text-xs xl:text-sm text-zinc-400 italic">
                                "Hold CTRL to compare."
                            </li>
                        }
                    })}
                {can_sell
                    .then(|| {
                        view! {
                            <li class="text-xs xl:text-sm text-zinc-400 italic">
                                "Right click to sell."
                            </li>
                        }
                    })}
            </ul>

        </div>
    }
}

pub fn name_color_rarity(item_rarity: ItemRarity) -> &'static str {
    match item_rarity {
        ItemRarity::Normal => "text-stone-100",
        ItemRarity::Magic => "text-blue-400",
        ItemRarity::Rare => "text-[#f0bf48]",
        ItemRarity::Masterwork => "text-fuchsia-400",
        ItemRarity::Unique => "text-[#ff8c4d]",
    }
}

fn tooltip_rarity_palette(item_rarity: ItemRarity) -> TooltipFramePalette {
    match item_rarity {
        ItemRarity::Normal => TooltipFramePalette {
            border_class: "border-[#6c5329]/85",
            inner_border_class: "border-white/8",
            shine_color: "rgba(230,230,236,0.2)",
        },
        ItemRarity::Magic => TooltipFramePalette {
            border_class: "border-[#6c5329]/85",
            inner_border_class: "border-blue-200/18",
            shine_color: "rgba(144,205,255,0.44)",
        },
        ItemRarity::Rare => TooltipFramePalette {
            border_class: "border-[#7a5d29]/90",
            inner_border_class: "border-[#f3db9d]/18",
            shine_color: "rgba(255,226,145,0.5)",
        },
        ItemRarity::Masterwork => TooltipFramePalette {
            border_class: "border-[#74528a]/88",
            inner_border_class: "border-fuchsia-200/18",
            shine_color: "rgba(228,183,255,0.46)",
        },
        ItemRarity::Unique => TooltipFramePalette {
            border_class: "border-[#8c5628]/92",
            inner_border_class: "border-[#ffd1af]/18",
            shine_color: "rgba(255,170,116,0.54)",
        },
    }
}

#[component]
pub fn ArmorTooltip(item_specs: Arc<ItemSpecs>, item_base: Arc<ItemBase>) -> impl IntoView {
    item_specs
        .armor_specs
        .as_ref()
        .zip(item_base.armor_specs.as_ref())
        .map(|(specs, base_specs)| {
            let armor_color = if specs.armor.round() != base_specs.armor.round() {
                "text-blue-400"
            } else {
                "text-white"
            };

            let block_color = if specs.block != base_specs.block {
                "text-blue-400"
            } else {
                "text-white"
            };

            view! {
                {if *specs.armor > 0.0 {
                    Some(
                        view! {
                            <li class="text-zinc-400 text-xs xl:text-sm ">
                                "Physical Defense: "
                                <span class=format!(
                                    "{} font-semibold",
                                    armor_color,
                                )>{format!("{:.0}", *specs.armor)}</span>
                            </li>
                        },
                    )
                } else {
                    None
                }}
                {if specs.block.get() > 0.0 {
                    Some(
                        view! {
                            <li class="text-zinc-400 text-xs xl:text-sm ">
                                "Block Chance: "
                                <span class=format!(
                                    "{} font-semibold",
                                    block_color,
                                )>{format!("{:.0}%", specs.block.get())}</span>
                            </li>
                        },
                    )
                } else {
                    None
                }}
            }
        })
}

#[component]
pub fn WeaponTooltip(item_specs: Arc<ItemSpecs>, item_base: Arc<ItemBase>) -> impl IntoView {
    item_specs
        .weapon_specs
        .as_ref()
        .zip(item_base.weapon_specs.as_ref())
        .map(|(specs, base_specs)| {
            let mut damage_lines = vec![];

            for damage_type in DamageType::iter() {
                let specs_value = specs.damage.get(damage_type).copied().unwrap_or_default();
                let base_value = base_specs
                    .damage
                    .get(damage_type)
                    .copied()
                    .unwrap_or_default();

                let damage_color = match damage_type {
                    DamageType::Physical => {
                        if specs_value.min.get().round() != base_value.min.get().round()
                            || specs_value.max.get().round() != base_value.max.get().round()
                        {
                            "text-blue-400"
                        } else {
                            "text-white"
                        }
                    }
                    DamageType::Fire => "text-red-400",
                    DamageType::Poison => "text-lime-400",
                    DamageType::Storm => "text-amber-400",
                };

                if specs_value.min.get() > 0.0 || specs_value.max.get() > 0.0 {
                    let damage_type_name = match damage_type {
                        DamageType::Poison => "Poison ",
                        _ => effects_tooltip::damage_type_str(Some(damage_type)),
                    };

                    damage_lines.push(view! {
                        <li class="text-zinc-400 text-xs xl:text-sm ">
                            {damage_type_name} "Damage: "
                            <span class=format!(
                                "{} font-semibold",
                                damage_color,
                            )>
                                {format!(
                                    "{:.0} - {:.0}",
                                    specs_value.min.get(),
                                    specs_value.max.get(),
                                )}
                            </span>
                        </li>
                    });
                }
            }

            let shape = format!(", {}", skill_tooltip::shape_str(specs.shape));

            let range = match specs.range {
                SkillRange::Melee => "Melee",
                SkillRange::Distance => "Distance",
                SkillRange::Any => "Any",
            };

            let cooldown_color = if specs.cooldown != base_specs.cooldown {
                "text-blue-400"
            } else {
                "text-white"
            };

            let crit_chance_color = if specs.crit_chance != base_specs.crit_chance {
                "text-blue-400"
            } else {
                "text-white"
            };

            let crit_damage_color =
                if specs.crit_damage.get().round() != base_specs.crit_damage.get().round() {
                    "text-blue-400"
                } else {
                    "text-white"
                };

            view! {
                {(!damage_lines.is_empty())
                    .then(|| {
                        view! { <li class="text-zinc-400 text-xs xl:text-sm ">{range} {shape}</li> }
                    })}
                {damage_lines}
                {(specs.crit_chance.value.get() > 0.0 && specs.crit_damage.get() > 0.0)
                    .then(|| {
                        view! {
                            <li class="text-zinc-400 text-xs xl:text-sm ">
                                "Critical Hit Chance: "
                                <span class=format!(
                                    "{} font-semibold",
                                    crit_chance_color,
                                )>{format!("{:.0}%", specs.crit_chance.value.get())}</span>
                            </li>
                            <li class="text-zinc-400 text-xs xl:text-sm ">
                                "Critical Hit Damage: "
                                <span class=format!(
                                    "{} font-semibold",
                                    crit_damage_color,
                                )>
                                    {format!(
                                        "+{}%",
                                        number::format_number(specs.crit_damage.get()),
                                    )}
                                </span>
                            </li>
                        }
                    })}
                {(specs.cooldown.get() > 0.0)
                    .then(|| {
                        view! {
                            <li class="text-zinc-400 text-xs xl:text-sm ">
                                "Cooldown: "
                                <span class=format!(
                                    "{} font-semibold",
                                    cooldown_color,
                                )>{format!("{:.1}s", specs.cooldown.get() * 0.1)}</span>
                            </li>
                        }
                    })}
            }
        })
}

#[component]
pub fn RuneTooltip(item_specs: Arc<ItemSpecs>) -> impl IntoView {
    item_specs.rune_specs.as_ref().map(|specs| {
        let item_rarity = item_rarity_str(Some(item_specs.modifiers.rarity));
        view! {
            <li class="text-zinc-400 text-xs xl:text-sm ">{item_rarity}" Rune"</li>
            {(specs.root_node)
                .then(|| {
                    view! {
                        <li class="text-white text-xs xl:text-sm ">
                            "Transform Node into Root Node"
                        </li>
                    }
                })}
            <li class="text-zinc-400 text-xs xl:text-sm  italic">
                "Socket into an empty Passive Node to give the following effects:"
            </li>
        }
    })
}

#[component]
pub fn MapTooltip(item_specs: Arc<ItemSpecs>) -> impl IntoView {
    let data_context: DataContext = expect_context();

    item_specs.map_specs.as_ref().map(|specs| {
        let item_rarity = item_rarity_str(Some(item_specs.modifiers.rarity));
        view! {
            <li class="text-zinc-400 text-xs xl:text-sm ">{item_rarity}" Edict"</li>

            {specs
                .area_id
                .as_ref()
                .map(|area_id| {
                    view! {
                        <li class="text-zinc-400 text-xs xl:text-sm ">
                            "Only for: "
                            <span class="text-white font-semibold">
                                {data_context
                                    .areas_specs
                                    .read_untracked()
                                    .get(area_id)
                                    .map(|area| area.name.clone())
                                    .unwrap_or(area_id.clone())}
                            </span>
                        </li>
                    }
                })}

            {(specs.reward_slots > 0)
                .then(|| {
                    view! {
                        <li class="text-zinc-400 text-xs xl:text-sm ">
                            "Rare Reward Slots: "
                            <span class="text-white font-semibold">
                                {format!("+{:.0}", specs.reward_slots)}
                            </span>
                        </li>
                    }
                })}

            {(specs.reward_picks > 0)
                .then(|| {
                    view! {
                        <li class="text-zinc-400 text-xs xl:text-sm ">
                            "Reward Picks: "
                            <span class="text-white font-semibold">
                                {format!("+{:.0}", specs.reward_picks)}
                            </span>
                        </li>
                    }
                })}

            {match specs.max_power_shard_level {
                Some(max_power_shard_level) => {
                    view! {
                        <li class="text-zinc-400 text-xs xl:text-sm ">
                            "Unlocks Power Shards up to Area Level: "
                            <span class="text-white font-semibold">{max_power_shard_level}</span>
                        </li>
                    }
                        .into_any()
                }
                None => {
                    view! {
                        <li class="text-zinc-400 text-xs xl:text-sm ">
                            "Does not unlock Power Shards"
                        </li>
                    }
                        .into_any()
                }
            }}

            <li class="text-zinc-400 text-xs xl:text-sm  italic">
                "Apply to a Grind to give all Enemies the following effects:"
            </li>
        }
    })
}

#[component]
pub fn ItemSlotTooltip(
    item_specs: Arc<ItemSpecs>,
    base_item_level: AreaLevel,
    show_level: bool,
) -> impl IntoView {
    view! {
        {item_specs
            .slot
            .map(|slot| {
                let item_slot = match slot {
                    ItemSlot::Amulet => "Amulet",
                    ItemSlot::Body => "Body Armor",
                    ItemSlot::Boots => "Boots",
                    ItemSlot::Gloves => "Gloves",
                    ItemSlot::Helmet => "Helmet",
                    ItemSlot::Ring => "Ring",
                    ItemSlot::Shield => "Off-hand",
                    ItemSlot::Accessory => "Cloak",
                    ItemSlot::Weapon => {
                        if item_specs.categories.contains(ItemCategory::MeleeWeapon2H) {
                            "Two-Handed Melee Weapon"
                        } else if item_specs.categories.contains(ItemCategory::RangedWeapon) {
                            "Ranged Weapon"
                        } else if item_specs.categories.contains(ItemCategory::MeleeWeapon1H) {
                            "One-Handed Melee Weapon"
                        } else {
                            "Weapon"
                        }
                    }
                };
                let item_rarity = item_rarity_str(Some(item_specs.modifiers.rarity));

                // if item_specs.base.extra_slots.contains(&ItemSlot::Shield) {
                // "Two-Handed Weapon"
                // } else {
                // "One-Handed Weapon"
                // }

                view! {
                    <li class="text-zinc-400 text-xs xl:text-sm ">
                        {item_rarity} " " {item_slot}
                        {(show_level).then(|| format!(" - Level {}", base_item_level))}
                    </li>
                }
            })}
    }
}

#[component]
pub fn QualityTooltip(item_specs: Arc<ItemSpecs>) -> impl IntoView {
    view! {
        {(item_specs.modifiers.quality > 0.0)
            .then(|| {
                view! {
                    <li class="text-zinc-400 text-xs xl:text-sm ">
                        "Quality: "
                        <span class="text-white font-semibold">
                            {format!("+{:.0}%", item_specs.modifiers.quality)}
                        </span>
                    </li>
                }
            })}
    }
}

#[component]
pub fn SoulTooltip(item_specs: Arc<ItemSpecs>) -> impl IntoView {
    let is_eldritch_soul = item_specs.categories.contains(ItemCategory::Eldritch);
    let is_soul = item_specs.categories.contains(ItemCategory::Soul) && !is_eldritch_soul;
    view! {
        {is_eldritch_soul
            .then(|| {
                let soul_category = soul_category_str(&item_specs.categories);

                view! {
                    <li class="text-zinc-400 text-xs xl:text-sm">
                        {format!("{} Eldritch Soul", soul_category)}
                    </li>
                    <li class="text-zinc-400 text-xs xl:text-sm  italic">
                        "Can be imbued into a Rare or Unique Item of the same category to grant:"
                    </li>
                }
            })}
        {is_soul
            .then(|| {
                let soul_category = soul_category_str(&item_specs.categories);

                view! {
                    <li class="text-zinc-400 text-xs xl:text-sm">
                        {format!("{} Soul", soul_category)}
                    </li>
                    <li class="text-zinc-400 text-xs xl:text-sm  italic">
                        "Can be imbued into a Rare Item of the same category to grant:"
                    </li>
                }
            })}
        {item_specs
            .categories
            .contains(ItemCategory::Remnant)
            .then(|| {

                view! {
                    <li class="text-zinc-400 text-xs xl:text-sm  italic">
                        "Can be sacrificed for a chance to extract its Unique Soul."
                    </li>
                }
            })}
    }
}

fn soul_category_str(item_categories: &ItemCategorySet) -> &'static str {
    item_categories
        .iter()
        .find(|item_category| {
            matches!(
                item_category,
                ItemCategory::Accessory
                    | ItemCategory::Amulet
                    | ItemCategory::Body
                    | ItemCategory::Boots
                    | ItemCategory::Cloak
                    | ItemCategory::Focus
                    | ItemCategory::Gloves
                    | ItemCategory::Helmet
                    | ItemCategory::Map
                    | ItemCategory::MeleeWeapon1H
                    | ItemCategory::MeleeWeapon2H
                    | ItemCategory::RangedWeapon
                    | ItemCategory::Ring
                    | ItemCategory::Rune
                    | ItemCategory::Shield
                    | ItemCategory::SpellWeapon
            )
        })
        .map(item_category_str)
        .unwrap_or("")
}

pub fn formatted_affixes_list(
    affixes: &[ItemAffix],
    affix_type: AffixType,
) -> Vec<impl IntoView + use<>> {
    let data_context: DataContext = expect_context();
    let item_affixes = data_context.item_affixes.read_untracked();
    let item_bases = data_context.item_bases.read_untracked();
    affixes
        .iter()
        .filter(|affix| affix.affix_type == affix_type)
        .map(|affix| {
            let affix_meta = match affix_type {
                AffixType::Base | AffixType::Unique | AffixType::Upgrade => view! { <li class="text-zinc-400 text-xs -mb-1">{affix_type_str(affix.affix_type)}</li> }
                .into_any(),
                _ => {
                    let affix_item_base = affix
                        .base_item_id
                        .as_ref()
                        .and_then(|item_id| item_bases.get(item_id));

                    let base_affix = affix_item_base
                        .and_then(|affix_item_base| affix_item_base.affixes.get(&affix.affix_id));

                    let item_affix = item_affixes.get(&affix.affix_id);

                    let mut tags: Vec<_> = item_affix
                        .map(|base_affix| base_affix.tags.iter().collect())
                        .unwrap_or_default();
                    tags.sort();

                    if base_affix
                        .map(|item_base_affix| item_base_affix.is_unique)
                        .unwrap_or_default()
                    {
                        tags.push(AffixTag::Unique);
                    }

                    let tags: Vec<_> = tags
                        .into_iter()
                        .map(|tag| affix_tag_str(tag).to_string())
                        .collect();

                    view! {
                        <li class=if affix_type == AffixType::Eldritch {
                            "text-teal-300 text-xs -mb-1"
                        } else if affix_type == AffixType::Soul {
                            "text-fuchsia-300 text-xs -mb-1"
                        } else {
                            "text-zinc-400 text-xs -mb-1"
                        }>
                            {affix_type_str(affix.affix_type)}" "
                            <span class="italic">
                                "‘"
                                {item_affix
                                    .map(|base_affix| base_affix.name.clone())
                                    .or(
                                        affix_item_base
                                            .map(|affix_item_base| affix_item_base.name.clone()),
                                    )
                                    .unwrap_or("Affix".to_string())}"’"
                            </span> "  ·  Level: " {affix.item_level}"  ·  " {tags.join(", ")}
                        </li>
                    }
                    .into_any()
                }
            };

            let effect_blueprints = affix
                .base_item_id
                .as_ref()
                .and_then(|item_id| item_bases.get(item_id))
                .and_then(|item_base| item_base.affixes.get(&affix.affix_id))
                .map(|blueprint| blueprint.effects.clone())
                .or_else(|| {
                    item_affixes
                        .get(&affix.affix_id)
                        .map(|blueprint| blueprint.effects.clone())
                })
                .unwrap_or_default();

            let effects = affix
                .effects
                .iter()
                .enumerate()
                .filter_map(|(idx, affix_effect)| {
                    let effect = effects_tooltip::format_stat(&affix_effect.stat_effect);
                    if effect.is_empty() {
                        return None;
                    }

                    let blueprint = effect_blueprints.get(idx);

                    let range = blueprint.and_then(|blueprint|{
                        let format_range_value = |value: f64| {
                            let value = number::format_number(value.round());
                            match affix_effect.stat_effect.modifier {
                               Modifier::Flat => value,
                               Modifier::Increased | Modifier::More => format!("{value}%"),
                            }
                        };
                        let min = format_range_value(blueprint.value.min);
                        let max = format_range_value(blueprint.value.max);
                        (min != max).then_some((min, max))
                    });

                    Some(view! {
                        <li class="whitespace-pre-line">
                            <span class="text-blue-400">{effect}</span>
                            <span class="ml-1 text-xs text-zinc-400 inline-block whitespace-nowrap">
                                "  ·  " {scope_str(affix_effect.scope)}
                                {range
                                    .map(|(min, max)| {
                                        view! {
                                            " ("
                                            {min}
                                            "–"
                                            {max}
                                            ")"
                                        }
                                            .into_any()
                                    })}
                            </span>
                        </li>
                    })
                })
                .collect::<Vec<_>>();

            view! {
                {affix_meta}
                {effects}
            }
        })
        .collect()
}

pub fn affix_type_str(affix_type: AffixType) -> &'static str {
    match affix_type {
        AffixType::Base => "Base affix",
        AffixType::Prefix => "Prefix",
        AffixType::Suffix => "Suffix",
        AffixType::Soul => "Soul affix",
        AffixType::Eldritch => "Eldritch affix",
        AffixType::Unique => "Unique affix",
        AffixType::Upgrade => "Empowering affix",
    }
}

fn affix_tag_str(affix_tag: AffixTag) -> &'static str {
    match affix_tag {
        AffixTag::Unique => "Unique",
        AffixTag::Attack => "Attack",
        AffixTag::Armor => "Defense",
        AffixTag::Critical => "Critical",
        AffixTag::Fire => "Fire",
        AffixTag::Gold => "Gold",
        AffixTag::Life => "Life",
        AffixTag::Mana => "Mana",
        AffixTag::Physical => "Physical",
        AffixTag::Poison => "Toxic",
        AffixTag::Skill => "Skill",
        AffixTag::Speed => "Speed",
        AffixTag::Spell => "Spell",
        AffixTag::Status => "Status",
        AffixTag::Stealth => "Stealth",
        AffixTag::Storm => "Storm",
        AffixTag::Threat => "Threat",
    }
}

pub fn item_category_str(item_category: ItemCategory) -> &'static str {
    match item_category {
        ItemCategory::Armor => "Armor Piece",
        ItemCategory::AttackWeapon => "Attack Weapon",
        ItemCategory::SpellWeapon => "Spell Weapon",
        ItemCategory::MeleeWeapon => "Melee Weapon",
        ItemCategory::MeleeWeapon1H => "One-Handed Melee Weapon",
        ItemCategory::MeleeWeapon2H => "Two-Handed Melee Weapon",
        ItemCategory::RangedWeapon => "Ranged Weapon",
        ItemCategory::Shield => "Shield",
        ItemCategory::Focus => "Magic Focus",
        ItemCategory::Jewelry => "Jewelry",
        ItemCategory::Accessory => "Cloak",
        ItemCategory::Amulet => "Amulet",
        ItemCategory::Body => "Body Armor",
        ItemCategory::Boots => "Boots",
        ItemCategory::Cloak => "Cloak",
        ItemCategory::Gloves => "Gloves",
        ItemCategory::Helmet => "Helmet",
        ItemCategory::Ring => "Ring",
        ItemCategory::Map => "Edict",
        ItemCategory::Rune => "Rune",
        ItemCategory::Soul => "Soul",
        ItemCategory::Eldritch => "Eldritch",
        ItemCategory::Remnant => "Remnant",
    }
}

pub fn item_slot_str(item_slot: ItemSlot) -> &'static str {
    match item_slot {
        ItemSlot::Amulet => "Amulet",
        ItemSlot::Body => "Body Armor",
        ItemSlot::Boots => "Boots",
        ItemSlot::Gloves => "Gloves",
        ItemSlot::Helmet => "Helmet",
        ItemSlot::Ring => "Ring",
        ItemSlot::Shield => "Offhand",
        ItemSlot::Accessory => "Cloak",
        ItemSlot::Weapon => "Weapon",
    }
}
