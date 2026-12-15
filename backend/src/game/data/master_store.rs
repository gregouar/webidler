use anyhow::{Result, anyhow};
use backend_shared::signature::HmacKey;
use futures::future::join_all;
use indexmap::IndexMap;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fmt::Debug,
    hash::Hash,
    path::{Path, PathBuf},
    sync::Arc,
};

use shared::data::{
    achievements::{AchievementReward, AchievementSpecs},
    character_status::{StatusEffectType, StatusSpecs},
    cosmetics::CosmeticType,
    grind::QuestReward,
    item::ItemCategory,
    item_affix::affix_group_id,
    monster::MonsterSpecs,
    passive::PassivesTreeSpecs,
    pets::PetSpecs,
    skill::{BaseSkillSpecs, SkillEffectType, SkillId},
    skill_mastery::SkillMasterySpecs,
    stat_effect::StatType,
    temple::BenedictionsCategory,
};

use super::{
    area::AreaBlueprint, indexed_store::IndexedStore, items_store::ItemsStore,
    loot_table::LootTable, manifest, monster::BaseMonsterSpecs,
};

use crate::game::{
    data::{
        loot_table::{GambleTable, GambleTableBlueprint},
        manifest::ManifestCategory,
    },
    utils::json::LoadJsonFromFile,
};

// TODO: Load from zip/dat file and compress at build time for prod release

pub type PassivesStore = HashMap<String, PassivesTreeSpecs>;
pub type BenedictionsStore = IndexMap<String, BenedictionsCategory>;
pub type SkillsStore = IndexedStore<String, BaseSkillSpecs>;
// Not IndexedStore because do not share same indexing as SkillsStore:
pub type SkillMasteriesStore = HashMap<SkillId, SkillMasterySpecs>;
pub type StatusesStore = IndexedStore<String, StatusSpecs>;
pub type MonstersSpecsStore = HashMap<String, BaseMonsterSpecs>;
pub type LootTablesStore = HashMap<String, LootTable>;
pub type AreaBlueprintStore = HashMap<String, AreaBlueprint>;
pub type AchievementsStore = IndexMap<String, AchievementSpecs>;
pub type CosmeticsStore = IndexMap<String, CosmeticType>;
pub type PetsStore = HashMap<String, PetSpecs>;

#[derive(Debug, Clone)]
pub struct MasterStore {
    pub achievements_store: Arc<AchievementsStore>,
    pub cosmetics_store: Arc<CosmeticsStore>,
    pub pets_store: Arc<PetsStore>,
    pub passives_store: Arc<PassivesStore>,
    pub benedictions_store: Arc<BenedictionsStore>,
    pub skills_store: Arc<SkillsStore>,
    pub skill_masteries_store: Arc<SkillMasteriesStore>,
    pub statuses_store: Arc<StatusesStore>,
    pub items_store: Arc<ItemsStore>,

    pub loot_tables_store: Arc<LootTablesStore>,
    pub gamble_table: Arc<GambleTable>,
    pub monster_specs_store: Arc<MonstersSpecsStore>,
    pub area_blueprints_store: Arc<AreaBlueprintStore>,
}

impl LoadJsonFromFile for MonsterSpecs {}
impl LoadJsonFromFile for AchievementSpecs {}
impl LoadJsonFromFile for CosmeticType {}
impl LoadJsonFromFile for PetSpecs {}
impl LoadJsonFromFile for BaseSkillSpecs {}
impl LoadJsonFromFile for SkillMasterySpecs {}
impl LoadJsonFromFile for StatusSpecs {}
impl LoadJsonFromFile for PassivesTreeSpecs {}
impl LoadJsonFromFile for BenedictionsCategory {}

