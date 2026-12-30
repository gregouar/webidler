use std::collections::HashMap;

use shared::{
    constants::{MAX_POWER_SHARD_LEVEL_BASE, POWER_SHARD_LEVELS_NEEDED},
    data::{
        area::AreaLevel,
        item::{
            ArmorSpecs, BaseItemId, ItemBase, ItemModifiers, ItemRarity, ItemSpecs, MapSpecs,
            WeaponSpecs,
        },
        item_affix::{AffixEffect, AffixEffectScope, AffixType, ItemAffix, aggregate_effects},
        modifier::Modifier,
        skill::SkillType,
        stat_effect::{
            DamageStatType, DamageType, LuckyRollType, Matchable, MinMax, StatEffect,
            StatSkillFilter, StatType, ToDamageTypes, compare_options,
        },
        values::NonNegative,
    },
    http::server::ItemUniqueCollection,
};

use crate::game::{
    data::{
        area::AreaBlueprint,
        items_store::ItemsStore,
        master_store::{AreaBlueprintStore, LootTablesStore},
    },
    systems::loot_generator::perfect_roll,
};

pub fn init_item_specs_from_store(
    items_store: &ItemsStore,
    item_modifiers: ItemModifiers,
) -> Option<ItemSpecs> {
    items_store
        .items
        .get(&item_modifiers.base_item_id)
        .map(|item_base| {
            create_item_specs(items_store, item_base, item_modifiers, Default::default())
        })
}

pub fn create_item_specs(
    items_store: &ItemsStore,
    item_base: &ItemBase,
    mut modifiers: ItemModifiers,
    gold_price: NonNegative,
    // signature_key: &HmacKey,
) -> ItemSpecs {
    items_store.items.attach_key(&mut modifiers.base_item_id);
    let affixes = compute_affixes(items_store, item_base, &modifiers);
    let required_level = item_base.min_area_level.max(
        affixes
            .iter()
            .map(|affix| affix.item_level)
            .max()
            .unwrap_or_default(),
    );
    let effects: Vec<StatEffect> =
        (&aggregate_effects(&affixes, AffixEffectScope::Local, false)).into();

    let mut extra_slots = item_base.extra_slots;
    for effect in effects.iter() {
        if let StatType::RemoveSlotUse(item_slot) = &effect.stat {
            extra_slots.remove(*item_slot);
        }
    }

    ItemSpecs {
        slot: item_base.slot,
        extra_slots,
        categories: item_base.categories,
        weapon_specs: item_base
            .weapon_specs
            .clone()
            .map(|weapon_specs| compute_weapon_specs(weapon_specs, modifiers.quality, &effects)),
        armor_specs: item_base
            .armor_specs
            .clone()
            .map(|armor_specs| compute_armor_specs(armor_specs, modifiers.quality, &effects)),
        map_specs: item_base
            .map_specs
            .clone()
            .map(|map_specs| compute_map_specs(map_specs, &modifiers, &affixes)),
        rune_specs: item_base.rune_specs.clone(),
        modifiers,
        affixes,
        disable_reroll: item_base.disable_reroll,
        required_level,
        gold_price,
    }

    // if let Ok(serialized_item_specs) = rmp_serde::to_vec(&item_specs) {
    //     item_specs.signature = signature::compute_hmac(&serialized_item_specs, signature_key);
    // }

    // item_specs
}

pub fn compute_affixes(
    items_store: &ItemsStore,
    base: &ItemBase,
    modifiers: &ItemModifiers,
) -> Vec<ItemAffix> {
    let mut affixes = modifiers
        .affixes
        .iter()
        .filter_map(|roll| {
            if let Some(source_base_item_id) = &roll.base_item_id {
                let source_base = items_store.items.get(source_base_item_id).or_else(|| {
                    tracing::warn!(
                        source_base_item_id = source_base_item_id.to_string(),
                        affix_id = roll.affix_id,
                        item_base_id = modifiers.base_item_id.to_string(),
                        "missing source base item for item affix"
                    );
                    None
                })?;
                let effect = source_base.affixes.get(&roll.affix_id).or_else(|| {
                    tracing::warn!(
                        source_base_item_id = source_base_item_id.to_string(),
                        affix_id = roll.affix_id,
                        item_base_id = modifiers.base_item_id.to_string(),
                        "missing item affix blueprint on source base item"
                    );
                    None
                })?;
                return Some(ItemAffix {
                    base_item_id: roll.base_item_id.clone(),
                    affix_id: roll.affix_id.clone(),
                    affix_type: roll.affix_type,
                    effects: effect
                        .effects
                        .iter()
                        .map(|blueprint| {
                            compute_affix_effect(
                                blueprint,
                                roll.value,
                                (roll.affix_type == AffixType::Base).then_some(modifiers.quality),
                            )
                        })
                        .collect(),
                    item_level: source_base.min_area_level,
                });
            }

            let blueprint = items_store.affixes_table.get(&roll.affix_id).or_else(|| {
                tracing::warn!(
                    affix_id = roll.affix_id,
                    base_item_id = modifiers.base_item_id.to_string(),
                    "missing item affix blueprint"
                );
                None
            })?;
            Some(ItemAffix {
                base_item_id: None,
                affix_id: roll.affix_id.clone(),
                affix_type: roll.affix_type,
                effects: blueprint
                    .effects
                    .iter()
                    .map(|effect| compute_affix_effect(effect, roll.value, None))
                    .collect(),
                item_level: blueprint.item_level,
            })
        })
        .collect::<Vec<_>>();

    affixes.extend(compute_upgrade_affix(base, modifiers));
    affixes
}

