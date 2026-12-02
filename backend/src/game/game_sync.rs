use anyhow::Result;

use shared::{
    data::{
        character::CharacterSpecs,
        cosmetics::CharacterCosmetics,
        monster::MonsterSpecsPatch,
        passive::PurchasedNodes,
        pets::PlayerPets,
        user::{UserCharacterId, UserUnlocks},
    },
    messages::server::{InitGameMessage, SyncGameStateMessage},
};

use super::game_data::GameInstanceData;

use crate::websocket::WebSocketConnection;

#[derive(Debug, Clone, Copy, Default)]
pub struct MonsterSpecsPatchMask(u8);

impl MonsterSpecsPatchMask {
    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }

    pub fn insert(&mut self, index: usize) {
        assert!(
            index < u8::BITS as usize,
            "monster index exceeds patch mask capacity"
        );
        self.0 |= 1 << index;
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MonsterSpecsPatchMasks {
    pub attrs: MonsterSpecsPatchMask,
    pub skills: MonsterSpecsPatchMask,
    pub triggers: MonsterSpecsPatchMask,
}

impl MonsterSpecsPatchMasks {
    pub fn is_empty(&self) -> bool {
        let Self {
            attrs,
            skills,
            triggers,
        } = self;

        attrs.is_empty() && skills.is_empty() && triggers.is_empty()
    }

    pub fn insert_changes(
        &mut self,
        index: usize,
        before: &CharacterSpecs,
        after: &CharacterSpecs,
    ) {
        if before.character_attrs != after.character_attrs {
            self.attrs.insert(index);
        }
        if before
            .skills_specs
            .iter()
            .map(|skill| &skill.targets)
            .ne(after.skills_specs.iter().map(|skill| &skill.targets))
        {
            self.skills.insert(index);
        }
        if before.triggers != after.triggers {
            self.triggers.insert(index);
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (u8, bool, bool, bool)> + '_ {
        let changed = self.attrs.0 | self.skills.0 | self.triggers.0;
        (0..u8::BITS as u8)
            .filter(move |&index| changed & (1 << index) != 0)
            .map(|index| {
                let bit = 1 << index;
                (
                    index,
                    self.attrs.0 & bit != 0,
                    self.skills.0 & bit != 0,
                    self.triggers.0 & bit != 0,
                )
            })
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn sync_init_game(
    client_conn: &mut WebSocketConnection,
    character_id: &UserCharacterId,
    game_data: &mut GameInstanceData,
    passives_tree_build: PurchasedNodes,
    character_cosmetics: CharacterCosmetics,
    user_unlocks: UserUnlocks,
    player_pets: PlayerPets,
    has_ever_looted_gems: bool,
) -> Result<()> {
    game_data.reset_syncers();
    client_conn
        .send(
            &InitGameMessage {
                character_id: *character_id,
                character_cosmetics,
                user_unlocks,
                achievements: game_data.achievements.clone(),
                has_ever_looted_gems,
                realm: game_data.realm,
                area_id: game_data.area_id.clone(),
                map_item: game_data.map_item.clone(),
                area_specs: game_data.area_specs.clone(),
                area_state: game_data.area_state.read().clone(),
                quest_completed: game_data.quest_completed,
                passives_tree_specs: game_data.passives_tree_specs.clone(),
                passives_tree_state: game_data.passives_tree_state.read().clone(),
                passives_tree_build,
                player_base_specs: game_data.player_base_specs.read().clone(),
                skill_mastery_skill_specs: game_data.skill_mastery_skill_specs.clone(),
                player_specs: game_data.player_specs.read().clone(),
                player_state: game_data.player_state.clone(),
                player_pets,
                auto_skills: game_data.player_controller.auto_skills.read().clone(),
            }
            .into(),
        )
        .await
}

/// Start sending the current game state to the client if the previous update has finished.
/// Returns false when an update is still in flight; syncers are left untouched in that case.
pub async fn sync_update_game(
    client_conn: &mut WebSocketConnection,
    game_data: &mut GameInstanceData,
) -> Result<bool> {
    if !client_conn.poll_pending_send().await? {
        return Ok(false);
    }

    let monster_specs = game_data.monster_base_specs.sync();
    let monster_specs_to_patch = std::mem::take(&mut game_data.monster_specs_to_patch);

    let monster_specs_patch =
        (!monster_specs_to_patch.is_empty() && monster_specs.is_none()).then(|| {
            monster_specs_to_patch
                .iter()
                .filter_map(|(index, attrs, skills, triggers)| {
                    let character_specs = &game_data
                        .monster_specs
                        .get(usize::from(index))?
                        .character_specs;
                    Some((
                        index,
                        MonsterSpecsPatch {
                            character_attrs: attrs.then(|| character_specs.character_attrs.clone()),
                            skill_specs_targets: skills.then(|| {
                                character_specs
                                    .skills_specs
                                    .iter()
                                    .map(|skill| skill.targets.clone())
                                    .collect()
                            }),
                            triggers: triggers.then(|| character_specs.triggers.clone()),
                        },
                    ))
                })
                .collect()
        });

    let message = SyncGameStateMessage {
        area_state: game_data.area_state.sync(),
        area_threat: game_data.area_threat.clone(),
        passives_tree_state: game_data.passives_tree_state.sync(),
        player_base_specs: game_data.player_base_specs.sync(),
        player_specs: game_data.player_specs.sync(),
        player_inventory: game_data.player_inventory.sync(),
        player_state: game_data.player_state.clone(),
        auto_skills: game_data.player_controller.auto_skills.sync(),
        player_resources: game_data.player_resources.sync(),
        player_stamina: game_data.player_stamina,
        monster_specs,
        monster_specs_patch,
        monster_states: game_data.monster_states.clone(),
        queued_loot: game_data.queued_loot.sync(),
        game_stats: game_data.game_stats.clone(),
        grind_rewards: game_data.grind_rewards.sync(),
    };

    client_conn.start_background_send(&message.into())?;

    Ok(true)
}