impl MasterStore {
    pub async fn load_from_folder(
        folder_path: impl AsRef<Path>,
        item_signature_key: HmacKey,
    ) -> Result<Self> {
        let manifest = manifest::load_manifest(folder_path).await?;

        let (
            achievements_store,
            cosmetics_store,
            pets_store,
            passives_store,
            benedictions_store,
            skills_store,
            skill_masteries_store,
            statuses_store,
            items_store_content,
            item_affixes_table,
            item_adjectives_table,
            item_nouns_table,
            loot_tables_store,
            gamble_tables_store,
            monster_specs_store,
        ) = tokio::join!(
            join_load_and_merge_tables(manifest.get_resources(ManifestCategory::Achievements)),
            join_load_and_merge_tables(manifest.get_resources(ManifestCategory::Cosmetics)),
            join_load_and_merge_tables(manifest.get_resources(ManifestCategory::Pets)),
            join_load_and_merge_tables(manifest.get_resources(ManifestCategory::Passives)),
            join_load_and_merge_tables(manifest.get_resources(ManifestCategory::Benedictions)),
            join_load_and_merge_tables(manifest.get_resources(ManifestCategory::Skills)),
            join_load_and_merge_tables(manifest.get_resources(ManifestCategory::SkillMasteries)),
            join_load_and_merge_tables::<StatusesStore, _, _>(
                manifest.get_resources(ManifestCategory::Statuses),
            ),
            join_load_and_merge_tables(manifest.get_resources(ManifestCategory::Items)),
            join_load_and_merge_tables(manifest.get_resources(ManifestCategory::ItemAffixes)),
            join_load_and_merge_lists(manifest.get_resources(ManifestCategory::ItemAdjectives)),
            join_load_and_merge_lists(manifest.get_resources(ManifestCategory::ItemNouns)),
            join_load_and_map(manifest.get_resources(ManifestCategory::Loot)),
            join_load_and_map(manifest.get_resources(ManifestCategory::GambleTable)),
            join_load_and_map(manifest.get_resources(ManifestCategory::Monsters)),
        );

        let loot_tables_store = loot_tables_store?;

        let area_blueprints_store =
            join_load_and_map(manifest.get_resources(ManifestCategory::Areas))
                .await?
                .into_iter()
                .map(|(f, schema)| {
                    Ok((
                        f,
                        AreaBlueprint::populate_from_schema(schema, &loot_tables_store)?,
                    ))
                })
                .collect::<Result<_>>()?;

        let gamble_tables_store: HashMap<String, GambleTableBlueprint> = gamble_tables_store?;
        let gamble_table_blueprint = gamble_tables_store
            .get("0_gamble_table.json")
            .expect("missing 'gamble_table.json'");
        let gamble_table = GambleTable {
            loot_table: LootTable {
                area_specific: false,
                entries: gamble_table_blueprint
                    .loot_tables
                    .iter()
                    .flat_map(|t| {
                        loot_tables_store
                            .get(t)
                            .unwrap_or_else(|| panic!("missing loot table '{t}'"))
                            .entries
                            .clone()
                    })
                    .collect(),
            },
            item_rarity: gamble_table_blueprint.item_rarity,
        };

        // TODO: Pre attack indexed keys?

        let master_store = MasterStore {
            achievements_store: Arc::new(achievements_store?),
            cosmetics_store: Arc::new(cosmetics_store?),
            pets_store: Arc::new(pets_store?),
            passives_store: Arc::new(passives_store?),
            benedictions_store: Arc::new(benedictions_store?),
            skills_store: Arc::new(skills_store?),
            skill_masteries_store: Arc::new(skill_masteries_store?),
            statuses_store: Arc::new(statuses_store?.into_indexed_keys()),
            items_store: Arc::new(ItemsStore::new(
                items_store_content?,
                item_affixes_table?,
                item_adjectives_table?,
                item_nouns_table?,
                item_signature_key,
            )),
            loot_tables_store: Arc::new(loot_tables_store),
            gamble_table: Arc::new(gamble_table),
            monster_specs_store: Arc::new(monster_specs_store?),
            area_blueprints_store: Arc::new(area_blueprints_store),
        };

        verify_store_integrity(&master_store)?;

        Ok(master_store)
    }
}

/// Load several files in parallel and store the results in a hash map
async fn join_load_and_map<T: LoadJsonFromFile>(paths: Vec<PathBuf>) -> Result<HashMap<String, T>> {
    join_all(paths.into_iter().map(|f| async move {
        Result::<_>::Ok((
            f.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string(),
            T::load_from_file(f).await?,
        ))
    }))
    .await
    .into_iter()
    .collect::<Result<_>>()
}

