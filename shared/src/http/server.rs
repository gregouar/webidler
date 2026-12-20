use chrono::{DateTime, Utc};
use indexmap::IndexMap;
use std::{collections::HashMap, fmt, time::Duration};

use serde::{Deserialize, Serialize};

use crate::data::{
    achievements::AchievementSpecs,
    area::{AreaLevel, AreaSpecs},
    character_status::{StatusId, StatusSpecs},
    cosmetics::CosmeticType,
    item::{BaseItemId, ItemBase, ItemSpecs},
    item_affix::ItemAffixBlueprint,
    market::MarketItem,
    passive::{PassivesTreeAscension, PassivesTreeSpecs, PurchasedNodes},
    pets::{PetSpecs, PlayerPets},
    player::PlayerInventory,
    realms::Realm,
    skill::{BaseSkillSpecs, SkillId, SkillSpecs},
    skill_mastery::{PlayerSkillMasteries, SkillMasterySpecs, SkillMasteryState},
    stash::{Stash, StashItem},
    temple::{BenedictionsCategory, PlayerBenedictions},
    user::{User, UserCharacter, UserCharacterId, UserDetails, UserGrindArea, UserId, UserUnlocks},
    values::NonNegative,
};

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ErrorResponse {
    pub error: String,
}

impl fmt::Display for ErrorResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.error)
    }
}

