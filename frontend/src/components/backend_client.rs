use codee::{Decoder, binary::MsgpackSerdeCodec};
use leptos::prelude::*;
use reqwest::StatusCode;
use std::time::Duration;

use shared::{
    constants::{DATA_VERSION, DATA_VERSION_HEADER},
    data::{
        realms::Realm,
        stash::StashId,
        user::{UserCharacterId, UserId},
    },
    http::{
        client::{
            AscendPassivesRequest, BrowseMarketItemsRequest, BuyBenedictionsRequest,
            BuyMarketItemRequest, CreateCharacterRequest, EditMarketItemRequest,
            ExchangeGemsStashRequest, ForgeAffixRequest, ForgeImbueRequest, ForgeRerollRequest,
            ForgeSacrificeRequest, ForgeTemperRequest, ForgeUpgradeRequest, ForgotPasswordRequest,
            GambleItemRequest, GetStashItemsRequest, InventoryDeleteRequest, InventoryEquipRequest,
            InventorySortRequest, InventoryUnequipRequest, RejectMarketItemRequest,
            ResetPasswordRequest, SaveFavoriteSkillsRequest, SavePassivesRequest,
            SaveSkillMasteryUpgradesRequest, SellMarketItemRequest, SignInRequest, SignUpRequest,
            SocketPassiveRequest, StoreStashItemRequest, TakeStashItemRequest,
            UpdateAccountRequest, UpdateCharacterPetsRequest, UpdateCharacterRequest,
            UpgradeStashRequest,
        },
        server::{
            AscendPassivesResponse, BrowseMarketItemsResponse, BuyBenedictionsResponse,
            BuyMarketItemResponse, ClaimRewardAchievementResponse, CreateCharacterResponse,
            DeleteAccountResponse, DeleteCharacterResponse, EditMarketItemResponse, ErrorResponse,
            ExchangeGemsStashResponse, ForgeAffixResponse, ForgeImbueResponse, ForgeRerollResponse,
            ForgeSacrificeResponse, ForgeTemperResponse, ForgeUpgradeResponse,
            ForgotPasswordResponse, GambleItemResponse, GetAccountUserUnlocksResponse,
            GetCharacterDetailsResponse, GetDiscordInviteResponse, GetMarketStashItemsResponse,
            GetMasterDataResponse, GetStashItemsResponse, GetUserCharactersResponse,
            GetUserDetailsResponse, InventoryDeleteResponse, InventoryEquipResponse,
            InventorySortResponse, InventoryUnequipResponse, LeaderboardResponse, NewsResponse,
            PlayersCountResponse, RealmUniquesCollection, ReconcileAchievementsResponse,
            RejectMarketItemResponse, ResetPasswordResponse, SaveFavoriteSkillsResponse,
            SavePassivesResponse, SaveSkillMasteryUpgradesResponse, SellMarketItemResponse,
            SignInResponse, SignUpResponse, SocketPassiveResponse, StoreStashItemResponse,
            TakeStashItemResponse, UpdateAccountResponse, UpdateCharacterPetsResponse,
            UpgradeStashResponse,
        },
    },
};

use crate::components::{auth::AuthState, client_update::ClientUpdate};

#[derive(Clone)]
pub enum BackendError {
    NotFound,
    Unauthorized(String),
    Forbidden,
    UserError(String),
    ServerError(String),
    ServerNotResponding,
    UpdateRequired,
    OtherError,
}

impl std::fmt::Display for BackendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BackendError::NotFound => write!(f, "Not found"),
            BackendError::Unauthorized(reason) => write!(f, "Unauthorized: {reason}"),
            BackendError::Forbidden => write!(f, "Forbidden"),
            BackendError::UserError(reason) => write!(f, "{reason}"),
            BackendError::ServerError(reason) => write!(f, "Server error: {reason}"),
            BackendError::ServerNotResponding => write!(f, "Server not responding"),
            BackendError::UpdateRequired => write!(f, "Game client update required"),
            BackendError::OtherError => write!(f, "Unknown error"),
        }
    }
}

#[derive(Clone, Copy)]
pub struct BackendClient {
    http_url: &'static str,
    ws_url: &'static str,
    auth: AuthState,
    client_update: ClientUpdate,
}

