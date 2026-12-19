use std::{collections::HashMap, sync::Arc};

use codee::string::JsonSerdeCodec;
use leptos::{html::*, prelude::*, task::spawn_local, web_sys};
use leptos_router::hooks::use_navigate;

use leptos_use_storage::use_session_storage;
use shared::{
    data::{
        area::AreaSpecs,
        cosmetics::CosmeticType,
        realms::Realm,
        user::{UserCharacter, UserCharacterActivity, UserCharacterId, UserDetails},
    },
    types::Username,
};

use crate::{
    assets::img_asset,
    components::{
        accessibility::AccessibilityContext,
        backend_client::BackendClient,
        chat::{chat_context::ChatContext, chat_panel::ChatPanel},
        data_context::DataContext,
        icons::header_icons::{AchievementsIcon, AlmanacIcon},
        settings::SettingsContext,
        shared::{
            account::AccountSettingsPanel,
            achievements::{AchievementsPanel, are_rewards_available},
            almanac::AlmanacPanel,
            character_editor::CharacterEditor,
            leaderboard::LeaderboardPanel,
            news::NewsInset,
            player_count::PlayerCount,
            settings::SettingsModal,
        },
        ui::{
            ALink,
            buttons::{MenuButton, MenuButtonRed},
            card::{Card, CardInset, CardTitle},
            confirm::ConfirmContext,
            header::BaseHeaderMenu,
            loading_screen::LoadingScreen,
            toast::*,
            tooltip::{StaticTooltip, StaticTooltipPosition},
        },
    },
};