// Public

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct LeaderboardEntry {
    pub realm: Realm,
    pub user_id: UserId,
    pub username: String,
    pub character_id: UserCharacterId,
    pub character_name: String,

    pub area_id: String,
    pub area_level: AreaLevel,
    pub created_at: DateTime<Utc>,
    pub elapsed_time: Duration,
    pub comments: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct NewsEntry {
    pub content: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PlayersCountResponse {
    pub value: i64,
    pub glimpse: Vec<LeaderboardEntry>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct LeaderboardResponse {
    pub entries: Vec<LeaderboardEntry>,
}
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct NewsResponse {
    pub entries: Vec<NewsEntry>,
}

// Users

pub type RealmUniquesCollection = HashMap<Realm, HashMap<BaseItemId, RealmUniqueDiscovery>>;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct RealmUniqueDiscovery {
    pub character_name: String,
    pub unlocked_at: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SignUpResponse {}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SignInResponse {
    pub jwt: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ForgotPasswordResponse {}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ResetPasswordResponse {}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct GetUserResponse {
    pub user: User,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct GetUserDetailsResponse {
    pub user_details: UserDetails,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct UpdateAccountResponse {}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct DeleteAccountResponse {}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct GetDiscordInviteResponse {
    pub code: String,
}

// Characters

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct CreateCharacterResponse {
    pub character_id: UserCharacterId,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct GetUserCharactersResponse {
    pub characters: Vec<UserCharacter>,
    pub user_unlocks: UserUnlocks,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct GetCharacterDetailsResponse {
    pub character: UserCharacter,
    pub areas: Vec<UserGrindArea>,
    pub inventory: PlayerInventory,
    pub ascension: PassivesTreeAscension,
    pub passives_build: PurchasedNodes,
    pub benedictions: PlayerBenedictions,
    pub skill_masteries: PlayerSkillMasteries,
    pub skill_mastery_skill_specs: HashMap<SkillId, SkillSpecs>,

    pub user_unlocks: UserUnlocks, // Needed for claim rewards...
    pub achievements: HashMap<String, DateTime<Utc>>,
    pub pets: PlayerPets,

    pub character_stash: Option<Stash>,
    pub user_stash: Option<Stash>,
    pub market_stash: Option<Stash>,

    #[serde(default)]
    pub achievements_progress: HashMap<String, u64>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct UpdateCharacterResponse {}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct GetAccountUserUnlocksResponse {
    pub user_unlocks: UserUnlocks,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ReconcileAchievementsResponse {
    pub user_unlocks: UserUnlocks,
    pub achievements: HashMap<String, DateTime<Utc>>,
    pub newly_unlocked_achievements: Vec<String>,
    pub achievements_progress: HashMap<String, u64>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ClaimRewardAchievementResponse {
    pub user_unlocks: UserUnlocks,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct UpdateCharacterPetsResponse {}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct DeleteCharacterResponse {}

// Game

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct GetMasterDataResponse {
    pub areas: HashMap<String, AreaSpecs>,
    pub skills: HashMap<SkillId, BaseSkillSpecs>,
    pub skill_masteries: IndexMap<SkillId, SkillMasterySpecs>,
    pub statuses: HashMap<StatusId, StatusSpecs>,
    pub cosmetics: IndexMap<String, CosmeticType>,
    pub pets: HashMap<String, PetSpecs>,
    pub achievements: IndexMap<String, AchievementSpecs>,
    pub passives_tree_specs: PassivesTreeSpecs,
    pub benedictions_specs: IndexMap<String, BenedictionsCategory>,
    pub item_bases: HashMap<BaseItemId, ItemBase>,
    pub item_affixes: HashMap<String, ItemAffixBlueprint>,
    pub item_uniques_collection: HashMap<BaseItemId, ItemUniqueCollection>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ItemUniqueCollection {
    pub item_specs: ItemSpecs,
    pub area_id: Option<String>,
    #[serde(default)]
    pub unique_area: bool,
    #[serde(default)]
    pub boss_only: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct AscendPassivesResponse {
    pub character: UserCharacter,
    pub ascension: PassivesTreeAscension,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SocketPassiveResponse {
    pub ascension: PassivesTreeAscension,
    pub inventory: PlayerInventory,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SavePassivesResponse {}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct BuyBenedictionsResponse {
    pub character: UserCharacter,
    pub player_benedictions: PlayerBenedictions,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SaveFavoriteSkillsResponse {
    pub favorite_skills: Vec<SkillId>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SaveSkillMasteryUpgradesResponse {
    pub skill_mastery: SkillMasteryState,
    pub skill_specs: SkillSpecs,
}

// Market

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct BrowseMarketItemsResponse {
    pub items: Vec<MarketItem>,
    pub has_more: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SellMarketItemResponse {
    pub inventory: PlayerInventory,
    pub stash: Stash,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct EditMarketItemResponse {}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct BuyMarketItemResponse {
    pub resource_gems: NonNegative,
    pub inventory: PlayerInventory,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct RejectMarketItemResponse {}

// Stash

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct UpgradeStashResponse {
    pub resource_gold: NonNegative,
    pub stash: Stash,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ExchangeGemsStashResponse {
    pub resource_gems: NonNegative,
    pub stash: Stash,
}
// #[derive(Serialize, Deserialize, Debug, Clone, Default)]
// pub struct BrowseStashItemsResponse {
//     pub items: Vec<StashItem>,
//     pub has_more: bool,
// }

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct GetStashItemsResponse {
    pub items: Vec<StashItem>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct GetMarketStashItemsResponse {
    pub items: Vec<MarketItem>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct StoreStashItemResponse {
    pub inventory: PlayerInventory,
    pub stash: Stash,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TakeStashItemResponse {
    pub inventory: PlayerInventory,
    pub stash: Stash,
}

// Forge

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ForgeAffixResponse {
    pub resource_gems: NonNegative,
    pub inventory: PlayerInventory,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ForgeUpgradeResponse {
    pub resource_gems: NonNegative,
    pub inventory: PlayerInventory,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ForgeTemperResponse {
    pub resource_gems: NonNegative,
    pub inventory: PlayerInventory,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ForgeRerollResponse {
    pub resource_gems: NonNegative,
    pub inventory: PlayerInventory,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ForgeSacrificeResponse {
    pub resource_gems: NonNegative,
    pub inventory: PlayerInventory,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ForgeImbueResponse {
    pub inventory: PlayerInventory,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct GambleItemResponse {
    pub resource_gems: NonNegative,
    pub inventory: PlayerInventory,
}

// Inventory

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct InventoryEquipResponse {
    pub inventory: PlayerInventory,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct InventoryUnequipResponse {
    pub inventory: PlayerInventory,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct InventoryDeleteResponse {
    pub inventory: PlayerInventory,
    pub resource_gold: NonNegative,
    pub resource_gems: NonNegative,
    pub gold_reward: NonNegative,
    pub gems_reward: NonNegative,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct InventorySortResponse {
    pub inventory: PlayerInventory,
}