async fn join_load_and_merge_tables<T, K, V>(paths: Vec<PathBuf>) -> Result<T>
where
    T: LoadJsonFromFile + IntoIterator<Item = (K, V)> + FromIterator<(K, V)>,
    K: Clone + Debug + Eq + Hash,
{
    let tables = join_all(paths.into_iter().map(|path| async move {
        Result::<_>::Ok((path.clone(), T::load_from_file(path).await?))
    }))
    .await
    .into_iter()
    .collect::<Result<Vec<_>>>()?;

    let mut merged_keys = HashSet::new();
    let mut merged_entries = Vec::new();
    for (path, table) in tables {
        let entries = table.into_iter().collect::<Vec<_>>();
        let keys = entries
            .iter()
            .map(|(key, _)| key.clone())
            .collect::<HashSet<_>>();
        if let Some(duplicate) = merged_keys.intersection(&keys).next() {
            return Err(anyhow!(
                "Duplicate store key {duplicate:?} while merging '{}'",
                path.display()
            ));
        }
        merged_keys.extend(keys);
        merged_entries.extend(entries);
    }

    Ok(merged_entries.into_iter().collect())
}

async fn join_load_and_merge_lists<T>(paths: Vec<PathBuf>) -> Result<Vec<T>>
where
    T: LoadJsonFromFile,
{
    let lists = join_all(
        paths
            .into_iter()
            .map(|path| async move { Vec::<T>::load_from_file(path).await }),
    )
    .await
    .into_iter()
    .collect::<Result<Vec<_>>>()?;

    Ok(lists.into_iter().flatten().collect())
}

