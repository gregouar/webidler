use shared::data::{
    stat_effect::EffectsMap,
    temple::{BenedictionEffect, PlayerBenedictions, PlayerBenedictionsCategory},
    user::UserCharacterId,
};
use sqlx::Transaction;

use crate::{
    app_state::MasterStore,
    db::{self, pool::Database},
    game::data::master_store::BenedictionsStore,
    rest::AppError,
};

pub fn generate_effects_map_from_benedictions(
    benedictions_store: &BenedictionsStore,
    player_benedictions: &PlayerBenedictions,
) -> EffectsMap {
    player_benedictions
        .categories
        .iter()
        .flat_map(|(category_id, player_category)| {
            let store_category = benedictions_store.get(category_id);

            player_category.purchased_benedictions.iter().filter_map(
                move |(benediction_id, upgrade_level)| {
                    let specs = store_category?.benedictions.get(benediction_id)?;

                    specs.compute_stat_effect(upgrade_level.into_inner())
                },
            )
        })
        .fold(EffectsMap::default(), |mut effects, stat_effect| {
            *effects
                .0
                .entry((
                    stat_effect.stat.clone(),
                    stat_effect.modifier,
                    stat_effect.bypass_ignore,
                ))
                .or_default() += stat_effect.value;

            effects
        })
}

pub fn find_benediction_value(
    benedictions_store: &BenedictionsStore,
    player_benedictions: &PlayerBenedictions,
    benediction_effect: &BenedictionEffect,
) -> f64 {
    player_benedictions
        .categories
        .iter()
        .flat_map(|(category_id, player_category)| {
            let store_category = benedictions_store.get(category_id);

            player_category.purchased_benedictions.iter().filter_map(
                move |(benediction_id, upgrade_level)| {
                    let benediction = store_category?.benedictions.get(benediction_id)?;
                    if *benediction_effect == benediction.effect {
                        benediction.compute_value(upgrade_level.into_inner())
                    } else {
                        None
                    }
                },
            )
        })
        .fold(0.0, |total, value| total + value)
}

pub async fn update_benedictions(
    tx: &mut Transaction<'_, Database>,
    master_store: &MasterStore,
    character_id: &UserCharacterId,
    player_benedictions: &PlayerBenedictions,
) -> Result<(), AppError> {
    let (_, _, mut prev_benedictions, _) =
        db::characters_data::load_character_data(&mut **tx, character_id)
            .await?
            .unwrap_or_default();

    sanitize_benedictions(&master_store.benedictions_store, &mut prev_benedictions);

    validate_benedictions(
        &master_store.benedictions_store,
        &prev_benedictions,
        player_benedictions,
    )?;

    let cost = compute_benedictions_cost(
        &master_store.benedictions_store,
        &prev_benedictions,
        player_benedictions,
    )?;

    db::characters::update_character_resources(&mut **tx, character_id, 0.0, 0.0, -cost, 0.0)
        .await?;

    db::characters_data::save_character_benedictions(&mut **tx, character_id, player_benedictions)
        .await?;

    Ok(())
}

pub fn compute_benedictions_cost(
    benedictions_store: &BenedictionsStore,
    previous_benedictions: &PlayerBenedictions,
    new_benedictions: &PlayerBenedictions,
) -> anyhow::Result<f64> {
    new_benedictions
        .categories
        .iter()
        .try_fold(0.0, |total, (category_id, new_category)| {
            let category_specs = benedictions_store
                .get(category_id)
                .ok_or_else(|| anyhow::anyhow!("invalid benediction category"))?;
            let previous_level = previous_benedictions
                .categories
                .get(category_id)
                .map(|category| category.upgrade_level.into_inner())
                .unwrap_or_default();
            let category_cost = category_specs
                .compute_price_range(previous_level, new_category.upgrade_level.into_inner())
                .ok_or_else(|| anyhow::anyhow!("invalid benediction cost"))?;
            let total = total + category_cost;

            if total.is_finite() {
                Ok(total)
            } else {
                Err(anyhow::anyhow!("benediction cost overflow"))
            }
        })
}

pub fn validate_benedictions(
    benedictions_store: &BenedictionsStore,
    prev_benedictions: &PlayerBenedictions,
    player_benedictions: &PlayerBenedictions,
) -> anyhow::Result<()> {
    for (category_id, player_category) in player_benedictions.categories.iter() {
        if !validate_benediction(benedictions_store, category_id, player_category) {
            return Err(anyhow::anyhow!("invalid benedictions"));
        }
    }

    for (category_id, prev_category) in prev_benedictions.categories.iter() {
        let upgrade_level = player_benedictions
            .categories
            .get(category_id)
            .map(|category| category.upgrade_level)
            .unwrap_or_default();

        if upgrade_level < prev_category.upgrade_level {
            return Err(anyhow::anyhow!("invalid benedictions"));
        }
    }

    Ok(())
}

pub fn sanitize_benedictions(
    benedictions_store: &BenedictionsStore,
    player_benedictions: &mut PlayerBenedictions,
) {
    player_benedictions
        .categories
        .retain(|category_id, _| benedictions_store.contains_key(category_id));

    for (category_id, player_category) in player_benedictions.categories.iter_mut() {
        let category_specs = benedictions_store.get(category_id).unwrap();

        player_category.upgrade_level = player_category
            .upgrade_level
            .into_inner()
            .min(category_specs.max_upgrade_level)
            .try_into()
            .expect("clamping a valid upgrade level must remain valid");

        if !validate_benediction(benedictions_store, category_id, player_category) {
            player_category.purchased_benedictions.clear();
        }
    }
}

fn validate_benediction(
    benedictions_store: &BenedictionsStore,
    category_id: &str,
    player_category: &PlayerBenedictionsCategory,
) -> bool {
    let Some(category_specs) = benedictions_store.get(category_id) else {
        return false;
    };

    if player_category.upgrade_level.into_inner() > category_specs.max_upgrade_level {
        return false;
    }

    for benediction_id in player_category.purchased_benedictions.keys() {
        if !category_specs.benedictions.contains_key(benediction_id) {
            return false;
        }
    }

    let Some(total_level) = player_category
        .purchased_benedictions
        .values()
        .try_fold(0u64, |total, level| total.checked_add(level.into_inner()))
    else {
        return false;
    };
    if total_level > player_category.upgrade_level.into_inner() {
        return false;
    }

    true
}