#[component]
pub fn UserDashboardPage() -> impl IntoView {
    let refresh_trigger = RwSignal::new(0u64);
    let data_context = expect_context::<DataContext>();

    let username = RwSignal::new(String::new());
    // let dashboard_user_unlocks = RwSignal::new(UserUnlocks::default());

    let async_data = LocalResource::new({
        let backend = expect_context::<BackendClient>();
        move || async move {
            let _ = refresh_trigger.read();

            if data_context.load_data(backend).await.is_err() {
                return None;
            }
            let areas = data_context.areas_specs.get_untracked();

            let user_details = backend.get_me().await.map(|r| r.user_details).ok();
            match user_details {
                Some(user_details) => {
                    let (characters, user_unlocks) = backend
                        .get_user_characters(&user_details.user.user_id)
                        .await
                        .map(|r| (r.characters, r.user_unlocks))
                        .unwrap_or_default();

                    username.set(user_details.user.username.clone());

                    Some((areas, user_details, characters, user_unlocks))
                }
                None => None,
            }
        }
    });

    let exit_fullscreen = move || {
        if let Some(doc) = web_sys::window().and_then(|w| w.document())
            && doc.fullscreen_element().is_some()
        {
            doc.exit_fullscreen();
        }
    };

    let sign_out = {
        let navigate = use_navigate();
        let backend = expect_context::<BackendClient>();
        move || {
            exit_fullscreen();
            backend.sign_out();
            spawn_local(async move {
                let _ = backend.post_signout().await;
            });
            navigate("/", Default::default());
        }
    };

    Effect::new({
        let sign_out = sign_out.clone();
        move || {
            if async_data.get().map(|x| x.is_none()).unwrap_or_default() {
                sign_out()
            }
        }
    });

    let open_settings = RwSignal::new(false);
    let open_account = RwSignal::new(false);
    let open_leaderboard = RwSignal::new(false);
    let open_achievements = RwSignal::new(false);
    let open_almanac = RwSignal::new(false);
    let open_character_panel = RwSignal::new(false);

    let selected_character_id = RwSignal::new(None);
    let selected_character_name = RwSignal::new(None);
    let selected_character_portrait = RwSignal::new(None);
    let selected_character_title = RwSignal::new(None::<String>);
    let selected_character_badge = RwSignal::new(None::<String>);

    let user_unlocks = RwSignal::new(Default::default());

    let chat_context: ChatContext = expect_context();

    view! {
        <main class="my-0 mx-auto w-full text-center overflow-x-hidden flex flex-col min-h-screen">
            <BaseHeaderMenu>
                <div class="flex gap-2">
                    <MenuButton on:click=move |_| {
                        open_settings.set(!open_settings.get_untracked());
                        open_leaderboard.set(false);
                        open_account.set(false);
                        open_achievements.set(false);
                        open_almanac.set(false);
                    }>"⚙"</MenuButton>
                    <MenuButton
                        class:hidden
                        class:xl:inline
                        on:click=move |_| {
                            chat_context.opened.set(!chat_context.opened.get_untracked())
                        }
                    >
                        "🗪"
                    </MenuButton>
                    <MenuButton on:click=move |_| {
                        open_leaderboard.set(!open_leaderboard.get_untracked());
                        open_settings.set(false);
                        open_account.set(false);
                        open_achievements.set(false);
                        open_almanac.set(false);
                    }>"Leaderboard"</MenuButton>
                    <MenuButton title="Almanac" on:click=move |_| {
                        open_almanac.update(|open| *open = !*open);
                        open_leaderboard.set(false);
                        open_settings.set(false);
                        open_account.set(false);
                        open_achievements.set(false);
                    }>
                        <AlmanacIcon />
                    </MenuButton>
                    <a
                        href="https://webidler.gitbook.io/wiki/"
                        target="_blank"
                        rel="noopener noreferrer"
                    >
                        <MenuButton>"Wiki"</MenuButton>
                    </a>
                </div>

                <h1 class=" text-shadow-lg/100 shadow-gray-950 text-amber-200 text-2xl/30 xl:text-4xl font-semibold leading-none tracking-tight font-display">
                    "Welcome, " {move || username.get()}"!"
                </h1>

                <div class="flex gap-2">
                    <MenuButton
                        on:click=move |_| {
                            open_achievements.set(!open_achievements.get_untracked());
                            open_settings.set(false);
                            open_leaderboard.set(false);
                            open_account.set(false);
                            open_almanac.set(false);
                        }
                        title="Achievements"
                    >
                        <AchievementsIcon class:text-amber-300=move || are_rewards_available(
                            user_unlocks,
                            None,
                        ) />
                    </MenuButton>
                    <MenuButton on:click=move |_| {
                        open_account.set(!open_account.get_untracked());
                        open_leaderboard.set(false);
                        open_settings.set(false);
                        open_achievements.set(false);
                        open_almanac.set(false);
                    }>"Account Settings"</MenuButton>
                    <MenuButtonRed on:click=move |_| sign_out()>"Sign Out"</MenuButtonRed>
                </div>
            </BaseHeaderMenu>

            <PlayerCount />
            <DiscordInviteBanner />

            <div class="relative flex-1">
                <SettingsModal open=open_settings />
                <LeaderboardPanel open=open_leaderboard />
                <AccountSettingsPanel open=open_account refresh_trigger />

                <Transition fallback=move || {
                    view! { <LoadingScreen detail="Loading your characters and account data." /> }
                }>
                    {move || {
                        Suspend::new(async move {
                            let (areas, user_details, mut characters, user_unlocks_data) = async_data
                                .await
                                .unwrap_or_default();
                            characters
                                .sort_by(|a, b| {
                                    let a_is_grinding = matches!(
                                        a.activity,
                                        UserCharacterActivity::Grinding(_, _)
                                    );
                                    let b_is_grinding = matches!(
                                        b.activity,
                                        UserCharacterActivity::Grinding(_, _)
                                    );
                                    b_is_grinding
                                        .cmp(&a_is_grinding)
                                        .then_with(|| b.updated_at.cmp(&a.updated_at))
                                });
                            user_unlocks.set(user_unlocks_data);
                            let areas = Arc::new(areas);

                            view! {
                                <AchievementsPanel open=open_achievements user_unlocks />
                                <AlmanacPanel open=open_almanac realm_tabs=true />
                                <CharacterEditor
                                    open=open_character_panel
                                    user_id=user_details.user.user_id
                                    on_saved=Callback::new(move |_| {
                                        refresh_trigger.update(|n| *n += 1)
                                    })
                                    selected_character_id
                                    selected_character_name
                                    selected_character_portrait
                                    selected_character_title
                                    selected_character_badge
                                    user_unlocks
                                />
                                <div class="absolute inset-0 p-1 xl:p-4">
                                    <div class="relative w-full max-h-full flex justify-between gap-1 xl:gap-4 ">

                                        <div class="w-full min-h-0 flex justify-center gap-2 xl:gap-4">
                                            <div class="relative w-3xl min-w-0">
                                                <div class="absolute inset-0 flex flex-col gap-2 xl:gap-4">
                                                    <NewsPanel />
                                                    <ChatPanel pinnable=true pin_label="Pin chat below news" />
                                                </div>
                                            </div>
                                            <CharactersSelection
                                                areas=areas.clone()
                                                characters
                                                user_details
                                                refresh_trigger
                                                open_character_panel
                                                selected_character_id
                                                selected_character_name
                                                selected_character_portrait
                                                selected_character_title
                                                selected_character_badge
                                            />
                                        </div>
                                    </div>
                                </div>
                            }
                        })
                    }}
                </Transition>
            </div>
        </main>
    }
}