impl BackendClient {
    pub fn new(http_url: &'static str, ws_url: &'static str, client_update: ClientUpdate) -> Self {
        BackendClient {
            http_url: http_url.trim_end_matches('/'),
            ws_url: ws_url.trim_end_matches('/'),
            auth: AuthState::new(),
            client_update,
        }
    }

    pub fn sign_out(&self) {
        self.auth.sign_out();
    }

    pub fn is_authenticated(&self) -> bool {
        self.auth.is_authenticated()
    }
    pub fn track_authenticated(&self) -> bool {
        self.auth.track_authenticated()
    }

    pub async fn get_access_token(&self) -> Result<String, BackendError> {
        self.auth.get_access_token(*self).await
    }

    // Game

    pub fn get_game_ws_url(&self) -> String {
        format!("{}/ws?data_version={DATA_VERSION}", self.ws_url)
    }

    pub async fn get_players_count(&self) -> Result<PlayersCountResponse, BackendError> {
        self.get("players").await
    }

    pub async fn get_leaderboard(&self, realm: Realm) -> Result<LeaderboardResponse, BackendError> {
        self.get(&format!("leaderboard?realm={}", realm.realm_id()))
            .await
    }

    pub async fn get_news(&self) -> Result<NewsResponse, BackendError> {
        self.get("news").await
    }

    pub async fn get_master_data(&self) -> Result<GetMasterDataResponse, BackendError> {
        self.get(&format!("game/master-data?data_version={DATA_VERSION}"))
            .await
    }

    pub async fn post_ascend_passives(
        &self,
        request: &AscendPassivesRequest,
    ) -> Result<AscendPassivesResponse, BackendError> {
        self.post_auth("game/passives", request).await
    }

    pub async fn post_socket_passive(
        &self,
        request: &SocketPassiveRequest,
    ) -> Result<SocketPassiveResponse, BackendError> {
        self.post_auth("game/passives/socket", request).await
    }

    pub async fn post_save_passives(
        &self,
        request: &SavePassivesRequest,
    ) -> Result<SavePassivesResponse, BackendError> {
        self.post_auth("game/passives/build", request).await
    }

    pub async fn post_buy_benedictions(
        &self,
        request: &BuyBenedictionsRequest,
    ) -> Result<BuyBenedictionsResponse, BackendError> {
        self.post_auth("game/benedictions", request).await
    }

    pub async fn post_save_favorite_skills(
        &self,
        request: &SaveFavoriteSkillsRequest,
    ) -> Result<SaveFavoriteSkillsResponse, BackendError> {
        self.post_auth("game/skill-masteries/favorites", request)
            .await
    }

    pub async fn post_save_skill_mastery_upgrades(
        &self,
        request: &SaveSkillMasteryUpgradesRequest,
    ) -> Result<SaveSkillMasteryUpgradesResponse, BackendError> {
        self.post_auth("game/skill-masteries/upgrades", request)
            .await
    }

    // Auth

    pub async fn get_me(&self) -> Result<GetUserDetailsResponse, BackendError> {
        self.get_auth("account/me").await
    }

    pub async fn post_signin(
        &self,
        request: &SignInRequest,
    ) -> Result<SignInResponse, BackendError> {
        let response: SignInResponse = self.post("account/signin", request).await?;
        self.auth.set_access_token(response.jwt.clone());
        Ok(response)
    }

    pub async fn post_refresh(&self) -> Result<SignInResponse, BackendError> {
        self.post("account/refresh", &()).await
    }

    pub async fn post_signout(&self) -> Result<SignInResponse, BackendError> {
        self.post("account/signout", &()).await
    }

    pub async fn post_signup(
        &self,
        request: &SignUpRequest,
    ) -> Result<SignUpResponse, BackendError> {
        self.post("account/signup", request).await
    }

    pub async fn post_forgot_password(
        &self,
        request: &ForgotPasswordRequest,
    ) -> Result<ForgotPasswordResponse, BackendError> {
        self.post("account/forgot-password", request).await
    }

    pub async fn post_reset_password(
        &self,
        request: &ResetPasswordRequest,
    ) -> Result<ResetPasswordResponse, BackendError> {
        self.post("account/reset-password", request).await
    }

