use aes_gcm::{Aes256Gcm, KeyInit};
use axum::extract::FromRef;
use base64::prelude::*;
use chrono::{DateTime, Utc};
use jsonwebtoken::{DecodingKey, EncodingKey};
use std::{env, sync::Arc};
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use backend_shared::profanities_checker::ProfanitiesChecker;

use crate::integration::{chat::ChatIntegration, discord::DiscordIntegration};

pub use crate::{
    db::pool::DbPool,
    email::EmailService,
    game::{data::master_store::MasterStore, sessions::SessionsStore},
};

#[derive(Clone)]
pub struct AppState {
    pub app_settings: AppSettings,
    pub db_pool: DbPool,
    pub email_service: EmailService,
    pub master_store: MasterStore,
    pub sessions_store: SessionsStore,
    pub game_tasks: TaskTracker,
    pub discord_integration: DiscordIntegration,
    pub chat_integration: ChatIntegration,
    pub profanities_checker: Arc<ProfanitiesChecker>,

    pub shutdown: CancellationToken,
}

#[derive(Clone)]
pub struct AppSettings {
    pub jwt_encoding_key: EncodingKey,
    pub jwt_decoding_key: DecodingKey,
    pub aes_key: Aes256Gcm,
    pub hash_key: String,
    pub frontend_url: String,
    pub game_start_at_utc: Option<DateTime<Utc>>,
    pub master_data_cache_enabled: bool,
}

impl AppSettings {
    pub fn from_env() -> Self {
        let jwt_secret = env::var("JWT_SECRET").expect("JWT_SECRET must be set");
        let aes_key_str: [u8; 32] = BASE64_STANDARD
            .decode(
                std::env::var("AES_KEY")
                    .expect("AES_KEY must be set")
                    .as_bytes(),
            )
            .expect("AES_KEY must be base64")
            .try_into()
            .expect("AES_KEY must be 32 bytes");
        let master_data_cache_enabled = env::var("MASTER_DATA_CACHE_ENABLED")
            .map(|value| {
                value
                    .parse()
                    .expect("MASTER_DATA_CACHE_ENABLED must be true or false")
            })
            .unwrap_or(true);

        Self {
            jwt_encoding_key: EncodingKey::from_secret(jwt_secret.as_ref()),
            jwt_decoding_key: DecodingKey::from_secret(jwt_secret.as_ref()),
            aes_key: Aes256Gcm::new_from_slice(&aes_key_str).expect("failed to create AES key"),
            hash_key: env::var("HASH_KEY").expect("HASH_KEY must be set"),
            frontend_url: env::var("FRONTEND_URL").expect("FRONTEND_URL must be set"),
            game_start_at_utc: env::var("GAME_START_AT_UTC")
                .ok()
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    DateTime::parse_from_rfc3339(&value)
                        .expect("GAME_START_AT_UTC must be a valid RFC 3339 timestamp")
                        .with_timezone(&Utc)
                }),
            master_data_cache_enabled,
        }
    }
}

impl FromRef<AppState> for AppSettings {
    fn from_ref(app_state: &AppState) -> AppSettings {
        app_state.app_settings.clone()
    }
}
impl FromRef<AppState> for DbPool {
    fn from_ref(app_state: &AppState) -> DbPool {
        app_state.db_pool.clone()
    }
}
impl FromRef<AppState> for EmailService {
    fn from_ref(app_state: &AppState) -> EmailService {
        app_state.email_service.clone()
    }
}
impl FromRef<AppState> for MasterStore {
    fn from_ref(app_state: &AppState) -> MasterStore {
        app_state.master_store.clone()
    }
}
impl FromRef<AppState> for SessionsStore {
    fn from_ref(app_state: &AppState) -> SessionsStore {
        app_state.sessions_store.clone()
    }
}
impl FromRef<AppState> for DiscordIntegration {
    fn from_ref(app_state: &AppState) -> DiscordIntegration {
        app_state.discord_integration.clone()
    }
}
impl FromRef<AppState> for ChatIntegration {
    fn from_ref(app_state: &AppState) -> ChatIntegration {
        app_state.chat_integration.clone()
    }
}
impl FromRef<AppState> for Arc<ProfanitiesChecker> {
    fn from_ref(app_state: &AppState) -> Arc<ProfanitiesChecker> {
        app_state.profanities_checker.clone()
    }
}