#[component]
fn CharactersSelection(
    areas: Arc<HashMap<String, AreaSpecs>>,
    characters: Vec<UserCharacter>,
    user_details: UserDetails,
    refresh_trigger: RwSignal<u64>,
    open_character_panel: RwSignal<bool>,
    selected_character_id: RwSignal<Option<UserCharacterId>>,
    selected_character_name: RwSignal<Option<Username>>,
    selected_character_portrait: RwSignal<Option<String>>,
    selected_character_title: RwSignal<Option<String>>,
    selected_character_badge: RwSignal<Option<String>>,
) -> impl IntoView {
    let characters_len = characters.len();

    view! {
        <Card class="h-full w-2xl">
            <div class="flex flex-row justify-between items-center px-4">
                <CardTitle>"Your Characters"</CardTitle>
                <span class="text-sm text-zinc-400 font-medium">
                    {format!("{characters_len} / {}", user_details.max_characters)}
                </span>
            </div>

            <CardInset class="w-full h-full">
                <div class="flex flex-col gap-3">
                    <For
                        each=move || characters.clone()
                        key=|c| c.character_id
                        children=move |character| {
                            view! {
                                <CharacterSlot
                                    character=character
                                    areas=areas.clone()
                                    refresh_trigger=refresh_trigger
                                    open_character_panel
                                    selected_character_id
                                    selected_character_name
                                    selected_character_portrait
                                    selected_character_title
                                    selected_character_badge
                                />
                            }
                        }
                    />

                    {if characters_len < user_details.max_characters as usize {
                        Some(
                            view! {
                                <CreateCharacterSlot on:click=move |_| {
                                    open_character_panel.set(true);
                                    selected_character_id.set(None);
                                    selected_character_name.set(None);
                                    selected_character_portrait.set(None);
                                    selected_character_title.set(None);
                                    selected_character_badge.set(None);
                                } />
                            },
                        )
                    } else {
                        None
                    }}
                </div>
            </CardInset>
        </Card>
    }
}

