use std::{env, sync::Arc};

use shared::data::{area::AreaLevel, item::ItemSpecs, realms::Realm};
use shared_chat::{
    messages::client::ClientPostMessage,
    types::{ChatChannel, ChatContent, LinkedItemBytes, UserId},
};

#[derive(Clone)]
pub struct ChatIntegration {
    pub chat_url: Arc<String>,
}

impl ChatIntegration {
    pub fn from_env() -> Self {
        Self {
            chat_url: Arc::new(env::var("CHAT_URL").expect("CHAT_URL must be set")),
        }
    }

    pub async fn send_private_message(
        &self,
        user_id: UserId,
        content: String,
        linked_item: Option<&ItemSpecs>,
    ) -> anyhow::Result<()> {
        let res = reqwest::Client::new()
            .post(format!("{}/message/{}", self.chat_url, user_id))
            .header("Content-Type", "application/json")
            .json(&ClientPostMessage {
                channel: ChatChannel::System,
                content: ChatContent::try_new(content)?,
                character_id: None,
                linked_item: linked_item.and_then(to_linked_item_bytes),
            })
            .send()
            .await?;

        if !res.status().is_success() {
            let err = res.text().await?;
            anyhow::bail!("Chat API error: {}", err);
        }

        Ok(())
    }

    pub async fn broadcast_message(
        &self,
        content: String,
        linked_item: Option<&ItemSpecs>,
    ) -> anyhow::Result<()> {
        let res = reqwest::Client::new()
            .post(format!("{}/message", self.chat_url))
            .header("Content-Type", "application/json")
            .json(&ClientPostMessage {
                channel: ChatChannel::System,
                content: ChatContent::try_new(content)?,
                character_id: None,
                linked_item: linked_item.and_then(to_linked_item_bytes),
            })
            .send()
            .await?;

        if !res.status().is_success() {
            let err = res.text().await?;
            anyhow::bail!("Chat API error: {}", err);
        }

        Ok(())
    }

    pub async fn broadcast_new_unique(
        &self,
        character_name: &str,
        realm: Realm,
        item_specs: &ItemSpecs,
    ) {
        if let Err(error) = self
            .broadcast_message(
                format!(
                    "'{}'{} is the first to discover {}!",
                    character_name,
                    chat_realm_label(realm),
                    item_specs.modifiers.name,
                ),
                Some(&item_specs),
            )
            .await
        {
            tracing::warn!(%error, "failed to announce uniques collection discovery");
        }
    }

    pub async fn broadcast_new_power_level(
        &self,
        character_name: &str,
        realm: Realm,
        power_level: AreaLevel,
    ) {
        if let Err(err) = self
            .broadcast_message(
                format!(
                    "'{}'{} is the first to reach Power Level {}!",
                    character_name,
                    chat_realm_label(realm),
                    power_level,
                ),
                None,
            )
            .await
        {
            tracing::error!("failed to broadcast highscore: {}", err);
        }
    }

    pub async fn broadcast_new_area_level(
        &self,
        character_name: &str,
        realm: Realm,
        max_area_level: AreaLevel,
        area_name: &str,
    ) {
        if let Err(err) = self
            .broadcast_message(
                format!(
                    "'{}'{} is the first to beat Area Level {:0} in '{}'!",
                    character_name,
                    chat_realm_label(realm),
                    max_area_level,
                    area_name,
                ),
                None,
            )
            .await
        {
            tracing::error!("failed to broadcast highscore: {}", err);
        }
    }
}

fn to_linked_item_bytes(item_specs: &ItemSpecs) -> Option<LinkedItemBytes> {
    // let mut cloned_item_specs = item_specs.clone();
    // cloned_item_specs.signature = Default::default();
    LinkedItemBytes::try_new(rmp_serde::to_vec(item_specs).ok()?).ok()
}

pub fn chat_realm_label(realm: Realm) -> &'static str {
    match realm {
        Realm::Standard => "",
        Realm::StandardSSF => " [SSF]",
        Realm::Legacy => " [Legacy]",
        Realm::LegacySSF => " [Legacy SSF]",
    }
}