fn compute_affix_effect(
    blueprint: &shared::data::item_affix::AffixEffectBlueprint,
    roll: u8,
    quality: Option<f32>,
) -> AffixEffect {
    let value = (blueprint.value.min
        + (blueprint.value.max - blueprint.value.min) * roll.clamp(0, 100) as f64 * 0.01)
        * (1.0 + quality.unwrap_or_default() as f64 * 0.01);

    AffixEffect {
        scope: blueprint.scope,
        stat_effect: StatEffect {
            stat: blueprint.stat.clone(),
            modifier: blueprint.modifier,
            value: value.round(),
            bypass_ignore: blueprint.bypass_ignore,
        },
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

fn compute_map_specs(
    mut map_specs: MapSpecs,
    modifiers: &ItemModifiers,
    affixes: &[ItemAffix],
) -> MapSpecs {
    map_specs.max_power_shard_level = (modifiers.rarity != ItemRarity::Unique).then(|| {
        let max_power_shard_level = MAX_POWER_SHARD_LEVEL_BASE
            + map_specs.max_power_shard_level.unwrap_or_default()
            + affixes
                .iter()
                .map(|affix| affix.item_level)
                .sum::<AreaLevel>()
                / 4;

        max_power_shard_level - max_power_shard_level % POWER_SHARD_LEVELS_NEEDED
    });
    map_specs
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

pub fn generate_uniques_collection(
    loot_tables_store: &LootTablesStore,
    items_store: &ItemsStore,
    area_blueprints_store: &AreaBlueprintStore,
) -> HashMap<BaseItemId, ItemUniqueCollection> {
    items_store
        .items
        .iter()
        .filter(|(_, item_base)| item_base.rarity == ItemRarity::Unique)
        .filter_map(|(item_id, _)| {
            let (area_id, unique_area, boss_only) = area_blueprints_store
                .iter()
                .filter_map(|(area_id, area)| {
                    compute_loot_score(loot_tables_store, items_store, area_id, area, item_id)
                        .map(|score| (area_id, score))
                })
                .max_by(|(left_id, left_score), (right_id, right_score)| {
                    left_score
                        .cmp(right_score)
                        .then_with(|| right_id.cmp(left_id))
                })
                .map_or(
                    (None, false, false),
                    |(area_id, (not_unique, not_boss_only, _))| {
                        (Some(area_id.clone()), !not_unique, !not_boss_only)
                    },
                );

            perfect_roll(items_store, item_id).map(|item_specs| {
                (
                    item_id.clone(),
                    ItemUniqueCollection {
                        item_specs,
                        area_id,
                        boss_only,
                        unique_area,
                    },
                )
            })
        })
        .collect()
}

fn compute_loot_score(
    loot_tables_store: &LootTablesStore,
    items_store: &ItemsStore,
    area_id: &String,
    area_blueprint: &AreaBlueprint,
    item_id: &BaseItemId,
) -> Option<(bool, bool, u64)> {
    let mut boss_only = false;
    let mut score = area_blueprint
        .loot_table
        .entries
        .iter()
        .chain(area_blueprint.loot_table_area.entries.iter())
        .filter(|loot_entry| loot_entry.item_id == *item_id)
        .map(|loot_entry| {
            if loot_entry.boss_only {
                boss_only = true;
            }
            loot_entry.weight
        })
        .sum();

    // This is highly inefficient, but it's only once then cached so who cares
    for reward_loot_table in items_store
        .items
        .values()
        .filter_map(|item_base| item_base.map_specs.as_ref())
        .filter(|map_specs| {
            map_specs
                .replace_area_id
                .as_ref()
                .is_some_and(|replace_area_id| replace_area_id == area_id)
        })
        .filter_map(|map_specs| map_specs.reward_loot_table.as_ref())
    {
        let Some(reward_loot_table) = loot_tables_store.get(reward_loot_table) else {
            continue;
        };

        score += reward_loot_table
            .entries
            .iter()
            .filter(|loot_entry| loot_entry.item_id == *item_id)
            .map(|loot_entry| loot_entry.weight)
            .sum::<u64>();
    }

    (score > 0).then_some((!area_blueprint.specs.hidden, !boss_only, score))
}