#[component]
fn CharacterSlot(
    character: UserCharacter,
    refresh_trigger: RwSignal<u64>,
    areas: Arc<HashMap<String, AreaSpecs>>,
    open_character_panel: RwSignal<bool>,
    selected_character_id: RwSignal<Option<UserCharacterId>>,
    selected_character_name: RwSignal<Option<Username>>,
    selected_character_portrait: RwSignal<Option<String>>,
    selected_character_title: RwSignal<Option<String>>,
    selected_character_badge: RwSignal<Option<String>>,
) -> impl IntoView {
    let settings: SettingsContext = expect_context();
    let data_context = expect_context::<DataContext>();
    let portrait_image = data_context
        .cosmetics_specs
        .read_untracked()
        .get(&character.portrait)
        .and_then(|cosmetic| match cosmetic {
            CosmeticType::Portrait(specs) => Some(specs.image.clone()),
            _ => None,
        })
        .unwrap_or_else(|| character.portrait.clone());
    let is_legacy = matches!(character.realm, Realm::Legacy | Realm::LegacySSF);
    let is_ssf =
        character.is_ssf || matches!(character.realm, Realm::StandardSSF | Realm::LegacySSF);
    let delete_character = Arc::new({
        let backend = expect_context::<BackendClient>();
        let toaster = expect_context::<Toasts>();
        let character_id = character.character_id;

        move || {
            spawn_local(async move {
                match backend.delete_character(&character_id).await {
                    Ok(_) => {
                        refresh_trigger.update(|n| *n += 1);
                        show_toast(
                            toaster,
                            "Character deleted!".to_string(),
                            ToastVariant::Success,
                        );
                    }
                    Err(e) => {
                        show_toast(
                            toaster,
                            format!("Failed to delete character: {e}"),
                            ToastVariant::Error,
                        );
                    }
                }
            });
        }
    });

    let try_delete_character = {
        let confirm_context = expect_context::<ConfirmContext>();
        move |_| {
            (confirm_context.confirm)(
                "Deleting your character is irreversible and you will loose all items and progress, are you sure?".to_string(),
                delete_character.clone(),
            );
        }
    };

    let play_character = {
        let navigate = use_navigate();
        let (_, set_character_id_storage, _) =
            use_session_storage::<UserCharacterId, JsonSerdeCodec>("character_id");
        let (_, set_area_id_storage, _) =
            use_session_storage::<Option<String>, JsonSerdeCodec>("area_id");
        let character_activity = character.activity.clone();
        let accessibility: AccessibilityContext = expect_context();

        move |_| {
            accessibility.go_fullscreen();
            set_character_id_storage.set(character.character_id);
            match &character_activity {
                UserCharacterActivity::Rusting => navigate("/town", Default::default()),
                UserCharacterActivity::Grinding(area_id, _) => {
                    set_area_id_storage.set(Some(area_id.clone()));
                    navigate("/game", Default::default())
                }
            }
        }
    };

    let edit_character = {
        let character_id = character.character_id;
        let name = character.name.clone();
        let portrait = character.portrait.clone();
        let title = character.cosmetics.title.clone();
        let badge = character.cosmetics.badge.clone();
        move |_| {
            open_character_panel.set(true);
            selected_character_id.set(Some(character_id));
            selected_character_name.set(Username::try_new(&name).ok());
            selected_character_portrait.set(Some(portrait.clone()));
            selected_character_title.set(title.clone());
            selected_character_badge.set(badge.clone());
        }
    };

    view! {
        <div class=move || {
            format!(
                "relative overflow-clip rounded-[10px] flex flex-row items-stretch h-full border {} {} {}",
                if settings.uses_heavy_effects() {
                    "border-[#6c5329]/70"
                } else if settings.uses_surface_effects() {
                    "border-[#665131]/75"
                } else {
                    "border-[#5c4a2e]/80"
                },
                if settings.uses_surface_effects() {
                    "bg-[linear-gradient(180deg,rgba(214,177,102,0.05),rgba(0,0,0,0.14)),linear-gradient(135deg,rgba(39,38,44,0.96),rgba(18,18,22,1))]"
                } else {
                    "bg-[linear-gradient(180deg,rgba(181,147,87,0.04),rgba(0,0,0,0.1)),linear-gradient(135deg,rgba(36,35,40,0.98),rgba(19,19,23,1))]"
                },
                if settings.uses_heavy_effects() {
                    "shadow-[0_6px_16px_rgba(0,0,0,0.26),inset_0_1px_0_rgba(255,255,255,0.04),inset_0_-1px_0_rgba(0,0,0,0.32)]"
                } else {
                    ""
                },
            )
        }>
            <Show when=move || settings.uses_surface_effects()>
                <div class="pointer-events-none absolute inset-[1px] rounded-[9px] border border-[#d4b57a]/8"></div>
            </Show>
            <Show when=move || settings.uses_heavy_effects()>
                <span class="pointer-events-none absolute inset-x-6 top-[1px] h-px bg-gradient-to-r from-transparent via-[#edd39a]/40 to-transparent"></span>
            </Show>

            <div
                class=move || {
                    format!(
                        "relative z-10 w-28 min-h-0 overflow-clip border-r {}",
                        if settings.uses_surface_effects() {
                            "border-[#6c5329]/45"
                        } else {
                            "border-[#5c4a2e]/60"
                        },
                    )
                }
                style=move || {
                    if settings.uses_textures() {
                        format!(
                            "background-image: url('{}');",
                            img_asset("ui/paper_background.webp"),
                        )
                    } else {
                        "background-image: linear-gradient(180deg, rgba(227,207,176,0.92), rgba(189,163,121,0.88)); background-color: #e3cfb0;"
                            .to_string()
                    }
                }
            >
                <img
                    draggable="false"
                    src=img_asset(&portrait_image)
                    alt="Portrait"
                    class="w-full h-full object-cover"
                />
            </div>

            <div class="relative z-10 flex flex-col justify-between flex-grow p-2 xl:p-3 h-full min-w-0">
                <div class="flex gap-2 absolute top-3 right-3 z-10">
                    <MenuButton on:click=try_delete_character>"❌"</MenuButton>
                </div>

                <div class="xl:space-y-1 overflow-x-hidden text-left pr-10">
                    <div>
                        <ALink underline=false href=format!("/view-character/{}", character.name)>
                            <span class="text-lg font-semibold text-shadow-lg/100 shadow-gray-950 text-amber-300 truncate font-display">
                                {character.name.clone()}
                            </span>
                        </ALink>
                    </div>

                    <div class="flex flex-wrap items-center gap-1">
                        {if is_legacy {
                            Some(
                                view! {
                                    <span class="inline-flex items-center gap-1.5 rounded-full border border-[#8a6232]/75 px-2.5 py-1 text-[10px] font-semibold uppercase tracking-[0.14em] text-[#f4d9a4] bg-[linear-gradient(180deg,rgba(197,143,63,0.24),rgba(60,38,17,0.48))] shadow-[inset_0_1px_0_rgba(255,236,200,0.26),inset_0_-1px_0_rgba(0,0,0,0.3),0_1px_2px_rgba(0,0,0,0.3)]">
                                        "Legacy"
                                    </span>
                                },
                            )
                        } else {
                            None
                        }}
                        {if is_ssf {
                            Some(
                                view! {
                                    <StaticTooltip
                                        position=StaticTooltipPosition::Top
                                        tooltip=|| {
                                            "Solo Self Found: this character cannot trade items with other players and plays in an isolated economy."
                                        }
                                    >
                                        <span class="inline-flex cursor-help items-center gap-1.5 rounded-full border border-[#3f6365]/75 px-2.5 py-1 text-[10px] font-semibold uppercase tracking-[0.14em] text-[#b7eceb] bg-[linear-gradient(180deg,rgba(65,123,126,0.24),rgba(20,39,44,0.56))] shadow-[inset_0_1px_0_rgba(231,255,255,0.2),inset_0_-1px_0_rgba(0,0,0,0.3),0_1px_2px_rgba(0,0,0,0.3)]">
                                            "SSF"
                                        </span>
                                    </StaticTooltip>
                                },
                            )
                        } else {
                            None
                        }}
                    </div>

                    <div class="text-sm text-zinc-300 truncate">
                        {if character.power_level > 0 {
                            format!("Power Level: {}", character.power_level)
                        } else {
                            "Newbie".to_string()
                        }}
                    </div>

                    <div class="text-sm text-zinc-300 truncate">
                        {match character.activity {
                            UserCharacterActivity::Rusting => view! { "Rusting in Town" }.into_any(),
                            UserCharacterActivity::Grinding(area_id, area_level) => {
                                view! {
                                    "Grinding: "
                                    {areas
                                        .get(&area_id)
                                        .map(|area_specs| area_specs.name.clone())
                                        .unwrap_or(area_id)}
                                    " ("
                                    {area_level}
                                    ")"
                                }
                                    .into_any()
                            }
                        }}
                    </div>
                </div>

                <div class="mt-3 flex gap-2">
                    <MenuButton on:click=edit_character>"Edit"</MenuButton>
                    <MenuButton class="flex-1" on:click=play_character.clone()>
                        "Play"
                    </MenuButton>
                </div>
            </div>
        </div>
    }
}

