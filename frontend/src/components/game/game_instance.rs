use chrono::{DateTime, Utc};
use codee::string::JsonSerdeCodec;

use leptos::{html::*, prelude::*, task::spawn_local};
use leptos_use_storage::use_session_storage;

use shared::{
    data::{area::StartAreaConfig, monster::MonsterSpecsPatch, user::UserCharacterId},
    messages::{
        client::ClientConnectMessage,
        server::{ErrorType, InitGameMessage, ServerMessage, SyncGameStateMessage},
    },
};

use crate::components::{
    backend_client::BackendClient,
    data_context::DataContext,
    game::{
        GameContext,
        battle_scene::BattleScene,
        header_menu::HeaderMenu,
        panels::{EndGrindPanel, GameInventoryPanel, PassivesPanel, SkillsPanel, StatisticsPanel},
        websocket::WebsocketContext,
    },
    shared::{
        achievements::{self, AchievementsPanel},
        almanac::AlmanacPanel,
        pets::PetsPanel,
        settings::SettingsModal,
    },
    ui::{
        loading_screen::LoadingScreen, number::format_local_time,
        progress_bars::provide_cooldown_clock, toast::*,
    },
};

#[component]
pub fn GameInstance() -> impl IntoView {
    let game_context = GameContext::new();
    provide_context(game_context);
    provide_cooldown_clock();

    let backend = expect_context::<BackendClient>();

    let (get_character_id_storage, _, _) =
        use_session_storage::<UserCharacterId, JsonSerdeCodec>("character_id");

    let (get_area_config_storage, _, _) =
        use_session_storage::<Option<StartAreaConfig>, JsonSerdeCodec>("area_config");

    let conn = expect_context::<WebsocketContext>();
    let server_down_until = RwSignal::new(None::<DateTime<Utc>>);

    let connect = Callback::new({
        let conn = conn.clone();
        move |()| {
            let conn = conn.clone();
            spawn_local(async move {
                if let Ok(jwt) = backend.get_access_token().await {
                    conn.send(
                        &ClientConnectMessage {
                            jwt,
                            character_id: get_character_id_storage.get_untracked(),
                            area_config: get_area_config_storage.get_untracked(),
                        }
                        .into(),
                    );
                }
            });
        }
    });

    Effect::new({
        move |_| {
            if conn.connected.get() {
                connect.run(());
            } else {
                game_context.opening_town_portal.set(false);
            }
        }
    });

    Effect::new({
        let conn = conn.clone();
        move |_| {
            if let Some(message) = conn.message.get() {
                if matches!(&message, ServerMessage::Connect(_)) {
                    // The server can request a fresh access token after holding
                    // this socket open for a scheduled start.
                    connect.run(());
                } else {
                    handle_message(&game_context, server_down_until, message);
                }
            }
        }
    });

    view! {
        <div class="sr-only" role="status">
            {move || game_context.opening_town_portal.get().then_some("Opening Town Portal…")}
        </div>
        <main
            class="my-0 mx-auto w-full text-center overflow-x-hidden flex flex-col min-h-screen"
            inert=move || game_context.opening_town_portal.get()
        >
            <Show
                when=move || game_context.started.get()
                fallback=move || {
                    view! {
                        <LoadingScreen
                            title="Connecting..."
                            detail=Signal::derive(move || {
                                server_down_until
                                    .get()
                                    .map(|launch_time| {
                                        format!(
                                            "Game server not available before {}, please wait here...",
                                            format_local_time(launch_time),
                                        )
                                    })
                                    .unwrap_or_else(|| {
                                        "Connecting to the game server.".to_owned()
                                    })
                            })
                        />
                    }
                }
            >
                <HeaderMenu />
                <div class="relative flex-1">
                    <BattleScene />
                    <SkillsPanel open=game_context.open_skills />
                    <PassivesPanel open=game_context.open_passives />
                    <StatisticsPanel open=game_context.open_statistics />
                    <GameInventoryPanel open=game_context.open_inventory />
                    <EndGrindPanel />
                    <SettingsModal open=game_context.open_settings />
                    <AlmanacPanel open=game_context.open_almanac realm=game_context.realm />
                    <AchievementsPanel
                        open=game_context.open_achievements
                        user_unlocks=game_context.user_unlocks
                        achievements=game_context.achievements
                    />
                    <PetsPanel
                        open=game_context.open_pets
                        character_id=Signal::derive(move || game_context.character_id.get())
                        player_pets=game_context.player_pets
                        user_unlocks=game_context.user_unlocks
                    />
                </div>
            </Show>
        </main>
    }
}