    // Account

    pub async fn post_update_account(
        &self,
        request: &UpdateAccountRequest,
    ) -> Result<UpdateAccountResponse, BackendError> {
        self.post_auth("account/update", request).await
    }

    pub async fn delete_account(
        &self,
        user_id: &UserId,
    ) -> Result<DeleteAccountResponse, BackendError> {
        self.del_auth(&format!("account/{user_id}")).await
    }

    pub async fn get_discord_invite(&self) -> Result<GetDiscordInviteResponse, BackendError> {
        self.get_auth("discord").await
    }

    // Characters

    pub async fn get_user_characters(
        &self,
        user_id: &UserId,
    ) -> Result<GetUserCharactersResponse, BackendError> {
        self.get_auth(&format!("users/{user_id}/characters")).await
    }

    pub async fn get_character_details(
        &self,
        character_id: &UserCharacterId,
    ) -> Result<GetCharacterDetailsResponse, BackendError> {
        self.get_auth(&format!("characters/{character_id}")).await
    }

    pub async fn get_account_user_unlocks(
        &self,
    ) -> Result<GetAccountUserUnlocksResponse, BackendError> {
        self.get_auth("account/user-unlocks").await
    }

    pub async fn get_realm_uniques_collection(
        &self,
    ) -> Result<RealmUniquesCollection, BackendError> {
        self.get_auth("game/realm-uniques-collection").await
    }

    pub async fn post_reconcile_achievements(
        &self,
        character_id: &UserCharacterId,
    ) -> Result<ReconcileAchievementsResponse, BackendError> {
        self.post_auth(
            &format!("characters/{character_id}/achievements/reconcile"),
            &(),
        )
        .await
    }

    pub async fn post_claim_reward_achievement(
        &self,
        achievement_id: &String,
    ) -> Result<ClaimRewardAchievementResponse, BackendError> {
        self.post_auth(&format!("achievements/claim/{achievement_id}"), &())
            .await
    }

    pub async fn post_update_character_pets(
        &self,
        character_id: &UserCharacterId,
        request: &UpdateCharacterPetsRequest,
    ) -> Result<UpdateCharacterPetsResponse, BackendError> {
        self.post_auth(&format!("characters/{character_id}/pets"), request)
            .await
    }

    pub async fn get_character_by_name(
        &self,
        character_name: &str,
    ) -> Result<GetCharacterDetailsResponse, BackendError> {
        self.get(&format!("view-character/{character_name}")).await
    }

    pub async fn post_create_character(
        &self,
        user_id: &UserId,
        request: &CreateCharacterRequest,
    ) -> Result<CreateCharacterResponse, BackendError> {
        self.post_auth(&format!("users/{user_id}/characters"), request)
            .await
    }

    pub async fn post_update_character(
        &self,
        character_id: &UserCharacterId,
        request: &UpdateCharacterRequest,
    ) -> Result<UpdateAccountResponse, BackendError> {
        self.post_auth(&format!("characters/{character_id}"), request)
            .await
    }

    pub async fn delete_character(
        &self,
        character_id: &UserCharacterId,
    ) -> Result<DeleteCharacterResponse, BackendError> {
        self.del_auth(&format!("characters/{character_id}")).await
    }

    // Market

    pub async fn get_market_stash_items(
        &self,
        stash_id: &StashId,
    ) -> Result<GetMarketStashItemsResponse, BackendError> {
        self.get_auth(&format!("market/listings/{stash_id}")).await
    }

    pub async fn browse_market_items(
        &self,
        request: &BrowseMarketItemsRequest,
    ) -> Result<BrowseMarketItemsResponse, BackendError> {
        self.post_auth("market", request).await
    }

    pub async fn buy_market_item(
        &self,
        request: &BuyMarketItemRequest,
    ) -> Result<BuyMarketItemResponse, BackendError> {
        self.post_auth("market/buy", request).await
    }

    pub async fn reject_market_item(
        &self,
        request: &RejectMarketItemRequest,
    ) -> Result<RejectMarketItemResponse, BackendError> {
        self.post_auth("market/reject", request).await
    }

    pub async fn sell_market_item(
        &self,
        request: &SellMarketItemRequest,
    ) -> Result<SellMarketItemResponse, BackendError> {
        self.post_auth("market/sell", request).await
    }

