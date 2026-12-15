use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{
    data::{
        cosmetics::CharacterCosmetics,
        item::{InventorySortType, ItemCategory, ItemSlot},
        item_affix::AffixType,
        market::MarketFilters,
        passive::{PassiveNodeId, PurchasedNodes},
        pets::PlayerPets,
        realms::Realm,
        skill::SkillId,
        stash::StashType,
        temple::PlayerBenedictions,
        user::{UserCharacterId, UserId},
    },
    types::{Email, ItemPrice, PaginationLimit, Password, Username},
};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SignUpRequest {
    pub captcha_token: String,

    pub username: Username,
    pub email: Option<Email>,
    pub password: Password,
    pub accepted_terms: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SignInRequest {
    pub captcha_token: String,

    pub username: Username,
    pub password: Password,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ForgotPasswordRequest {
    pub captcha_token: String,

    pub email: Email,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ResetPasswordRequest {
    pub captcha_token: String,

    pub user_id: UserId,
    pub password: Password,
    pub password_token: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct UpdateAccountRequest {
    pub username: Option<Username>,
    pub email: Option<Option<Email>>,

    pub old_password: Option<Password>,
    pub password: Option<Password>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CreateCharacterRequest {
    pub name: Username,
    pub portrait: String,

    pub is_ssf: bool,
    pub legacy: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct UpdateCharacterRequest {
    pub name: Username,
    pub portrait: String,
    pub cosmetics: CharacterCosmetics,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct UpdateCharacterPetsRequest {
    pub pets: PlayerPets,
}

// Temple

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct BuyBenedictionsRequest {
    pub character_id: UserCharacterId,
    pub player_benedictions: PlayerBenedictions,
}

// Skill Masteries

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SaveFavoriteSkillsRequest {
    pub character_id: UserCharacterId,
    pub favorite_skills: Vec<SkillId>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SaveSkillMasteryUpgradesRequest {
    pub character_id: UserCharacterId,
    pub skill_id: SkillId,
    pub upgrades_bought: HashMap<String, u16>,
}

// Ascend

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct AscendPassivesRequest {
    pub character_id: UserCharacterId,
    pub ascended_nodes: HashMap<PassiveNodeId, u8>,
    // pub passives_tree_ascension: PassivesTreeAscension,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SocketPassiveRequest {
    pub character_id: UserCharacterId,
    pub passive_node_id: PassiveNodeId,
    pub item_index: Option<u8>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SavePassivesRequest {
    pub character_id: UserCharacterId,
    pub purchased_nodes: PurchasedNodes,
}

// Market

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct BrowseMarketItemsRequest {
    pub user_id: UserId,
    pub realm: Realm,

    pub own_listings: bool,
    pub is_deleted: bool,

    pub filters: MarketFilters,

    pub skip: u32,
    pub limit: PaginationLimit,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SellMarketItemRequest {
    pub character_id: UserCharacterId,
    pub recipient_name: Option<Username>,
    pub item_index: usize,
    pub price: f64,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct EditMarketItemRequest {
    pub character_id: UserCharacterId,
    pub item_index: u32,
    pub price: f64,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct BuyMarketItemRequest {
    pub character_id: UserCharacterId,
    pub item_index: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct RejectMarketItemRequest {
    pub item_index: u32,
}

// Stash

#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
pub enum StashAction {
    Store,
    Take,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct UpgradeStashRequest {
    pub character_id: UserCharacterId,
    pub stash_type: StashType,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ExchangeGemsStashRequest {
    pub character_id: UserCharacterId,
    pub amount: ItemPrice,
    pub stash_action: StashAction,
}

// #[derive(Serialize, Deserialize, Debug, Clone, Default)]
// pub struct BrowseStashItemsRequest {
//     pub filters: MarketFilters,

//     pub skip: u32,
//     pub limit: PaginationLimit,
// }

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct GetStashItemsRequest {
    pub character_id: UserCharacterId,
    pub sort_type: InventorySortType,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct StoreStashItemRequest {
    pub character_id: UserCharacterId,
    pub item_index: usize,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TakeStashItemRequest {
    pub character_id: UserCharacterId,
    pub item_index: u32,
}

// Forge

#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
pub enum ForgeAffixOperation {
    Add(Option<AffixType>),
    Remove,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ForgeAffixRequest {
    pub character_id: UserCharacterId,
    pub item_index: u32,
    pub operation: ForgeAffixOperation,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ForgeUpgradeRequest {
    pub character_id: UserCharacterId,
    pub item_index: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ForgeTemperRequest {
    pub character_id: UserCharacterId,
    pub item_index: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ForgeRerollRequest {
    pub character_id: UserCharacterId,
    pub item_index: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ForgeSacrificeRequest {
    pub character_id: UserCharacterId,
    pub item_index: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ForgeImbueRequest {
    pub character_id: UserCharacterId,
    pub item_index: u32,
    pub soul_index: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct GambleItemRequest {
    pub character_id: UserCharacterId,
    pub item_category: Option<ItemCategory>,
}

// Inventory

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct InventoryEquipRequest {
    pub character_id: UserCharacterId,
    pub item_index: u8,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct InventoryUnequipRequest {
    pub character_id: UserCharacterId,
    pub item_slot: ItemSlot,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct InventoryDeleteRequest {
    pub character_id: UserCharacterId,
    pub item_indexes: Vec<u8>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct InventorySortRequest {
    pub character_id: UserCharacterId,
    pub sort_type: InventorySortType,
}
