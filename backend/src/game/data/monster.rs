use serde::{Deserialize, Serialize};

use shared::data::{
    character::{CharacterSize, CharacterSpecs},
    character_status::{StatusId, StatusTag},
    monster::{MonsterRarity, MonsterSpecs},
    skill::BaseSkillSpecs,
    values::Percent,
};

use crate::game::utils::json::LoadJsonFromFile;

use super::DataInit;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct StatusResistanceBlueprint {
    status_tag: Option<StatusTag>,
    status_id: Option<StatusId>,
    value: Percent,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct BaseMonsterSpecs {
    #[serde(flatten)]
    pub character_specs: CharacterSpecs,
    pub skills: Vec<BaseSkillSpecs>,

    #[serde(default)]
    pub rarity: MonsterRarity,

    #[serde(default)]
    pub status_resistances: Vec<StatusResistanceBlueprint>,
}

impl DataInit<&BaseMonsterSpecs> for MonsterSpecs {
    fn init(specs: &BaseMonsterSpecs) -> Self {
        let reward_factor = match specs.character_specs.character_static.size {
            CharacterSize::Small => 1.0,
            CharacterSize::Large | CharacterSize::Tall => 2.0,
            CharacterSize::Huge => 4.0,
            CharacterSize::Gargantuan => 6.0,
        }
        .into();
        let mut monster_specs = Self {
            character_specs: specs.character_specs.clone(),
            rarity: specs.rarity,
            experience_reward: reward_factor,
            gold_reward: reward_factor.into(),
            skill_reward: reward_factor,
        };

        monster_specs
            .character_specs
            .character_attrs
            .status_resistances = specs
            .status_resistances
            .iter()
            .map(|bp| ((bp.status_tag, bp.status_id.clone()), bp.value.into()))
            .collect();

        // let attrs = &mut monster_specs.character_specs.character_attrs;
        // attrs.status_resistances.clear();
        // for resistance in &specs.status_resistances {
        //     attrs
        //         .status_resistances
        //         .entry((resistance.status_id.clone(), resistance.status_tag))
        //         .or_default()
        //         .apply_modifier(resistance.value, Modifier::Flat);
        // }

        monster_specs
    }
}

impl LoadJsonFromFile for BaseMonsterSpecs {}
