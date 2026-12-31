use enumset::EnumSetType;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator;
use strum_macros::EnumIter;

use crate::{
    data::{
        area::AreaLevel,
        chance::Chance,
        indexed_key::IndexedKey,
        item_affix::{AffixEffect, AffixEffectBlueprint, AffixType, ItemAffix},
        modifier::ModifiableValue,
        skill::{SkillRange, SkillShape},
        stat_effect::{DamageMap, DamageType, Matchable},
        trigger::TriggerSpecs,
        values::{Damage, NonNegative, Percent},
    },
    serde_utils::default_true,
};

pub type BaseItemId = IndexedKey<String>;

// pub type ItemSignature = [u8; 32];

#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    Copy,
    PartialEq,
    PartialOrd,
    Eq,
    Ord,
    Default,
    Hash,
    EnumIter,
)]
pub enum ItemRarity {
    #[default]
    Normal,
    Magic,
    Rare,
    Masterwork,
    Unique,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InventorySortType {
    #[default]
    Rarity,
    ItemType,
    ItemLevel,
    ItemBase,
}

impl InventorySortType {
    pub fn next(self) -> Self {
        match self {
            Self::Rarity => Self::ItemType,
            Self::ItemType => Self::ItemLevel,
            Self::ItemLevel => Self::ItemBase,
            Self::ItemBase => Self::Rarity,
        }
    }

    pub fn compare(self, a: &ItemSpecs, b: &ItemSpecs) -> std::cmp::Ordering {
        let rarity = || b.modifiers.rarity.cmp(&a.modifiers.rarity);
        let category = || {
            let sort_category = |item: &ItemSpecs| {
                let mut categories = item.categories.iter().rev();
                let category = categories.next();
                let soul_category = (category == Some(ItemCategory::Soul))
                    .then(|| categories.next())
                    .flatten();
                (category, soul_category)
            };
            sort_category(a)
                .cmp(&sort_category(b))
                .then_with(|| a.slot.cmp(&b.slot))
        };
        let level = || b.required_level.cmp(&a.required_level);
        let ordering: std::cmp::Ordering = match self {
            Self::Rarity => rarity().then_with(category).then_with(level),
            Self::ItemType => category().then_with(rarity).then_with(level),
            Self::ItemLevel => level().then_with(category).then_with(rarity),
            Self::ItemBase => a
                .modifiers
                .base_item_id
                .cmp(&b.modifiers.base_item_id)
                .then_with(rarity)
                .then_with(level),
        };
        ordering
            .then_with(|| a.modifiers.level.cmp(&b.modifiers.level))
            .then_with(|| b.modifiers.quality.total_cmp(&a.modifiers.quality))
            .then_with(|| a.modifiers.base_item_id.cmp(&b.modifiers.base_item_id))
    }
}

#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    EnumIter,
    PartialOrd,
    Ord,
    EnumSetType,
)]
#[enumset(no_super_impls, repr = "u16", serialize_repr = "list")]
pub enum ItemSlot {
    Accessory,
    Helmet,
    Amulet,
    Weapon,
    Body,
    Shield,
    Gloves,
    Boots,
    Ring,
}

impl Matchable for ItemSlot {
    fn is_match(&self, other: &Self) -> bool {
        self == other
    }
}

pub type ItemSlotSet = enumset::EnumSet<ItemSlot>;

impl TryFrom<usize> for ItemSlot {
    type Error = anyhow::Error;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        use ItemSlot::*;
        Ok(match value {
            0 => Accessory,
            1 => Amulet,
            2 => Body,
            3 => Boots,
            4 => Gloves,
            5 => Helmet,
            6 => Ring,
            7 => Shield,
            8 => Weapon,
            _ => return Err(anyhow::anyhow!("invalid slot")),
        })
    }
}

impl From<ItemSlot> for usize {
    fn from(value: ItemSlot) -> Self {
        use ItemSlot::*;
        match value {
            Accessory => 0,
            Amulet => 1,
            Body => 2,
            Boots => 3,
            Gloves => 4,
            Helmet => 5,
            Ring => 6,
            Shield => 7,
            Weapon => 8,
        }
    }
}