fn handle_message(
    game_context: &GameContext,
    server_down_until: RwSignal<Option<DateTime<Utc>>>,
    message: ServerMessage,
) {
    match message {
        ServerMessage::Connect(_) => {}
        ServerMessage::ServerDown(message) => {
            server_down_until.set(Some(message.expected_launch_time));
        }
        ServerMessage::InitGame(m) => {
            init_game(game_context, *m);
        }
        ServerMessage::UpdateGame(m) => {
            sync_game(game_context, *m);
        }
        ServerMessage::AchievementsUnlocked(message) => {
            let data_context = expect_context::<DataContext>();
            let toaster = expect_context::<Toasts>();

            for achievement_id in message.achievement_ids.iter() {
                game_context
                    .user_unlocks
                    .write()
                    .achievements
                    .insert(achievement_id.clone(), Utc::now());
                game_context
                    .achievements
                    .write()
                    .insert(achievement_id.clone(), Utc::now());
            }
            achievements::notify_newly_unlocked_achievements(
                data_context,
                toaster,
                message.achievement_ids,
            );
        }
        ServerMessage::Error(error_message) => {
            game_context.opening_town_portal.set(false);
            let toaster = expect_context::<Toasts>();
            show_toast(
                toaster,
                error_message.message,
                match error_message.error_type {
                    ErrorType::Server => ToastVariant::Error,
                    ErrorType::Game => ToastVariant::Warning,
                },
            );
            if error_message.must_disconnect {
                let navigate = leptos_router::hooks::use_navigate();
                navigate("/", Default::default());
            }
        }
        ServerMessage::Disconnect => {
            let navigate = leptos_router::hooks::use_navigate();
            navigate("/town", Default::default());
        }
    }
}

fn init_game(game_context: &GameContext, init_message: InitGameMessage) {
    let InitGameMessage {
        character_id,
        character_cosmetics,
        user_unlocks,
        achievements,
        has_ever_looted_gems,
        realm,
        area_id,
        map_item,
        area_specs,
        area_state,
        quest_completed,
        passives_tree_specs,
        passives_tree_state,
        passives_tree_build,
        player_base_specs,
        skill_mastery_skill_specs,
        player_specs,
        player_state,
        player_pets,
        auto_skills,
    } = init_message;

    game_context.character_id.set(character_id);
    game_context.character_cosmetics.set(character_cosmetics);
    game_context.player_pets.set(player_pets);
    game_context.user_unlocks.set(user_unlocks);
    game_context.achievements.set(achievements);
    game_context.has_ever_looted_gems.set(has_ever_looted_gems);
    game_context.area_id.set(area_id);
    game_context.realm.set(realm);
    game_context.map_item.set(map_item);
    game_context.area_specs.set(area_specs);
    game_context.area_state.set(area_state);
    game_context.quest_completed.set(quest_completed);
    game_context.passives_tree_specs.set(passives_tree_specs);
    game_context.passives_tree_state.set(passives_tree_state);
    game_context.passives_tree_build.set(passives_tree_build);
    game_context.player_base_specs.set(player_base_specs);
    game_context
        .skill_mastery_skill_specs
        .set(skill_mastery_skill_specs);
    game_context.player_specs.set(player_specs);
    game_context.player_state.set(player_state);
    game_context.player_auto_skills.set(auto_skills);
    game_context.started.set(true);
}

fn sync_game(game_context: &GameContext, sync_message: SyncGameStateMessage) {
    let SyncGameStateMessage {
        area_state,
        area_threat,
        passives_tree_state,
        player_base_specs,
        player_specs,
        player_inventory,
        player_state,
        auto_skills,
        player_resources,
        player_stamina,
        monster_specs,
        monster_specs_patch,
        monster_states,
        queued_loot,
        game_stats,
        grind_rewards,
    } = sync_message;

    game_context.area_state.sync(area_state);
    game_context.area_threat.set(area_threat);
    game_context.passives_tree_state.sync(passives_tree_state);
    game_context.player_base_specs.sync(player_base_specs);
    game_context.player_specs.sync(player_specs);
    if let Some(player_inventory) = player_inventory {
        game_context.player_inventory.set(player_inventory);
    }
    if let Some(auto_skills) = auto_skills {
        game_context.player_auto_skills.set(auto_skills);
    }
    game_context.player_resources.sync(player_resources);
    game_context.player_state.set(player_state);
    game_context.player_stamina.set(player_stamina);
    if let Some(monster_specs) = monster_specs {
        game_context.monster_specs.set(monster_specs);
        game_context
            .monster_specs_generation
            .update(|generation| *generation = generation.wrapping_add(1));
    }
    if let Some(monster_specs_patch) = monster_specs_patch {
        game_context.monster_specs.update(|monster_specs| {
            for (index, monster_specs_patch) in monster_specs_patch {
                if let Some(monster_specs) = monster_specs.get_mut(index as usize) {
                    let MonsterSpecsPatch {
                        character_attrs,
                        skill_specs_targets,
                        triggers,
                    } = monster_specs_patch;

                    if let Some(character_attrs) = character_attrs {
                        monster_specs.character_specs.character_attrs = character_attrs;
                    }
                    if let Some(triggers) = triggers {
                        monster_specs.character_specs.triggers = triggers;
                    }
                    if let Some(skill_specs_targets) = skill_specs_targets {
                        for (targets_patch, skill_specs) in skill_specs_targets
                            .into_iter()
                            .zip(monster_specs.character_specs.skills_specs.iter_mut())
                        {
                            skill_specs.targets = targets_patch;
                        }
                    }
                }
            }
        });
    }
    game_context.monster_states.set(monster_states);
    game_context.queued_loot.sync(queued_loot);
    game_context.game_stats.set(game_stats);
    if let Some(grind_rewards) = grind_rewards {
        game_context.grind_rewards.set(grind_rewards);
    }
}