#[component]
fn CreateCharacterSlot() -> impl IntoView {
    let settings: SettingsContext = expect_context();
    view! {
        <div class=move || {
            format!(
                "relative overflow-clip rounded-[10px] flex flex-row items-stretch min-h-[7.5rem] cursor-pointer transition active:translate-y-[1px] active:brightness-95 border {} {} {} {}",
                if settings.uses_heavy_effects() {
                    "border-[#6c5329]/65"
                } else if settings.uses_surface_effects() {
                    "border-[#665131]/70"
                } else {
                    "border-[#5c4a2e]/75"
                },
                if settings.uses_surface_effects() {
                    "bg-[linear-gradient(180deg,rgba(214,177,102,0.04),rgba(0,0,0,0.14)),linear-gradient(135deg,rgba(39,38,44,0.96),rgba(18,18,22,1))]"
                } else {
                    "bg-[linear-gradient(180deg,rgba(181,147,87,0.04),rgba(0,0,0,0.1)),linear-gradient(135deg,rgba(36,35,40,0.98),rgba(19,19,23,1))]"
                },
                if settings.uses_heavy_effects() {
                    "shadow-[0_6px_16px_rgba(0,0,0,0.24),inset_0_1px_0_rgba(255,255,255,0.04)] hover:shadow-[0_8px_18px_rgba(0,0,0,0.28),inset_0_1px_0_rgba(255,255,255,0.05)]"
                } else {
                    ""
                },
                if settings.uses_heavy_effects() {
                    "hover:border-[#a27f46]"
                } else if settings.uses_surface_effects() {
                    "hover:border-[#947542]"
                } else {
                    "hover:border-[#85683d]"
                },
            )
        }>
            <Show when=move || settings.uses_surface_effects()>
                <div class="pointer-events-none absolute inset-[1px] rounded-[9px] border border-[#d4b57a]/8"></div>
            </Show>
            <Show when=move || settings.uses_heavy_effects()>
                <span class="pointer-events-none absolute inset-x-6 top-[1px] h-px bg-gradient-to-r from-transparent via-[#edd39a]/35 to-transparent"></span>
            </Show>

            <div class=move || {
                format!(
                    "relative z-10 w-24 xl:w-28 min-h-0 border-r {} {}",
                    if settings.uses_surface_effects() {
                        "border-[#6c5329]/45"
                    } else {
                        "border-[#5c4a2e]/60"
                    },
                    if settings.uses_surface_effects() {
                        "bg-[linear-gradient(180deg,rgba(255,255,255,0.02),rgba(0,0,0,0.06)),linear-gradient(135deg,rgba(31,30,36,0.98),rgba(15,15,18,1))]"
                    } else {
                        "bg-[linear-gradient(180deg,rgba(185,150,87,0.03),rgba(0,0,0,0.04)),linear-gradient(135deg,rgba(32,31,36,0.98),rgba(16,16,19,1))]"
                    },
                )
            }>
                <div class="relative flex h-full w-full items-center justify-center">
                    <svg
                        xmlns="http://www.w3.org/2000/svg"
                        class="h-8 w-8 text-amber-300"
                        fill="none"
                        viewBox="0 0 24 24"
                        stroke="currentColor"
                        stroke-width="2"
                    >
                        <path stroke-linecap="round" stroke-linejoin="round" d="M12 4v16m8-8H4" />
                    </svg>
                </div>
            </div>

            <div class="relative z-10 flex min-w-0 flex-1 items-center px-4 xl:px-5 text-left">
                <div class="flex flex-col justify-center">
                    <div class="text-lg xl:text-xl font-semibold text-shadow-lg/100 shadow-gray-950 text-amber-300 truncate font-display">
                        "Create Character"
                    </div>
                </div>
            </div>
        </div>
    }
}