fn verify_store_integrity(master_store: &MasterStore) -> Result<()> {
    let mut errors = Vec::new();

    let size_two_passives = master_store
        .passives_store
        .values()
        .flat_map(|tree| &tree.nodes)
        .filter_map(|(passive_id, passive)| (passive.size == 2).then_some(*passive_id))
        .collect::<HashSet<_>>();
    let mut passive_soul_affixes = HashSet::new();

    for (item_id, item) in master_store
        .items_store
        .items
        .iter()
        .filter(|(_, item)| item.categories.contains(&ItemCategory::Soul))
    {
        for affix_effect in item.affixes.values().flat_map(|affix| affix.effects.iter()) {
            let StatType::AllocatePassive(passive_id) = &affix_effect.stat else {
                continue;
            };

            passive_soul_affixes.insert(*passive_id);

            if !size_two_passives.contains(passive_id) {
                errors.push(anyhow!(
                    "Soul item '{item_id}' allocates passive '{passive_id}', which is not a size-2 passive node"
                ));
            }
        }
    }

    for passive_id in size_two_passives.difference(&passive_soul_affixes) {
        errors.push(anyhow!(
            "Size-2 passive node '{passive_id}' has no soul item affix"
        ));
    }

    for (achievement_id, achievement) in master_store.achievements_store.iter() {
        for reward in &achievement.rewards {
            let missing_reward = match reward {
                AchievementReward::Cosmetic(id) => {
                    (!master_store.cosmetics_store.contains_key(id)).then_some(("cosmetic", id))
                }
                AchievementReward::Pet(id) => {
                    (!master_store.pets_store.contains_key(id)).then_some(("pet", id))
                }
            };
            if let Some((reward_type, reward_id)) = missing_reward {
                errors.push(anyhow!(
                    "Missing {reward_type} reward '{reward_id}' referenced by achievement '{achievement_id}'"
                ));
            }
        }
    }

    for loot in master_store
        .loot_tables_store
        .values()
        .flat_map(|t| &t.entries)
    {
        if !master_store.items_store.items.contains_key(&loot.item_id) {
            errors.push(anyhow!("Missing item '{}' from store", loot.item_id));
        }
    }

    verify_map_area_references(master_store, &mut errors);
    verify_affix_group_tiers(&master_store.items_store, &mut errors);

    for (area_id, area) in master_store.area_blueprints_store.iter() {
        let Some(quest) = &area.specs.quest else {
            continue;
        };
        match &quest.reward {
            QuestReward::Item { item_id, .. } => {
                if !master_store.items_store.items.contains_key(item_id) {
                    errors.push(anyhow!(
                        "Missing quest reward item '{}' referenced by area '{}'",
                        item_id,
                        area_id
                    ));
                }
            }
            QuestReward::Loot {
                loot_tables: Some(loot_table_ids),
                ..
            } => {
                if loot_table_ids.is_empty() {
                    errors.push(anyhow!(
                        "Quest reward in area '{}' has an empty loot table list",
                        area_id
                    ));
                }
                for loot_table_id in loot_table_ids {
                    if !master_store.loot_tables_store.contains_key(loot_table_id) {
                        errors.push(anyhow!(
                            "Missing loot table '{}' referenced by quest in area '{}'",
                            loot_table_id,
                            area_id
                        ));
                    }
                }
            }
            QuestReward::Loot {
                loot_tables: None, ..
            } => {}
        }
    }

    for spawn in master_store.area_blueprints_store.values().flat_map(|w| {
        w.bosses
            .iter()
            .flat_map(|b| &b.spawns)
            .chain(w.waves.iter().flat_map(|w| &w.spawns))
    }) {
        if master_store
            .monster_specs_store
            .get(&spawn.monster)
            .is_none()
        {
            errors.push(anyhow!("Missing monster '{}' from store", spawn.monster));
        }
    }

    for skill_effect in master_store
        .skills_store
        .values()
        .flat_map(|skill_specs| {
            skill_specs
                .targets
                .iter()
                .flat_map(|target| target.effects.iter())
                .chain(
                    skill_specs
                        .triggers
                        .iter()
                        .flat_map(|trigger| trigger.trigger_effect.effects.iter()),
                )
        })
        .chain(
            master_store
                .monster_specs_store
                .values()
                .flat_map(|monster| {
                    monster.skills.iter().flat_map(|skill_specs| {
                        skill_specs
                            .targets
                            .iter()
                            .flat_map(|target| target.effects.iter())
                            .chain(
                                skill_specs
                                    .triggers
                                    .iter()
                                    .flat_map(|trigger| trigger.trigger_effect.effects.iter()),
                            )
                    })
                }),
        )
        .chain(
            master_store
                .passives_store
                .get("default")
                .unwrap()
                .nodes
                .values()
                .flat_map(|passive| {
                    passive
                        .triggers
                        .iter()
                        .flat_map(|trigger| trigger.trigger_effect.effects.iter())
                }),
        )
        .chain(master_store.items_store.items.values().flat_map(|item| {
            item.triggers
                .iter()
                .flat_map(|trigger| trigger.trigger_effect.effects.iter())
        }))
        .chain(
            master_store
                .statuses_store
                .iter()
                .flat_map(|(_, status_specs)| {
                    status_specs.effects.iter().flat_map(|status_effect| {
                        match &status_effect.status_effect_type {
                            StatusEffectType::Trigger { trigger_specs, .. } => {
                                trigger_specs.trigger_effect.effects.iter()
                            }
                            _ => [].iter(),
                        }
                    })
                }),
        )
    {
        if let SkillEffectType::ApplyStatus { status_id, .. } = &skill_effect.effect_type
            && master_store.statuses_store.get(status_id).is_none()
        {
            errors.push(anyhow!("Missing status '{}' from store", status_id));
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(anyhow!(
            "Store integrity check failed:\n{}",
            errors
                .iter()
                .map(|e| format!(" - {e}"))
                .collect::<Vec<_>>()
                .join("\n")
        ))
    }
}

fn verify_map_area_references(master_store: &MasterStore, errors: &mut Vec<anyhow::Error>) {
    for (item_id, item) in master_store.items_store.items.iter() {
        let Some(map_specs) = &item.map_specs else {
            continue;
        };

        for (field, area_id) in [
            ("area_id", &map_specs.area_id),
            ("replace_area_id", &map_specs.replace_area_id),
        ] {
            if let Some(area_id) = area_id
                && !master_store.area_blueprints_store.contains_key(area_id)
            {
                errors.push(anyhow!(
                    "Map item '{item_id}' has unknown {field} '{area_id}'"
                ));
            }
        }
    }
}

fn verify_affix_group_tiers(items_store: &ItemsStore, errors: &mut Vec<anyhow::Error>) {
    let mut affixes_by_group_and_tier = BTreeMap::<_, Vec<_>>::new();

    for (affix_id, affix) in &items_store.affixes_table {
        affixes_by_group_and_tier
            .entry((affix_group_id(affix_id), affix.tier))
            .or_default()
            .push((affix_id.as_str(), affix.affix_type));
    }

    for ((group_id, tier), mut affixes) in affixes_by_group_and_tier {
        if affixes.windows(2).any(|pair| pair[0].1 != pair[1].1) {
            affixes.sort_unstable();
            let definitions = affixes
                .iter()
                .map(|(affix_id, affix_type)| format!("{affix_id} ({affix_type:?})"))
                .collect::<Vec<_>>()
                .join(", ");
            errors.push(anyhow!(
                "Affix group '{group_id}' has conflicting affix types for tier {tier}: {definitions}"
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_store_integrity() -> Result<(), Box<dyn std::error::Error>> {
        MasterStore::load_from_folder("../data", Default::default()).await?;
        Ok(())
    }
}