    pub async fn edit_market_item(
        &self,
        request: &EditMarketItemRequest,
    ) -> Result<EditMarketItemResponse, BackendError> {
        self.post_auth("market/edit", request).await
    }

    // Stash

    pub async fn upgrade_stash(
        &self,
        request: &UpgradeStashRequest,
    ) -> Result<UpgradeStashResponse, BackendError> {
        self.post_auth("stashes/upgrade", request).await
    }

    pub async fn exchange_gems_stash(
        &self,
        request: &ExchangeGemsStashRequest,
        stash_id: &StashId,
    ) -> Result<ExchangeGemsStashResponse, BackendError> {
        self.post_auth(&format!("stashes/{stash_id}/gems"), request)
            .await
    }

    pub async fn get_stash_items(
        &self,
        request: &GetStashItemsRequest,
        stash_id: &StashId,
    ) -> Result<GetStashItemsResponse, BackendError> {
        self.post_auth(&format!("stashes/{stash_id}/items"), request)
            .await
    }

    // pub async fn browse_stash_items(
    //     &self,
    //     request: &BrowseStashItemsRequest,
    //     stash_id: &StashId,
    // ) -> Result<BrowseStashItemsResponse, BackendError> {
    //     self.post_auth(&format!("stashes/{stash_id}"), request)
    //         .await
    // }

    pub async fn take_stash_item(
        &self,
        request: &TakeStashItemRequest,
        stash_id: &StashId,
    ) -> Result<TakeStashItemResponse, BackendError> {
        self.post_auth(&format!("stashes/{stash_id}/take"), request)
            .await
    }

    pub async fn store_stash_item(
        &self,
        request: &StoreStashItemRequest,
        stash_id: &StashId,
    ) -> Result<StoreStashItemResponse, BackendError> {
        self.post_auth(&format!("stashes/{stash_id}/store"), request)
            .await
    }

    // Forge

    pub async fn forge_affix(
        &self,
        request: &ForgeAffixRequest,
    ) -> Result<ForgeAffixResponse, BackendError> {
        self.post_auth("forge/affix", request).await
    }

    pub async fn forge_upgrade(
        &self,
        request: &ForgeUpgradeRequest,
    ) -> Result<ForgeUpgradeResponse, BackendError> {
        self.post_auth("forge/upgrade", request).await
    }

    pub async fn forge_temper(
        &self,
        request: &ForgeTemperRequest,
    ) -> Result<ForgeTemperResponse, BackendError> {
        self.post_auth("forge/temper", request).await
    }

    pub async fn forge_reroll(
        &self,
        request: &ForgeRerollRequest,
    ) -> Result<ForgeRerollResponse, BackendError> {
        self.post_auth("forge/reroll", request).await
    }

    pub async fn forge_sacrifice(
        &self,
        request: &ForgeSacrificeRequest,
    ) -> Result<ForgeSacrificeResponse, BackendError> {
        self.post_auth("forge/sacrifice", request).await
    }

    pub async fn forge_imbue(
        &self,
        request: &ForgeImbueRequest,
    ) -> Result<ForgeImbueResponse, BackendError> {
        self.post_auth("forge/imbue", request).await
    }

    pub async fn gamble_item(
        &self,
        request: &GambleItemRequest,
    ) -> Result<GambleItemResponse, BackendError> {
        self.post_auth("forge/gamble", request).await
    }

    // Inventory

    pub async fn inventory_equip(
        &self,
        request: &InventoryEquipRequest,
    ) -> Result<InventoryEquipResponse, BackendError> {
        self.post_auth("inventory/equip", request).await
    }

    pub async fn inventory_unequip(
        &self,
        request: &InventoryUnequipRequest,
    ) -> Result<InventoryUnequipResponse, BackendError> {
        self.post_auth("inventory/unequip", request).await
    }

    pub async fn inventory_delete(
        &self,
        request: &InventoryDeleteRequest,
    ) -> Result<InventoryDeleteResponse, BackendError> {
        self.post_auth("inventory/delete", request).await
    }

    pub async fn inventory_sort(
        &self,
        request: &InventorySortRequest,
    ) -> Result<InventorySortResponse, BackendError> {
        self.post_auth("inventory/sort", request).await
    }