#[component]
fn DiscordInviteBanner() -> impl IntoView {
    let backend = expect_context::<BackendClient>();
    let toaster = expect_context::<Toasts>();

    let invite_url = RwSignal::new(None::<String>);
    let loading = RwSignal::new(false);

    let fetch_invite = move |_| {
        loading.set(true);

        spawn_local(async move {
            match backend.get_discord_invite().await {
                Ok(resp) => invite_url.set(Some(format!("https://discord.gg/{}", resp.code))),
                Err(e) => {
                    show_toast(
                        toaster,
                        format!("Failed to get Discord invite: {e}"),
                        ToastVariant::Error,
                    );
                }
            }

            loading.set(false);
        });
    };

    view! {
        <div class="
        sticky left-0 top-0 z-20
        items-center justify-between
        hidden xl:flex
        w-full px-4 py-2
        bg-slate-800/90 backdrop-blur
        border-b border-slate-700
        gap-4
        text-sm
        ">
            <div class="text-slate-300">
                "Help shape the future of the game and join our community on Discord to give feedback, suggest new features, and access early information."
            </div>

            {move || match invite_url.get() {
                Some(url) => {
                    view! {
                        <a
                            href=url
                            target="_blank"
                            class="px-3 py-1 rounded bg-amber-500 text-black font-semibold hover:bg-amber-400 transition"
                        >
                            "Join"
                        </a>
                    }
                        .into_any()
                }
                None => {
                    view! {
                        <button
                            on:click=fetch_invite
                            disabled=loading
                            class="px-3 py-1 rounded bg-slate-700 text-slate-200 border border-slate-600 hover:bg-slate-600 transition disabled:opacity-50"
                        >
                            {move || if loading.get() { "..." } else { "Get Link" }}
                        </button>
                    }
                        .into_any()
                }
            }}
        </div>
    }
}

#[component]
fn NewsPanel() -> impl IntoView {
    view! {
        <Card class="text-left w-full flex-1 min-h-0">
            <div class="px-4 shrink-0">
                <CardTitle>"News"</CardTitle>
            </div>

            <NewsInset class="w-full flex-1 min-h-0 gap-3" />
        </Card>
    }
}
