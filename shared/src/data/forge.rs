use std::collections::HashMap;

use crate::{
    data::{
        area::AreaLevel,
        item::{ItemBase, ItemCategory, ItemModifiers, ItemRarity, ItemSpecs},
        item_affix::{AffixType, ItemAffix, ItemAffixBlueprint},
        values::NonNegative,
    },
    http::client::ForgeAffixOperation,
};

pub const MAX_AFFIXES: usize = 4;
pub const PREFIX_PRICE_FACTOR: f64 = 2.0;
pub const SUFFIX_PRICE_FACTOR: f64 = 2.0;
pub const MAX_TEMPERED_ITEM_QUALITY: f32 = 50.0;

fn affix_price(amount: usize) -> Option<f64> {
    match amount {
        0 => Some(1.0),
        1 => Some(2.0),
        2 => Some(3.0),
        3 => Some(4.0),
        _ => None,
    }
}

fn remove_price(amount: usize) -> Option<NonNegative> {
    if amount > 0 { Some(5.0.into()) } else { None }
}

pub fn affix_operation_price(
    operation: ForgeAffixOperation,
    affixes_amount: usize,
    item_specs: &ItemSpecs,
) -> Option<NonNegative> {
    if item_specs.categories.contains(ItemCategory::Soul)
        || item_specs.categories.contains(ItemCategory::Remnant)
    {
        return None;
    }

    let price_base_factor = 1.0
        + item_specs.modifiers.level as f64
            * 0.005
            * (if item_specs.map_specs.is_some() {
                0.5
            } else {
                1.0
            });

    match operation {
        ForgeAffixOperation::Add(affix_type) => affix_price(affixes_amount).map(|price| {
            price_base_factor
                * price
                * match affix_type {
                    Some(AffixType::Prefix) => PREFIX_PRICE_FACTOR,
                    Some(AffixType::Suffix) => SUFFIX_PRICE_FACTOR,
                    _ => 1.0,
                }
        }),
        ForgeAffixOperation::Remove => {
            remove_price(affixes_amount).map(|price| price_base_factor * price.get())
        }
    }
    .map(|x| x.round().into())
}

pub fn gamble_price(item_level: AreaLevel, item_category: Option<ItemCategory>) -> NonNegative {
    let factor = match item_category {
        Some(item_category) => match item_category {
            ItemCategory::Map => 1.5,
            _ => 1.0,
        },
        None => 0.5,
    };
    ((item_level as f64 * factor / 10.0).floor() + 10.0).into()
}

pub fn sacrifice_price(item_specs: &ItemSpecs) -> NonNegative {
    let max_level = item_specs
        .affixes
        .iter()
        .filter(|affix| {
            matches!(
                affix.affix_type,
                AffixType::Prefix | AffixType::Suffix | AffixType::Soul
            )
        })
        .map(|affix| affix.item_level as f64)
        .max_by(|a, b| a.total_cmp(b))
        .unwrap_or_default()
        * (if item_specs.map_specs.is_some() {
            0.4
        } else {
            1.0
        });

    (((max_level.powf(1.2) - 2.0) / 20.0 / 5.0).round() * 5.0).into()
}
// pub fn sacrifice_price(affixes: &[ItemAffix]) -> NonNegative {
//     (affixes
//         .iter()
//         .filter(|affix| {
//             matches!(
//                 affix.affix_type,
//                 AffixType::Prefix | AffixType::Suffix | AffixType::Soul
//             )
//         })
//         .map(|affix| affix.item_level as f64)
//         .max_by(|a, b| a.total_cmp(b))
//         .unwrap_or_default()
//         / 5.0)
//         .round()
//         .into()
// }

pub fn can_reroll(item: &ItemSpecs) -> bool {
    item.modifiers.rarity != ItemRarity::Normal
        && !item.categories.contains(ItemCategory::Soul)
        && !item.categories.contains(ItemCategory::Remnant)
        && !item.disable_reroll
}

pub fn reroll_price(affixes: &[ItemAffix], item_rarity: ItemRarity) -> NonNegative {
    let base_price = (affixes
        .iter()
        .filter(|affix| affix.affix_type != AffixType::Upgrade)
        .map(|affix| affix.item_level as f64)
        .max_by(|a, b| a.total_cmp(b))
        .unwrap_or_default()
        / 15.0
        + 1.0)
        .round();

    let price = if item_rarity == ItemRarity::Unique {
        5.0
    } else {
        1.0
    } * base_price;

    price.into()
}

pub fn upgrade_item_price(
    item_base: &ItemBase,
    item_modifiers: &ItemModifiers,
) -> Option<NonNegative> {
    item_base
        .upgrade_levels
        .get(item_modifiers.upgrade_level as usize)
        .and_then(|next_upgrade_level| {
            (*next_upgrade_level <= item_modifiers.level)
                .then_some((*next_upgrade_level / 2 + item_base.min_area_level) as f64)
                .map(Into::into)
        })
}

pub fn temper_item_price(
    item_base: &ItemBase,
    item_modifiers: &ItemModifiers,
) -> Option<NonNegative> {
    let quality = item_modifiers.quality.clamp(0.0, MAX_TEMPERED_ITEM_QUALITY);
    (!item_base.ignore_quality && quality < MAX_TEMPERED_ITEM_QUALITY)
        .then(|| ((f64::from(quality) / 5.0).floor() + 1.0).powi(2))
        .map(Into::into)
}

pub fn can_imbue(item: &ItemSpecs) -> bool {
    matches!(
        item.modifiers.rarity,
        ItemRarity::Rare | ItemRarity::Masterwork | ItemRarity::Unique
    ) && !item.categories.contains(ItemCategory::Soul)
        && !item.categories.contains(ItemCategory::Remnant)
}

pub fn is_compatible_soul(
    affixes_table: &HashMap<String, ItemAffixBlueprint>,
    item: &ItemSpecs,
    soul: &ItemSpecs,
) -> bool {
    can_imbue(item)
        && soul.categories.contains(ItemCategory::Soul)
        && soul.categories.is_superset(item.categories)
        && soul.affixes.len() == 1
        && soul.affixes.first().is_some_and(|soul_affix| {
            soul_affix.base_item_id.is_some()
                || !item.affixes.iter().any(|affix| {
                    let affix_family = affixes_table.get(&affix.affix_id).map(|a| &a.family);
                    let soul_affix_family =
                        affixes_table.get(&soul_affix.affix_id).map(|a| &a.family);

                    affix.affix_type != AffixType::Soul && soul_affix_family == affix_family
                })
        })
        && (item.modifiers.rarity != ItemRarity::Unique
            || soul.categories.contains(ItemCategory::Eldritch))
    // .is_some_and(|affix| item.can_replace_soul_affix(affix))
}