    // Protected

    async fn get<T>(&self, endpoint: &str) -> Result<T, BackendError>
    where
        T: serde::de::DeserializeOwned,
    {
        deserialize_response(
            reqwest::get(format!("{}/{}", self.http_url, endpoint)).await,
            self.client_update,
        )
        .await
    }

    async fn get_auth<T>(&self, endpoint: &str) -> Result<T, BackendError>
    where
        T: serde::de::DeserializeOwned,
    {
        let token = self.get_access_token().await?;
        deserialize_response(
            reqwest::Client::new()
                .get(format!("{}/{}", self.http_url, endpoint))
                .timeout(Duration::from_secs(60))
                .bearer_auth(&token)
                .send()
                .await,
            self.client_update,
        )
        .await
    }

    async fn post<T, P>(&self, endpoint: &str, payload: &P) -> Result<T, BackendError>
    where
        T: serde::de::DeserializeOwned,
        P: serde::ser::Serialize,
    {
        deserialize_response(
            reqwest::Client::new()
                .post(format!("{}/{}", self.http_url, endpoint))
                .timeout(Duration::from_secs(60))
                .json(payload)
                .with_credentials()
                .send()
                .await,
            self.client_update,
        )
        .await
    }

    async fn post_auth<T, P>(&self, endpoint: &str, payload: &P) -> Result<T, BackendError>
    where
        T: serde::de::DeserializeOwned,
        P: serde::ser::Serialize,
    {
        let token = self.get_access_token().await?;
        deserialize_response(
            reqwest::Client::new()
                .post(format!("{}/{}", self.http_url, endpoint))
                .bearer_auth(&token)
                .timeout(Duration::from_secs(60))
                .json(payload)
                .send()
                .await,
            self.client_update,
        )
        .await
    }

    async fn del_auth<T>(&self, endpoint: &str) -> Result<T, BackendError>
    where
        T: serde::de::DeserializeOwned,
    {
        let token = self.get_access_token().await?;
        deserialize_response(
            reqwest::Client::new()
                .delete(format!("{}/{}", self.http_url, endpoint))
                .timeout(Duration::from_secs(60))
                .bearer_auth(&token)
                .send()
                .await,
            self.client_update,
        )
        .await
    }
}

trait RequestBuilderCredentialsExt {
    fn with_credentials(self) -> Self;
}

impl RequestBuilderCredentialsExt for reqwest::RequestBuilder {
    #[cfg(target_arch = "wasm32")]
    fn with_credentials(self) -> Self {
        self.fetch_credentials_include()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn with_credentials(self) -> Self {
        self
    }
}

async fn deserialize_response<T>(
    response: reqwest::Result<reqwest::Response>,
    client_update: ClientUpdate,
) -> Result<T, BackendError>
where
    T: serde::de::DeserializeOwned,
{
    let Ok(response) = response else {
        return Err(BackendError::ServerNotResponding);
    };

    if let Some(server_version) = response
        .headers()
        .get(DATA_VERSION_HEADER)
        .and_then(|value| value.to_str().ok())
        && !client_update.check(server_version)
    {
        return Err(BackendError::UpdateRequired);
    }

    let status = response.status();
    if status != StatusCode::OK {
        let err = match response.json::<ErrorResponse>().await {
            Ok(e) => e.error,
            Err(_) => String::new(),
        };

        return Err(match status {
            StatusCode::NOT_FOUND => BackendError::NotFound,
            StatusCode::UNAUTHORIZED => BackendError::Unauthorized(err),
            StatusCode::FORBIDDEN => BackendError::Forbidden,
            StatusCode::CONFLICT => BackendError::UserError(err),
            StatusCode::INTERNAL_SERVER_ERROR => BackendError::ServerError(err),
            _ => BackendError::OtherError,
        });
    }

    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    if content_type.contains("msgpack") {
        let bytes = response
            .bytes()
            .await
            .map_err(|_| BackendError::OtherError)?;

        MsgpackSerdeCodec::decode(&bytes).map_err(|_| BackendError::OtherError)
    } else {
        response.json().await.map_err(|_| BackendError::OtherError)
    }
}