#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    EnumIter,
    PartialOrd,
    Ord,
    EnumSetType,
)]
#[enumset(no_super_impls, repr = "u32", serialize_repr = "list")]
pub enum ItemCategory {
    // Major categories:
    Armor,
    AttackWeapon,
    SpellWeapon,
    MeleeWeapon,
    MeleeWeapon1H,
    MeleeWeapon2H,
    RangedWeapon,
    Shield,
    Focus,
    Jewelry,
    Accessory,
    // Minor categories:
    Amulet,
    Body,
    Boots,
    Cloak,
    Gloves,
    Helmet,
    Ring,
    // Other categories:
    Map,
    Rune,
    Soul,
    Eldritch,
    Remnant,
}
pub type ItemCategorySet = enumset::EnumSet<ItemCategory>;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct ItemBase {
    pub name: String,
    pub icon: String,
    #[serde(default)]
    pub description: Option<String>,

    #[serde(default)]
    pub slot: Option<ItemSlot>,
    #[serde(default)]
    pub extra_slots: ItemSlotSet,
    pub categories: ItemCategorySet,

    #[serde(default)]
    pub min_area_level: AreaLevel,
    #[serde(default)]
    pub rarity: ItemRarity,
    #[serde(default)]
    pub affixes: IndexMap<String, ItemAffixEffectBlueprint>,
    #[serde(default)]
    pub triggers: Vec<TriggerSpecs>,

    #[serde(default)]
    pub weapon_specs: Option<WeaponSpecs>,
    #[serde(default)]
    pub armor_specs: Option<ArmorSpecs>,
    #[serde(default)]
    pub rune_specs: Option<RuneSpecs>,
    #[serde(default)]
    pub map_specs: Option<MapSpecs>,

    #[serde(default)]
    pub ignore_quality: bool,
    #[serde(default)]
    pub disable_reroll: bool,

    #[serde(default)]
    pub upgrade_levels: Vec<AreaLevel>,
    #[serde(default)]
    pub upgrade_effects: Vec<AffixEffect>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ItemAffixEffectBlueprint {
    #[serde(default)]
    pub effects: Vec<AffixEffectBlueprint>,

    #[serde(default = "default_true")]
    pub is_unique: bool,
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ItemModifiers {
    pub base_item_id: BaseItemId,
    pub name: String,

    pub rarity: ItemRarity,
    pub level: AreaLevel,
    pub quality: f32,
    pub upgrade_level: u8,

    pub affixes: Vec<AffixRoll>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct AffixRoll {
    pub affix_type: AffixType,
    pub base_item_id: Option<BaseItemId>,
    pub affix_id: String,
    pub value: u8,
}

// #[cfg(feature = "modifiable")]
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ItemSpecs {
    pub slot: Option<ItemSlot>,
    pub extra_slots: ItemSlotSet,
    // We could get rid of this, but for convenience it's really nice...
    pub categories: ItemCategorySet,
    // pub base: ItemBase,
    pub modifiers: ItemModifiers,

    pub affixes: Vec<ItemAffix>,

    pub weapon_specs: Option<WeaponSpecs>,
    pub armor_specs: Option<ArmorSpecs>,
    pub map_specs: Option<MapSpecs>,
    pub rune_specs: Option<RuneSpecs>,

    pub required_level: AreaLevel,
    pub gold_price: NonNegative,

    pub disable_reroll: bool,
    // #[serde(default)]
    // pub signature: ItemSignature,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct WeaponSpecs {
    #[serde(default)]
    pub range: SkillRange,
    #[serde(default)]
    pub shape: SkillShape,

    pub cooldown: ModifiableValue<NonNegative>,

    // #[serde(rename_all = "snake_case")]
    pub damage: DamageMap,

    pub crit_chance: Chance,
    pub crit_damage: ModifiableValue<Damage>,
}

impl WeaponSpecs {
    pub fn average_damages(&self) -> f64 {
        DamageType::iter()
            .map(|damage_type| self.average_damage_type(damage_type))
            .sum()
    }

    pub fn average_damage_type(&self, damage_type: DamageType) -> f64 {
        self
                .damage.get(damage_type)
                .map(|value| 10.0 / self.cooldown.get()
            // TODO: Lucky?
            * (1.0 + self.crit_damage.get() * self.crit_chance.value.get() as f64 * 0.0001)*(value.min.get() + value.max.get()) * 0.5).unwrap_or_default()
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct ArmorSpecs {
    #[serde(default)]
    pub armor: ModifiableValue<f64>,
    #[serde(default)]
    pub block: ModifiableValue<Percent>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct RuneSpecs {
    #[serde(default)]
    pub root_node: bool,
}
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct MapSpecs {
    #[serde(default)]
    pub area_id: Option<String>,
    #[serde(default)]
    pub reward_picks: u8,
    #[serde(default)]
    pub reward_slots: u8,
    #[serde(default)]
    pub max_power_shard_level: Option<AreaLevel>,

    // #[serde(default)]
    // pub loot_tables: Vec<String>,
    #[serde(default)]
    pub replace_area_id: Option<String>,
    #[serde(default)]
    pub reward_loot_table: Option<String>,
}

impl ItemModifiers {
    pub fn count_affixes(&self, affix_type: AffixType) -> usize {
        self.affixes
            .iter()
            .filter(|affix| affix.affix_type == affix_type)
            .count()
    }

    pub fn count_presuffixes(&self) -> usize {
        self.affixes
            .iter()
            .filter(|affix| matches!(affix.affix_type, AffixType::Prefix | AffixType::Suffix))
            .count()
    }
}

// impl ItemSpecs {
//     /// A soul affix can replace another of the same family, but not be added on an item with
//     /// other affixes of the same family.
//     pub fn can_replace_soul_affix(&self, soul_affix: &ItemAffix) -> bool {
//         !self
//             .affixes
//             .iter()
//             .any(|affix| affix.affix_type != AffixType::Soul && affix.family == soul_affix.family)
//     }
// }
